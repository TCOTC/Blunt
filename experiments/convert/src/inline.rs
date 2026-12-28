mod ticks;

use pulldown_cmark::{Event, Tag, TagEnd};
use std::collections::VecDeque;
use std::ops::Range;

pub(crate) struct Element {
    pub name: &'static str,
    pub open: &'static str,
    pub close: &'static str,
}

macro_rules! elements {
    ($($name:literal),+) => {
        const ELEMENTS: &[Element] = &[$(Element {
            name: $name,
            open: concat!("<", $name, ">"),
            close: concat!("</", $name, ">"),
        }),+];
    }
}

elements!("u", "ins", "sup", "sub", "kbd", "mark", "samp", "var");

pub(crate) fn lookup(name: &str) -> Option<&'static Element> {
    kind(name).map(|id| &ELEMENTS[id])
}

fn kind(name: &str) -> Option<usize> {
    ELEMENTS
        .iter()
        .position(|item| item.name.eq_ignore_ascii_case(name))
}

fn token(raw: &str) -> Option<(usize, bool)> {
    let inner = raw.strip_prefix('<')?.strip_suffix('>')?.trim_ascii_end();
    let (name, closing) = match inner.strip_prefix('/') {
        Some(name) => (name, true),
        None => (inner, false),
    };
    Some((kind(name)?, closing))
}

struct Opening {
    kind: usize,
    previous: Option<usize>,
    depth: usize,
    position: usize,
}

#[derive(Default)]
struct Openings {
    stack: Vec<Opening>,
    last: [Option<usize>; ELEMENTS.len()],
}

impl Openings {
    fn push(&mut self, kind: usize, depth: usize, position: usize) {
        let previous = self.last[kind].replace(self.stack.len());
        self.stack.push(Opening {
            kind,
            previous,
            depth,
            position,
        });
    }

    fn pop(&mut self) {
        let item = self.stack.pop().unwrap();
        self.last[item.kind] = item.previous;
    }

    fn close(&mut self, kind: usize, depth: usize) -> Option<usize> {
        let i = self.last[kind]?;
        if self.stack[i].depth != depth {
            return None;
        }
        let paired = i + 1 == self.stack.len();
        let position = self.stack[i].position;
        while self.stack.len() > i {
            self.pop();
        }
        paired.then_some(position)
    }
}

type Located<'a> = (Event<'a>, Range<usize>);

fn decoration(tag: TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough
    )
}

fn scoped(tag: TagEnd) -> bool {
    decoration(tag) || matches!(tag, TagEnd::Link | TagEnd::Image)
}

#[derive(Default)]
pub(crate) struct Conflicts {
    ticks: Vec<usize>,
    labels: Vec<usize>,
}

impl Conflicts {
    pub fn escaped(&self, source: &str) -> Option<String> {
        if self.ticks.is_empty() && self.labels.is_empty() {
            return None;
        }
        let mut literal = vec![false; source.len()];
        for &start in &self.ticks {
            for (i, _) in source.as_bytes()[start..]
                .iter()
                .take_while(|&&b| b == b'`')
                .enumerate()
            {
                literal[start + i] = true;
            }
        }
        for &start in &self.labels {
            literal[start] = true;
        }
        let mut out = String::with_capacity(source.len() + self.ticks.len() + self.labels.len());
        let mut from = 0;
        for (at, _) in literal.iter().enumerate().filter(|(_, escape)| **escape) {
            out.push_str(&source[from..at]);
            out.push('\\');
            from = at;
        }
        out.push_str(&source[from..]);
        Some(out)
    }
}

fn paired<'a>(
    source: &'a str,
    events: impl Iterator<Item = Located<'a>>,
    ticks: &mut Vec<usize>,
) -> impl Iterator<Item = Located<'a>> {
    let mut block = memchr::memchr(b'`', source.as_bytes()).map(|_| ticks::Block::default());
    let mut events = events.inspect(move |e| {
        if let Some(block) = &mut block {
            block.observe(source, e, ticks);
        }
    });
    let mut depth = 0;
    let mut pending = Openings::default();
    let mut buffer = VecDeque::<Located>::new();
    std::iter::from_fn(move || {
        loop {
            if pending.stack.is_empty() && !buffer.is_empty() {
                return buffer.pop_front();
            }
            let Some((mut event, range)) = events.next() else {
                pending.stack.clear();
                return buffer.pop_front();
            };
            match event {
                Event::Start(ref tag) if !scoped(tag.to_end()) => depth += 1,
                Event::End(tag) if !scoped(tag) => {
                    while pending.stack.last().is_some_and(|item| item.depth == depth) {
                        pending.pop();
                    }
                    depth -= 1;
                }
                Event::InlineHtml(raw) => {
                    let parsed = token(&raw);
                    event = Event::Text(raw);
                    match parsed {
                        Some((kind, false)) => pending.push(kind, depth, buffer.len()),
                        Some((kind, true)) => {
                            if let Some(position) = pending.close(kind, depth) {
                                let element = &ELEMENTS[kind];
                                buffer[position].0 = Event::InlineHtml(element.open.into());
                                event = Event::InlineHtml(element.close.into());
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            if pending.stack.is_empty() && buffer.is_empty() {
                return Some((event, range));
            }
            buffer.push_back((event, range));
        }
    })
}

struct Decoration<'a> {
    position: usize,
    parent: Option<usize>,
    marker: &'a str,
}

fn marker(source: &str, tag: TagEnd) -> &str {
    let width = match tag {
        TagEnd::Strong => 2,
        TagEnd::Strikethrough if source.starts_with("~~") => 2,
        _ => 1,
    };
    &source[..width]
}

pub(crate) fn resolve<'a>(
    source: &'a str,
    input: impl Iterator<Item = Located<'a>>,
    conflicts: &mut Conflicts,
) -> impl Iterator<Item = Event<'a>> {
    let mut events = paired(source, input, &mut conflicts.ticks);
    let check_children = memchr::memchr(b'[', source.as_bytes()).is_some()
        || memchr::memchr3(b'*', b'_', b'~', source.as_bytes()).is_some();
    let labels = &mut conflicts.labels;
    let mut brackets = Vec::<(usize, Option<usize>, bool)>::new();
    let mut parents = Vec::new();
    let mut styles = Vec::<Decoration>::new();
    let mut output = VecDeque::new();
    let mut images = 0;
    std::iter::from_fn(move || {
        if !check_children {
            return events.next().map(|(event, _)| event);
        }
        loop {
            if styles.is_empty() && !output.is_empty() {
                return output.pop_front();
            }
            let (mut event, range) = events.next()?;
            match &event {
                Event::InlineHtml(tag) => {
                    if tag.starts_with("</") {
                        parents.pop();
                    } else {
                        parents.push(range.start);
                    }
                    if images > 0 {
                        event = Event::Text("".into());
                    }
                }
                Event::Start(Tag::Image { .. } | Tag::Link { .. }) => {
                    let image = matches!(event, Event::Start(Tag::Image { .. }));
                    if !image && let Some(&(at, _, false)) = brackets.last() {
                        labels.push(at);
                    }
                    let at = range.start + usize::from(image);
                    brackets.push((at, parents.last().copied(), image));
                    images += usize::from(image);
                }
                Event::End(TagEnd::Image | TagEnd::Link) => {
                    let (at, parent, image) = brackets.pop().expect("paired label");
                    if parent != parents.last().copied() {
                        labels.push(at);
                    }
                    images -= usize::from(image);
                }
                Event::Start(tag) if decoration(tag.to_end()) => {
                    styles.push(Decoration {
                        position: output.len(),
                        parent: parents.last().copied(),
                        marker: marker(&source[range], tag.to_end()),
                    });
                }
                Event::End(tag) if decoration(*tag) => {
                    let start = styles.pop().expect("paired decoration");
                    if start.parent != parents.last().copied() {
                        output[start.position] = Event::Text(start.marker.into());
                        event = Event::Text(start.marker.into());
                    }
                }
                _ => {}
            }
            if styles.is_empty() && output.is_empty() {
                return Some(event);
            }
            output.push_back(event);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::ELEMENTS;
    use crate::{to_html, to_markdown};

    #[test]
    fn nested_elements_roundtrip_in_all_orders() {
        for a in ELEMENTS {
            for b in ELEMENTS {
                for c in ELEMENTS {
                    let body = format!(
                        "{}甲{}乙{}丙{}丁{}戊{}",
                        a.open, b.open, c.open, c.close, b.close, a.close
                    );
                    let html = format!("<p>{body}</p>\n");
                    assert_eq!(to_html(&body).unwrap(), html);
                    assert_eq!(to_markdown(&html).unwrap(), body + "\n");
                }
            }
        }
    }

    #[test]
    fn adjacent_tags_have_independent_boundaries() {
        for a in ELEMENTS {
            for b in ELEMENTS {
                let body = format!("{}甲{}{}乙{}", a.open, a.close, b.open, b.close);
                let html = format!("<p>{body}</p>\n");
                assert_eq!(to_html(&body).unwrap(), html);
                assert_eq!(to_markdown(&html).unwrap(), body + "\n");
            }
        }
    }
}
