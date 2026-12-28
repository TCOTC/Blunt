use super::Writer;
use crate::inline;
use memchr::memchr3;

pub(super) fn paragraphs(mut input: &str) -> Option<String> {
    if !input.starts_with("<p>")
        || !input.trim_ascii_end().ends_with("</p>")
        || memchr3(b'&', b'\r', 0, input.as_bytes()).is_some()
    {
        return None;
    }
    let mut out = Writer::default();
    let mut label = Writer::default();
    while !input.is_empty() {
        input = input.strip_prefix("<p>")?;
        loop {
            let (text, tag) = input.split_at(input.find('<')?);
            out.plain(text);
            if let Some(rest) = tag.strip_prefix("</p>") {
                input = rest.trim_ascii_start();
                out.separate();
                break;
            }
            let mut semantic = None;
            let (name, close, body, href) = if let Some(rest) = tag.strip_prefix("<strong>") {
                ("strong", "</strong>", rest, None)
            } else if let Some(rest) = tag.strip_prefix("<em>") {
                ("em", "</em>", rest, None)
            } else if let Some(rest) = tag.strip_prefix("<del>") {
                ("del", "</del>", rest, None)
            } else if let Some(rest) = tag.strip_prefix("<code>") {
                ("code", "</code>", rest, None)
            } else if let Some(rest) = tag.strip_prefix("<a href=\"") {
                let (url, rest) = rest.split_once('"')?;
                ("a", "</a>", rest.strip_prefix('>')?, Some(url))
            } else {
                let (name, rest) = tag.strip_prefix('<')?.split_once('>')?;
                let element = inline::lookup(name)?;
                semantic = Some(element);
                (element.name, element.close, rest, None)
            };
            let (content, end) = body.split_at(body.find('<')?);
            input = end.strip_prefix(close)?;
            if name == "code" {
                out.inline_code(content).ok()?;
                continue;
            }
            label.text.clear();
            label.space = false;
            label.leading = false;
            label.plain(content);
            if let Some(url) = href {
                out.link(false, &label.text, url, None).ok()?;
            } else if let Some(element) = semantic {
                out.semantic(element, &label.text).ok()?;
            } else {
                out.marked(name, &label).ok()?;
            }
        }
    }
    Some(out.finish())
}

#[cfg(test)]
mod tests {
    use super::paragraphs;
    use crate::{Fragment, to_markdown};

    fn compare(input: &str) {
        let reference = Fragment::parse(input).and_then(|tree| tree.to_markdown());
        assert_eq!(to_markdown(input), reference, "{input:?}");
    }

    #[test]
    fn conservative_recognition() {
        let input = "<p>中文🙂<strong>标题</strong>：<em>文</em> <del>旧</del> <code>fn()</code> <a href=\"/a\">下一页</a></p>\n<p><kbd>X</kbd> H<sub>2</sub>O</p>";
        assert!(paragraphs(input).is_some());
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
        for tail in [
            "<p>未闭合",
            "<p>A&amp;B</p>",
            "<p><code></code></p>",
            "<p><em><b>a</b></em></p>",
            "<p><a href=\"javascript:void\">X</a></p>",
            "<p><unknown></unknown></p>",
        ] {
            let full = format!("{}{tail}", input.repeat(64));
            assert!(paragraphs(&full).is_none());
            compare(&full);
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
            assert!(paragraphs(&text).is_some());
            compare(&text);
        }
    }
}
