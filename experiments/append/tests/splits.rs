use blunt_append::{Event, Stream};

fn parse<'a>(chunks: impl IntoIterator<Item = &'a str>) -> (String, Vec<Event>) {
    let mut stream = Stream::default();
    let mut events = vec![];
    for chunk in chunks {
        stream.push(chunk, |event| events.push(event));
    }
    let source = stream.finish(|event| events.push(event));
    (source, events)
}

fn assert_splits(source: &str, expected: Vec<Event>) {
    let full = (source.to_string(), expected);
    for (i, _) in source.char_indices().chain([(source.len(), ' ')]) {
        assert_eq!(parse([&source[..i], "", &source[i..]]), full, "split {i}");
    }
    let chars = source
        .char_indices()
        .map(|(i, ch)| &source[i..i + ch.len_utf8()]);
    assert_eq!(parse(chars), full);
}

#[test]
fn matches_chinese_punctuation_escapes_and_newlines() {
    assert_splits("前**重要，**后", vec![Event::Strong(5..14)]);
    assert_splits("**🌏**", vec![Event::Strong(2..6)]);
    for input in ["", "**未完", "**a\nb**", r"\**a**", "****"] {
        assert_splits(input, vec![]);
    }
}

#[test]
fn fences_suppress_inline_marks_and_restore_offsets() {
    assert_splits(
        "```\r\n**x**\r\n```\r\n**y**",
        vec![
            Event::FenceStart(0..5),
            Event::FenceEnd(12..17),
            Event::Strong(19..20),
        ],
    );
    assert_splits(
        "```\n**x**",
        vec![Event::FenceStart(0..4), Event::FenceEnd(9..9)],
    );
    assert_splits(
        "```\n```",
        vec![Event::FenceStart(0..4), Event::FenceEnd(4..7)],
    );
    assert_splits("```", vec![Event::FenceStart(0..3), Event::FenceEnd(3..3)]);
}

#[test]
fn definitions_patch_only_matching_labels_once() {
    let text = "[a][x][b][y]\n[x]: u\n[x]: v\n[c][x]";
    assert_splits(
        text,
        vec![
            Event::Definition(13..20),
            Event::Link {
                text: 1..2,
                end: 6,
                url: 18..19,
            },
            Event::Definition(20..27),
            Event::Link {
                text: 28..29,
                end: 33,
                url: 18..19,
            },
        ],
    );
    assert_splits(
        "[a][x]\n[x]: url",
        vec![
            Event::Definition(7..15),
            Event::Link {
                text: 1..2,
                end: 6,
                url: 12..15,
            },
        ],
    );
}

#[test]
fn updates_arrive_before_finish() {
    let mut stream = Stream::default();
    let mut events = vec![];
    stream.push("[a][x]\n**字*", |e| events.push(e));
    assert!(events.is_empty());
    stream.push("*\n[x]: target\n", |e| events.push(e));
    assert_eq!(
        events,
        vec![
            Event::Strong(9..12),
            Event::Definition(15..27),
            Event::Link {
                text: 1..2,
                end: 6,
                url: 20..26
            }
        ]
    );
    assert_eq!(&stream.source()[9..12], "字");
}

#[test]
fn all_partitions_of_short_inputs_preserve_events() {
    for text in ["**x**", "```\n**\n```", "[a][x]\n[x]: b", r"\**x**"] {
        let expected = parse([text]);
        for mask in 0..1 << (text.len() - 1) {
            let mut last = 0;
            let chunks = (1..=text.len()).filter_map(|i| {
                if i < text.len() && mask & (1 << (i - 1)) == 0 {
                    return None;
                }
                let chunk = &text[last..i];
                last = i;
                Some(chunk)
            });
            assert_eq!(parse(chunks), expected, "mask {mask}");
        }
    }
}
