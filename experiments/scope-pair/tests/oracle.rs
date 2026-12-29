use scope_pair::{Ambiguity, Event, Layout, pair};

#[derive(Clone, Copy, Debug)]
struct Tag {
    at: usize,
    end: usize,
    name: &'static str,
    closing: bool,
}

fn escaped(source: &str, at: usize) -> bool {
    (at - source[..at].trim_end_matches('\\').len()) % 2 == 1
}

fn tags(source: &str) -> Vec<Tag> {
    let names = ["u", "ins", "sup", "sub", "kbd", "mark", "samp", "var"];
    source
        .match_indices('<')
        .filter_map(|(at, _)| {
            let (body, _) = source[at + 1..].split_once('>')?;
            let closing = body.starts_with('/');
            let label = body.strip_prefix('/').unwrap_or(body).trim_ascii_end();
            let name = *names.iter().find(|name| name.eq_ignore_ascii_case(label))?;
            (!escaped(source, at)).then_some(Tag {
                at,
                end: at + body.len() + 2,
                name,
                closing,
            })
        })
        .collect()
}

fn match_tags(tags: &[Tag]) -> Vec<(Tag, Tag)> {
    let mut stack = Vec::<Tag>::new();
    let mut pairs = Vec::new();
    for &tag in tags {
        if !tag.closing {
            stack.push(tag);
        } else if let Some(index) = stack.iter().rposition(|open| open.name == tag.name) {
            if index + 1 == stack.len() {
                pairs.push((stack[index], tag));
            }
            stack.truncate(index);
        }
    }
    pairs
}

fn position(event: &Event) -> usize {
    match *event {
        Event::Open { at, .. } | Event::Close { at, .. } | Event::Literal { at, .. } => at,
        Event::Code { open, .. } => open,
    }
}

fn reference(source: &str, pairs: &[(Tag, Tag)]) -> Vec<Event> {
    let parent = |at| {
        pairs
            .iter()
            .filter(|(open, close)| open.end <= at && at < close.at)
            .map(|(open, _)| open.at)
            .max()
    };

    let mut runs = Vec::new();
    let mut cursor = 0;
    while let Some(offset) = source[cursor..].find('`') {
        let at = cursor + offset;
        cursor = source.len() - source[at..].trim_start_matches('`').len();
        runs.push(at..cursor);
    }

    let mut events = Vec::new();
    for &(open, close) in pairs {
        events.push(Event::Open {
            at: open.at,
            end: open.end,
            name: open.name,
            close: close.at,
        });
        events.push(Event::Close {
            at: close.at,
            end: close.end,
            name: close.name,
        });
    }
    let mut i = 0;
    while let Some(run) = runs.get(i) {
        i += 1;
        let open = run.start + usize::from(escaped(source, run.start));
        let width = run.end - open;
        if width == 0 {
            continue;
        }
        let scope = parent(open);
        if let Some(offset) = runs[i..]
            .iter()
            .position(|next| next.len() == width && parent(next.start) == scope)
        {
            i += offset + 1;
            let close = runs[i - 1].start;
            events.retain(|event| !(open..close).contains(&position(event)));
            events.push(Event::Code { open, close, width });
        } else {
            events.push(Event::Literal { at: open, width });
        }
    }
    events.sort_by_key(position);
    events
}

fn check_alternative(source: &str, tags: &[Tag], pairs: &[(Tag, Tag)], events: &[Event]) {
    let mut masked = source.to_owned();
    let mut code = Vec::new();
    let mut visible = Vec::new();
    for &event in events {
        match event {
            Event::Open { at, .. } | Event::Close { at, .. } => {
                visible.push(*tags.iter().find(|tag| tag.at == at).unwrap());
            }
            Event::Code { open, close, width } => {
                let body = open + width..close;
                masked.replace_range(body.clone(), &" ".repeat(body.len()));
                code.push(body);
            }
            Event::Literal { .. } => {}
        }
    }
    let active = match_tags(&visible);
    assert_eq!(reference(&masked, &active), events, "{source:?}");

    let hidden = |at| code.iter().position(|body| body.contains(&at));
    for &(left, right) in pairs {
        let conserved = match (hidden(left.at), hidden(right.at)) {
            (Some(a), Some(b)) => a == b,
            (None, None) => active
                .iter()
                .any(|(a, b)| a.at == left.at && b.at == right.at),
            (None, Some(_)) => active
                .iter()
                .any(|(a, b)| a.at == left.at && pairs.iter().all(|(_, end)| end.at != b.at)),
            (Some(_), None) => active
                .iter()
                .any(|(a, b)| b.at == right.at && pairs.iter().all(|(start, _)| start.at != a.at)),
        };
        assert!(conserved, "{source:?} {left:?} {right:?} {events:?}");
    }
}

fn compare(source: &str) {
    let tags = tags(source);
    let pairs = match_tags(&tags);
    let expected = reference(source, &pairs);
    let actual = |layout, ambiguity| {
        pair(source, layout, ambiguity)
            .unwrap()
            .events()
            .collect::<Vec<_>>()
    };
    for layout in [Layout::Jump, Layout::Rollback] {
        assert_eq!(
            actual(layout, Ambiguity::TagsFirst),
            expected,
            "{layout:?} {source:?}"
        );
    }

    let preserved = actual(Layout::Jump, Ambiguity::PreserveAnchors);
    assert_eq!(
        actual(Layout::Rollback, Ambiguity::PreserveAnchors),
        preserved,
        "{source:?}"
    );
    if preserved != expected {
        assert!(
            tags.len() > pairs.len() * 2,
            "{source:?} {preserved:?} {expected:?}"
        );
        check_alternative(source, &tags, &pairs, &preserved);
    }
}

#[test]
fn short_combinations() {
    fn generate(source: &mut String, remaining: usize) {
        compare(source);
        if remaining > 0 {
            for token in ["<u>", "</u>", "<kbd>", "</kbd>", "\\", "`", "中"] {
                let end = source.len();
                source.push_str(token);
                generate(source, remaining - 1);
                source.truncate(end);
            }
        }
    }
    generate(&mut String::new(), 6);
}

#[test]
fn mixed_inline_ranges() {
    let tags = [
        ["<u>", "</u>"],
        ["<Kbd >", "</KbD\t>"],
        ["<ins>", "</INS>"],
        ["<suP\n>", "</sup>"],
        ["<Sub>", "</sub>"],
        ["<samp>", "</samp>"],
        ["<mark>", "</mark>"],
        ["<var>", "</var>"],
    ];
    let invalid = ["<var/>", "<kbd a>", "<u\u{a0}>", "<"];
    let ticks = ["`", "``", "\\`", "\\``", "```", "`x`", "`<u>`", "`</kbd>`"];
    let text = ["\\", "\\\\", "甲", " "];
    let tokens = [tags.as_flattened(), &invalid, &ticks, &text].concat();
    let mut state = 0x34f655d5_u32;
    for _ in 0..10_000 {
        let mut source = String::new();
        for _ in 0..64 {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            source.push_str(tokens[state as usize % tokens.len()]);
        }
        compare(&source);
    }
}

#[test]
fn overlapping_code_candidates() {
    for (left, right) in [("`", "``"), ("``", "`"), ("``", "```")] {
        for prefix in ["", "<u>"] {
            let start = format!("{prefix}{left}<u>{left}</u>{right}");
            for tail in ["", left, right] {
                let end = format!("{right}<u></kbd></u>{tail}");
                compare(&format!("{start}x{left}<u><kbd>{end}"));
                compare(&format!("{start}<u>{left}<kbd>{end}"));
            }
        }
    }
}

#[test]
fn width_boundaries() {
    for width in [15, 16, 17, 31, 32, 65_534, 65_535, 65_536] {
        let run = "`".repeat(width);
        let escaped = format!("\\`{run}<u>{run}x`{run}</u>\\{run}");
        compare(&escaped);
        compare(&format!("{run}<u>{run}甲{run}</u>`{run}"));
        if width <= 32 {
            for len in [width * width - 1, width * width, width * width + 1] {
                compare(&format!("{escaped:len$}"));
            }
        }
    }
}
