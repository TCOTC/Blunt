use blunt_convert::{Fragment, to_html, to_markdown};

#[test]
fn inline_elements_roundtrip_with_boundaries() {
    for body in [
        "前<u>重点</u>后，<ins>插入</ins>。",
        "H<sub>2</sub>O，x<sup>2</sup>。",
        "<kbd>Ctrl</kbd>+<kbd>C</kbd>",
        "<kbd><kbd>Ctrl</kbd> + <kbd>V</kbd></kbd>",
        "<mark><strong>重要</strong></mark>，<var>x</var> 与 <samp>OK</samp>",
        "<a href=\"/x\">x<sup>2</sup></a>",
        "<sup>一</sup><sub>二</sub><kbd>Esc</kbd>",
        "<em>前<kbd>Ctrl</kbd>后</em>",
    ] {
        let html = format!("<p>{body}</p>\n");
        let md = to_markdown(&html).unwrap();
        assert_eq!(md, Fragment::parse(&html).unwrap().to_markdown().unwrap());
        assert_eq!(to_html(&md).unwrap(), html, "{md:?}");
    }
}

#[test]
fn markdown_inside_a_tag_and_text_import_have_distinct_meanings() {
    let source = "<span>**重点**</span>";
    let mut reference = String::new();
    pulldown_cmark::html::push_html(&mut reference, pulldown_cmark::Parser::new(source));
    assert_eq!(reference, "<p><span><strong>重点</strong></span></p>\n");
    assert_eq!(
        to_html(&to_markdown(source).unwrap()).unwrap(),
        "<p>**重点**</p>\n"
    );
    assert_eq!(
        to_html("<kbd>**Ctrl**</kbd>").unwrap(),
        "<p><kbd><strong>Ctrl</strong></kbd></p>\n"
    );
    let md = to_markdown("<p><kbd>**Ctrl**</kbd></p>").unwrap();
    assert_eq!(to_html(&md).unwrap(), "<p><kbd>**Ctrl**</kbd></p>\n");
    assert_eq!(
        to_html("__粗体__").unwrap(),
        "<p><strong>粗体</strong></p>\n"
    );
    assert_eq!(to_html("A<SUP>2</SUP>").unwrap(), "<p>A<sup>2</sup></p>\n");
}

#[test]
fn preserved_semantics_compose_with_markdown() {
    for source in [
        "# x<sup>2</sup> 和 H<sub>2</sub>O",
        "按 <kbd>Ctrl</kbd> 与 <kbd>\\*</kbd>。",
        "- 按下 <kbd>Enter</kbd>\n- 输出 <samp>OK</samp>",
        "| 快捷键 |\n| --- |\n| <kbd>Esc</kbd> |",
        "<sup>[来源][doc]</sup>\n\n[doc]: /doc",
        "x<sup>2</sup>**加粗** <mark>_文字_</mark>",
    ] {
        let html = to_html(source).unwrap();
        let rebuilt = to_markdown(&html).unwrap();
        assert_eq!(to_html(&rebuilt).unwrap(), html, "{rebuilt:?}");
    }
}

#[test]
fn literals_do_not_form_elements() {
    for source in [
        "前<sup>未闭合",
        "前</sup>孤立",
        "前<sup>错</sub>",
        "前<sub><sup>错</sub></sup>",
        "前<sup>段落\n\n后</sup>",
        "前<sup title='abc'>属性</sup>",
        "前<sup onclick='bad()'>属性</sup>",
        "前<sup/>后",
        "前<sup>标题\n\n# 后</sup>",
        "前`<sup>2</sup>`",
        "前\\<sup>2\\</sup>",
        "前&lt;sup&gt;2&lt;/sup&gt;",
        "![<sup>2</sup>](/x)",
        "```\n<sup>2</sup>\n```",
    ] {
        let html = to_html(source).unwrap();
        for tag in ["<sup", "</sup>", "<sub", "</sub>"] {
            assert!(!html.contains(tag), "{source:?} -> {html:?}");
        }
    }
    assert_eq!(
        to_markdown("<kbd id='a' onclick='x'>Ctrl</kbd>").unwrap(),
        "<kbd>Ctrl</kbd>\n"
    );
}

#[test]
fn a_mismatch_is_confined_to_its_own_range() {
    for (source, body) in [
        ("<mark>甲</sup>乙</mark>", "<mark>甲&lt;/sup&gt;乙</mark>"),
        (
            "<mark>甲<sup>2<sub>3</sup></sub>乙</mark>",
            "<mark>甲&lt;sup&gt;2&lt;sub&gt;3&lt;/sup&gt;&lt;/sub&gt;乙</mark>",
        ),
        (
            "<kbd>甲 **内</kbd>部** 乙</kbd>",
            "<kbd>甲 **内</kbd>部** 乙&lt;/kbd&gt;",
        ),
        (
            "<kbd>甲 **<kbd>内** 乙</kbd>",
            "&lt;kbd&gt;甲 **<kbd>内** 乙</kbd>",
        ),
        ("<sup>开 <kbd>Ctrl</kbd>", "&lt;sup&gt;开 <kbd>Ctrl</kbd>"),
        (
            "<u>文字 `</u>` 继续</u>",
            "<u>文字 <code>&lt;/u&gt;</code> 继续</u>",
        ),
        ("<kbd>**Ctrl</kbd>**", "<kbd>**Ctrl</kbd>**"),
        ("前<sup>**错</sup>**", "前<sup>**错</sup>**"),
        ("前 **<sup>错** 后</sup>", "前 **<sup>错** 后</sup>"),
        (
            "前 **<sup>2** 与 **3</sup>** 后",
            "前 **<sup>2** 与 **3</sup>** 后",
        ),
    ] {
        assert_eq!(
            to_html(source).unwrap(),
            format!("<p>{body}</p>\n"),
            "{source}"
        );
    }
}

#[test]
fn a_new_scope_cannot_complete_an_earlier_element() {
    for source in [
        "- 前 <sup>2\n- 后 </sup>",
        "| 甲 | 乙 |\n| --- | --- |\n| <sup>左 | 右</sup> |",
    ] {
        let html = to_html(source).unwrap();
        assert!(
            html.contains("&lt;sup&gt;") && html.contains("&lt;/sup&gt;"),
            "{html:?}"
        );
    }
}

#[test]
fn crossing_labels_preserve_elements_and_literal_markers() {
    for source in [
        "[前 <sup>2](/doc) 后</sup>",
        "<u>[前</u> 后](/doc)",
        "<kbd>[</kbd> 和 <kbd>](url)</kbd>",
        "<sup>![</sup> 和 <sub>](/img)</sub>",
        "<kbd>[`A`</kbd> 与 <kbd>B](/x)</kbd>",
    ] {
        let body = source.replace("`A`", "<code>A</code>");
        let html = format!("<p>{body}</p>\n");
        assert_eq!(to_html(source).unwrap(), html, "{source}");
        assert_eq!(to_html(&to_markdown(&html).unwrap()).unwrap(), html);
    }
}

#[test]
fn independent_scopes_preserve_local_pairs() {
    for (source, body) in [
        (
            "<kbd>`</kbd> 和 <kbd>`</kbd>",
            "<kbd>`</kbd> 和 <kbd>`</kbd>",
        ),
        (
            "<sup>``</sup> 和 <sub>``</sub>",
            "<sup>``</sup> 和 <sub>``</sub>",
        ),
        (
            "<kbd>`</kbd> 和 <kbd>`C`</kbd>",
            "<kbd>`</kbd> 和 <kbd><code>C</code></kbd>",
        ),
        ("<kbd>`</kbd> 和 `C`", "<kbd>`</kbd> 和 <code>C</code>"),
        (
            "<kbd>`</kbd> 和 <kbd>`</kbd> 末尾 `C`",
            "<kbd>`</kbd> 和 <kbd>`</kbd> 末尾 <code>C</code>",
        ),
        (
            "<u>`<kbd>A</kbd><kbd>B</kbd>`</u>",
            "<u><code>&lt;kbd&gt;A&lt;/kbd&gt;&lt;kbd&gt;B&lt;/kbd&gt;</code></u>",
        ),
        ("<u>`</u>` 继续</u>", "<u><code>&lt;/u&gt;</code> 继续</u>"),
        (
            "[<sup>1</sup> <https://example.org>](/x)",
            "[<sup>1</sup> <a href=\"https://example.org\">https://example.org</a>](/x)",
        ),
    ] {
        let html = format!("<p>{body}</p>\n");
        assert_eq!(to_html(source).unwrap(), html, "{source}");
        assert_eq!(to_html(&to_markdown(&html).unwrap()).unwrap(), html);
    }
}

#[test]
fn punctuation_near_wrapped_semantics_survives_import() {
    for body in [
        "前<strong><kbd>Ctrl</kbd></strong>后",
        "前<em><u>文字</u></em>后",
        "前<sup><em>甲</em>乙</sup>后",
        "<kbd>Ctrl</kbd><strong>和</strong><kbd>C</kbd>",
    ] {
        let html = format!("<p>{body}</p>\n");
        let md = to_markdown(&html).unwrap();
        assert_eq!(to_html(&md).unwrap(), html, "{md}");
    }
}

#[test]
fn repaired_suffix_respects_block_context_and_global_definitions() {
    let conflict = "<kbd>`</kbd> 和 <kbd>`</kbd>";
    let literal = "<kbd>\\`</kbd> 和 <kbd>\\`</kbd>";
    for text in [
        "# 标题\n\n段落\n\n   HERE",
        "- 项目\n  - 内层 HERE\n\n后续",
        "前文\n\n> 引用\n>\n> HERE",
        "前文\r\n\r\nHERE\r\n\r\n结束",
        "前文\r\rHERE\r\r结束",
        "段落\n\n| 按键 |\n| --- |\n| HERE |",
        "开头 [1]\n\n按 HERE 见 [1]\n\n[1]: /doc",
        "[1]: /doc\n\n开头 [1]\n\nHERE [1]",
        "头\n\n    x\n\n---\n\n# HERE",
        "段落\n\n[文字](/a)\n\nHERE",
    ] {
        let expected = to_html(&text.replace("HERE", literal)).unwrap();
        assert_eq!(
            to_html(&text.replace("HERE", conflict)).unwrap(),
            expected,
            "{text}"
        );
        if text.contains("[1]") {
            assert_eq!(expected.matches("href=\"/doc\"").count(), 2, "{expected}");
        }
    }
}

#[test]
fn a_later_fence_cannot_change_strikethrough_in_a_previous_paragraph() {
    let angle = "```\n<\n```";
    let link = r"[~](/) ~a\~~b";
    let code = "<pre><code>&lt;\n</code></pre>\n";
    let deleted = "<p><a href=\"/\">~</a> <del>a~</del>b</p>\n";
    let body = format!("{link}\n\n{angle}");
    assert_eq!(to_html(&body), Ok(format!("{deleted}{code}")));
    assert_eq!(
        to_html(&format!("[d]: /\n\n{body}")),
        Ok(format!("{deleted}{code}"))
    );
    assert_eq!(
        to_html(&format!("{angle}\n\n{body}")),
        Ok(format!("{code}{deleted}{code}"))
    );
    assert_eq!(
        to_html(&format!("{angle}\n\n{link}\n\n```\nx\n```")),
        Ok(format!("{code}{deleted}<pre><code>x\n</code></pre>\n"))
    );
}

#[test]
fn an_unpaired_tag_after_a_fence_stays_literal() {
    let md = "[d]: /\n\n```\n<u>\n```\n\nx <u>";
    let html = "<pre><code>&lt;u&gt;\n</code></pre>\n<p>x &lt;u&gt;</p>\n";
    assert_eq!(to_html(md), Ok(html.into()));
}

#[test]
fn a_second_table_keeps_its_own_alignment_across_inline_tags() {
    let md = "[d]: /\n\n| L |\n| - |\n| a |\n\n| A |\n| -: |\n| <U>x</u> |";
    let html = "<table><thead><tr><th>L</th></tr></thead><tbody>\n<tr><td>a</td></tr>\n</tbody></table>\n\
                <table><thead><tr><th style=\"text-align: right\">A</th></tr></thead><tbody>\n\
                <tr><td style=\"text-align: right\"><u>x</u></td></tr>\n</tbody></table>\n";
    assert_eq!(to_html(md), Ok(html.into()));
}

#[test]
fn a_hidden_reference_preserves_the_previous_list_and_quoted_code() {
    let md = "[d]: /\n\n- [d]\n\n> - 前\n> - <code>a\r\n>   [d]</code>";
    let html = "<ul>\n<li><a href=\"/\">d</a></li>\n</ul>\n\
                <blockquote>\n<ul>\n<li>前</li>\n<li><code>a\n[d]</code></li>\n</ul>\n</blockquote>\n";
    assert_eq!(to_html(md), Ok(html.into()));
}

#[test]
fn a_retried_block_cannot_reinterpret_indentation_before_cr() {
    assert_eq!(
        to_html("a\n\tb\r\r<u>`</u>`[](:)"),
        Err(blunt_convert::Error::Destination)
    );
}

#[test]
fn scope_recovery_preserves_reference_links_and_autolinks() {
    for (source, body) in [
        (
            "<sup>[</sup> 与 <sup>][ref]</sup>\n\n[ref]: /x",
            "<sup>[</sup> 与 <sup>]<a href=\"/x\">ref</a></sup>",
        ),
        ("`前 <sup>2`后</sup>", "`前 <sup>2`后</sup>"),
        (
            "<kbd>`</kbd> 与 `C` 和 <kbd>`</kbd>",
            "<kbd>`</kbd> 与 <code>C</code> 和 <kbd>`</kbd>",
        ),
        (
            "[外 <u><https://example.org></u>](/doc)",
            "[外 <u><a href=\"https://example.org\">https://example.org</a></u>](/doc)",
        ),
    ] {
        let html = format!("<p>{body}</p>\n");
        assert_eq!(to_html(source).unwrap(), html, "{source}");
        assert_eq!(to_html(&to_markdown(&html).unwrap()).unwrap(), html);
    }
}

#[test]
fn backslash_before_a_closer_stays_inside_code() {
    for (source, body) in [
        (
            r"`<kbd>\` 与 `x`",
            r"<code>&lt;kbd&gt;\</code> 与 <code>x</code>",
        ),
        (r"<u>`<kbd>\`</u>", r"<u><code>&lt;kbd&gt;\</code></u>"),
        (
            r"<kbd>`</kbd> 和 <kbd>\`</kbd>",
            "<kbd>`</kbd> 和 <kbd>`</kbd>",
        ),
    ] {
        assert_eq!(
            to_html(source).unwrap(),
            format!("<p>{body}</p>\n"),
            "{source}"
        );
    }
}

#[test]
fn explicit_marks_allow_adjacent_and_empty_formatting() {
    for body in [
        "<em></em>",
        "<strong>甲</strong><strong>乙</strong>",
        "<del>甲</del><del>乙</del>",
        "<code></code><code>x</code>",
        "<mark><em>音</em></mark>",
        "<sup><strong>甲</strong></sup>",
    ] {
        assert_eq!(to_html(body).unwrap(), format!("<p>{body}</p>\n"));
    }
    assert_eq!(
        to_html("<em>**内**</em>").unwrap(),
        "<p><em><strong>内</strong></em></p>\n"
    );
}

#[test]
fn explicit_code_is_literal_except_for_entities() {
    for (source, body) in [
        ("<code>**x**</code>", "<code>**x**</code>"),
        ("**<code>**</code>**", "<strong><code>**</code></strong>"),
        (
            "<code>`</code> 和 <code>`</code>",
            "<code>`</code> 和 <code>`</code>",
        ),
        (
            "<code>`**x**` &amp; &#96;</code>",
            "<code>`**x**` &amp; `</code>",
        ),
        (
            "<code>\\*x\\* [a](/url)</code>",
            "<code>\\*x\\* [a](/url)</code>",
        ),
        (
            "<code><u>abc</u></code>",
            "<code>&lt;u&gt;abc&lt;/u&gt;</code>",
        ),
        ("<CODE>~~s~~</CODE>", "<code>~~s~~</code>"),
        ("<code>**x**", "&lt;code&gt;<strong>x</strong>"),
        (
            "`<code>**x**</code>`",
            "<code>&lt;code&gt;**x**&lt;/code&gt;</code>",
        ),
        ("![<code>*x*</code>](/a)", "<img src=\"/a\" alt=\"*x*\" />"),
        (
            "<code title='a'>**x**</code>",
            "&lt;code title='a'&gt;<strong>x</strong>&lt;/code&gt;",
        ),
    ] {
        assert_eq!(
            to_html(source).unwrap(),
            format!("<p>{body}</p>\n"),
            "{source}"
        );
    }
}

#[test]
fn standalone_breaks_respect_block_boundaries() {
    assert_eq!(
        to_html("<br>\r\n**后**").unwrap(),
        "<p><br />\n<strong>后</strong></p>\n"
    );
    assert_eq!(
        to_html("- <br>\n  - 乙").unwrap(),
        "<ul>\n<li><br />\n<ul>\n<li>乙</li>\n</ul>\n</li>\n</ul>\n"
    );
    for source in [
        "<!--\n<br>\n-->",
        "<pre>\n<br>\n</pre>",
        "<div data-x='\n<br>\n'>",
        "~~~\n<br>\n~~~",
    ] {
        let html = to_html(source).unwrap();
        assert!(html.contains("&lt;br&gt;"), "{source:?} -> {html:?}");
    }
    assert_eq!(
        to_html("[r]\n\n<br>\n# x\n[r]: /u").unwrap(),
        "<p><a href=\"/u\">r</a></p>\n<p><br />\n</p>\n<h1>x</h1>\n",
    );
}

#[test]
fn explicit_breaks_preserve_trailing_and_empty_lines() {
    for source in ["<br>", "<br/>", "<br />", "<BR>"] {
        assert_eq!(to_html(source).unwrap(), "<p><br />\n</p>\n", "{source}");
        assert_eq!(
            to_html(&format!("甲{source}")).unwrap(),
            "<p>甲<br />\n</p>\n"
        );
    }
    assert_eq!(
        to_html("甲<br><br>乙").unwrap(),
        "<p>甲<br />\n<br />\n乙</p>\n"
    );
    assert!(!to_html("甲<br class=x>乙").unwrap().contains("<br"));
}

#[test]
fn quoted_tags_cannot_steal_visible_pairs_or_merge_siblings() {
    for name in ["u", "kbd", "sup", "del"] {
        let open = format!("<{name}>");
        let close = format!("</{name}>");
        let sibling = format!("{open}`{close}");
        let mut samples = vec![
            (sibling.clone(), sibling.clone()),
            (
                format!("{open}`X`{close}"),
                format!("{open}<code>X</code>{close}"),
            ),
        ];
        for text in [&open, &close, "<mark>", "</mark>", "<kbd>X</kbd>"] {
            let escaped = text.replace('<', "&lt;").replace('>', "&gt;");
            for (ticks, tail) in [("`", ""), ("``", "`X")] {
                samples.push((
                    format!("{open}{ticks}{text}{tail}{ticks}Y{close}"),
                    format!("{open}<code>{escaped}{tail}</code>Y{close}"),
                ));
            }
        }
        for (a, left) in &samples {
            for (b, right) in &samples {
                for (prefix, suffix) in [("", ""), (&*open, &*close)] {
                    let input = format!("{prefix}{a}{b}{suffix}");
                    let expected = format!("<p>{prefix}{left}{right}{suffix}</p>\n");
                    assert_eq!(to_html(&input).unwrap(), expected, "{input}");
                }
            }
        }
    }
}
