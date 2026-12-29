use super::{Table, Writer, is_heading, ordered_number};
use crate::inline;
use memchr::memchr2;
use std::borrow::Cow;

pub(super) fn blocks(input: &str) -> Option<String> {
    let input = input.trim_ascii();
    if !matches!(
        input.as_bytes(),
        [b'<', b'p' | b'h' | b'u' | b'o' | b'b' | b't', ..]
    ) || !input.ends_with('>')
        || memchr2(b'\r', 0, input.as_bytes()).is_some()
    {
        return None;
    }
    let mut out = Writer::default();
    let mut labels: [Writer; 3] = Default::default();
    Input { rest: input }.sequence(&mut out, &mut labels, false)?;
    Some(out.finish())
}

fn reset(out: &mut Writer) {
    out.text.clear();
    *out = Writer {
        text: std::mem::take(&mut out.text),
        ..Writer::default()
    };
}

const LIST_DEPTH: usize = 4;

struct Input<'a> {
    rest: &'a str,
}

impl<'a> Input<'a> {
    fn expect(&mut self, prefix: &str) -> Option<()> {
        self.rest = self.rest.strip_prefix(prefix)?;
        Some(())
    }

    fn take(&mut self, prefix: &str) -> bool {
        self.expect(prefix).is_some()
    }

    fn read_until(&mut self, end: u8, mut emit: impl FnMut(&'a str)) -> Option<()> {
        loop {
            let at = memchr2(end, b'&', self.rest.as_bytes())?;
            let (head, tail) = self.rest.split_at(at);
            if !head.is_empty() {
                emit(head);
            }
            if tail.as_bytes()[0] == end {
                self.rest = &tail[1..];
                return Some(());
            }
            let (entity, rest) = tail.split_once(';')?;
            emit(match entity {
                "&amp" => "&",
                "&lt" => "<",
                "&gt" => ">",
                "&quot" => "\"",
                "&#x27" => "'",
                _ => return None,
            });
            self.rest = rest;
        }
    }

    fn value(&mut self, end: u8) -> Option<Cow<'a, str>> {
        let mut value: Cow<'a, str> = Cow::Borrowed("");
        self.read_until(end, |chunk| value += chunk)?;
        Some(value)
    }

    fn inline(
        &mut self,
        out: &mut Writer,
        parent: &str,
        labels: &mut [Writer],
        linked: bool,
    ) -> Option<()> {
        self.inline_prefix(out, parent, labels, linked)?;
        self.expect("/")?;
        self.expect(parent)?;
        self.expect(">")
    }

    fn inline_prefix(
        &mut self,
        out: &mut Writer,
        parent: &str,
        labels: &mut [Writer],
        linked: bool,
    ) -> Option<()> {
        loop {
            self.read_until(b'<', |part| out.plain(part))?;
            if self.rest.starts_with('/') {
                return Some(());
            }
            if self.take("br />") {
                out.line_break(matches!(parent, "p" | "li"), self.rest.split_once('<')?.0);
                continue;
            }
            if self.take("code>") {
                let text = self.value(b'<')?;
                if text.is_empty() || !self.take("/code>") {
                    return None;
                }
                out.inline_code(&text);
                continue;
            }
            let (label, deeper) = labels.split_first_mut()?;
            reset(label);
            let image = self.take("img src=\"");
            if image || !linked && self.take("a href=\"") {
                let url = self.value(b'"')?;
                if image {
                    self.expect(" alt=\"")?;
                    label.image_label(&self.value(b'"')?, out.in_table);
                    self.expect(" />")?;
                } else {
                    self.expect(">")?;
                    label.in_table = out.in_table;
                    self.inline(label, "a", deeper, true)?;
                }
                out.link(image, label, &url, None).ok()?;
            } else {
                let (name, rest) = self.rest.split_once('>')?;
                let Some(tag) = inline::lookup(name) else {
                    return Some(());
                };
                self.rest = rest;
                label.start_style(out, tag);
                self.inline(label, tag.name, deeper, linked)?;
                out.style(tag.name, tag, label).ok()?;
            }
        }
    }

    fn take_block(&mut self, open: &str) -> bool {
        self.rest = self.rest.trim_ascii_start();
        self.take(open)
    }

    fn pre(&mut self, out: &mut Writer) -> Option<()> {
        let class = if self.take("<code>") {
            Cow::Borrowed("")
        } else {
            self.expect("<code class=\"")?;
            let class = self.value(b'"')?;
            self.expect(">")?;
            class
        };
        let content = self.value(b'<')?;
        self.expect("/code></pre>")?;
        out.code_block(&content, &class);
        Some(())
    }

    fn list(
        &mut self,
        out: &mut Writer,
        labels: &mut [Writer],
        item: &mut Writer,
        tag: &str,
        remaining: usize,
    ) -> Option<()> {
        let remaining = remaining.checked_sub(1)?;
        let number = match tag {
            "ul" => None,
            "ol" => Some(1),
            _ => {
                let start = tag.strip_prefix("ol start=\"")?.strip_suffix('"')?;
                if start.contains(['"', '&']) {
                    return None;
                }
                Some(ordered_number(start).ok()?)
            }
        };
        let must_interrupt = out.tight && !out.text.is_empty();
        if must_interrupt && number.is_some_and(|n| n != 1) {
            return None;
        }
        let mut list = out.begin_list(number);
        let mut nested = Writer::default();
        let mut loose = None;
        while self.take_block("<li>") {
            reset(item);
            let first_item = loose.is_none();
            let content = self.rest.trim_ascii_start();
            let wrapped = content.starts_with("<p>");
            if *loose.get_or_insert(wrapped) != wrapped {
                return None;
            }
            if wrapped {
                self.rest = content.strip_prefix('<')?;
            } else {
                item.tight = true;
                self.inline_prefix(item, "li", labels, false)?;
            }
            while !self.take("/li>") {
                if wrapped && self.take("p>") {
                    self.inline(item, "p", labels, false)?;
                    if first_item && item.text.is_empty() {
                        return None;
                    }
                    item.separate();
                } else if self.take("pre>") {
                    self.pre(item)?;
                } else {
                    let (child, rest) = self.rest.split_once('>')?;
                    self.rest = rest;
                    self.list(item, labels, &mut nested, child, remaining)?;
                    self.rest = self.rest.trim_ascii_start().strip_prefix("</li>")?;
                    break;
                }
                self.rest = self.rest.trim_ascii_start().strip_prefix('<')?;
            }
            if must_interrupt && first_item && item.text.is_empty() {
                return None;
            }
            out.list_item(&mut list, wrapped, &item.text);
        }
        self.expect(if number.is_some() { "</ol>" } else { "</ul>" })?;
        out.end_list(list);
        Some(())
    }

    fn table(&mut self, out: &mut Writer, labels: &mut [Writer], cell: &mut Writer) -> Option<()> {
        self.expect("<thead><tr>")?;
        out.separate();
        let mut table = Table::default();
        loop {
            let header = table.columns == 0;
            while self.take(if header { "<th" } else { "<td" }) {
                let direction = if self.take(">") {
                    ""
                } else {
                    let style = self.rest.strip_prefix(" style=\"text-align: ")?;
                    let (align, rest) = style.split_once("\">")?;
                    if !matches!(align, "left" | "center" | "right") {
                        return None;
                    }
                    self.rest = rest;
                    align
                };
                reset(cell);
                cell.in_table = true;
                self.inline(cell, table.tag(), labels, false)?;
                table.cell(&mut out.text, &cell.text).ok()?;
                if header {
                    table.align(direction);
                }
            }
            self.expect("</tr>")?;
            table.end_row(&mut out.text).ok()?;
            if header {
                self.expect("</thead><tbody>")?;
            }
            if !self.take_block("<tr>") {
                break;
            }
        }
        self.expect("</tbody></table>")?;
        out.separate();
        Some(())
    }

    fn sequence(&mut self, out: &mut Writer, labels: &mut [Writer], quote: bool) -> Option<()> {
        let mut block = Writer::default();
        loop {
            self.rest = self.rest.trim_ascii_start();
            if !quote && self.rest.is_empty() {
                return Some(());
            }
            let (name, rest) = self.rest.strip_prefix('<')?.split_once('>')?;
            self.rest = rest;
            match name {
                "/blockquote" if quote => return Some(()),
                "p" => {
                    self.inline(out, "p", labels, false)?;
                    out.separate();
                }
                "hr /" => out.rule(),
                "table" => self.table(out, labels, &mut block)?,
                name if is_heading(name) => {
                    reset(&mut block);
                    self.inline(&mut block, name, labels, false)?;
                    out.heading(name, &block.text);
                }
                "pre" => self.pre(out)?,
                "blockquote" if !quote => {
                    reset(&mut block);
                    self.sequence(&mut block, labels, true)?;
                    out.quote(&block.text);
                }
                tag => self.list(out, labels, &mut block, tag, LIST_DEPTH)?,
            }
        }
    }
}

#[cfg(test)]
mod coverage;

#[cfg(test)]
mod tests {
    use super::blocks;
    use crate::{Fragment, to_markdown};

    fn compare(input: &str) {
        let reference = Fragment::parse(input).and_then(|tree| tree.to_markdown());
        assert_eq!(to_markdown(input), reference, "{input:?}");
    }

    #[test]
    fn fallback_keeps_neighboring_list_code_unchanged() {
        let unit = concat!(
            "<ol start=\"9\">\n<li><p>运行命令</p>\n",
            "<pre><code class=\"language-rust\">a &lt; b &amp;&amp; x\n</code></pre>\n",
            "<ul><li>检查输出</li></ul>\n</li>\n<li><p>完成</p></li>\n</ol>\n"
        );
        let variant = unit.replace("</code>", "</CODE>");
        let body = unit.repeat(2);
        let expected = blocks(&body).unwrap();
        compare(&body);
        for mixed in [format!("{unit}{variant}"), format!("{variant}{unit}")] {
            assert!(blocks(&mixed).is_none());
            assert_eq!(to_markdown(&mixed).unwrap(), expected);
        }
    }

    #[test]
    fn list_items_share_preformatted_code() {
        let code = "<pre><code class=\"language-a&amp;b\">\n&lt;x&gt;&amp;\n</code></pre>";
        let child = "<ul><li>子</li></ul>";
        for list in [
            format!("<ul><li>前\n{code}</li><li><pre><code></code></pre></li></ul>"),
            format!(
                "<ol start=\"9\"><li><p>前</p>{code}<p>后</p></li><li><p>乙</p>{code}{child}</li></ol>"
            ),
            format!("<blockquote><ul><li>{code}{code}{child}</li></ul></blockquote>"),
        ] {
            let expected = Fragment::parse(&list).unwrap().to_markdown().unwrap();
            assert_eq!(blocks(&list), Some(expected), "{list}");
        }
        for body in [
            format!("前{code}后"),
            format!("{child}{code}"),
            format!("{code}<p>后</p>"),
            "<pre><code>a<br />b</code></pre>".into(),
            "<pre><code>甲&nbsp;乙</code></pre>".into(),
            "<pre><code>甲</pre>".into(),
        ] {
            let input = format!("<ul><li>先</li><li>{body}</li></ul>");
            assert!(blocks(&input).is_none(), "{body}");
            compare(&input);
        }
    }

    #[test]
    fn canonical_tables_share_cell_and_row_rules() {
        let table = concat!(
            "<table><thead><tr><th>甲</th><th style=\"text-align: right\">乙</th></tr></thead><tbody>\n",
            "<tr><td><a href=\"/doc\"><code>x\\|y</code></a></td>",
            "<td style=\"text-align: right\"><em><img src=\"/x\" alt=\"a|b\" /></em></td></tr>\n",
            "<tr><td>\\|<br />甲&amp;乙</td><td></td></tr>\n</tbody></table>\n"
        );
        let empty = "<table><thead><tr><th></th></tr></thead><tbody>\n</tbody></table>";
        let wrapped = format!("<p>前</p><blockquote>{table}</blockquote>{empty}<h2>末</h2>");
        for input in [table, empty, &wrapped] {
            let expected = Fragment::parse(input).unwrap().to_markdown().unwrap();
            assert_eq!(blocks(input), Some(expected), "{input}");
        }
        for body in [
            "外部文本<tr><td>甲</td></tr>",
            "<tr><td>甲<td>乙</tr>",
            "<tr><td colspan=\"2\">合并</td></tr>",
            "<tr><td>甲</td><td>乙</td></tr>",
            "<tr><td><p>甲</p></td></tr>",
            "<tr><td><a href=\"Stream::map\">甲</a></td></tr>",
        ] {
            let input = format!(
                "{table}<table><thead><tr><th>甲</th></tr></thead><tbody>{body}</tbody></table>"
            );
            assert!(blocks(&input).is_none(), "{body}");
            compare(&input);
        }
    }

    #[test]
    fn conservative_recognition() {
        let paragraph = "<p>中文🙂<strong>标题</strong>：<em>文</em> <del>旧</del> <code>fn()</code> <a href=\"/a\">下一页</a></p>\n<p><kbd>X</kbd> H<sub>2</sub>O</p>";
        let document = "<h3>标题</h3><ol><li><a href=\"x&amp;y\"><strong>乙</strong></a></li></ol><blockquote><p>甲<br />&amp;</p></blockquote><pre><code>code</code></pre>";
        for input in [paragraph, document] {
            assert!(blocks(input).is_some());
            compare(input);
            for (at, c) in input.char_indices() {
                for replacement in ["", "\r", "\0", "&amp;", " ", "<", ">", "\"", "。"] {
                    compare(&format!(
                        "{}{}{}",
                        &input[..at],
                        replacement,
                        &input[at + c.len_utf8()..]
                    ));
                }
            }
        }
        let prefix = paragraph.repeat(64);
        let depth = "<em>".repeat(100);
        for tail in [
            "<p>未闭合",
            "<p>A&nbsp;B</p>",
            "<p><code></code></p>",
            "<p><em><b>a</b></em></p>",
            "<p><a href=\"javascript:void\">X</a></p>",
            "<p><unknown></unknown></p>",
            "<ul><li><p>one</p></li><li>two</li></ul>",
            "<ul><li>a<ul><li>b</li></ul>after</li></ul>",
            "<blockquote><blockquote><p>x</p></blockquote></blockquote>",
            "<p><a href=\"x\"><em><a href=\"y\">nested</a></em></a></p>",
            "<p>甲<br />&#32;<em>乙</em></p>",
            &format!("<p><a href=\"Stream::map\">x</a></p>{depth}"),
        ] {
            let full = format!("{prefix}{tail}");
            assert!(blocks(&full).is_none(), "{tail:?}");
            compare(&full);
        }
    }

    #[test]
    fn supported_blocks_match_the_tree() {
        for input in [
            "\t<h1># 甲 ###</h1>\n<h6></h6><hr /><p>正文</p>\x0C",
            "<h2><em> A. </em> 中文 <kbd><strong>Ctrl</strong></kbd></h2>",
            "<p>甲 <strong>、<em>乙</em>丙</strong>丁<del> 旧 </del>。</p>",
            "<p>A&amp;B &amp;lt; &lt;b&gt; &quot; &#x27; <code>&lt;z&gt;</code></p>",
            "<p><a href=\"https://[::1]/?a&amp;b\"><img src=\"//[::2]\" alt=\"A &quot;[x]&quot;\" /></a></p>",
            "<p>甲<br />\n乙<br />\n<em>丙<br />丁</em><br />&amp;<br /></p>",
            "<ul><li> \t 甲<br />乙 </li><li> # +a</li><li> </li></ul>",
            "<ol start=\" +009 \"><li><p>first</p><p>later</p></li><li><p>next</p></li></ol>",
            "<ol></ol> <ol><li>one</li></ol><p> </p><ol><li>two</li></ol>",
            "<blockquote>\n<p>甲</p>\n<ul><li><strong>乙</strong></li></ul>\n</blockquote>",
            "<pre><code class=\"language-a&amp;b\">\n```\n&lt;a&gt;\n</code></pre>",
        ] {
            let expected = Fragment::parse(input).unwrap().to_markdown().unwrap();
            assert_eq!(
                blocks(input).as_deref(),
                Some(expected.as_str()),
                "{input:?}"
            );
        }
    }

    #[test]
    fn mixed_boundaries() {
        let tokens = [
            "中文",
            "。",
            "🙂",
            "\n",
            "\t",
            "\x0C",
            " ",
            "x",
            "*",
            "!",
            "1.",
            "#",
            "\\",
            "[",
            "]",
            "a|b",
            "<strong>甲！</strong>",
            "<em> 乙 </em>",
            "<a href=\"/c\">标题</a>",
            "<code> ` </code>",
            "<del>ab</del>",
        ];
        let mut seed = 17u32;
        for _ in 0..4096 {
            let mut text = String::from("<p>");
            for _ in 0..24 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                text.push_str(tokens[seed as usize % tokens.len()]);
            }
            text.push_str("</p>");
            assert!(blocks(&text).is_some());
            compare(&text);
        }
    }

    #[test]
    fn canonical_list_suffixes() {
        for (source, expected) in [
            (
                "<ul><li>A\n<ul><li>B</li><li>C</li></ul>\n</li><li>D</li></ul>",
                "- A\n  - B\n  - C\n- D\n",
            ),
            (
                "<ol start=\"9\"><li>A<ul><li>B</li></ul></li><li>C<ul><li>D</li></ul></li></ol>",
                "9. A\n   - B\n10. C\n    - D\n",
            ),
            (
                "<ul><li><p>A</p><ol start=\"3\"><li>B</li></ol></li><li><p>C</p></li></ul>",
                "- A\n\n  3. B\n\n- C\n",
            ),
            (
                "<ul><li>A<ul><li><p>B</p><p>C</p></li><li><p>D</p></li></ul></li></ul>",
                "- A\n  - B\n\n    C\n\n  - D\n",
            ),
        ] {
            assert_eq!(blocks(source).as_deref(), Some(expected), "{source:?}");
            assert_eq!(
                Fragment::parse(source).unwrap().to_markdown().unwrap(),
                expected
            );
        }
        let deep = format!("{}末{}", "<ul><li>A".repeat(4), "</li></ul>".repeat(4));
        assert_eq!(
            blocks(&deep).unwrap(),
            Fragment::parse(&deep).unwrap().to_markdown().unwrap()
        );
    }

    #[test]
    fn uncertain_lists_fall_back() {
        let table =
            "<table><thead><tr><th>H</th></tr></thead><tbody><tr><td>V</td></tr></tbody></table>";
        for child in [
            "<ol start=\"2\"><li>x</li></ol>",
            "<ul><li></li><li>x</li></ul>",
            "<ul><li>  </li><li>x</li></ul>",
            "<ul><li>x</li></ul>body",
            "<ul><li>x</li></ul><ul><li>y</li></ul>",
            "<ul><li><p>x</p></li><li>y</li></ul>",
            "<ul><li>x</li></ul><blockquote>y</blockquote>",
            "<blockquote>y</blockquote>",
            "<ol start=\"1000000000\"><li>x</li></ol>",
            "<ul><li>x</li></ol>",
            table,
        ] {
            let source = format!("<ul><li>A{child}</li><li>尾</li></ul>");
            assert!(blocks(&source).is_none(), "{source:?}");
            let tree = Fragment::parse(&source).and_then(|tree| tree.to_markdown());
            assert_eq!(to_markdown(&source), tree, "{source:?}");
        }
        let deep = format!("{}末{}", "<ul><li>A".repeat(5), "</li></ul>".repeat(5));
        assert!(blocks(&deep).is_none());
    }
}
