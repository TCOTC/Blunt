use blunt_convert::{Error, Fragment, to_html, to_markdown};

#[track_caller]
fn import(source: &str, expected: &str) {
    let md = to_markdown(source).unwrap();
    let tree = Fragment::parse(source).unwrap().to_markdown().unwrap();
    assert_eq!(md, tree, "{source:?}");
    let output = to_html(&md).unwrap();
    assert_eq!(output, expected, "{source:?} -> {md:?}");
    assert_eq!(to_markdown(&output).unwrap(), md);
}

#[test]
fn wrappers_keep_distinct_paragraphs_inside_a_list_item() {
    for name in ["div", "section", "main", "article", "header", "footer"] {
        for middle in [
            format!("乙<{name}>丙</{name}>"),
            format!("<{name}><span>乙</span></{name}> <a id=\"loc\">丙</a>"),
            format!("乙<{name}> <span></span><!-- gap --></{name}>丙"),
            format!("<{name}>乙<div>丙</div></{name}>"),
        ] {
            import(
                &format!("<ul><li>甲</li><li>{middle}</li></ul>"),
                "<ul>\n<li>\n<p>甲</p>\n</li>\n<li>\n<p>乙</p>\n<p>丙</p>\n</li>\n</ul>\n",
            );
        }
    }
    import(
        "<ul><li><div>a<span>b</span></div><ul><li>c</li></ul></li></ul>",
        "<ul>\n<li>ab\n<ul>\n<li>c</li>\n</ul>\n</li>\n</ul>\n",
    );
}

#[test]
fn line_breaks_follow_the_enclosing_block() {
    for body in ["<br />a", "甲<br /> # 乙", "a<br />1. b", "a<br /><br />b"] {
        for tag in ["div", "section", "span"] {
            let wrapped = format!("<{tag}>{body}</{tag}>");
            for (open, close) in [
                ("<ul><li>", "</li><li>尾</li></ul>"),
                (
                    "<blockquote><ol start=\"9\"><li>",
                    "</li></ol></blockquote>",
                ),
                ("<h2>", "</h2>"),
            ] {
                let bare = format!("{open}{body}{close}");
                let alternate = format!("{open}{wrapped}{close}");
                let expected = to_markdown(&bare).unwrap();
                assert_eq!(to_markdown(&alternate).unwrap(), expected, "{alternate}");
                import(&alternate, &to_html(&expected).unwrap());
            }
        }
    }
    import("<div>a<br />b</div>", "<p>a<br />\nb</p>\n");
    import("<h2><div>a<br />b</div></h2>", "<h2>a<br />\nb</h2>\n");
}

#[test]
fn ordered_items_continue_past_the_largest_marker() {
    for start in ["0", "999999998", "999999999"] {
        let html =
            format!("<ol start=\"{start}\">\n<li>甲</li>\n<li>乙</li>\n<li>丙</li>\n</ol>\n");
        import(&html, &html);
    }
    for start in ["unknown", "", "+1", "0000000000000000000001"] {
        import(
            &format!("<ol start=\"{start}\"><li>甲</li></ol>"),
            "<ol>\n<li>甲</li>\n</ol>\n",
        );
    }
    import(
        "<ol start=\" 0000000000000000000003 \"><li>甲</li></ol>",
        "<ol start=\"3\">\n<li>甲</li>\n</ol>\n",
    );
    for start in ["1000000000", "4294967296", "-1", "-9223372036854775810"] {
        assert_eq!(
            to_markdown(&format!("<ol start=\"{start}\"><li>甲</li></ol>")),
            Err(Error::Unsupported("ol".into()))
        );
    }
}

#[test]
fn language_names_are_decoded_once() {
    import(
        "<pre><code class=\"language- language-rust\">a</code></pre>",
        "<pre><code class=\"language-rust\">a\n</code></pre>\n",
    );
    for lang in [
        "\x0bx\x0b",
        "a`b",
        "a&amp;amp;b",
        "a&amp;#42;b",
        r"x\*y",
        r"x\\y",
        r"\`&amp;#96;",
        "&quot;&lt;a&gt;",
    ] {
        let html = format!("<pre><code class=\"language-{lang}\">a\n```\nb\n</code></pre>\n");
        import(&html, &html);
    }
}

#[test]
fn lists_separate_blocks_that_would_merge() {
    let quote = "<blockquote>\n<p>甲</p>\n</blockquote>\n";
    let list = format!("<ul>\n<li>\n{quote}{quote}</li>\n</ul>\n");
    import(&list, &list);
    for nested in [
        "<ol start=\"3\">\n<li>乙</li>\n</ol>\n",
        "<ul>\n<li></li>\n</ul>\n",
    ] {
        import(
            &format!("<ul><li>甲{nested}</li><li>末</li></ul>"),
            &format!("<ul>\n<li>\n<p>甲</p>\n{nested}</li>\n<li>\n<p>末</p>\n</li>\n</ul>\n"),
        );
    }
    import(
        &format!("<ul><li>{quote}乙</li></ul>"),
        &format!("<ul>\n<li>\n{quote}乙</li>\n</ul>\n"),
    );
}

#[test]
fn empty_content_preserves_list_and_quote_boundaries() {
    let quote = "<blockquote>\n<p>x</p>\n</blockquote>\n";
    let list = "<ul>\n<li>x</li>\n</ul>\n";
    for gap in [
        "<span><span> </span></span>",
        "<a></a>",
        "<a id=\"toc\"> </a>",
        "<img>",
        "<img alt=\"图\">",
        "<section><a><span> <img></span></a></section>",
        "<p> </p>",
    ] {
        import(
            &format!("<ul><li>x<ul><li>{gap}</li></ul></li></ul>"),
            "<ul>\n<li>\n<p>x</p>\n<ul>\n<li></li>\n</ul>\n</li>\n</ul>\n",
        );
        import(&format!("{list}{gap}{list}"), &list.repeat(2));
        import(
            &format!("<ul><li>{quote}{gap}{quote}</li></ul>"),
            &format!("<ul>\n<li>\n{quote}{quote}</li>\n</ul>\n"),
        );
    }
}

#[test]
fn empty_destinations_still_produce_content() {
    for (input, expected) in [
        ("<a name=\"toc\"><span>乙</span></a>", "乙"),
        ("<a href=\"\"></a>", "<a href=\"\"></a>"),
        ("<img src=\"\" alt=\"图\">", "<img src=\"\" alt=\"图\" />"),
        ("<a><em></em></a>", "<em></em>"),
        ("<a><code></code></a>", "<code></code>"),
    ] {
        import(
            &format!("<ul><li>甲<ul><li>{input}</li></ul></li></ul>"),
            &format!("<ul>\n<li>甲\n<ul>\n<li>{expected}</li>\n</ul>\n</li>\n</ul>\n"),
        );
    }
    for body in ["<a href=\"z:z\"></a>", "<a><img src=\"z:z\"></a>"] {
        assert_eq!(
            to_markdown(&format!("<ul><li>甲<ul><li>{body}</li></ul></li></ul>")),
            Err(Error::Destination)
        );
    }
}

#[test]
fn list_boundaries_follow_output_across_empty_blocks_and_wrappers() {
    let first = "<ol start=\"3\">\n<li>甲</li>\n</ol>\n";
    let second = "<ol start=\"8\">\n<li>乙</li>\n</ol>\n";
    for source in [
        format!("{first}<p> </p>{second}"),
        format!("{first}<ol></ol>{second}"),
        format!("{first}<ul></ul>{second}"),
        format!("<div>{first}</div><section>{second}</section>"),
    ] {
        import(&source, &format!("{first}{second}"));
    }
    let list = "<ul>\n<li>甲</li>\n</ul>\n";
    import(
        &format!("{list}<div>{list}</div><ul></ul>{list}"),
        &list.repeat(3),
    );
}

#[test]
fn wrapped_blocks_preserve_quote_ownership_and_list_tightness() {
    let quote = "<blockquote>\n<p>甲</p>\n</blockquote>\n";
    for body in [
        format!("<div>{quote}</div>乙"),
        format!("{quote}<section><span> </span>乙</section>"),
        "<div><blockquote><p>甲</p><ul></ul></blockquote></div>乙".to_owned(),
    ] {
        import(
            &format!("<ul><li>{body}</li><li>末</li></ul>"),
            &format!("<ul>\n<li>\n{quote}乙</li>\n<li>末</li>\n</ul>\n"),
        );
    }
    import(
        &format!("<ul><li><div>{quote}</div><ul></ul><section>{quote}</section></li></ul>"),
        &format!("<ul>\n<li>\n{quote}{quote}</li>\n</ul>\n"),
    );
    let nested = "<ul>\n<li>乙</li>\n</ul>\n";
    import(
        &format!("<ul><li><div>甲</div>{nested}</li><li>末</li></ul>"),
        &format!("<ul>\n<li>甲\n{nested}</li>\n<li>末</li>\n</ul>\n"),
    );
}

#[test]
fn paragraph_after_a_quoted_list_is_stable_on_first_import() {
    for tag in ["ul", "ol"] {
        let list = format!("<{tag}>\n<li>甲</li>\n</{tag}>\n");
        let expected = format!(
            "<ul>\n<li>\n<blockquote>\n{list}</blockquote>\n<p>乙</p>\n</li>\n<li>\n<p>末</p>\n</li>\n</ul>\n"
        );
        for body in [
            list.clone(),
            format!("<div>{list}</div><span> </span><ul></ul>"),
        ] {
            import(
                &format!("<ul><li><blockquote>{body}</blockquote>乙</li><li>末</li></ul>"),
                &expected,
            );
        }
    }
}

#[test]
fn tables_and_following_content_stay_separate() {
    let table = "<table><thead><tr><th>标题</th></tr></thead><tbody>\n<tr><td>值</td></tr>\n</tbody></table>\n";
    import(
        &format!("<ul><li>{table}{table}尾</li></ul>"),
        &format!("<ul>\n<li>{table}{table}<p>尾</p>\n</li>\n</ul>\n"),
    );
}

#[track_caller]
fn stable(body: &str, expected: &str) {
    let html = format!("<ul><li>{body}</li></ul>");
    assert_eq!(to_markdown(&html).as_deref(), Ok(expected), "{html:?}");
    let tree = Fragment::parse(&html).unwrap().to_markdown().unwrap();
    assert_eq!(tree, expected, "{html:?}");
    let rendered = to_html(expected).unwrap();
    assert_eq!(
        to_markdown(&rendered).as_deref(),
        Ok(expected),
        "{rendered:?}"
    );
}

#[test]
fn empty_paragraphs_do_not_force_block_only_items_loose() {
    let quote = "<blockquote><p>x</p></blockquote>";
    let ordered = "<ol><li>y</li></ol>";
    for body in [
        "",
        " \t\n",
        "<!--隐藏-->",
        "<script>隐藏</script>",
        "<span><a id=\"toc\"><img alt=\"图\"></a></span>",
    ] {
        let gap = format!("<p>{body}</p>");
        stable(&format!("{quote}{gap}{ordered}"), "- > x\n  1. y\n");
        stable(&format!("{quote}{gap}{quote}"), "- > x\n\n  > x\n");
        stable(&format!("{gap}</li><li>{gap}"), "- \n- \n");
        stable(&format!("<span>x</span>{gap}y"), "- x\n\n  y\n");
        stable(&format!("<p>x</p></li><li>{gap}"), "- x\n\n- \n");
        stable(&format!("{gap}</li><li><p>y</p>"), "- \n\n- y\n");
    }
}

#[test]
fn markup_that_writes_bytes_keeps_the_paragraph() {
    for inline in [
        "<em></em>",
        "<code></code>",
        "<br />",
        "<a href=\"\"></a>",
        "<img src=\"\" alt=\"\" />",
        "<a><span>x</span></a>",
        "&nbsp;",
        "\x0b",
    ] {
        let paragraph = format!("<p>{inline}</p>");
        let md = to_markdown(&paragraph).unwrap();
        let text = md.trim_end_matches('\n');
        assert!(!text.is_empty(), "{inline:?}");
        stable(
            &format!("{paragraph}</li><li><p></p>"),
            &format!("- {text}\n\n- \n"),
        );
    }
}

#[test]
fn an_empty_label_does_not_suppress_an_error() {
    let link = "<ul><li><p></p></li><li><p><a href=\"Stream::map\"></a></p></li></ul>";
    assert_eq!(to_markdown(link), Err(Error::Destination));
    let deep = format!("{link}{}", "<em>".repeat(100));
    assert_eq!(to_markdown(&deep), Err(Error::Depth));
}
