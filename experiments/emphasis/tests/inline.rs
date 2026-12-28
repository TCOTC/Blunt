mod support;
use blunt_emphasis::{
    Policy,
    inline::{Event, Inline},
};

fn start(event: &Event) -> usize {
    match event {
        Event::Emphasis(pair) => pair.open,
        Event::Code { open, .. } | Event::Escape(open) => *open,
    }
}

fn parse(
    text: &str,
    cuts: impl IntoIterator<Item = usize>,
    policy: Policy,
) -> (Vec<Event>, Vec<usize>) {
    let mut inline = Inline::new(policy);
    let mut events = Vec::new();
    let mut ends = Vec::new();
    let (mut offset, mut stable) = (0, 0);
    for end in cuts {
        let next = inline.push(&text[offset..end], |event| {
            assert!(
                start(&event) >= stable,
                "{text:?}: {event:?} before {stable}"
            );
            events.push(event);
        });
        assert!((stable..=end).contains(&next) && text.is_char_boundary(next));
        ends.push(next);
        stable = next;
        offset = end;
    }
    assert_eq!(offset, text.len());
    assert_eq!(
        inline.finish(|event| {
            assert!(
                start(&event) >= stable,
                "{text:?}: {event:?} before {stable}"
            );
            events.push(event);
        }),
        text
    );
    (events, ends)
}

fn html(text: &str, events: Vec<Event>) -> String {
    let mut tokens = Vec::new();
    for event in events {
        match event {
            Event::Escape(i) => tokens.push((i, i + 1, String::new())),
            Event::Code { open, close, width } => {
                let code = text[open + width..close]
                    .replace("\r\n", "\n")
                    .replace(['\r', '\n'], " ");
                let body = if code.starts_with(' ')
                    && code.ends_with(' ')
                    && code.contains(|ch| ch != ' ')
                {
                    &code[1..code.len() - 1]
                } else {
                    &code
                };
                tokens.push((open, close + width, format!("<code>{body}</code>")));
            }
            Event::Emphasis(pair) => pair.expand(|mark| {
                let tag = if mark.width == 2 { "strong" } else { "em" };
                tokens.push((mark.open, mark.open + mark.width, format!("<{tag}>")));
                tokens.push((mark.close, mark.close + mark.width, format!("</{tag}>")));
            }),
        }
    }
    tokens.sort_unstable();
    let mut pos = 0;
    let mut result = String::new();
    for (from, to, token) in tokens {
        result.push_str(&text[pos..from]);
        result.push_str(&token);
        pos = to;
    }
    result.push_str(&text[pos..]);
    result
}

#[test]
fn waits_for_the_entire_closer_or_end_of_paragraph() {
    for (text, expected, released) in [
        ("a`**x**`!", "a<code>**x**</code>!", true),
        ("a`**x**``!", "a`<strong>x</strong>``!", false),
        ("a`**x**", "a`<strong>x</strong>", false),
    ] {
        let (events, bounds) = parse(text, 1..=text.len(), Policy::Flanking);
        assert!(bounds[..bounds.len() - 1].iter().all(|&n| n == 1));
        assert_eq!(
            *bounds.last().unwrap(),
            if released { text.len() } else { 1 }
        );
        assert_eq!(html(text, events), expected);
    }
}

#[test]
fn every_cut_preserves_shielding_and_published_bounds() {
    for text in [
        r"\**x**",
        r"\\**x**",
        r"\``*x*`",
        r"`a\`**x**",
        r"``a`*b*`",
        r"*`*`*!",
        "` 文\r\n🙂 `",
        "**文`，`**字",
        "``a\\```b``!",
        "a``b`c```d`",
    ] {
        let breaks: Vec<_> = text.char_indices().skip(1).map(|(i, _)| i).collect();
        for policy in [Policy::Flanking, Policy::Cjk] {
            let (events, ends) = parse(text, breaks.iter().copied().chain([text.len()]), policy);
            for mask in 0..1 << breaks.len() {
                let cuts = breaks
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .chain([(breaks.len(), text.len())]);
                let (found, bounds) = parse(text, cuts.clone().map(|(_, end)| end), policy);
                assert_eq!(found, events, "{text:?}");
                assert!(bounds.iter().copied().eq(cuts.map(|(i, _)| ends[i])));
            }
        }
    }
}

#[test]
fn long_runs_split_at_each_byte() {
    let ticks = "`".repeat(65536);
    let input = format!("{ticks}**a**{ticks}");
    let (events, _) = parse(&input, 1..=input.len(), Policy::Flanking);
    assert_eq!(html(&input, events), "<code>**a**</code>");
}

#[test]
fn failed_outer_run_preserves_every_inner_pair() {
    let text = "`` `a` `b`";
    let (events, bounds) = parse(text, 1..=text.len(), Policy::Flanking);
    assert!(bounds.iter().all(|&end| end == 0));
    assert_eq!(html(text, events), "`` <code>a</code> <code>b</code>");
}

fn paragraphs(output: &str) -> impl Iterator<Item = &str> + Clone {
    output
        .trim_end()
        .strip_prefix("<p>")
        .unwrap()
        .strip_suffix("</p>")
        .unwrap()
        .split("</p>\n<p>")
}

fn codes(html: &str) -> Vec<&str> {
    html.split("<code>")
        .skip(1)
        .map(|s| s.split_once("</code>").unwrap().0)
        .collect()
}

#[test]
#[ignore = "requires cmark, markdown-it and markdown-rs Wasm"]
fn reference_parsers() {
    let mut cases = Vec::new();
    for len in 0..=7 {
        for mut n in 0..5usize.pow(len) {
            cases.push(
                (0..len)
                    .map(|_| {
                        let ch = ['`', '\\', '*', 'a', ' '][n % 5];
                        n /= 5;
                        ch
                    })
                    .collect::<String>(),
            );
        }
    }
    let parts = [
        "`", "``", "```", "\\", "\\\\", "*", "**", "***", "文", "，", "🙂", " ", "a", "!",
    ];
    let mut seed = 37u32;
    for _ in 0..8192 {
        let mut text = String::new();
        for _ in 0..24 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            text.push_str(parts[(seed >> 16) as usize % parts.len()]);
        }
        cases.push(text);
    }
    cases.push("`` `a` `b`".to_owned());
    let output = support::cmark(&cases);
    let md = support::render(
        &cases,
        std::process::Command::new("node").arg("../stream/inline.mjs"),
    );
    let other = paragraphs(&md);
    assert_eq!(other.clone().count(), cases.len());
    let mut different = Vec::new();
    let mut results = Vec::new();
    let references = paragraphs(&output);
    assert_eq!(references.clone().count(), cases.len());
    for ((text, expected), alternate) in cases.iter().zip(references).zip(other) {
        let cuts = text.char_indices().map(|(i, ch)| i + ch.len_utf8());
        let (events, _) = parse(text, cuts, Policy::Flanking);
        assert_eq!(events, parse(text, [text.len()], Policy::Flanking).0);
        let actual = format!("x {} y", html(text, events));
        assert_eq!(actual, alternate, "{text:?}");
        if actual != expected {
            assert_ne!(codes(&actual), codes(expected), "{text:?}");
            different.push(text.clone());
            results.push(actual);
        }
    }
    println!(
        "{} cases, {} cmark differences",
        cases.len(),
        different.len()
    );
    if different.is_empty() {
        return;
    }
    let wasm = support::render(
        &different,
        std::process::Command::new("node").args(["../stream/inline.mjs", "--wasm"]),
    );
    let rendered = paragraphs(&wasm);
    assert_eq!(rendered.clone().count(), different.len());
    let mut other_markup = 0;
    for ((text, actual), reference) in different.iter().zip(results).zip(rendered) {
        assert_eq!(codes(&actual), codes(reference), "{text:?}");
        other_markup += usize::from(actual != reference);
    }
    println!("{other_markup} markdown-rs differences outside code");
}
