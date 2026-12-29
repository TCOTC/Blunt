use blunt_convert::{Error, Fragment, to_html, to_markdown};

#[track_caller]
fn check_import(input: &str, expected: &str) {
    let markdown = to_markdown(input).unwrap_or_else(|e| panic!("{input:?} -> {e}"));
    let tree = Fragment::parse(input).unwrap();
    assert_eq!(tree.to_markdown().unwrap(), markdown, "{input:?}");
    assert_eq!(
        to_html(&markdown).as_deref(),
        Ok(expected),
        "{input:?} -> {markdown:?}"
    );
    assert_eq!(to_markdown(expected), Ok(markdown), "{input:?}");
}

#[track_caller]
fn paragraph(body: &str) {
    let html = format!("<p>{body}</p>");
    check_import(&html, &format!("{html}\n"));
}

#[test]
fn empty_and_adjacent_marks_keep_their_boundaries() {
    for tag in ["em", "strong", "del", "code"] {
        paragraph(&format!("<{tag}></{tag}>"));
        paragraph(&format!("前<{tag}>甲</{tag}><{tag}>乙</{tag}>后"));
    }
    paragraph("前<em></em><strong></strong><kbd></kbd><code></code>后");
}

#[test]
fn chinese_text_and_literal_markers_preserve_nesting() {
    for body in [
        "前<del>原<del>删除</del>文</del>后",
        "<strong>按<em>甲</em><em>乙</em>键</strong>",
        "前<em><strong>字</strong><em>号</em></em>后",
        "选<em>ⓐ</em>项",
        "甲<em>\u{3000}</em>乙<strong>\u{a0}</strong>丙",
        r"<kbd>**左**</kbd><em>\*</em><del>~~</del>",
    ] {
        paragraph(body);
    }
}

#[test]
fn whitespace_collapses_only_at_html_space_characters() {
    check_import("<p>&#11;甲&#11;</p>", "<p>\x0b甲\x0b</p>\n");
    paragraph("点<kbd> </kbd>继续");
    paragraph("前<mark> <code> x </code> </mark>后");
    check_import(
        "<p>按<kbd> \t空格\n </kbd>查看<a href=\"/doc\">\n 文档\t</a>。</p>",
        "<p>按<kbd> 空格 </kbd>查看<a href=\"/doc\"> 文档 </a>。</p>\n",
    );
}

#[test]
fn inline_code_preserves_whitespace_and_literal_syntax() {
    for body in [
        "<code>  </code><code> ` </code><code>  x  </code>",
        "<code> \t一\n\n二\t </code>",
        "<kbd><code>&lt;kbd&gt;</code></kbd>",
        "<code>&lt;kbd&gt;</code><code>&lt;/kbd&gt;</code>",
        "<code>&lt;code&gt;</code><code>&lt;/code&gt;</code>",
        r"<code>&lt;/code&gt; `**x**` \* [文](/doc) &amp;#42;</code>",
    ] {
        paragraph(body);
    }
}

#[test]
fn inline_and_block_code_skip_hidden_contents() {
    check_import(
        "<p><code>甲<script>x</script>乙</code></p><pre><code>甲<style>y</style>乙</code></pre>",
        "<p><code>甲乙</code></p>\n<pre><code>甲乙\n</code></pre>\n",
    );
}

#[test]
fn hard_breaks_preserve_inline_and_block_structure() {
    check_import("<p><br></p>", "<p><br />\n</p>\n");
    check_import(
        "<p><em><br></em>甲<br><br># 乙<br></p>",
        "<p><em><br />\n</em>甲<br />\n<br />\n# 乙<br />\n</p>\n",
    );
    check_import(
        "<h2> 第一行<br>标题 ## </h2>",
        "<h2>第一行<br />\n标题 ##</h2>\n",
    );
}

#[test]
fn table_cells_and_paragraphs_preserve_literals_and_attributes() {
    for body in [
        r"<code>甲\|乙</code>",
        "<code>a\n\nb</code>",
        "<br />\n",
        "<img src=\"/img\" alt=\"[注]\\*与&amp;#42;|\n换行\" title=\"图\n\n例\" />",
        "<a href=\"/doc?a=1&amp;b=2\" title=\"&quot;样例&quot;\n\n路径\\|&amp;#42;\">文档</a>",
    ] {
        paragraph(body);
        let html = format!(
            "<table><thead><tr><th>示例</th></tr></thead><tbody>\n<tr><td>{body}</td></tr>\n</tbody></table>"
        );
        check_import(&html, &format!("{html}\n"));
    }
}

#[test]
fn carriage_returns_in_code_and_attributes_become_line_feeds() {
    let fragment = |text: &str| {
        format!(
            "<p><code>{text}</code><img src=\"/img\" alt=\"{text}\" title=\"{text}\" /></p>\n\
             <pre><code>{text}\n</code></pre>\n"
        )
    };
    check_import(&fragment("甲&#13;乙&#13;&#10;丙"), &fragment("甲\n乙\n丙"));
}

#[test]
fn imported_links_require_inline_labels_and_single_line_destinations() {
    check_import(
        "<p><a href=\" \t/doc \">文档</a></p>",
        "<p><a href=\"/doc\">文档</a></p>\n",
    );
    for input in [r#"<a href="/a&#13;b">文</a>"#, r#"<img src="/a&#10;b">"#] {
        assert_eq!(to_markdown(input), Err(Error::Destination), "{input:?}");
    }
    assert_eq!(
        to_markdown(r#"<a href="/doc"><p>文档</p></a>"#),
        Err(Error::Unsupported("a".into()))
    );
}

#[test]
fn quoted_and_tight_list_items_preserve_inline_boundaries() {
    for body in [
        "<code>&lt;kbd&gt;</code><code>&lt;/kbd&gt;</code>",
        "<code>一\n二</code>",
        "甲<br />\n# 乙",
        "<br />\n",
        "<a href=\"/doc\" title=\"&quot;引号&quot;\">原文</a>",
    ] {
        let quote = format!("<blockquote>\n<p>{body}</p>\n</blockquote>\n");
        check_import(&quote, &quote);
        let list = format!("<ul>\n<li>{body}</li>\n<li>乙</li>\n</ul>\n");
        check_import(&list, &list);
    }
}
