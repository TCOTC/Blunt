use comrak::{Arena, nodes::NodeValue, parse_document};
use pulldown_cmark::{Event, Options, Parser, Tag};
use std::hint::black_box;

enum Kind {
    Document,
    Heading,
    Quote,
    List,
    Item,
    CodeBlock,
    Rule,
    Emph,
    Strong,
    Link,
    Image,
    Code,
    Table,
    Strike,
}

fn signature(kinds: impl Iterator<Item = Kind>) -> String {
    let mut counts = [0usize; Kind::Strike as usize + 1];
    for kind in kinds {
        counts[kind as usize] += 1;
    }
    counts.map(|n| n.to_string()).join(" ")
}

fn event_kind(event: Event<'_>) -> Option<Kind> {
    Some(match event {
        Event::Start(Tag::Heading { .. }) => Kind::Heading,
        Event::Start(Tag::BlockQuote(_)) => Kind::Quote,
        Event::Start(Tag::List(_)) => Kind::List,
        Event::Start(Tag::Item) => Kind::Item,
        Event::Start(Tag::CodeBlock(_)) => Kind::CodeBlock,
        Event::Rule => Kind::Rule,
        Event::Start(Tag::Emphasis) => Kind::Emph,
        Event::Start(Tag::Strong) => Kind::Strong,
        Event::Start(Tag::Link { .. }) => Kind::Link,
        Event::Start(Tag::Image { .. }) => Kind::Image,
        Event::Code(_) => Kind::Code,
        Event::Start(Tag::Table(_)) => Kind::Table,
        Event::Start(Tag::Strikethrough) => Kind::Strike,
        _ => return None,
    })
}

fn node_kind(value: &NodeValue) -> Option<Kind> {
    Some(match value {
        NodeValue::Document => Kind::Document,
        NodeValue::Heading(_) => Kind::Heading,
        NodeValue::BlockQuote => Kind::Quote,
        NodeValue::List(_) => Kind::List,
        NodeValue::Item(_) => Kind::Item,
        NodeValue::CodeBlock(_) => Kind::CodeBlock,
        NodeValue::ThematicBreak(_) => Kind::Rule,
        NodeValue::Emph(_) => Kind::Emph,
        NodeValue::Strong(_) => Kind::Strong,
        NodeValue::Link(_) => Kind::Link,
        NodeValue::Image(_) => Kind::Image,
        NodeValue::Code(_) => Kind::Code,
        NodeValue::Table(_) => Kind::Table,
        NodeValue::Strikethrough(_) => Kind::Strike,
        _ => return None,
    })
}

pub(super) fn pulldown(input: &str, flags: Options) -> Result<(), String> {
    let kinds = Parser::new_ext(input, flags).filter_map(event_kind);
    let preview = signature(std::iter::once(Kind::Document).chain(kinds));
    super::batches(input, preview, 1, |source| {
        for event in Parser::new_ext(source, flags) {
            black_box(&event);
        }
        Ok(1)
    })
}

pub(super) fn comrak(input: &str, options: &comrak::Options<'_>) -> Result<(), String> {
    let preview = {
        let arena = Arena::new();
        let root = parse_document(&arena, input, options);
        signature(
            root.descendants()
                .filter_map(|node| node_kind(&node.data.borrow().value)),
        )
    };
    super::batches(input, preview, 1, |source| {
        let arena = Arena::new();
        black_box(parse_document(&arena, source, options));
        Ok(1)
    })
}
