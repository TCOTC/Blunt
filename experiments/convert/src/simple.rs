use super::{Output, allowed};
use pulldown_cmark_escape::{FmtWriter, escape_href, escape_html, escape_html_body_text};
use std::fmt::{self, Write};

#[cfg(test)]
mod tests;

const TEXT: [bool; 256] = boundaries(b"*_~&>!");
const DESTINATION: [bool; 256] = boundaries(b" ()");

const fn boundaries(extra: &[u8]) -> [bool; 256] {
    let mut table = [false; 256];
    let mut i = 0;
    while i < 128 {
        table[i] = matches!(i as u8, 0..=31 | b'[' | b']' | b'\\' | b'`' | b'|' | b'<');
        i += 1;
    }
    i = 0;
    while i < extra.len() {
        table[extra[i] as usize] = true;
        i += 1;
    }
    table
}

fn split<'a>(text: &'a str, boundaries: &[bool; 256]) -> (&'a str, &'a str) {
    let end = text
        .bytes()
        .position(|b| boundaries[b as usize])
        .unwrap_or(text.len());
    text.split_at(end)
}

fn text_len(bytes: &[u8]) -> usize {
    const GROUP: usize = 4;
    let stop = |&b: &u8| TEXT[b as usize];
    let mut rest = bytes;
    if let Some((head, tail)) = bytes.split_first_chunk::<{ 2 * GROUP }>() {
        if let Some(end) = head.iter().position(stop) {
            return end;
        }
        rest = tail;
        while let Some((group, tail)) = rest.split_first_chunk::<GROUP>() {
            if group.iter().fold(false, |hit, &b| hit | TEXT[b as usize]) {
                break;
            }
            rest = tail;
        }
    }
    let end = rest.iter().position(stop).unwrap_or(rest.len());
    bytes.len() - rest.len() + end
}

fn split_text(text: &str) -> (&str, &str) {
    text.split_at(text_len(text.as_bytes()))
}

fn link<'a>(out: &mut Output, text: &'a str, image: bool) -> Result<&'a str, fmt::Error> {
    let (label, rest) = split(text, &TEXT);
    let destination = rest.strip_prefix("](").ok_or(fmt::Error)?;
    let (url, rest) = split(destination, &DESTINATION);
    let rest = rest.strip_prefix(')').ok_or(fmt::Error)?;
    if (url.contains('&') && url.contains(';')) || !allowed(url) {
        return Err(fmt::Error);
    }

    out.write_str(if image { "<img src=\"" } else { "<a href=\"" })?;
    escape_href(FmtWriter(&mut *out), url)?;
    if image {
        out.write_str("\" alt=\"")?;
        escape_html(FmtWriter(&mut *out), label)?;
        out.write_str("\" />")?;
    } else {
        out.write_str("\">")?;
        out.write_str(label)?;
        out.write_str("</a>")?;
    }
    Ok(rest)
}

fn multi_code(text: &str) -> Option<(&str, &str)> {
    let body = text.trim_start_matches('`');
    let width = text.len() - body.len();
    let mut rest = body;
    loop {
        let at = memchr::memchr2(b'`', b'|', rest.as_bytes())?;
        let run = &rest[at..];
        if run.starts_with('|') {
            return None;
        }
        rest = run.trim_start_matches('`');
        if run.len() - rest.len() == width {
            return Some((&body[..body.len() - run.len()], rest));
        }
    }
}

fn code<'a>(out: &mut Output, text: &'a str) -> Result<&'a str, fmt::Error> {
    let (body, rest) = match text[1..].split_once('`').ok_or(fmt::Error)? {
        ("", _) => multi_code(text).ok_or(fmt::Error)?,
        pair => pair,
    };
    if body.is_empty()
        || rest.starts_with('`')
        || body.starts_with(' ')
        || body.ends_with(' ')
        || body.contains(['\\', '\r', '\0', '<'])
    {
        return Err(fmt::Error);
    }
    out.write_str("<code>")?;
    escape_html_body_text(FmtWriter(&mut *out), body)?;
    out.write_str("</code>")?;
    Ok(rest)
}

fn word_edge(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}')
}

fn emphasis<'a>(out: &mut Output, text: &'a str) -> Result<&'a str, fmt::Error> {
    let (mark, open, close) = if text.starts_with("**") {
        ("**", "<strong>", "</strong>")
    } else {
        ("*", "<em>", "</em>")
    };
    let (body, rest) = split(&text[mark.len()..], &TEXT);
    let rest = rest.strip_prefix(mark).ok_or(fmt::Error)?;
    if rest.starts_with('*') || !body.starts_with(word_edge) || !body.ends_with(word_edge) {
        return Err(fmt::Error);
    }
    out.write_str(open)?;
    out.write_str(body)?;
    out.write_str(close)?;
    Ok(rest)
}

fn element(text: &str) -> Option<(&str, &str)> {
    let (tag, inner) = crate::inline::strip_opening(text)?;
    let (_, tail) = split(inner, &TEXT);
    let rest = tail.strip_prefix(tag.close)?;
    Some(text.split_at(text.len() - rest.len()))
}

fn inline(out: &mut Output, mut text: &str) -> fmt::Result {
    while !text.is_empty() {
        let (literal, rest) = split_text(text);
        out.write_str(literal)?;
        text = match rest.as_bytes() {
            [] => break,
            [b'<', ..] => {
                let (tag, tail) = element(rest).ok_or(fmt::Error)?;
                out.write_str(tag)?;
                tail
            }
            [b'[', ..] => link(out, &rest[1..], false)?,
            [b'!', b'[', ..] => link(out, &rest[2..], true)?,
            [b'!', ..] => {
                out.write_str("!")?;
                &rest[1..]
            }
            [b'`', ..] => code(out, rest)?,
            [b'*', ..] => emphasis(out, rest)?,
            _ => return Err(fmt::Error),
        };
    }
    Ok(())
}

fn paragraph_line(out: &mut Output, text: &str, prefix: &str) -> fmt::Result {
    if text.is_empty()
        || text.starts_with([' ', '#', '>', '+', '-', '=', '\u{feff}'])
        || text.starts_with("```")
        || text.ends_with(' ')
        || text.as_bytes()[0].is_ascii_digit()
            && text
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .starts_with(['.', ')'])
    {
        return Err(fmt::Error);
    }
    out.write_str(prefix)?;
    inline(out, text)
}

fn heading(out: &mut Output, text: &str) -> fmt::Result {
    let tail = text.trim_start_matches('#');
    let (open, close) = match text.len() - tail.len() {
        1 => ("<h1>", "</h1>\n"),
        2 => ("<h2>", "</h2>\n"),
        3 => ("<h3>", "</h3>\n"),
        4 => ("<h4>", "</h4>\n"),
        5 => ("<h5>", "</h5>\n"),
        6 => ("<h6>", "</h6>\n"),
        _ => return Err(fmt::Error),
    };
    let body = tail.strip_prefix(' ').ok_or(fmt::Error)?;
    if body.is_empty() || body.starts_with(' ') || body.ends_with([' ', '#']) {
        return Err(fmt::Error);
    }
    out.write_str(open)?;
    inline(out, body)?;
    out.write_str(close)
}

pub(super) fn blocks(out: &mut Output, source: &str, first: Option<usize>) -> fmt::Result {
    if let Some(at) = first {
        element(&source[at..]).ok_or(fmt::Error)?;
    }
    let mut paragraph = false;
    let mut after_list = false;
    let mut lines = source.lines();
    while let Some(text) = lines.next() {
        if text.is_empty() || text.starts_with('#') {
            if paragraph {
                out.write_str("</p>\n")?;
                paragraph = false;
            }
            if !text.is_empty() {
                heading(out, text)?;
                after_list = false;
            }
        } else if text.starts_with("- ") {
            if paragraph || after_list {
                return Err(fmt::Error);
            }
            out.write_str("<ul>\n")?;
            for row in std::iter::once(text).chain(lines.by_ref().take_while(|s| !s.is_empty())) {
                let item = row.strip_prefix("- ").ok_or(fmt::Error)?;
                paragraph_line(out, item, "<li>")?;
                out.write_str("</li>\n")?;
            }
            out.write_str("</ul>\n")?;
            after_list = true;
        } else {
            after_list = false;
            paragraph_line(out, text, if paragraph { "\n" } else { "<p>" })?;
            paragraph = true;
        }
    }
    if paragraph {
        out.write_str("</p>\n")?;
    }
    Ok(())
}
