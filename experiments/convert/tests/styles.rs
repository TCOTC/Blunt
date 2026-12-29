use blunt_convert::to_html;

const MARKS: &[(&str, &str)] = &[
    ("*", "em"),
    ("**", "strong"),
    ("_", "em"),
    ("__", "strong"),
    ("~", "del"),
    ("~~", "del"),
];

#[test]
fn each_element_keeps_its_local_pairs() {
    for tag in [
        "u", "ins", "sup", "sub", "kbd", "mark", "samp", "var", "em", "strong", "del",
    ] {
        for &(a, outer) in MARKS {
            for &(b, inner) in MARKS {
                for (word, expected) in [
                    ("x", "x"),
                    ("中文", "中文"),
                    ("+", "+"),
                    ("「键」", "「键」"),
                    ("`x`", "<code>x</code>"),
                    ("[x](/x)", "<a href=\"/x\">x</a>"),
                    ("<kbd>x</kbd>", "<kbd>x</kbd>"),
                    ("\\*", "*"),
                ] {
                    let child = format!("<{tag}>{b}{word}{b}</{tag}>");
                    let rendered = format!("<{tag}><{inner}>{expected}</{inner}></{tag}>");
                    for (source, body) in [
                        (
                            format!("{a}{child}{a}"),
                            format!("<{outer}>{rendered}</{outer}>"),
                        ),
                        (
                            format!("<kbd>{a}</kbd>{child}"),
                            format!("<kbd>{a}</kbd>{rendered}"),
                        ),
                        (
                            format!("{child}<kbd>{a}</kbd>"),
                            format!("{rendered}<kbd>{a}</kbd>"),
                        ),
                    ] {
                        assert_eq!(
                            to_html(&source).unwrap(),
                            format!("<p>{body}</p>\n"),
                            "{source}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_single_literal_marker_does_not_consume_a_parent_delimiter() {
    for &(mark, style) in MARKS {
        for body in [
            format!("<kbd>{mark}</kbd>"),
            format!("<u>{mark}x</u>"),
            format!("<u>x{mark}</u>"),
        ] {
            let input = format!("{mark}{body}{mark}");
            assert_eq!(
                to_html(&input).unwrap(),
                format!("<p><{style}>{body}</{style}></p>\n"),
                "{input}"
            );
        }
    }
}

#[test]
fn repaired_scopes_preserve_links_images_and_opaque_text() {
    for (source, expected) in [
        (
            "***<u>***+***</u>***",
            "<em><strong><u><em><strong>+</strong></em></u></strong></em>",
        ),
        (
            "*<u>*<sup>*+*</sup>*</u>*",
            "<em><u><em><sup><em>+</em></sup></em></u></em>",
        ),
        ("![~<u>~~+~~</u>~](/x)", "<img src=\"/x\" alt=\"+\" />"),
        (
            "[*<u>*+*</u>*][r]\n\n[r]: /ref",
            "<a href=\"/ref\"><em><u><em>+</em></u></em></a>",
        ),
        (
            "*<u>*+*</u>* <kbd>\\*&#42;</kbd> `**` <code>~~</code>",
            "<em><u><em>+</em></u></em> <kbd>**</kbd> <code>**</code> <code>~~</code>",
        ),
        (
            "*<u>*+*</u>* [*x*](/a) *b*",
            "<em><u><em>+</em></u></em> <a href=\"/a\"><em>x</em></a> <em>b</em>",
        ),
    ] {
        assert_eq!(
            to_html(source).unwrap(),
            format!("<p>{expected}</p>\n"),
            "{source}"
        );
    }
}

#[test]
fn a_run_split_by_crossing_pairs_stays_literal_in_its_element() {
    for &(mark, style) in MARKS {
        for glyph in ["*", "_", "~"] {
            for len in 1..=12 {
                let run = glyph.repeat(len);
                let input = format!("{mark}<kbd>{run}</kbd>{mark}");
                assert_eq!(
                    to_html(&input).unwrap(),
                    format!("<p><{style}><kbd>{run}</kbd></{style}></p>\n"),
                    "{input}"
                );
            }
        }
    }
}

#[test]
fn long_runs_distinguish_local_pairs_from_crossed_literals() {
    let inner = "<em><strong><strong>+</strong></strong></em>";
    assert_eq!(
        to_html("*****<u>*****+*****</u>*****").unwrap(),
        format!("<p><em><strong><strong><u>{inner}</u></strong></strong></em></p>\n")
    );
    let crossed = "*****<u>x***** y *****z</u>*****";
    assert_eq!(to_html(crossed).unwrap(), format!("<p>{crossed}</p>\n"));
}

#[test]
fn repairing_one_scope_preserves_the_surrounding_block_edges() {
    for (trigger, control) in [
        ("*<u>*+*</u>*", "<em><u><em>+</em></u></em>"),
        ("<kbd>*</kbd><u>*+*</u>", "<kbd>\\*</kbd><u><em>+</em></u>"),
    ] {
        for template in [
            "> @ *x\n>*",
            "> @ *x<br>*",
            "> @ *x<br>\n>*",
            "> @ *x<br> \n>*",
            "> @ *x<br>\t\n>*",
            "> @ *x<br>\r>*",
            "- > @ *x<BR />\t\r\n  >*+*",
            "> @ *x<br>  \n>*",
            "> @ _x  \r\n>_",
            "> @ **x\\\n>**",
            "|h|i|\n|-|-|\n|@ *+**|",
            "|h|i|\n|-|-|\n|@ __+_|<kbd>*</kbd>|",
            "[@ ![*+*](/pic)](/link)",
            "中 @ 「_字_」\u{3000}**另**",
        ] {
            let source = template.replace('@', trigger);
            let expected = to_html(&template.replace('@', control)).unwrap();
            assert_eq!(to_html(&source).unwrap(), expected, "{source}");
        }
    }
}

#[test]
fn dense_scopes_retain_order_across_batches() {
    let group = "*<u>*+*</u>* _<u>_+_</u>_ ~~<sup>~+~</sup>~~";
    let rendered =
        "<em><u><em>+</em></u></em> <em><u><em>+</em></u></em> <del><sup><del>+</del></sup></del>";
    for prefix in ["", "<kbd>*</kbd> "] {
        let source = format!("{prefix}{}{group}", format!("{group} ").repeat(256));
        let body = format!("{prefix}{}{rendered}", format!("{rendered} ").repeat(256));
        assert_eq!(to_html(&source).unwrap(), format!("<p>{body}</p>\n"));
    }
}

#[test]
fn emphasis_and_strikethrough_respect_scope_and_closing_order() {
    for (source, expected) in [
        ("*<u>~~+*~~</u>*", "<em><u><del>+*</del></u></em>"),
        ("~~<u>*+~~*</u>~~", "<del><u><em>+~~</em></u></del>"),
        (
            "<kbd>*</kbd><u>*+*</u> *甲 ~~乙* 丙~~",
            "<kbd>*</kbd><u><em>+</em></u> <em>甲 ~~乙</em> 丙~~",
        ),
        (
            "<kbd>*</kbd><u>*+*</u> ~~甲 *乙~~ 丙*",
            "<kbd>*</kbd><u><em>+</em></u> <del>甲 *乙</del> 丙*",
        ),
        ("*<u>~~甲*乙</u>~~", "*<u>~~甲*乙</u>~~"),
        (
            "「*<u>~~*乙*~~</u>*」",
            "「<em><u><del><em>乙</em></del></u></em>」",
        ),
    ] {
        assert_eq!(
            to_html(source).unwrap(),
            format!("<p>{expected}</p>\n"),
            "{source}"
        );
    }
}

#[test]
fn cached_pairs_use_the_current_event_slots() {
    let mut source = String::new();
    let mut expected = String::new();
    for (md, html) in [
        ("+", "+"),
        ("[x](/p)", "<a href=\"/p\">x</a>"),
        (
            "[![x](/pic)](/p)",
            "<a href=\"/p\"><img src=\"/pic\" alt=\"x\" /></a>",
        ),
        ("[[x]]", "[[x]]"),
        ("+", "+"),
    ] {
        source.push_str(&format!("*<u>*{md}*</u>*\n\n"));
        expected.push_str(&format!("<p><em><u><em>{html}</em></u></em></p>\n"));
    }
    assert_eq!(to_html(&source).unwrap(), expected);
}

#[test]
fn short_projections_resume_after_large_batches() {
    for (wide, html) in [
        ("<u>*+*</u>".repeat(117), "<u><em>+</em></u>".repeat(117)),
        (
            ["**字**"; 192].join(" "),
            ["<strong>字</strong>"; 192].join(" "),
        ),
    ] {
        let source = format!("**<u>**+**</u>**\n\n<kbd>~</kbd> {wide}\n\n**<u>**[字](/a)**</u>**");
        let expected = format!(
            "<p><strong><u><strong>+</strong></u></strong></p>\n\
             <p><kbd>~</kbd> {html}</p>\n\
             <p><strong><u><strong><a href=\"/a\">字</a></strong></u></strong></p>\n"
        );
        assert_eq!(to_html(&source).unwrap(), expected);
    }
}

#[test]
fn nested_pairs_return_to_each_enclosing_element() {
    for depth in [57, 58, 129] {
        let source = format!("{}*+*{}", "*<u>".repeat(depth), "</u>*".repeat(depth));
        let html = format!(
            "{}<em>+</em>{}",
            "<em><u>".repeat(depth),
            "</u></em>".repeat(depth)
        );
        assert_eq!(
            to_html(&source).unwrap(),
            format!("<p>{html}</p>\n"),
            "depth {depth}"
        );
    }
}

#[test]
fn repeated_delimiters_return_to_the_outer_scope_after_a_link() {
    let local = "***<u>***+***</u>***";
    let body = "<em><strong><u><em><strong>+</strong></em></u></strong></em>";
    let source = format!("<kbd>~</kbd> {local} [{local}](/x) {local}");
    let expected = format!("<p><kbd>~</kbd> {body} <a href=\"/x\">{body}</a> {body}</p>\n");
    assert_eq!(to_html(&source).unwrap(), expected);
}
