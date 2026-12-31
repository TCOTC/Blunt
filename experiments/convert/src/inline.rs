pub(crate) mod breaks;
mod buffer;
mod labels;
mod literal;
pub(crate) mod retry;
mod styles;
mod ticks;

use buffer::Buffer;
use pulldown_cmark::{Event, LinkType, Tag, TagEnd};
use std::ops::Range;

pub(crate) struct Element {
    pub name: &'static str,
    pub open: &'static str,
    pub close: &'static str,
    pub preserve: bool,
}

macro_rules! elements {
    ($($preserve:literal => [$($name:literal),+]),+) => {
        const ELEMENTS: &[Element] = &[$($(Element {
            name: $name,
            open: concat!("<", $name, ">"),
            close: concat!("</", $name, ">"),
            preserve: $preserve,
        }),+),+];
    }
}

elements!(
    true => ["u", "ins", "sup", "sub", "kbd", "mark", "samp", "var"],
    false => ["em", "strong", "del"]
);

pub(crate) fn lookup(name: &str) -> Option<&'static Element> {
    kind(name).map(|id| &ELEMENTS[id])
}

pub(super) fn strip_opening(text: &str) -> Option<(&'static Element, &str)> {
    ELEMENTS
        .iter()
        .find_map(|tag| Some((tag, text.strip_prefix(tag.open)?)))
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

fn line_break(raw: &str) -> bool {
    let Some(inner) = raw.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else {
        return false;
    };
    inner
        .strip_suffix('/')
        .unwrap_or(inner)
        .trim_ascii_end()
        .eq_ignore_ascii_case("br")
}

struct Opening {
    kind: usize,
    previous: Option<usize>,
    position: usize,
}

#[derive(Default)]
struct Openings {
    stack: Vec<Opening>,
    last: [Option<usize>; ELEMENTS.len()],
}

impl Openings {
    fn push(&mut self, kind: usize, position: usize) {
        let previous = self.last[kind].replace(self.stack.len());
        self.stack.push(Opening {
            kind,
            previous,
            position,
        });
    }

    fn pop(&mut self) {
        let item = self.stack.pop().unwrap();
        self.last[item.kind] = item.previous;
    }

    fn clear(&mut self) {
        if !self.stack.is_empty() {
            self.stack.clear();
            self.last.fill(None);
        }
    }

    fn close(&mut self, kind: usize) -> Option<usize> {
        let i = self.last[kind]?;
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

fn boundary(event: &Event<'_>) -> bool {
    match event {
        Event::Start(tag) => !scoped(tag.to_end()),
        Event::End(tag) => !scoped(*tag),
        Event::Rule => true,
        _ => false,
    }
}

#[derive(Default)]
struct Conflicts {
    markers: Vec<usize>,
    shield: Vec<Range<usize>>,
    labels: Vec<usize>,
    code: literal::Plan,
}

fn paired<'a>(
    source: &'a str,
    mut events: impl Iterator<Item = Located<'a>>,
    markers: &mut Vec<usize>,
    shield: &mut Vec<Range<usize>>,
) -> impl Iterator<Item = Located<'a>> {
    let mut block = memchr::memchr(b'`', source.as_bytes()).map(|_| ticks::Block::default());
    let mut pending = Openings::default();
    let mut buffer = Buffer::default();
    let mut after_break = false;
    std::iter::from_fn(move || {
        loop {
            if pending.stack.is_empty() && !buffer.is_empty() {
                return buffer.pop_front();
            }
            let Some(located) = events.next() else {
                if let Some(block) = &mut block {
                    block.finish(shield);
                }
                pending.clear();
                return buffer.pop_front();
            };
            if let Some(block) = &mut block {
                block.observe(source, &located, shield);
            }
            let (mut event, range) = located;
            if std::mem::take(&mut after_break) && matches!(event, Event::SoftBreak) {
                continue;
            }
            match event {
                Event::Start(
                    Tag::Link {
                        link_type: LinkType::Reference,
                        ref id,
                        ..
                    }
                    | Tag::Image {
                        link_type: LinkType::Reference,
                        ref id,
                        ..
                    },
                ) if !pending.stack.is_empty() && id.starts_with("</") => {
                    if let Some(end) = id.find('>')
                        && let Some((kind, true)) = token(&id[..=end])
                        && pending.last[kind].is_some()
                        && let Some(at) = source[range.clone()].rfind('[')
                    {
                        markers.push(range.start + at);
                    }
                }
                ref other if boundary(other) => pending.clear(),
                Event::InlineHtml(ref raw) if line_break(raw) => {
                    event = Event::HardBreak;
                    after_break = true;
                }
                Event::InlineHtml(raw) => {
                    let parsed = token(&raw);
                    event = Event::Text(raw);
                    match parsed {
                        Some((kind, false)) => pending.push(kind, buffer.len()),
                        Some((kind, true)) => {
                            if let Some(position) = pending.close(kind) {
                                let element = &ELEMENTS[kind];
                                buffer.replace(position, Event::InlineHtml(element.open.into()));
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
            buffer.push_back(event, range);
        }
    })
}

fn resolve<'a>(
    source: &'a str,
    input: impl Iterator<Item = Located<'a>>,
    conflicts: &mut Conflicts,
    projected: Option<&'a str>,
    changed: &[usize],
) -> impl Iterator<Item = Event<'a>> {
    let collapsed = literal::collapse(source, input, projected, &mut conflicts.code);
    let parsed = projected.unwrap_or(source);
    let mut events = paired(
        parsed,
        collapsed,
        &mut conflicts.markers,
        &mut conflicts.shield,
    );
    let brackets = memchr::memchr(b'[', source.as_bytes()).is_some();
    let decorations = memchr::memchr3(b'*', b'_', b'~', source.as_bytes()).is_some();
    let mut labels = labels::Labels::new(changed, projected);
    let literal = &mut conflicts.labels;
    let mut styles = styles::Styles::default();
    std::iter::from_fn(move || {
        if !decorations && !brackets {
            return events.next().map(|(event, _)| event);
        }
        loop {
            if let Some(event) = styles.next() {
                return Some(event);
            }
            let Some((mut event, range)) = events.next() else {
                styles.finish(source);
                return styles.next();
            };
            if brackets || matches!(event, Event::InlineHtml(_)) {
                labels.observe(source, &event, &range, literal);
            }
            if labels.in_image() && matches!(event, Event::InlineHtml(_)) {
                event = Event::Text("".into());
            }
            if !decorations {
                return Some(event);
            }
            if let Some(event) = styles.observe(source, parsed, event, range, labels.parent()) {
                return Some(event);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::ELEMENTS;
    use crate::{Error, Output, render_document, to_html, to_markdown};

    #[test]
    fn automatic_target_escaping_is_charged_before_the_next_link() {
        let source = "x `<u>` <https://a`>\n\n[z](z:z)";
        let prefix = "<p>x <code>&lt;u&gt;</code> <a href=\"https://a%60\">https://a`</a></p>\n";
        let next = prefix.len() + "<p>".len();
        for (limit, expected) in [(next - 1, Error::Expansion), (next, Error::Destination)] {
            let mut output = Output::new(source.len());
            output.budget = limit;
            let result = render_document(&mut output, source, source.find('<'));
            assert_eq!(result, Err(expected));
            assert!(output.html.starts_with(prefix));
            assert_eq!(output.html.len() + output.budget, limit);
        }
    }

    #[test]
    fn nested_elements_roundtrip_in_all_orders() {
        for a in ELEMENTS.iter().filter(|e| e.preserve) {
            for b in ELEMENTS.iter().filter(|e| e.preserve) {
                for c in ELEMENTS.iter().filter(|e| e.preserve) {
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
        for a in ELEMENTS.iter().filter(|e| e.preserve) {
            for b in ELEMENTS.iter().filter(|e| e.preserve) {
                let body = format!("{}甲{}{}乙{}", a.open, a.close, b.open, b.close);
                let html = format!("<p>{body}</p>\n");
                assert_eq!(to_html(&body).unwrap(), html);
                assert_eq!(to_markdown(&html).unwrap(), body + "\n");
            }
        }
    }
}
