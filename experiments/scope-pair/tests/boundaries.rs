use scope_pair::{
    Ambiguity::{self, PreserveAnchors, TagsFirst},
    Event,
    Layout::{Jump, Rollback},
    pair,
};

fn open(name: &'static str, at: usize, close: usize) -> Event {
    Event::Open {
        name,
        at,
        end: at + name.len() + 2,
        close,
    }
}

fn close(name: &'static str, at: usize) -> Event {
    Event::Close {
        name,
        at,
        end: at + name.len() + 3,
    }
}

fn code(open: usize, close: usize, width: usize) -> Event {
    Event::Code { open, close, width }
}

fn literal(at: usize, width: usize) -> Event {
    Event::Literal { at, width }
}

#[track_caller]
fn check(inline: &str, ambiguity: Ambiguity, expected: &[Event]) {
    for layout in [Jump, Rollback] {
        let plan = pair(inline, layout, ambiguity).unwrap();
        let mut events = plan.events();
        for (i, &event) in expected.iter().enumerate() {
            assert_eq!(
                events.next(),
                Some(event),
                "{ambiguity:?} {layout:?} event {i}"
            );
        }
        assert_eq!(events.next(), None, "{ambiguity:?} {layout:?}");
    }
}

#[track_caller]
fn check_both(inline: &str, expected: &[Event]) {
    check(inline, TagsFirst, expected);
    check(inline, PreserveAnchors, expected);
}

#[test]
fn a_fake_opener_can_yield_its_closer_to_an_unmatched_opener() {
    let inline = "<u>`<u>`X</u>";
    check(
        inline,
        TagsFirst,
        &[literal(3, 1), open("u", 4, 9), literal(7, 1), close("u", 9)],
    );
    check(
        inline,
        PreserveAnchors,
        &[open("u", 0, 9), code(3, 7, 1), close("u", 9)],
    );
}

#[test]
fn a_fake_closer_can_be_quoted_without_changing_its_next_sibling() {
    let inline = r"<u>`</u>\`X</u><u>`</u>";
    check(
        inline,
        TagsFirst,
        &[
            open("u", 0, 4),
            literal(3, 1),
            close("u", 4),
            open("u", 15, 19),
            literal(18, 1),
            close("u", 19),
        ],
    );
    check(
        inline,
        PreserveAnchors,
        &[
            open("u", 0, 11),
            code(3, 9, 1),
            close("u", 11),
            open("u", 15, 19),
            literal(18, 1),
            close("u", 19),
        ],
    );
}

#[test]
fn a_spare_closer_cannot_merge_same_name_siblings() {
    check_both(
        "<u>`</u><u>`</u></u>",
        &[
            open("u", 0, 4),
            literal(3, 1),
            close("u", 4),
            open("u", 8, 12),
            literal(11, 1),
            close("u", 12),
        ],
    );
}

#[test]
fn a_single_code_span_can_cover_a_complete_inner_element() {
    let inline = "<u>`<kbd>X</kbd></u>`</u>";
    check(
        inline,
        TagsFirst,
        &[
            open("u", 0, 16),
            literal(3, 1),
            open("kbd", 4, 10),
            close("kbd", 10),
            close("u", 16),
            literal(20, 1),
        ],
    );
    check(
        inline,
        PreserveAnchors,
        &[open("u", 0, 21), code(3, 20, 1), close("u", 21)],
    );
}

#[test]
fn separate_code_spans_cannot_split_an_inner_element() {
    check_both(
        "<u>``<kbd>``X`</kbd></u>`</u>",
        &[
            open("u", 0, 20),
            literal(3, 2),
            open("kbd", 5, 14),
            literal(10, 2),
            literal(13, 1),
            close("kbd", 14),
            close("u", 20),
            literal(24, 1),
        ],
    );
}

#[test]
fn a_literal_in_an_earlier_sibling_cannot_steal_a_local_code_delimiter() {
    let inline = "<u>`</u> <kbd>`</kbd>`</kbd>";
    check(
        inline,
        TagsFirst,
        &[
            open("u", 0, 4),
            literal(3, 1),
            close("u", 4),
            open("kbd", 9, 15),
            literal(14, 1),
            close("kbd", 15),
            literal(21, 1),
        ],
    );
    check(
        inline,
        PreserveAnchors,
        &[
            open("u", 0, 4),
            literal(3, 1),
            close("u", 4),
            open("kbd", 9, 22),
            code(14, 21, 1),
            close("kbd", 22),
        ],
    );
}

#[test]
fn rejecting_a_merge_of_siblings_does_not_block_a_nearby_repair() {
    check(
        "<mark><u>`</u><u>`</u><kbd>`</kbd>`</kbd></mark>",
        PreserveAnchors,
        &[
            open("mark", 0, 41),
            open("u", 6, 10),
            literal(9, 1),
            close("u", 10),
            open("u", 14, 18),
            literal(17, 1),
            close("u", 18),
            open("kbd", 22, 35),
            code(27, 34, 1),
            close("kbd", 35),
            close("mark", 41),
        ],
    );
}

#[test]
fn escapes_only_shorten_opening_runs_and_respect_scope_boundaries() {
    check_both(
        r"\<u>`A</u>\\<U>\``乙\`</u>",
        &[
            literal(4, 1),
            open("u", 12, 23),
            code(17, 22, 1),
            close("u", 23),
        ],
    );
    check_both(
        r"<u>`</u><u>\`</u> `C\`",
        &[
            open("u", 0, 4),
            literal(3, 1),
            close("u", 4),
            open("u", 8, 13),
            close("u", 13),
            code(18, 21, 1),
        ],
    );
}

#[test]
fn oversized_runs_match_by_exact_width_after_an_escape() {
    let width = u16::MAX as usize + 7;
    let ticks = "`".repeat(width);
    let prefix = format!(r"\`{ticks}A{ticks}`B\");
    let inline = format!("{prefix}{ticks}C{ticks}`");
    check_both(
        &inline,
        &[
            code(2, prefix.len(), width),
            literal(prefix.len() + width + 1, width + 1),
        ],
    );
}

#[test]
fn oversized_tags_and_an_isolated_run_keep_their_byte_ranges() {
    let padding = " ".repeat(u16::MAX as usize);
    let start = format!("<VaR{padding}>");
    let ticks = "`".repeat(padding.len() + 1);
    let inline = format!("{start}{ticks}</var{padding}>");
    let end = start.len() + ticks.len();
    check_both(
        &inline,
        &[
            Event::Open {
                name: "var",
                at: 0,
                end: start.len(),
                close: end,
            },
            literal(start.len(), ticks.len()),
            Event::Close {
                name: "var",
                at: end,
                end: inline.len(),
            },
        ],
    );
}

#[test]
fn deeply_nested_scopes_keep_their_own_pairs_and_literals() {
    let depth = 8192;
    let start = "<u>`X` `";
    let end = "</u>";
    let mut inline = format!("{}{}`Y`", start.repeat(depth), end.repeat(depth));
    let tail = (start.len() + end.len()) * depth;
    let mut expected = Vec::new();
    for level in 0..depth {
        let at = level * start.len();
        expected.extend([
            open("u", at, tail - (level + 1) * end.len()),
            code(at + 3, at + 5, 1),
            literal(at + 7, 1),
        ]);
    }
    for level in 0..depth {
        expected.push(close("u", depth * start.len() + level * end.len()));
    }
    expected.push(code(tail, tail + 2, 1));
    check_both(&inline, &expected);
    inline.push_str("</kbd>");
    check_both(&inline, &expected);
}
