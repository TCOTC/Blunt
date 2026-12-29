use pulldown_cmark::{CowStr, Event, Tag, TagEnd};
use std::collections::VecDeque;

enum Item<'a> {
    Text(CowStr<'a>),
    Code(CowStr<'a>),
    InlineHtml(CowStr<'a>),
    Strong,
    Emphasis,
    Strikethrough,
    End(TagEnd),
    SoftBreak,
    HardBreak,
    Other,
}

impl<'a> TryFrom<Event<'a>> for Item<'a> {
    type Error = Event<'a>;

    #[inline]
    fn try_from(event: Event<'a>) -> Result<Self, Self::Error> {
        Ok(match event {
            Event::Text(text) => Self::Text(text),
            Event::Code(code) => Self::Code(code),
            Event::InlineHtml(html) => Self::InlineHtml(html),
            Event::Start(Tag::Strong) => Self::Strong,
            Event::Start(Tag::Emphasis) => Self::Emphasis,
            Event::Start(Tag::Strikethrough) => Self::Strikethrough,
            Event::End(tag) => Self::End(tag),
            Event::SoftBreak => Self::SoftBreak,
            Event::HardBreak => Self::HardBreak,
            other => return Err(other),
        })
    }
}

#[derive(Default)]
pub(super) struct Buffer<'a, M> {
    link_events: usize,
    front: VecDeque<(Event<'a>, M)>,
    entries: VecDeque<(Item<'a>, M)>,
    other: VecDeque<Event<'a>>,
}

impl<'a, M> Buffer<'a, M> {
    pub(super) fn len(&self) -> usize {
        self.front.len() + self.entries.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.front.is_empty() && self.entries.is_empty()
    }

    pub(super) fn replace(&mut self, slot: usize, event: Event<'a>) {
        if let Some((target, _)) = self.front.get_mut(slot) {
            *target = event;
            return;
        }
        let entry = &mut self.entries[slot - self.front.len()].0;
        assert!(!matches!(entry, Item::Other));
        *entry = Item::try_from(event).expect("compact replacement event");
    }

    pub(super) fn text(&self, slot: usize) -> Option<&str> {
        if let Some((event, _)) = self.front.get(slot) {
            return match event {
                Event::Text(text) => Some(text),
                _ => None,
            };
        }
        match &self.entries[slot - self.front.len()].0 {
            Item::Text(text) => Some(text),
            _ => None,
        }
    }

    #[inline(always)]
    pub(super) fn push_back(&mut self, event: Event<'a>, metadata: M) {
        if self.entries.is_empty()
            && (self.front.len() < self.front.capacity()
                || self.entries.capacity() == 0 && self.front.len() < self.link_events + 4)
        {
            if matches!(&event, Event::Start(Tag::Link { .. } | Tag::Image { .. })) {
                self.link_events += 3;
            }
            self.front.push_back((event, metadata));
            return;
        }
        let item = Item::try_from(event).unwrap_or_else(|other| {
            self.other.push_back(other);
            Item::Other
        });
        self.entries.push_back((item, metadata));
    }

    #[inline(always)]
    pub(super) fn pop_front(&mut self) -> Option<(Event<'a>, M)> {
        if !self.front.is_empty() {
            self.link_events = 0;
            return self.front.pop_front();
        }
        let (item, metadata) = self.entries.pop_front()?;
        let event = match item {
            Item::Text(text) => Event::Text(text),
            Item::Code(code) => Event::Code(code),
            Item::InlineHtml(html) => Event::InlineHtml(html),
            Item::Strong => Event::Start(Tag::Strong),
            Item::Emphasis => Event::Start(Tag::Emphasis),
            Item::Strikethrough => Event::Start(Tag::Strikethrough),
            Item::End(tag) => Event::End(tag),
            Item::SoftBreak => Event::SoftBreak,
            Item::HardBreak => Event::HardBreak,
            Item::Other => self.other.pop_front().expect("missing side queue event"),
        };
        Some((event, metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::Buffer;
    use pulldown_cmark::{Event, Tag};

    #[test]
    fn partial_drains_and_reuse_preserve_event_order() {
        let mut buffer = Buffer::default();
        for base in [0, 10] {
            for i in 0..4 {
                buffer.push_back(Event::SoftBreak, base + i);
            }
            buffer.push_back(Event::Rule, base + 4);
            buffer.push_back(Event::Code("x".into()), base + 5);
            for i in 0..4 {
                assert_eq!(buffer.pop_front(), Some((Event::SoftBreak, base + i)));
            }
            buffer.push_back(Event::Start(Tag::Paragraph), base + 6);
            assert_eq!(buffer.pop_front(), Some((Event::Rule, base + 4)));
            assert_eq!(
                buffer.pop_front(),
                Some((Event::Code("x".into()), base + 5))
            );
            assert_eq!(
                buffer.pop_front(),
                Some((Event::Start(Tag::Paragraph), base + 6))
            );
            assert_eq!(buffer.pop_front(), None);
            assert!(buffer.other.is_empty());
        }
    }

    #[test]
    fn replacements_keep_metadata_and_distinguish_empty_text() {
        let mut buffer = Buffer::default();
        for slot in 0..8 {
            buffer.push_back(Event::Text("".into()), slot);
        }
        for slot in [0, 7] {
            assert_eq!(buffer.text(slot), Some(""));
            buffer.replace(slot, Event::Text("*".into()));
            assert_eq!(buffer.text(slot), Some("*"));
            buffer.replace(slot, Event::Start(Tag::Emphasis));
            assert_eq!(buffer.text(slot), None);
        }
        for slot in 0..8 {
            let event = if matches!(slot, 0 | 7) {
                Event::Start(Tag::Emphasis)
            } else {
                Event::Text("".into())
            };
            assert_eq!(buffer.pop_front(), Some((event, slot)));
        }
    }
}
