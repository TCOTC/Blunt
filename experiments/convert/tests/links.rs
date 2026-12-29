use blunt_convert::{to_html, to_markdown};

fn assert_paragraph(source: &str, body: &str) {
    let expected = format!("<p>{body}</p>\n");
    assert_eq!(to_html(source).unwrap(), expected, "{source:?}");
    let rebuilt = to_markdown(&expected).unwrap();
    assert_eq!(to_html(&rebuilt).unwrap(), expected, "{rebuilt:?}");
}

#[test]
fn child_brackets_leave_parent_links_and_images_intact() {
    for text in ["[", "]", "![", "](/inner)"] {
        assert_paragraph(
            &format!("[按 <kbd>{text}</kbd>](/doc)"),
            &format!(r#"<a href="/doc">按 <kbd>{text}</kbd></a>"#),
        );
        assert_paragraph(
            &format!("![按 <kbd>{text}</kbd>][图]\n\n[图]: /img"),
            &format!(r#"<img src="/img" alt="按 {text}" />"#),
        );
    }
    assert_paragraph(
        "[<kbd>**]**</kbd>][doc]\n\n[doc]: /doc",
        r#"<a href="/doc"><kbd><strong>]</strong></kbd></a>"#,
    );
}

#[test]
fn crossing_reference_suffixes_leave_local_shortcuts_intact() {
    assert_paragraph(
        "<kbd>[1][</kbd> 与 <sup>][2]</sup>\n\n[1]: /one\n[2]: /two",
        r#"<kbd><a href="/one">1</a>[</kbd> 与 <sup>]<a href="/two">2</a></sup>"#,
    );
    assert_paragraph(
        "<kbd>![图][</kbd><kbd>]</kbd>\n\n[图]: /img \"说明\"",
        r#"<kbd><img src="/img" alt="图" title="说明" />[</kbd><kbd>]</kbd>"#,
    );
    assert_paragraph(
        "[1][<kbd>]</kbd>\n\n[1]: /one",
        r#"<a href="/one">1</a>[<kbd>]</kbd>"#,
    );
    assert_paragraph(
        "[<kbd>![图][</kbd>](/doc)\n\n[图]: /img",
        r#"<a href="/doc"><kbd><img src="/img" alt="图" />[</kbd></a>"#,
    );
}

#[test]
fn retries_cannot_bind_an_entity_to_a_different_definition() {
    assert_paragraph(
        "<u>[1][</u>]\n\n[1]: /one\n[</u>]: /wrong",
        r#"<u><a href="/one">1</a>[</u>]"#,
    );
    assert_paragraph("[a<u>]</u>]\n\n[a<u>&#93;</u>]: /wrong", "[a<u>]</u>]");
    assert_paragraph(
        "[1][a<u>[</u>]\n\n[1]: /one\n[a<u>&#91;</u>]: /wrong",
        r#"<a href="/one">1</a>[a<u>[</u>]"#,
    );
    assert_paragraph(
        "[<kbd>](:)</kbd>](/real)",
        r#"<a href="/real"><kbd>](:)</kbd></a>"#,
    );
    assert_paragraph(
        "![<u>[<https://e>](x)</u>](i)",
        r#"<img src="i" alt="[https://e](x)" />"#,
    );
}

#[test]
fn nested_links_keep_the_inner_anchor() {
    assert_paragraph(
        "[<kbd>[**甲**][id]</kbd>](/doc)\n\n[id]: /inner",
        r#"[<kbd><a href="/inner"><strong>甲</strong></a></kbd>](/doc)"#,
    );
    assert_paragraph(
        "[前 <u><a@b.org></u> 后](/doc)",
        r#"[前 <u><a href="mailto:a@b.org">a@b.org</a></u> 后](/doc)"#,
    );
}

#[test]
fn image_descriptions_flatten_links_and_preserve_surrounding_markup() {
    assert_paragraph(
        "![<u>**甲** [乙][id] `丙`</u>][图]\n\n[id]: /inner\n[图]: /img \"说明\"",
        r#"<img src="/img" alt="甲 乙 丙" title="说明" />"#,
    );
    assert_paragraph(
        "[<u>![<https://a.org>](/img)</u>](/doc)",
        r#"<a href="/doc"><u><img src="/img" alt="https://a.org" /></u></a>"#,
    );
    assert_paragraph(
        "[<u>![<sup>图</sup>][img]</u>][doc]\n\n[img]: /img\n[doc]: /doc",
        r#"<a href="/doc"><u><img src="/img" alt="图" /></u></a>"#,
    );
}
