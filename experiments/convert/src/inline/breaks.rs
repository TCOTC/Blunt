use super::scoped;
use memchr::{memchr, memchr_iter, memchr2};
use pulldown_cmark::{Event, Options, Parser, Tag};
use std::borrow::Cow;

fn trailing_break(line: &str) -> Option<usize> {
    if !line.as_bytes().get(..3)?.eq_ignore_ascii_case(b"<br") {
        return None;
    }
    let tail = line[3..].trim_start_matches([' ', '\t']);
    let tail = tail.strip_prefix('/').unwrap_or(tail).strip_prefix('>')?;
    let rest = tail.trim_start_matches([' ', '\t']);
    (rest.is_empty() || rest.starts_with(['\r', '\n'])).then_some(line.len() - tail.len())
}

const PROBE_LIMIT: usize = 256;

fn covered_by_first_block(probe: &str, last: usize, options: Options) -> bool {
    let limit = PROBE_LIMIT.min(probe.len() / 2);
    if last >= limit || !probe.starts_with(['<', '`', '~']) {
        return false;
    }
    let Some(lf) = memchr(b'\n', &probe.as_bytes()[last..limit]) else {
        return false;
    };
    let prefix = &probe[..last + lf + 1];
    if memchr2(b'[', b'|', prefix.as_bytes()).is_some() {
        return false;
    }
    matches!(
        Parser::new_ext(prefix, options).into_offset_iter().next(),
        Some((Event::Start(Tag::HtmlBlock | Tag::CodeBlock(_)), span))
            if span.start == 0 && span.end > last
    )
}

pub(crate) fn prepare(source: &str, first: usize, options: Options) -> Cow<'_, str> {
    let bytes = source.as_bytes();
    let mut masked = None;
    let mut last = 0;
    for at in memchr_iter(b'<', &bytes[first..]).map(|i| first + i) {
        if trailing_break(&source[at..]).is_some() {
            last = at;
            masked.get_or_insert_with(|| bytes.to_vec())[at] = b'x';
        }
    }
    let Some(masked) = masked else {
        return Cow::Borrowed(source);
    };
    let probe = String::from_utf8(masked).expect("only ASCII starts changed");
    let probe = if last == 0 {
        probe
            .split_once(['\r', '\n'])
            .map_or(probe.as_str(), |(line, _)| line)
    } else if covered_by_first_block(&probe, last, options) {
        return Cow::Borrowed(source);
    } else {
        &probe
    };
    let mut out = String::new();
    let mut from = 0;
    let mut first_inline = false;
    for (event, range) in Parser::new_ext(probe, options).into_offset_iter() {
        let at = range.start;
        if first_inline
            && matches!(event, Event::Text(_))
            && let Some(width) = trailing_break(&source[at..])
        {
            let preserved = width.saturating_sub("<br\n/>".len());
            out.push_str(&source[from..at + "<br".len() + preserved]);
            out.push_str("\n/>");
            from = at + width;
        }
        first_inline = match event {
            Event::Start(Tag::Paragraph | Tag::Item) | Event::Rule => true,
            Event::Start(Tag::Heading { .. }) => bytes[at] == b'<',
            Event::End(tag) => !scoped(tag),
            _ => false,
        };
    }
    if from == 0 {
        return Cow::Borrowed(source);
    }
    out.push_str(&source[from..]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::{Options, PROBE_LIMIT, covered_by_first_block, prepare};

    fn options() -> Options {
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH
    }

    fn check(source: &str, expected: &str) {
        let first = source.find('<').unwrap();
        assert_eq!(prepare(source, first, options()), expected);
    }

    fn covered(probe: &str) -> bool {
        covered_by_first_block(probe, probe.rfind("xbr>").unwrap(), options())
    }

    #[test]
    fn a_leading_break_survives_setext_and_single_column_separators() {
        check("<BR   />\r---\r尾", "<BR  \n/>\r---\r尾");
        check("<br>\n|---|\n|x|", "<br\n/>\n|---|\n|x|");
        check("a\r<br>\r尾", "a\r<br>\r尾");
        check("- # h\n  <br>\n\n<br>", "- # h\n  <br\n/>\n\n<br\n/>");
    }

    #[test]
    fn the_complete_line_must_fit_both_probe_limits() {
        let line = "<p>\nxbr>\n";
        let half = format!("{line}{}", "a".repeat(line.len()));
        assert!(covered(&half));
        assert!(!covered(&half[..half.len() - 1]));

        let fill = "a".repeat(PROBE_LIMIT - "<p>\nxbr>\r\n".len());
        let head = format!("<p>\n{fill}xbr>\r");
        let tail = "a".repeat(PROBE_LIMIT + 1);
        assert!(covered(&format!("{head}\n{tail}")));
        assert!(!covered(&format!("{head}字\n{tail}")));
    }

    #[test]
    fn first_block_coverage_and_prefix_exclusions() {
        let tail = format!("\n[|{}", "a".repeat(32));
        for (head, accepted, expected) in [
            ("<p\nid=x>\n# h\n", true, "<br>"),
            ("<span id=x>\n", true, "<br>"),
            ("~~~\n", true, "<br>"),
            ("<p>\n[\n", false, "<br>"),
            ("<p>\n|\n", false, "<br>"),
            ("<!-- -->\n", false, "<br\n/>"),
            ("<span\nid=x>\n# h\n", false, "<br\n/>"),
        ] {
            assert_eq!(covered(&format!("{head}xbr>{tail}")), accepted, "{head:?}");
            check(
                &format!("{head}<br>{tail}"),
                &format!("{head}{expected}{tail}"),
            );
        }
    }

    #[test]
    fn a_backtick_after_cr_can_invalidate_the_fence() {
        let tail = format!("\r`\n\n{}", "a".repeat(32));
        assert!(!covered(&format!("```\r\rxbr>{tail}")));
        check(
            &format!("```\r\r<br>{tail}"),
            &format!("```\r\r<br\n/>{tail}"),
        );
    }
}
