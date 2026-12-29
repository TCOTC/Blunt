use blunt_convert::{Error, Fragment, to_markdown};

#[track_caller]
fn check(html: &str) -> Result<String, Error> {
    let actual = to_markdown(html);
    let tree = Fragment::parse(html).and_then(|fragment| fragment.to_markdown());
    assert_eq!(actual, tree, "{html:?}");
    actual
}

fn table(head: &str, body: &str) -> String {
    format!(
        "<table><thead><tr><th style=\"text-align: right\">{head}</th></tr></thead>\
         <tbody>\n<tr><td>{body}</td></tr>\n</tbody></table>"
    )
}

fn documents(a: &str, b: &str) -> [String; 5] {
    let grid = table(a, b);
    let list = format!("<ol start=\"9\"><li>{a}\n<ul><li>{b}</li></ul></li><li>{b}</li></ol>");
    [
        format!("<p>{a}</p><h2>{b}</h2><p>{a}{b}</p>"),
        format!("{grid}<p>{b}</p><blockquote>{grid}</blockquote>"),
        format!("<blockquote>{list}</blockquote><p>{a}</p>"),
        format!("{list}\n{grid}\n{list}"),
        format!("<ul><li><p>{a}</p>{grid}</li><li><p>{b}</p></li></ul>"),
    ]
}

#[test]
fn equivalent_spellings_across_blocks() {
    let spellings = [
        ("", ""),
        (" \t", "&#32;&#9;"),
        ("甲\u{a0}乙", "甲&nbsp;乙"),
        ("&amp;lt;|&#x27;", "&#38;lt;&#124;&#39;"),
        ("<br />\n乙", "<br>\n&#20057;"),
        ("<code>\\|</code>", "<code>&#92;&#124;</code>"),
        ("<em><kbd>。</kbd></em>", "<EM><KBD>。</KBD></EM>"),
        (
            r#"<a href="/?a&amp;b">甲|乙</a>"#,
            r#"<a href='/?a&#38;b' href='/ignored'>甲&#124;乙</a>"#,
        ),
        (
            r#"<img src="/i" alt="&quot;|</td>" />"#,
            r#"<img alt='"&#124;&lt;/td&gt;' src='/i'>"#,
        ),
        (
            r#"<a href="/?a&amp;amp=1"><img src="/i" alt="&amp;|" /></a>"#,
            r#"<a href="/?a&amp=1"><img alt='&#38;|' src='/i'></a>"#,
        ),
    ];
    for (a, alt_a) in spellings {
        for (b, alt_b) in spellings {
            for (html, alias) in documents(a, b).into_iter().zip(documents(alt_a, alt_b)) {
                let expected = check(&html).unwrap_or_else(|err| panic!("{html:?} {err:?}"));
                assert_eq!(check(&alias), Ok(expected), "{html:?} vs {alias:?}");
            }
        }
    }
}

#[test]
fn nested_list_interruptions() {
    for start in ["0", "1", "9", "999999999", "&#49;", "-1"] {
        for parent in ["", "甲", "甲<br />\n", "<p>甲</p>"] {
            for first in [
                "",
                " ",
                "<p> </p>",
                "&amp;",
                "<em></em>",
                "<ul><li>子</li></ul>",
            ] {
                let child = format!("<ol start=\"{start}\"><li>{first}</li><li>乙</li></ol>");
                for tail in ["", "尾", "<blockquote><p>丙</p></blockquote>尾"] {
                    let html =
                        format!("<ul><li>前</li><li>{parent}{child}{tail}</li></ul><p>末</p>");
                    let result = check(&html);
                    if start == "-1" {
                        assert_eq!(result, Err(Error::Unsupported("ol".into())), "{html:?}");
                    } else {
                        assert!(result.is_ok(), "{html:?} {result:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn late_rejection_and_html_recovery() {
    let grid = table("题", "<a href=\"/x\">甲|乙</a>");
    let list = "<ol start=\"3\"><li>首</li></ol>";
    let next = "<ol start=\"8\"><li>末</li></ol>";
    for prefix in ["", list, &grid, "<blockquote><p>前</p></blockquote>"] {
        for tail in [
            "\u{feff}<p>甲</p>",
            "<p>甲&amp;\r乙</p>",
            "<p>甲&amp;\0乙</p>",
            "<p><em>甲</p><p>乙</em></p>",
            "<p><a href=\"/a\">甲<a href=\"/b\">乙</a></p>",
            "<p> </p><div><span> </span></div>",
            "<ul><li>甲<li>乙<ul><li>丙</ul>尾</ul>",
            "<ul><li>甲</li><li>乙<ul><li>丙</li></ul>尾</li></ul>",
            "<script>甲</p>乙</script>",
            &grid.replace("<tbody>", "<tbody>移出"),
            &grid.replace("</td>", ""),
            &grid.replace("<td>", "<td colspan=\"2\">"),
            &table("题", list),
            &table("题", &grid),
        ] {
            let _ = check(&format!("{prefix}\n\t{tail}\x0c{next}"));
        }
    }
}

#[test]
fn table_recovery_determines_the_first_error() {
    let wide = table("题", "甲</td><td>乙");
    let image = r#"<img src="Stream::map" alt="" />"#;
    assert_eq!(
        check(&wide.replace("</tbody>", &format!("{image}</tbody>"))),
        Err(Error::Destination),
    );
    assert_eq!(
        check(&format!("{wide}{image}")),
        Err(Error::Unsupported("tr".into())),
    );
}

#[test]
fn plain_runs_preserve_escape_and_whitespace_state() {
    for (body, expected) in [
        ("字 🙂*é\u{a0} !", "字 🙂\\*é\u{a0} !"),
        ("<em>!</em>🙂 甲", "*!*&#x1F642; 甲"),
        ("<em>!</em>\u{a0} 甲", "*!*\u{a0} 甲"),
        ("a<br /> \t- x", "a\\\n\\- x"),
        ("a<br />  1. x", "a\\\n1\\. x"),
        ("a<br />\u{a0}- x", "a\\\n\u{a0}- x"),
        ("9 . 9) 1 ) 1.", "9 . 9\\) 1 ) 1\\."),
        ("9&amp;.*_[]|\x0b\t 3)", "9\\&.\\*\\_\\[\\]\\|&#11; 3\\)"),
        ("甲\x1f乙\x0c \x0b\x0c丙", "甲\x1f乙 &#11; 丙"),
    ] {
        assert_eq!(
            check(&format!("<p>{body}</p>")).unwrap(),
            format!("{expected}\n")
        );
    }
}

#[test]
fn code_cannot_silently_drop_images() {
    let code = "<p><code>A<img src=x alt=Y>B</code></p>";
    for html in [
        code,
        "<pre><img src=x></pre>",
        "<pre><code><!--x--><span>A<img src=\"\">B</span></code></pre>",
    ] {
        assert_eq!(check(html), Err(Error::Unsupported("img".into())), "{html}");
    }
    assert_eq!(
        check("<p><code>&lt;img src=x&gt;</code></p>").unwrap(),
        "<code>&lt;img src=x&gt;</code>\n"
    );
    assert_eq!(
        check("<pre><code>&lt;img src=x&gt;</code></pre>").unwrap(),
        "```\n<img src=x>\n```\n"
    );
    let hidden = "<script><img src=x></script><template><img src=x></template>";
    assert_eq!(
        check(&format!("<p><code>A<img>{hidden}B</code></p>")).unwrap(),
        "`AB`\n"
    );
    let link = "<p><a href='bad:x'>x</a></p>";
    assert_eq!(check(&format!("{link}{code}")), Err(Error::Destination));
    assert_eq!(
        check(&format!("{code}{link}")),
        Err(Error::Unsupported("img".into()))
    );
    assert_eq!(
        check(&format!("{code}{}", "<span>".repeat(100))),
        Err(Error::Depth)
    );
}

#[test]
fn depth_precedes_writing_errors() {
    let link = r#"<p><a href="Stream::map">甲</a></p>"#;
    let width = table("题", "甲</td><td>乙");
    let bad_link = format!("{link}{width}");
    let bad_row = format!("{width}{link}");
    for levels in [1, 2, 3, 4, 5, 6, 47, 48] {
        let nested = format!(
            "{}甲{}",
            "<ul><li>".repeat(levels),
            "</li></ul>".repeat(levels)
        );
        if levels <= 6 {
            check(&nested).unwrap();
        }
        for (invalid, expected) in [
            (&bad_link, Error::Destination),
            (&bad_row, Error::Unsupported("tr".into())),
        ] {
            let html = format!("<p>前</p>{invalid}{nested}");
            let error = check(&html).unwrap_err();
            if levels >= 48 {
                assert_eq!(error, Error::Depth, "{html:?}");
            } else {
                assert_eq!(error, expected, "{html:?}");
            }
        }
    }
}
