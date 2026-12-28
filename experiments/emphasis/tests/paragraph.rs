use blunt_emphasis::{BOUNDED, Mark, Paragraph, Parser, Policy, SCAN};

fn parse<'a>(parts: impl IntoIterator<Item = &'a str>, policy: Policy) -> (Vec<Mark>, Vec<usize>) {
    let mut paragraph = Paragraph::new(policy);
    let mut events = vec![];
    let mut bounds = vec![];
    let mut stable = 0;
    let mut len = 0;
    for part in parts {
        paragraph.push(part, |mark| {
            assert!(mark.open >= stable, "{mark:?} before {stable}");
            events.push(mark);
        });
        len += part.len();
        let next = paragraph.stable_end();
        assert!((stable..=len).contains(&next));
        stable = next;
        bounds.push(next);
    }
    paragraph.finish(|mark| {
        assert!(mark.open >= stable);
        events.push(mark);
    });
    (events, bounds)
}

fn html(text: &str, events: &[Mark]) -> String {
    let mut tokens = Vec::with_capacity(events.len() * 2);
    for mark in events {
        let (open, close) = match mark.width {
            1 => ("<em>", "</em>"),
            2 => ("<strong>", "</strong>"),
            _ => unreachable!(),
        };
        tokens.push((mark.open, mark.width, open));
        tokens.push((mark.close, mark.width, close));
    }
    tokens.sort_unstable();
    let mut start = 0;
    let mut result = String::new();
    for (pos, width, token) in tokens {
        result.push_str(&text[start..pos]);
        assert_eq!(&text[pos..pos + width], "*".repeat(width));
        result.push_str(token);
        start = pos + width;
    }
    result.push_str(&text[start..]);
    result
}

#[test]
fn publishes_only_resolved_markup() {
    let (events, bounds) = parse(["前", "**", "文", "**", "字"], Policy::Flanking);
    assert_eq!(bounds, [3, 3, 3, 3, 13]);
    assert_eq!(html("前**文**字", &events), "前<strong>文</strong>字");
    let (events, bounds) = parse(["a ", "*x ", "**b**", " c", "*", "."], Policy::Flanking);
    assert_eq!(bounds, [2, 2, 2, 2, 2, 14]);
    assert_eq!(
        html("a *x **b** c*.", &events),
        "a <em>x <strong>b</strong> c</em>."
    );
}

#[test]
fn punctuation_changes_the_scope_of_a_match() {
    for (policy, expected) in [
        (Policy::Flanking, "**文，**字"),
        (Policy::IgnorePunctuation, "<strong>文，</strong>字"),
        (Policy::Cjk, "<strong>文，</strong>字"),
    ] {
        let text = "**文，**字";
        let (marks, bounds) = parse(["**文，**", "字"], policy);
        assert_eq!(html(text, &marks), expected);
        assert_eq!(bounds[0], 0);
    }
}

#[test]
fn all_partitions_agree() {
    for text in [
        "**文****字",
        "***a**b*",
        "**文，**字",
        "*a*b**c*d**",
        "*🙂!**𠮷*",
        "**a\nb**",
        "***x***",
        "a * * b",
        "”\u{fe01}**!**𠮷",
        "a**\u{fe00}**文",
        "字\u{e0100}**!**字",
        "*****字*****",
    ] {
        let breaks: Vec<_> = text.char_indices().skip(1).map(|(i, _)| i).collect();
        for policy in [Policy::Flanking, Policy::IgnorePunctuation, Policy::Cjk] {
            let expected = parse([text], policy).0;
            for mask in 0..(1 << breaks.len()) {
                let mut start = 0;
                let chunks = breaks
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &end)| (mask & (1 << i) != 0).then_some(end))
                    .chain([text.len()])
                    .map(|end| {
                        let chunk = &text[start..end];
                        start = end;
                        chunk
                    });
                assert_eq!(parse(chunks, policy).0, expected, "{text} {mask}");
            }
        }
    }
}

#[test]
fn searches_agree_on_deep_mismatches() {
    let text = format!("{}{}", "*a ".repeat(1024), "b**c* ".repeat(1024));
    let chunks = text
        .as_bytes()
        .chunks(7)
        .map(|c| str::from_utf8(c).unwrap());
    let (events, bounds) = parse(chunks.clone(), Policy::Flanking);
    assert_eq!(events.len(), 1024);
    compare_search::<SCAN>(chunks.clone(), &events, &bounds);
    compare_search::<BOUNDED>(chunks, &events, &bounds);
}

fn compare_search<'a, const SEARCH: u8>(
    chunks: impl Iterator<Item = &'a str>,
    events: &[Mark],
    bounds: &[usize],
) {
    let mut parser = Parser::<SEARCH>::default();
    let mut actual = Vec::new();
    for (i, chunk) in chunks.enumerate() {
        parser.push(chunk, |mark| actual.push(mark));
        assert_eq!(parser.stable_end(), bounds[i]);
    }
    parser.finish(|mark| actual.push(mark));
    assert_eq!(events, actual);
}

#[test]
#[ignore = "requires local cmark build"]
fn cmark_oracle() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut cases = Vec::new();
    for len in 0..=7 {
        for mut n in 0..4usize.pow(len) {
            let text: String = (0..len)
                .map(|_| {
                    let ch = ['*', 'a', '!', ' '][n % 4];
                    n /= 4;
                    ch
                })
                .collect();
            cases.push(text);
        }
    }
    for a in 1..=7 {
        for b in 1..=7 {
            for c in 1..=7 {
                for inner in ["文", "文，", "a!", "🙂", "字\n字", "“文”", "𠮷", "文 "]
                {
                    cases.push(format!(
                        "{}{inner}{}字{}",
                        "*".repeat(a),
                        "*".repeat(b),
                        "*".repeat(c)
                    ));
                }
            }
        }
    }
    let fragments = ["*", "**", "***", "****", "a", "!", "文", "，", "🙂", " "];
    let mut seed = 1u32;
    for _ in 0..8192 {
        let mut text = String::new();
        for _ in 0..24 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            text.push_str(fragments[(seed >> 16) as usize % fragments.len()]);
        }
        cases.push(text);
    }
    let mut child = Command::new("../../.tmp/cmark-build/src/cmark")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = cases
        .iter()
        .map(|s| format!("x {s} y\n\n"))
        .collect::<String>();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()).unwrap());
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(output.status.success());
    let output = String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n");
    let expected: Vec<_> = output.trim_end().split("</p>\n<p>").collect();
    assert_eq!(cases.len(), expected.len());
    for (text, reference) in cases.iter().zip(expected) {
        let reference = reference.trim_start_matches("<p>").trim_end_matches("</p>");
        let chunks = text
            .char_indices()
            .map(|(i, ch)| &text[i..i + ch.len_utf8()]);
        let (marks, bounds) = parse(chunks.clone(), Policy::Flanking);
        compare_search::<SCAN>(chunks.clone(), &marks, &bounds);
        compare_search::<BOUNDED>(chunks, &marks, &bounds);
        assert_eq!(marks, parse([text.as_str()], Policy::Flanking).0);
        assert!(bounds.iter().all(|&i| text.is_char_boundary(i)));
        assert_eq!(format!("x {} y", html(text, &marks)), reference, "{text:?}");
    }
    println!("{} cases", cases.len());
}
