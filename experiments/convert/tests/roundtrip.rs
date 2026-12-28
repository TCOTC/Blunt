use blunt_convert::{Error, to_html, to_markdown};

fn roundtrip(md: &str) {
    let html = to_html(md).unwrap();
    let rebuilt = to_markdown(&html).unwrap();
    let rendered = to_html(&rebuilt).unwrap();
    assert_eq!(rendered, html, "{md:?} -> {rebuilt:?}");
    assert_eq!(to_markdown(&rendered).unwrap(), rebuilt);
}

#[test]
fn renders_and_normalizes_references() {
    let html = "<p>见<a href=\"/a\" title=\"标题\">文档</a>。</p>\n";
    assert_eq!(
        to_html("见[文档][ID]。\n\n[id]: /a \"标题\"").unwrap(),
        html
    );
    assert_eq!(to_markdown(html).unwrap(), "见[文档](</a> \"标题\")。\n");
}

#[test]
fn urls_stabilize_on_the_first_conversion() {
    for url in [
        "/中文",
        "/a%20b",
        "/a?x=1&amp;b=2",
        "/a(b)",
        "/a\\b",
        "/a`b",
        "/空 格",
    ] {
        let html = format!("<a href=\"{url}\">链接</a>");
        let first = to_markdown(&html).unwrap();
        assert_eq!(to_markdown(&to_html(&first).unwrap()).unwrap(), first);
    }
}

#[test]
fn structural_roundtrips() {
    for md in [
        "# 标题\n\n中文 **粗体 *强调* 继续** 与 ~~删除~~。🌏",
        "普通段落\n\n---\n\n下一段",
        "行一  \n行二",
        "> 引用\n>\n> 分段\n>\n> > 嵌套",
        ">",
        "前文\n\n>\n\n> 后文",
        "> >",
        "3. 中文\n4. 第二项",
        "- 甲\n\n- 乙",
        "- 甲\n  - 子项\n  - 更多\n- 乙",
        "- 甲\n\n+ 乙\n\n- 丙",
        "1. 第一\n\n2) 第二",
        "- 甲\n  > 引用\n- 乙",
        "- 甲\n- ***",
        "## 标题 \\##",
        "| 甲 | 乙 |\n| :--- | ---: |\n| **中文** | a\\|b |",
        "| 甲 | 乙 |\n| --- | :---: |\n| `a\\|b` | [乙](/doc) |",
        "![图\\[片\\]](/a.png \"图\")",
        "[链接](<https://example.org/a(b)?x=1&y=2> \"含\\\"引号\")",
        "    代码\n    第二行",
        "~~~~rs\nlet s = \"```\";\n\n~~~~",
        "`` `正文` `` 和 `  空格  ` 与 `   `",
        "\\# 标题和 \\*星号\\* &amp; &lt;标签&gt;",
    ] {
        roundtrip(md);
    }
}

#[test]
fn text_is_not_reinterpreted_as_markup() {
    for (input, expected) in [
        (
            "<p>普通<strong> 加粗 </strong>文字</p>",
            "<p>普通 <strong>加粗</strong> 文字</p>\n",
        ),
        (
            "<p>!<a href='/a'>文</a></p>",
            "<p>!<a href=\"/a\">文</a></p>\n",
        ),
        (
            "<p>1. 文字 &amp; *星号*</p>",
            "<p>1. 文字 &amp; *星号*</p>\n",
        ),
    ] {
        assert_eq!(to_html(&to_markdown(input).unwrap()).unwrap(), expected);
    }
}

#[test]
fn preserves_cjk_punctuation_and_nested_emphasis() {
    for html in [
        "<p>前<strong>语句，</strong>后</p>\n",
        "<p>前<em>！语句</em>后</p>\n",
        "<p>前<strong><em>内层</em></strong>后</p>\n",
        "<p><em><em>斜体</em></em></p>\n",
        "<p><strong>中文<em>内层</em>文字</strong></p>\n",
        "<p><strong>甲</strong><em>乙</em></p>\n",
    ] {
        let source = to_markdown(html).unwrap();
        assert_eq!(to_html(&source).unwrap(), html, "{source}");
    }
}

#[test]
fn defensive_limits_and_raw_html() {
    assert_eq!(to_html("[bad](javascript:alert)"), Err(Error::Destination));
    assert_eq!(
        to_markdown("<a href='java&#x73;cript:alert'>X</a>"),
        Err(Error::Destination)
    );
    assert_eq!(to_markdown(&"<div>".repeat(200)), Err(Error::Depth));
    assert!(
        !to_html("<script>test</script>")
            .unwrap()
            .contains("<script>")
    );
    assert_eq!(
        to_markdown("<script>ignored</script><p>正文</p>").unwrap(),
        "正文\n"
    );
    let input = format!("{}\n\n[x]: /{}", "[x] ".repeat(600), "a".repeat(2048));
    assert!(matches!(to_html(&input), Err(Error::Expansion)));
}
