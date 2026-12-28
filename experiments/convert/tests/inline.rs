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
        "[前 <sup>2](/doc) 后</sup>",
    ] {
        let html = to_html(source).unwrap();
        assert!(
            html.contains("&lt;sup&gt;") && html.contains("&lt;/sup&gt;"),
            "{html:?}"
        );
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
