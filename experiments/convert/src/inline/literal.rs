mod containers;

use super::{Buffer, Located, boundary};
use containers::Containers;
use memchr::{memchr_iter, memchr3_iter};
use pulldown_cmark::{CowStr, Event, LinkType, Tag};
use std::ops::Range;

fn tag(bytes: &[u8]) -> bool {
    bytes
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"code"))
        && bytes[4..]
            .iter()
            .find(|&&b| !matches!(b, b' ' | b'\t' | 12))
            == Some(&b'>')
}

fn closer(bytes: &[u8]) -> Option<usize> {
    memchr_iter(b'<', bytes).find(|&at| bytes[at + 1..].strip_prefix(b"/").is_some_and(tag))
}

fn plain_continuations(mut body: &[u8], in_quote: bool) -> bool {
    while let Some(at) = memchr::memchr2(b'\r', b'\n', body) {
        let next = at + 1 + usize::from(body[at..].starts_with(b"\r\n"));
        body = &body[next..];
        if in_quote {
            body = body.strip_prefix(b">").unwrap_or(body);
        }
        let Some(start) = body.iter().position(|&b| !matches!(b, b' ' | b'\t')) else {
            return true;
        };
        body = &body[start..];
        if matches!(body[0], b'*' | b'_' | b'`' | b'~') {
            body = &body[1 + usize::from(body.get(1) == Some(&body[0]))..];
        }
        if !matches!(
            body.first(),
            Some(b'a'..=b'z' | b'A'..=b'Z' | 128..=255 | b'[' | b'!' | b'&' | b'\\')
        ) {
            return false;
        }
    }
    true
}

fn entity(s: &str) -> Option<(usize, char, Option<char>)> {
    let n = s.as_bytes().iter().take(33).position(|&b| b == b';')?;
    let name = &s[..n];
    if let Some(number) = name.strip_prefix('#') {
        let (digits, base, max) = match number.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, 6),
            None => (number, 10, 7),
        };
        if digits.len() > max || digits.starts_with('+') {
            return None;
        }
        let point = u32::from_str_radix(digits, base).ok()?;
        let ch = char::from_u32(point)
            .filter(|&c| c != '\0')
            .unwrap_or(char::REPLACEMENT_CHARACTER);
        return Some((n + 1, ch, None));
    }
    let &(first, second) = html5ever::data::NAMED_ENTITIES.get(&s[..=n])?;
    Some((
        n + 1,
        char::from_u32(first)?,
        char::from_u32(second).filter(|&c| c != '\0'),
    ))
}

fn literal<'a>(text: &'a str, cell: bool, containers: &Containers) -> CowStr<'a> {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut from = 0;
    let special = if cell { b'\\' } else { b'\n' };
    for at in memchr3_iter(b'&', b'\r', special, bytes) {
        match bytes[at] {
            b'&' => {
                let Some((len, ch, extra)) = entity(&text[at + 1..]) else {
                    continue;
                };
                out.push_str(&text[from..at]);
                out.push(ch);
                out.extend(extra);
                from = at + 1 + len;
            }
            b'\\' if bytes.get(at + 1) == Some(&b'|') => {
                out.push_str(&text[from..at]);
                from = at + 1;
            }
            b'\r' | b'\n' if at >= from => {
                out.push_str(&text[from..at]);
                out.push('\n');
                from = at + 1 + usize::from(bytes[at..].starts_with(b"\r\n"));
                from += containers.continuation(&bytes[from..], &mut out);
            }
            _ => {}
        }
    }
    if from == 0 {
        return text.into();
    }
    out.push_str(&text[from..]);
    out.into()
}

#[derive(Default)]
struct Block<'a> {
    containers: Containers,
    end: Option<usize>,
    cell: bool,
    brackets: bool,
    next_close: usize,
    item_end: usize,
    quote_end: usize,
    pending: Buffer<'a, Range<usize>>,
}

impl<'a> Block<'a> {
    fn next(&mut self, events: &mut impl Iterator<Item = Located<'a>>) -> Option<Located<'a>> {
        self.pending.pop_front().or_else(|| events.next())
    }

    fn body(
        &mut self,
        source: &str,
        (event, range): &Located,
        events: &mut impl Iterator<Item = Located<'a>>,
    ) -> Option<Range<usize>> {
        match event {
            _ if boundary(event) => {
                self.containers.observe(source, event, range.start);
                if matches!(event, Event::Start(Tag::BlockQuote(_))) {
                    self.quote_end = range.end;
                }
                self.end = matches!(
                    event,
                    Event::Start(Tag::Paragraph | Tag::Heading { .. } | Tag::TableCell)
                )
                .then_some(range.end);
                self.item_end = if matches!(event, Event::Start(Tag::Item)) {
                    range.end
                } else {
                    usize::MAX
                };
                self.cell = matches!(event, Event::Start(Tag::TableCell));
                self.brackets = false;
            }
            Event::Text(text) if !self.brackets => self.brackets = text.contains('['),
            Event::InlineHtml(raw) if tag(&raw.as_bytes()[1..]) => {
                if self.next_close < range.end {
                    self.next_close = closer(&source.as_bytes()[range.end..])
                        .map_or(usize::MAX, |offset| range.end + offset);
                }
                let close = self.next_close;
                if close >= self.end.unwrap_or(self.item_end) {
                    return None;
                }
                if self.end.is_some()
                    || plain_continuations(
                        &source.as_bytes()[range.end..close],
                        close < self.quote_end,
                    )
                {
                    return Some(range.end..close);
                }
                for (event, span) in events {
                    let stop = boundary(&event);
                    let reached = span.end > close;
                    self.pending.push_back(event, span);
                    if stop {
                        break;
                    }
                    if reached {
                        return Some(range.end..close);
                    }
                }
                self.end = Some(0);
            }
            _ => {}
        }
        None
    }
}

#[derive(Default)]
pub(super) struct Plan {
    restored: Vec<Range<usize>>,
    keep: Vec<Range<usize>>,
    retry: bool,
    stale: bool,
}

fn interferes_with_label(source: &str, event: &Event<'_>, range: &Range<usize>) -> bool {
    match event {
        Event::Start(Tag::Link { .. }) => true,
        Event::Text(text) => {
            text.as_ref() == "]"
                && &source[range.clone()] == "]"
                && !super::labels::escaped(source.as_bytes(), range.start)
        }
        _ => false,
    }
}

fn tick_projection(original: &str, masked: &str) -> bool {
    original.len() == masked.len()
        && original != masked
        && original
            .bytes()
            .zip(masked.bytes())
            .all(|(a, b)| a == b || (a, b) == (b'`', b'^'))
}

fn restore_ticks<'a>(original: &'a str, masked: &str, code: &str) -> Option<CowStr<'a>> {
    if !tick_projection(original, masked) {
        return None;
    }
    if code == masked {
        return Some(CowStr::Borrowed(original));
    }
    let mut text = code.as_bytes().to_vec();
    let mut carets = memchr_iter(b'^', code.as_bytes());
    for at in memchr_iter(b'^', masked.as_bytes()) {
        text[carets.next()?] = original.as_bytes()[at];
    }
    String::from_utf8(text).ok().map(CowStr::from)
}

pub(super) fn collapse<'a>(
    source: &'a str,
    mut events: impl Iterator<Item = Located<'a>>,
    projected: Option<&'a str>,
    plan: &mut Plan,
) -> impl Iterator<Item = Located<'a>> {
    let mut block = Block::default();
    let mut from = 0;
    std::iter::from_fn(move || {
        let mut skip = 0;
        'scan: loop {
            let Some(mut opening) = block.next(&mut events) else {
                if let Some(masked) = projected {
                    plan.stale |= source[from..] != masked[from..];
                }
                return None;
            };
            if opening.1.start < skip {
                continue;
            }
            let Some(body) = block.body(source, &opening, &mut events) else {
                if skip != 0 {
                    continue;
                }
                if let Some(masked) = projected {
                    plan.restore(&mut opening, source, masked, &mut from);
                }
                return Some(opening);
            };
            while let Some((event, r)) = block.next(&mut events) {
                if r.start == body.end && matches!(event, Event::InlineHtml(_)) {
                    let mut keep = plan.retry && source[body.clone()].contains('[');
                    if let Some(masked) = projected {
                        plan.stale |= source[from..body.start] != masked[from..body.start];
                        keep |= source[body.clone()] != masked[body.clone()];
                        from = body.end;
                    }
                    if keep {
                        plan.keep.push(body.clone());
                    }
                    if skip != 0 {
                        continue 'scan;
                    }
                    return Some((
                        Event::Code(literal(&source[body], block.cell, &block.containers)),
                        opening.1.start..r.end,
                    ));
                }
                if r.start < body.start
                    || r.end > body.end
                    || block.brackets && interferes_with_label(source, &event, &r)
                {
                    plan.retry = true;
                    skip = body.end;
                    plan.keep.push(body);
                    continue 'scan;
                }
                if let Event::Start(Tag::Link { link_type, .. } | Tag::Image { link_type, .. }) =
                    event
                {
                    plan.retry |= crate::reference(link_type);
                }
            }
            return None;
        }
    })
}

impl Plan {
    fn restore<'a>(
        &mut self,
        (event, range): &mut Located<'a>,
        source: &'a str,
        masked: &str,
        from: &mut usize,
    ) {
        let text = match event {
            Event::Start(Tag::Link {
                link_type: LinkType::Autolink | LinkType::Email,
                dest_url,
                ..
            }) => {
                let address = &source[range.start + 1..range.end - 1];
                if tick_projection(address, dest_url) {
                    *dest_url = CowStr::Borrowed(address);
                }
                return;
            }
            Event::Code(text) | Event::Text(text) => text,
            _ => return,
        };
        let Some(restored) = restore_ticks(&source[range.clone()], &masked[range.clone()], text)
        else {
            return;
        };
        *text = restored;
        let gap_changed = source[*from..range.start] != masked[*from..range.start];
        self.stale |= gap_changed;
        if !gap_changed
            && let Some(last) = self.restored.last_mut()
            && last.end == *from
        {
            last.end = range.end;
        } else {
            self.restored.push(range.clone());
        }
        *from = range.end;
    }

    pub(super) fn pending(&self) -> bool {
        self.retry || self.stale
    }

    pub(super) fn mask(
        &self,
        source: &str,
        projected: Option<&str>,
        shield: &[Range<usize>],
        pending_labels: bool,
    ) -> Option<String> {
        if !self.retry && shield.is_empty() && (!self.stale || pending_labels) {
            return None;
        }
        let mut masked = source.as_bytes().to_vec();
        if let Some(old) = projected {
            for span in &self.restored {
                masked[span.clone()].copy_from_slice(&old.as_bytes()[span.clone()]);
            }
        }
        for body in &self.keep {
            for at in body.clone() {
                match masked[at] {
                    b'\\' if masked.get(at + 1) == Some(&b'|') => {}
                    b'`' | b'*' | b'_' | b'~' | b'[' | b']' | b'<' | b'\\' => masked[at] = b'x',
                    _ => {}
                }
            }
        }
        for run in shield {
            masked[run.clone()].fill(b'^');
        }
        Some(String::from_utf8(masked).unwrap())
    }
}
