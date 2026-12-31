use super::buffer::Buffer;
use super::{boundary, decoration};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::num::NonZeroUsize;
use std::ops::Range;

const BATCH_BYTES: usize = 512;
const CACHE_BYTES: usize = BATCH_BYTES * 2;

#[derive(Default)]
pub(super) struct Styles<'a> {
    output: Buffer<'a, ()>,
    links: Vec<usize>,
    markers: Vec<Marker>,
    opens: Vec<usize>,
    crossed: bool,
    tilde: bool,
    next_tag: usize,
    cell_end: usize,
    line_start: bool,
    checked: usize,
    projection: Projection,
    separated: bool,
}

#[derive(Default)]
struct Projection {
    next: Vec<usize>,
    input: String,
    slots: Vec<usize>,
    cache: PairCache,
}

type Pair = (TagEnd, Range<usize>);

#[derive(Default)]
struct PairCache {
    previous: String,
    pairs: Vec<Pair>,
}

struct Marker {
    scope: usize,
    run: usize,
    at: usize,
    slot: usize,
    mate: Option<NonZeroUsize>,
    double: bool,
    line_start: bool,
}

impl Marker {
    fn width(&self) -> usize {
        1 + usize::from(self.double)
    }

    fn mismatched(&self, right: &Self, markers: &[Self], output: &Buffer<'_, ()>) -> bool {
        let (Some(a), Some(b)) = (self.mate, right.mate) else {
            return false;
        };
        let child = &markers[a.get() - 1];
        let other = &markers[b.get() - 1];
        child.scope > self.scope
            && child.scope == other.scope
            && child.run != other.run
            && output.text(child.slot).is_some_and(|text| !text.is_empty())
            && output.text(other.slot).is_some_and(|text| !text.is_empty())
    }
}

impl PairCache {
    fn visit(&mut self, input: &str, write: impl FnMut(Pair)) {
        let parse = || {
            Parser::new_ext(input, Options::ENABLE_STRIKETHROUGH)
                .into_offset_iter()
                .filter_map(|(event, range)| {
                    let Event::Start(tag) = event else {
                        return None;
                    };
                    let tag = tag.to_end();
                    decoration(tag).then_some((tag, range))
                })
        };
        if input.len() > CACHE_BYTES {
            parse().for_each(write);
        } else {
            if self.previous != input {
                self.previous.clear();
                self.previous.push_str(input);
                self.pairs.clear();
                self.pairs.extend(parse());
            }
            self.pairs.iter().cloned().for_each(write);
        }
    }
}

impl Projection {
    fn group(&mut self, markers: &[Marker], heads: &mut Vec<usize>) {
        heads.clear();
        debug_assert!(self.input.is_empty() && self.slots.is_empty());
        let active = &mut self.slots;
        self.next.resize(markers.len(), markers.len());
        for (i, marker) in markers.iter().enumerate().rev() {
            while let Some(&head) = active.last()
                && markers[head].scope > marker.scope
            {
                debug_assert!(markers[head].scope > marker.at);
                active.pop();
                heads.push(head);
            }
            self.next[i] = if let Some(head) = active.last_mut()
                && markers[*head].scope == marker.scope
            {
                std::mem::replace(head, i)
            } else {
                active.push(i);
                markers.len()
            };
        }
        heads.extend(active.drain(..).rev());
    }

    fn append_scope<'a>(
        &mut self,
        source: &'a str,
        markers: &[Marker],
        mut i: usize,
        cell_end: usize,
        output: &mut Buffer<'a, ()>,
    ) {
        let Self {
            next, input, slots, ..
        } = self;
        input.push('x');
        let mut last = None;
        while let Some(marker) = markers.get(i) {
            let at = marker.at;
            let len = marker.width();
            if last != Some(at) {
                if let Some(previous) = last {
                    input.push(neighbor(source[previous..].chars().next()));
                }
                if marker.line_start {
                    input.push(' ');
                } else if source.as_bytes()[at] == b'~'
                    && source[..at].ends_with('~')
                    && super::labels::escaped(source.as_bytes(), at - 1)
                {
                    input.push_str(r"\~");
                } else {
                    input.push(neighbor(source[..at].chars().next_back()));
                }
                slots.resize(input.len(), 0);
            }
            for offset in 0..len {
                let slot = marker.slot + offset;
                output.replace(
                    slot,
                    Event::Text(source[at + offset..at + offset + 1].into()),
                );
                slots.push(2 * i + offset);
            }
            input.push_str(&source[at..at + len]);
            last = Some(at + len);
            i = next[i];
        }
        if let Some(end) = last {
            input.push(if end == cell_end {
                ' '
            } else {
                neighbor(source[end..].chars().next())
            });
        }
    }

    fn apply(&mut self, markers: &[Marker], output: &mut Buffer<'_, ()>) {
        let input = self.input.as_str();
        let slots = &self.slots;
        let locate = |at: usize| {
            let position = slots[at];
            let marker = &markers[position / 2];
            (marker.slot + position % 2, marker)
        };
        self.cache.visit(input, |(tag, range)| {
            let len = width(&input[range.clone()], tag);
            let (a, left) = locate(range.start);
            let (b, right) = locate(range.end - len);
            if left.mismatched(right, markers, output) {
                return;
            }
            output.replace(
                a,
                Event::Start(match tag {
                    TagEnd::Emphasis => Tag::Emphasis,
                    TagEnd::Strong => Tag::Strong,
                    _ => Tag::Strikethrough,
                }),
            );
            output.replace(b, Event::End(tag));
            if len == 2 {
                output.replace(a + 1, Event::Text("".into()));
                output.replace(b + 1, Event::Text("".into()));
            }
        });
        self.input.clear();
        self.slots.clear();
    }
}

fn width(source: &str, tag: TagEnd) -> usize {
    match tag {
        TagEnd::Strong => 2,
        TagEnd::Strikethrough if source.starts_with("~~") => 2,
        _ => 1,
    }
}

fn delimiter(source: &str, range: &Range<usize>) -> bool {
    matches!(&source.as_bytes()[range.clone()], b"*" | b"_" | b"~")
        && !super::labels::escaped(source.as_bytes(), range.start)
}

impl<'a> Styles<'a> {
    pub(super) fn next(&mut self) -> Option<Event<'a>> {
        if self.markers.is_empty() {
            return self.output.pop_front().map(|(event, ())| event);
        }
        None
    }

    fn has_tag_from(&mut self, source: &str, at: usize) -> bool {
        if self.next_tag <= at {
            self.next_tag = memchr::memchr(b'<', &source.as_bytes()[at..])
                .map_or(source.len(), |offset| at + offset);
        }
        self.next_tag < source.len()
    }

    pub(super) fn observe(
        &mut self,
        source: &'a str,
        parsed: &str,
        event: Event<'a>,
        range: Range<usize>,
        parent: Option<usize>,
    ) -> Option<Event<'a>> {
        let scope = parent
            .max(self.links.last().copied())
            .map_or(0, |at| at + 1);
        let active = !self.markers.is_empty();
        let slot = self.output.len();
        let mut count = 0;
        let mut at = range.start;
        let mut mate = None;
        let line_start = std::mem::take(&mut self.line_start);
        match &event {
            Event::Start(Tag::Link { .. } | Tag::Image { .. }) => self.links.push(range.start),
            Event::End(TagEnd::Link | TagEnd::Image) => {
                self.links.pop();
            }
            Event::Start(tag) if decoration(tag.to_end()) => {
                if !active && !self.has_tag_from(source, at) {
                    return Some(event);
                }
                self.opens.push(self.markers.len());
                count = width(&source[range], tag.to_end());
            }
            Event::End(tag) if decoration(*tag) => {
                if let Some(start) = self.opens.pop() {
                    count = width(&source[range.clone()], *tag);
                    at = range.end - count;
                    if self.markers[start].scope != scope {
                        self.crossed = true;
                        self.markers[start].mate = NonZeroUsize::new(self.markers.len() + 1);
                        mate = NonZeroUsize::new(start + 1);
                    }
                }
            }
            Event::Code(_)
                if self.tilde
                    && parsed.as_bytes()[range.start] == b'<'
                    && parsed[range.clone()].contains('~') =>
            {
                self.separated = true;
            }
            Event::Text(_) if delimiter(source, &range) => {
                if !active && !self.has_tag_from(source, at) {
                    return Some(event);
                }
                self.tilde |= source.as_bytes()[at] == b'~';
                count = 1;
            }
            Event::SoftBreak | Event::HardBreak => {
                self.line_start = source[range.clone()].ends_with(['\n', '\r'])
                    || source[range.end..]
                        .trim_start_matches([' ', '\t'])
                        .starts_with(['\n', '\r'])
            }
            Event::Start(Tag::TableCell) => {
                self.finish(source);
                self.cell_end = range.end;
                self.line_start = true;
            }
            other if boundary(other) => self.finish(source),
            _ => {}
        }
        if count != 0 {
            let run = self
                .markers
                .last()
                .filter(|prev| {
                    prev.at + prev.width() == at
                        && source.as_bytes()[prev.at] == source.as_bytes()[at]
                })
                .map_or(at, |prev| prev.run);
            self.separated |= self.markers.first().is_some_and(|m| m.scope != scope);
            self.markers.push(Marker {
                line_start,
                run,
                slot,
                at,
                scope,
                mate,
                double: count == 2,
            });
        } else if !active {
            return Some(event);
        }
        let closing = matches!(&event, Event::End(tag) if decoration(*tag));
        let ready = closing && self.opens.is_empty() && !self.crossed && !self.tilde;
        self.output.push_back(event, ());
        if count == 2 {
            self.output.push_back(Event::Text("".into()), ());
        }
        if count != 0 && source.as_bytes().get(at + count) == Some(&source.as_bytes()[at]) {
            return None;
        }
        if ready {
            self.clear();
        } else if self.checked == 0
            && self.opens.is_empty()
            && count != 0
            && self.markers.len() >= 4
            && self.markers[0].scope == scope
            && self.needs_repair()
            && (self.markers.len() >= 64
                || !nearby_style(&source.as_bytes()[at + count..], closing))
        {
            self.checked = self.markers.len();
            self.repair(source);
            if self.markers.iter().all(|m| {
                (m.slot..m.slot + m.width())
                    .all(|slot| self.output.text(slot).is_none_or(str::is_empty))
            }) {
                self.clear();
            }
        }
        None
    }

    fn needs_repair(&self) -> bool {
        self.crossed || self.tilde && self.separated
    }

    pub(super) fn finish(&mut self, source: &'a str) {
        if self.needs_repair() && self.checked != self.markers.len() {
            self.repair(source);
        }
        self.clear();
    }

    fn clear(&mut self) {
        self.crossed = false;
        self.tilde = false;
        self.checked = 0;
        self.separated = false;
        self.markers.clear();
        self.opens.clear();
    }

    fn repair(&mut self, source: &'a str) {
        let heads = &mut self.opens;
        let projection = &mut self.projection;
        projection.group(&self.markers, heads);
        let groups = heads.len();
        for (index, head) in heads.drain(..).enumerate() {
            projection.append_scope(source, &self.markers, head, self.cell_end, &mut self.output);
            if index + 1 < groups && projection.input.len() < BATCH_BYTES {
                projection.input.push_str("\n\n");
            } else {
                projection.apply(&self.markers, &mut self.output);
            }
        }
    }
}

fn nearby_style(tail: &[u8], closing: bool) -> bool {
    let Some(at) = memchr::memchr(b'<', &tail[..tail.len().min(96)]) else {
        return false;
    };
    !closing || memchr::memchr3(b'*', b'_', b'~', &tail[..at]).is_some()
}

fn neighbor(c: Option<char>) -> char {
    match c {
        Some(c) if c.is_ascii_punctuation() => '.',
        Some(c) if !c.is_whitespace() => c,
        _ => ' ',
    }
}
