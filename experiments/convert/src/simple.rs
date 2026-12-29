use super::{Checkpoint, Error, Output, ReferenceBudget, allowed, render_document};
use pulldown_cmark_escape::{FmtWriter, escape_href, escape_html, escape_html_body_text};
use std::fmt::{self, Write};

mod references;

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

    if image {
        out.write_str("<img src=\"")?;
        escape_href(FmtWriter(&mut *out), url)?;
        out.write_str("\" alt=\"")?;
        escape_html(FmtWriter(&mut *out), label)?;
        out.write_str("\" />")?;
    } else {
        anchor(out, url, |out| out.write_str(label))?;
    }
    Ok(rest)
}

fn anchor(
    out: &mut Output,
    url: &str,
    label: impl FnOnce(&mut Output) -> fmt::Result,
) -> fmt::Result {
    out.write_str("<a href=\"")?;
    escape_href(FmtWriter(&mut *out), url)?;
    out.write_str("\">")?;
    label(out)?;
    out.write_str("</a>")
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

fn inline(out: &mut Output, text: &str) -> fmt::Result {
    inline_with(out, text, link)
}

fn inline_with<'a>(
    out: &mut Output,
    mut text: &'a str,
    mut link: impl FnMut(&mut Output, &'a str, bool) -> Result<&'a str, fmt::Error>,
) -> fmt::Result {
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

#[derive(PartialEq, Eq)]
enum Line {
    Blank,
    Heading,
    Item,
    Quote,
    Fence,
    Text,
}

fn classify(text: &str) -> Result<Line, fmt::Error> {
    let Some(&start) = text.as_bytes().first() else {
        return Ok(Line::Blank);
    };
    match start {
        b'#' => Ok(Line::Heading),
        b'-' | b'+' | b'*' if text.as_bytes().get(1) == Some(&b' ') => Ok(Line::Item),
        b'>' if text.starts_with("> ") => Ok(Line::Quote),
        b'`' if text.starts_with("```") => Ok(Line::Fence),
        b'~' if text.starts_with("~~~") => Ok(Line::Fence),
        b' ' | b'=' | b'+' | b'>' | b'-' => Err(fmt::Error),
        0xef if text.starts_with('\u{feff}') => Err(fmt::Error),
        b'0'..=b'9'
            if text
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .starts_with(['.', ')']) =>
        {
            Err(fmt::Error)
        }
        _ if text.ends_with(' ') => Err(fmt::Error),
        _ => Ok(Line::Text),
    }
}

fn paragraph_line(out: &mut Output, text: &str, prefix: &str) -> fmt::Result {
    if classify(text)? != Line::Text {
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

struct Lines<'a>(&'a str);

impl<'a> Iterator for Lines<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() {
            return None;
        }
        let Some((line, rest)) = self.0.split_once('\n') else {
            return Some(std::mem::take(&mut self.0));
        };
        self.0 = rest;
        Some(line.strip_suffix('\r').unwrap_or(line))
    }
}

impl<'a> Lines<'a> {
    fn content(&mut self) -> Option<&'a str> {
        let start = self.0;
        match self.next() {
            Some("") => {
                self.0 = start;
                None
            }
            row => row,
        }
    }

    fn skip_gap_before(&mut self, prefix: &str) -> bool {
        let mut tail = self.0;
        while let Some(next) = tail
            .strip_prefix('\n')
            .or_else(|| tail.strip_prefix("\r\n"))
        {
            tail = next;
        }
        if tail.len() == self.0.len() || !tail.starts_with(prefix) {
            return false;
        }
        self.0 = tail;
        true
    }
}

fn close_paragraph(out: &mut Output, paragraph: &mut bool) -> fmt::Result {
    if std::mem::take(paragraph) {
        out.write_str("</p>\n")?;
    }
    Ok(())
}

fn quote(out: &mut Output, first: &str, lines: &mut Lines<'_>) -> fmt::Result {
    paragraph_line(out, first, "<blockquote>\n<p>")?;
    let mut paragraph = true;
    while let Some(row) = lines.content() {
        if matches!(row, ">" | "> ") {
            close_paragraph(out, &mut paragraph)?;
        } else {
            let text = row.strip_prefix("> ").ok_or(fmt::Error)?;
            paragraph_line(out, text, if paragraph { "\n" } else { "<p>" })?;
            paragraph = true;
        }
    }
    close_paragraph(out, &mut paragraph)?;
    out.write_str("</blockquote>\n")
}

fn fenced(out: &mut Output, first: &str, lines: &mut Lines<'_>) -> fmt::Result {
    let marker = char::from(first.as_bytes()[0]);
    let tail = first.trim_start_matches(marker);
    let fence = &first[..first.len() - tail.len()];
    let language = tail.trim_matches(' ');
    if language.is_empty() {
        out.write_str("<pre><code>")?;
    } else {
        if !language
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+' | b'.' | b'#'))
        {
            return Err(fmt::Error);
        }
        out.write_str("<pre><code class=\"language-")?;
        out.write_str(language)?;
        out.write_str("\">")?;
    }
    for row in lines {
        if row.contains(['\r', '\0']) {
            return Err(fmt::Error);
        }
        let text = row.trim_start_matches(' ');
        if row.len() - text.len() <= 3
            && let Some(rest) = text.strip_prefix(fence)
            && rest.trim_start_matches(marker).bytes().all(|b| b == b' ')
        {
            return out.write_str("</code></pre>\n");
        }
        escape_html_body_text(FmtWriter(&mut *out), row)?;
        out.write_str("\n")?;
    }
    Err(fmt::Error)
}

fn list(out: &mut Output, first: &str, lines: &mut Lines<'_>) -> fmt::Result {
    let text = first[2..].trim_start_matches(' ');
    let prefix = &first[..first.len() - text.len()];
    if prefix.len() > 5 {
        return Err(fmt::Error);
    }
    let marker = first.as_bytes()[0];
    let extra = &prefix[2..];
    if !lines.skip_gap_before(prefix) {
        let start = lines.0;
        let point = out.checkpoint();
        paragraph_line(out, text, "<ul>\n<li>")?;
        list_rows::<false>(out, lines, marker, extra)?;
        if lines.0.len() == start.len() || !lines.skip_gap_before(prefix) {
            return out.write_str("</li>\n</ul>\n");
        }
        out.rewind(point);
        lines.0 = start;
    }
    paragraph_line(out, text, "<ul>\n<li>\n<p>")?;
    loop {
        list_rows::<true>(out, lines, marker, extra)?;
        if !lines.skip_gap_before(prefix) {
            break;
        }
    }
    out.write_str("</p>\n</li>\n</ul>\n")
}

fn list_rows<const LOOSE: bool>(
    out: &mut Output,
    lines: &mut Lines<'_>,
    marker: u8,
    extra: &str,
) -> fmt::Result {
    while let Some(row) = lines.content() {
        let [start, b' ', ..] = row.as_bytes() else {
            return Err(fmt::Error);
        };
        let mut text = &row[2..];
        if !extra.is_empty() {
            text = text.strip_prefix(extra).ok_or(fmt::Error)?;
        }
        if *start == marker {
            paragraph_line(
                out,
                text,
                if LOOSE {
                    "</p>\n</li>\n<li>\n<p>"
                } else {
                    "</li>\n<li>"
                },
            )?;
        } else if *start == b' ' {
            paragraph_line(out, text, "\n")?;
        } else {
            return Err(fmt::Error);
        }
    }
    Ok(())
}

#[derive(Debug)]
pub(super) struct Fallback<'a> {
    source: &'a str,
    first: Option<usize>,
    point: Checkpoint,
}

impl Fallback<'_> {
    pub(super) fn render(self, out: &mut Output) -> Result<(), Error> {
        out.rewind(self.point);
        render_document(out, self.source, self.first)
    }
}

pub(super) fn blocks<'a>(
    out: &mut Output,
    source: &'a str,
    first: Option<usize>,
) -> Result<(), Fallback<'a>> {
    let mut fallback = Fallback {
        source,
        first,
        point: out.checkpoint(),
    };
    let mut saved = None;
    if write_blocks(out, source, first, &mut saved).is_ok() {
        return Ok(());
    }
    if let Some((tail, point)) = saved
        && point.bytes > fallback.point.bytes
    {
        let cut = source.len() - tail.len();
        let valid = if first.is_some_and(|pos| pos < cut) {
            memchr::memchr2(b'<', b'[', tail.as_bytes()).is_none()
        } else {
            let same = first.is_none()
                && ReferenceBudget::new(source.len()).0 == ReferenceBudget::new(tail.len()).0;
            same || tail
                .split_once('[')
                .is_none_or(|(_, rest)| !rest.contains("]:"))
        };
        if valid {
            fallback.source = tail;
            fallback.first = first.and_then(|pos| pos.checked_sub(cut));
            fallback.point = point;
        }
    }
    if fallback.first.is_none() && references::write(out, &fallback).is_ok() {
        return Ok(());
    }
    Err(fallback)
}

fn write_blocks<'a>(
    out: &mut Output,
    source: &'a str,
    first: Option<usize>,
    saved: &mut Option<(&'a str, Checkpoint)>,
) -> fmt::Result {
    if let Some(at) = first {
        element(&source[at..]).ok_or(fmt::Error)?;
    }
    let mut paragraph = false;
    let mut after_list = false;
    let mut lines = Lines(source);
    loop {
        let rest = lines.0;
        let Some(text) = lines.next() else { break };
        match classify(text)? {
            Line::Blank => {
                close_paragraph(out, &mut paragraph)?;
                if !after_list {
                    *saved = Some((rest, out.checkpoint()));
                }
            }
            Line::Heading => {
                close_paragraph(out, &mut paragraph)?;
                heading(out, text)?;
                after_list = false;
            }
            Line::Text => {
                out.write_str(if paragraph { "\n" } else { "<p>" })?;
                inline(out, text)?;
                paragraph = true;
                after_list = false;
            }
            Line::Item if !paragraph && !after_list => {
                list(out, text, &mut lines)?;
                after_list = true;
            }
            Line::Quote if !paragraph => {
                quote(out, &text[2..], &mut lines)?;
                after_list = false;
            }
            Line::Fence if !paragraph => {
                fenced(out, text, &mut lines)?;
                after_list = false;
            }
            _ => return Err(fmt::Error),
        }
    }
    close_paragraph(out, &mut paragraph)
}
