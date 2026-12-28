use blunt_append::{Event, Stream};

#[test]
fn late_definitions_only_patch_their_own_occurrences() {
    let mut stream = Stream::default();
    let mut events = Vec::new();
    let prefix = "见[1] 和[文档][1]、[文档][]、[文档]。🙂后文\n\n";
    for (i, c) in prefix.char_indices() {
        stream.push(&prefix[i..i + c.len_utf8()], |event| events.push(event));
        assert_eq!(stream.display_end(), i + c.len_utf8());
    }
    assert_eq!(stream.stable_end(), "见".len());
    stream.push(&"后文".repeat(32768), |event| events.push(event));
    assert_eq!(stream.display_end(), stream.source().len());
    for chunk in ["\n\n[1]:  https://exa", "mple.org", "/资料 ", "\r"] {
        stream.push(chunk, |event| events.push(event));
        assert!(events.is_empty());
    }
    stream.push("\n", |event| events.push(event));
    let source = stream.source();
    let [Event::Definition(line), first, second] = events.as_slice() else {
        panic!("{events:?}")
    };
    assert_eq!(&source[line.clone()], "[1]:  https://example.org/资料 \r\n");
    for (event, raw, body) in [(first, "[1]", "1"), (second, "[文档][1]", "文档")] {
        let Event::Link { text, end, url } = event else {
            panic!("{event:?}")
        };
        assert_eq!(&source[text.start - 1..*end], raw);
        assert_eq!(&source[text.clone()], body);
        assert_eq!(&source[url.clone()], "https://example.org/资料");
    }
    events.clear();
    stream.push("[1]: /ignored\n[文档]: /new", |event| events.push(event));
    assert!(matches!(events.as_slice(), [Event::Definition(_)]));
    let source = stream.finish(|event| events.push(event));
    let links: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Link { text, end, url } => {
                Some((&source[text.start - 1..*end], &source[url.clone()]))
            }
            _ => None,
        })
        .collect();
    assert_eq!(links, [("[文档][]", "/new"), ("[文档]", "/new")]);
}

#[test]
fn unresolved_references_stay_literal_through_finish() {
    let mut stream = Stream::default();
    let raw = "见[编号]、[文档][id]、[文档][]。\n\n[id]:   ";
    stream.push(raw, |e| panic!("{e:?}"));
    assert_eq!(stream.display_end(), raw.len());
    assert_eq!(stream.finish(|e| panic!("{e:?}")), raw);
}

#[test]
fn known_reference_ignores_escaped_code_and_inline_links() {
    let raw = "[x]: /first\n[x]: /second\n\\[x] `[x]` [x](/inline) [x] [t][x] [x][]\n";
    for i in 0..=raw.len() {
        let mut stream = Stream::default();
        let mut links = Vec::new();
        let mut record = |event| {
            if let Event::Link { text, end, url } = event {
                links.push((&raw[text.start - 1..end], &raw[url]));
            }
        };
        stream.push(&raw[..i], &mut record);
        stream.push(&raw[i..], &mut record);
        assert_eq!(stream.stable_end(), raw.len());
        stream.finish(record);
        assert_eq!(
            links,
            [("[x]", "/first"), ("[t][x]", "/first"), ("[x][]", "/first")]
        );
    }
}
