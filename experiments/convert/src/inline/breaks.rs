use super::scoped;
use memchr::memchr_iter;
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

pub(crate) fn prepare(source: &str, first: usize, options: Options) -> Cow<'_, str> {
    let bytes = source.as_bytes();
    let mut masked = None;
    for at in memchr_iter(b'<', &bytes[first..]).map(|i| first + i) {
        if trailing_break(&source[at..]).is_some() {
            masked.get_or_insert_with(|| bytes.to_vec())[at] = b'x';
        }
    }
    let Some(masked) = masked else {
        return Cow::Borrowed(source);
    };
    let probe = String::from_utf8(masked).expect("only ASCII starts changed");
    let mut out = String::new();
    let mut from = 0;
    let mut first_inline = false;
    for (event, range) in Parser::new_ext(&probe, options).into_offset_iter() {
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
