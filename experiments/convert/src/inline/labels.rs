use super::boundary;
use pulldown_cmark::{BrokenLink, CowStr, Event, LinkType, Options, Parser, Tag, TagEnd};
use std::cell::{Cell, OnceCell};
use std::ops::Range;

pub(super) fn escaped(bytes: &[u8], at: usize) -> bool {
    bytes[..at]
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count()
        % 2
        == 1
}

fn changed_in(changed: &[usize], key: &Range<usize>) -> bool {
    changed
        .get(changed.partition_point(|&at| at < key.start))
        .is_some_and(|&at| at < key.end)
}

struct Element {
    at: usize,
    base: usize,
}

struct Link {
    at: usize,
    kind: LinkType,
    image: bool,
    nested: bool,
}

#[derive(Default)]
pub(super) struct Labels<'a, 'source> {
    changed: &'a [usize],
    projected: Option<&'source str>,
    parents: Vec<Element>,
    opens: Vec<usize>,
    links: Vec<Link>,
    after: usize,
    images: usize,
}

impl<'a, 'source> Labels<'a, 'source> {
    pub(super) fn new(changed: &'a [usize], projected: Option<&'source str>) -> Self {
        Self {
            changed,
            projected,
            ..Self::default()
        }
    }

    fn rewritten(&self, source: &str, key: Range<usize>) -> bool {
        changed_in(self.changed, &key)
            || self
                .projected
                .is_some_and(|masked| source[key.clone()] != masked[key])
    }

    pub(super) fn parent(&self) -> Option<usize> {
        self.parents.last().map(|p| p.at)
    }

    pub(super) fn in_image(&self) -> bool {
        self.images != 0
    }

    fn bracket(&mut self, bytes: &[u8], at: usize, literal: &mut Vec<usize>) {
        let base = self.parents.last().map_or(0, |p| p.base);
        if bytes[at] == b'[' {
            self.opens.push(at);
        } else if self.opens.len() > base {
            self.opens.pop();
        } else if base != 0 {
            literal.push(at);
        }
    }

    pub(super) fn observe(
        &mut self,
        source: &str,
        event: &Event<'_>,
        range: &Range<usize>,
        literal: &mut Vec<usize>,
    ) {
        let bytes = source.as_bytes();
        let previous = std::mem::replace(&mut self.after, range.end);
        match event {
            Event::InlineHtml(tag) if tag.starts_with("</") => {
                if let Some(parent) = self.parents.pop() {
                    literal.extend(self.opens.drain(parent.base..));
                }
            }
            Event::InlineHtml(_) => self.parents.push(Element {
                at: range.start,
                base: self.opens.len(),
            }),
            Event::Start(Tag::Image { link_type, .. } | Tag::Link { link_type, .. }) => {
                let image = matches!(event, Event::Start(Tag::Image { .. }));
                if !image && let Some(outer) = self.links.last_mut() {
                    outer.nested = !outer.image;
                }
                let at = range.start + usize::from(image);
                if bytes[at] == b'[' {
                    self.bracket(bytes, at, literal);
                    self.after = at + 1;
                }
                self.links.push(Link {
                    at,
                    kind: *link_type,
                    image,
                    nested: false,
                });
                self.images += usize::from(image);
            }
            Event::End(TagEnd::Image | TagEnd::Link) => {
                let Some(link) = self.links.pop() else { return };
                self.images -= usize::from(link.image);
                if bytes[link.at] != b'[' {
                    return;
                }
                let start = previous.max(link.at + 1);
                let Some(offset) = bytes
                    .get(start..range.end)
                    .and_then(|tail| memchr::memchr(b']', tail))
                else {
                    return;
                };
                let close = start + offset;
                self.bracket(bytes, close, literal);
                if link.nested {
                    literal.extend([link.at, close]);
                }
                match link.kind {
                    LinkType::Shortcut | LinkType::Collapsed
                        if self.rewritten(source, link.at..close) =>
                    {
                        literal.extend([link.at, close]);
                        if link.kind == LinkType::Collapsed && bytes[close + 1..].starts_with(b"[]")
                        {
                            literal.extend([close + 1, close + 2]);
                        }
                    }
                    LinkType::Reference if self.rewritten(source, close + 1..range.end) => {
                        if let Some(skip) = memchr::memchr(b'[', &bytes[close + 1..range.end]) {
                            literal.push(close + 1 + skip);
                        }
                    }
                    _ => {}
                }
                if matches!(link.kind, LinkType::Collapsed | LinkType::CollapsedUnknown)
                    && bytes[range.end..].starts_with(b"[]")
                {
                    self.after += 2;
                }
            }
            Event::Text(_) if matches!(&bytes[range.clone()], b"[" | b"]" | b"![") => {
                let at = range.end - 1;
                let before = &bytes[..at];
                if !escaped(bytes, at) {
                    self.bracket(bytes, at, literal);
                } else if bytes[at] == b'[' && before.ends_with(b"]\\") {
                    literal.push(at);
                }
            }
            other if boundary(other) => self.opens.clear(),
            _ => {}
        }
    }
}

fn original_key(source: &str, projected: &str, key: &str) -> Option<String> {
    let mut positions = memchr::memchr2_iter(b'x', b'^', key.as_bytes());
    let mut restored = key.as_bytes().to_vec();
    for at in memchr::memchr2_iter(b'x', b'^', projected.as_bytes()) {
        let pos = positions.next()?;
        if restored[pos] != projected.as_bytes()[at] {
            return None;
        }
        restored[pos] = source.as_bytes()[at];
    }
    if positions.next().is_some() {
        return None;
    }
    String::from_utf8(restored).ok()
}

#[derive(Default)]
pub(super) struct Recovery<'a> {
    parser: OnceCell<Parser<'a>>,
    pub(super) exhausted: Cell<bool>,
}

impl Recovery<'_> {
    pub(super) fn placeholders(&self, masked: &str) -> Option<String> {
        let mut input = String::new();
        for (label, _) in self.parser.get()?.reference_definitions().iter() {
            input.push('[');
            input.push_str(label);
            if escaped(label.as_bytes(), label.len()) {
                input.push(' ');
            }
            input.push_str("]: <>\n");
        }
        input.push('\n');
        input.push_str(masked);
        Some(input)
    }
}

fn key_span(
    masked: &str,
    kind: LinkType,
    span: Range<usize>,
    replay: bool,
) -> Option<(Range<usize>, LinkType)> {
    let recovered = match kind {
        LinkType::Reference => LinkType::ReferenceUnknown,
        LinkType::Shortcut => LinkType::ShortcutUnknown,
        LinkType::Collapsed => LinkType::CollapsedUnknown,
        LinkType::ReferenceUnknown | LinkType::ShortcutUnknown | LinkType::CollapsedUnknown
            if replay =>
        {
            kind
        }
        _ => return None,
    };
    if recovered != LinkType::ReferenceUnknown {
        return Some((span, recovered));
    }
    let (start, _) = masked[span.clone()]
        .rmatch_indices('[')
        .find(|(at, _)| !escaped(masked.as_bytes(), span.start + at))?;
    Some((span.start + start..span.end, recovered))
}

enum Fetch {
    Identity,
    Target,
}

fn target<'a, 'source: 'a>(
    defs: &'a pulldown_cmark::RefDefs<'source>,
    raw: &'source str,
    projected: &str,
    label: &str,
    fetch: Fetch,
) -> Option<(CowStr<'a>, CowStr<'a>)> {
    let start = usize::from(projected.starts_with('!')) + 1;
    if projected
        .get(start..)
        .and_then(|s| s.strip_prefix(label))
        .is_some_and(|s| matches!(s, "]" | "][]"))
    {
        let found = defs.get(&raw[start..start + label.len()])?;
        return Some(match fetch {
            Fetch::Identity => ("".into(), "".into()),
            Fetch::Target => (
                CowStr::Borrowed(&found.dest),
                CowStr::Borrowed(found.title.as_deref().unwrap_or_default()),
            ),
        });
    }
    let restored = if raw == projected {
        None
    } else {
        Some(original_key(raw, projected, label)?)
    };
    let found = defs.get(restored.as_deref().unwrap_or(label))?;
    Some(match fetch {
        Fetch::Identity => ("".into(), "".into()),
        Fetch::Target => (
            found.dest.clone(),
            found.title.clone().unwrap_or_else(|| "".into()),
        ),
    })
}

pub(super) fn retry<'a, 'source: 'a>(
    source: &'source str,
    masked: &'a str,
    options: Options,
    recovery: Option<&'a Recovery<'source>>,
    changed: &'a [usize],
    placeholders: Option<&'a str>,
) -> impl Iterator<Item = super::Located<'a>> {
    let input = placeholders.unwrap_or(masked);
    let offset = input.len() - masked.len();
    let replay = placeholders.is_some();
    let original = move |kind: LinkType, range: Range<usize>, label: &str, fetch: Fetch| {
        let state = recovery?;
        let (span, recovered) = key_span(masked, kind, range, replay)?;
        if changed_in(changed, &span) {
            return None;
        }
        let raw = &source[span.clone()];
        let projected = &masked[span];
        let renamed = raw != projected;
        if !renamed && (!replay || state.exhausted.get()) {
            return None;
        }
        let defs = state
            .parser
            .get_or_init(|| Parser::new_ext(source, options))
            .reference_definitions();
        let pair = target(defs, raw, projected, label, fetch)?;
        Some((if renamed { recovered } else { kind }, pair))
    };
    let missing = move |link: BrokenLink<'a>| {
        let range = link.span.start.checked_sub(offset)?..link.span.end - offset;
        let fetch = if replay {
            Fetch::Identity
        } else {
            Fetch::Target
        };
        original(link.link_type, range, &link.reference, fetch).map(|(_, pair)| pair)
    };
    let mut provisional = false;
    let mut projected_budget = crate::ReferenceBudget::new(input.len());
    let mut corrected_budget = crate::ReferenceBudget::new(masked.len());
    let parser = Parser::new_with_broken_link_callback(input, options, Some(missing));
    if offset != 0
        && let Some(state) = recovery
    {
        let original = state
            .parser
            .get_or_init(|| Parser::new_ext(source, options))
            .reference_definitions();
        let current = parser.reference_definitions();
        if current.iter().count() != original.iter().count()
            || original.iter().any(|(label, _)| {
                current.get(label).is_none_or(|def| {
                    def.span.end > offset || !def.dest.is_empty() || def.title.is_some()
                })
            })
        {
            state.exhausted.set(true);
        }
    }
    let valid = recovery.is_none_or(|state| !state.exhausted.get());
    parser
        .into_offset_iter()
        .map_while(move |(mut event, range)| {
            if !valid {
                return None;
            }
            if range.start < offset {
                recovery?.exhausted.set(true);
                return None;
            }
            let range = range.start - offset..range.end - offset;
            if let Some(state) = recovery
                && let Event::Start(
                    Tag::Link {
                        link_type,
                        dest_url,
                        title,
                        id,
                    }
                    | Tag::Image {
                        link_type,
                        dest_url,
                        title,
                        id,
                    },
                ) = &mut event
                && crate::reference(*link_type)
            {
                provisional |= !changed.is_empty() && changed_in(changed, &range);
                let projected_ok = projected_budget.charge(dest_url, title);
                let fetch = if state.exhausted.get() {
                    Fetch::Identity
                } else {
                    Fetch::Target
                };
                if let Some((kind, (url, name))) = original(*link_type, range.clone(), id, fetch) {
                    *link_type = kind;
                    *dest_url = url;
                    *title = name;
                }
                let corrected_ok = corrected_budget.charge(dest_url, title);
                if !projected_ok || !corrected_ok {
                    if provisional {
                        state
                            .parser
                            .get_or_init(|| Parser::new_ext(source, options));
                    }
                    if state.parser.get().is_some() {
                        state.exhausted.set(true);
                        if offset == 0 {
                            return None;
                        }
                    }
                }
            }
            Some((event, range))
        })
        .filter(move |(event, range)| super::retry::visible(source, changed, event, range))
        .fuse()
}
