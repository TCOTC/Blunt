use super::{
    DESTINATION, Fallback, Line, Lines, ReferenceBudget, TEXT, allowed, anchor, classify,
    close_paragraph, code, inline_with, link, split,
};
use crate::Output;
use memchr::memmem;
use std::collections::HashMap;
use std::fmt::{self, Write};
use unicase::Ascii;

const PROBE_BYTES: usize = 256;
const DEFINITION_BYTES: usize = 4096;

pub(super) fn write(out: &mut Output, fallback: &Fallback<'_>) -> fmt::Result {
    let source = fallback.source;
    let probe = &source.as_bytes()[..source.len().min(PROBE_BYTES)];
    if memmem::find(probe, b"][").is_none() {
        return Err(fmt::Error);
    }
    let (body, mut definitions) = Definitions::extract(source).ok_or(fmt::Error)?;
    #[cfg(test)]
    {
        assert!(out.before_retry.is_none());
        out.before_retry = Some(out.writes);
    }
    out.rewind(fallback.point);
    let reserve = out.budget.saturating_sub(source.len().saturating_mul(6));
    out.budget -= reserve;
    let result = definitions.paragraphs(out, body);
    out.budget += reserve;
    result
}

struct Definitions<'a> {
    targets: HashMap<Ascii<&'a str>, &'a str>,
    budget: ReferenceBudget,
}

fn key(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 999
        && label
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_'))
}

fn definition(line: &str) -> Option<(&str, &str)> {
    let (label, url) = line.strip_prefix('[')?.split_once("]: ")?;
    if !key(label)
        || url.is_empty()
        || !split(url, &DESTINATION).1.is_empty()
        || url.contains(['&', '>'])
        || !allowed(url)
    {
        return None;
    }
    Some((label, url))
}

impl<'a> Definitions<'a> {
    fn extract(source: &'a str) -> Option<(&'a str, Self)> {
        let floor = source.ceil_char_boundary(source.len().saturating_sub(DEFINITION_BYTES));
        let mut targets = HashMap::new();
        let mut cut = source.len();
        let mut start = source.len();
        let mut separated = false;
        for line in source[floor..].split_inclusive('\n').rev() {
            start -= line.len();
            if start == floor {
                break;
            }
            let text = match line.strip_suffix('\n') {
                Some(s) => s.strip_suffix('\r').unwrap_or(s),
                None => line,
            };
            if text.is_empty() {
                separated = true;
                continue;
            }
            let Some((label, url)) = definition(text) else {
                break;
            };
            targets.insert(Ascii::new(label), url);
            separated = false;
            cut = start;
        }
        if !separated || targets.is_empty() {
            return None;
        }
        Some((
            &source[..cut],
            Self {
                targets,
                budget: ReferenceBudget::new(source.len()),
            },
        ))
    }

    fn reference<'b>(
        &mut self,
        out: &mut Output,
        text: &'b str,
        image: bool,
    ) -> Result<&'b str, fmt::Error> {
        let (label, rest) = if let Some(inner) = text.strip_prefix('`') {
            let (body, tail) = inner.split_once('`').ok_or(fmt::Error)?;
            if body.contains(['[', ']']) {
                return Err(fmt::Error);
            }
            text.split_at(text.len() - tail.len())
        } else {
            split(text, &TEXT)
        };
        let Some(key_text) = rest.strip_prefix("][") else {
            return link(out, text, image);
        };
        if image {
            return Err(fmt::Error);
        }
        let (name, after) = key_text.split_once(']').ok_or(fmt::Error)?;
        if !key(name) {
            return Err(fmt::Error);
        }
        let url = *self.targets.get(&Ascii::new(name)).ok_or(fmt::Error)?;
        if !self.budget.charge(url, "") {
            return Err(fmt::Error);
        }
        anchor(out, url, |out| {
            if label.starts_with('`') {
                if !code(out, label)?.is_empty() {
                    return Err(fmt::Error);
                }
                Ok(())
            } else {
                out.write_str(label)
            }
        })?;
        Ok(after)
    }

    fn paragraphs(&mut self, out: &mut Output, body: &str) -> fmt::Result {
        let mut paragraph = false;
        for line in Lines(body) {
            match classify(line)? {
                Line::Blank => close_paragraph(out, &mut paragraph)?,
                Line::Text => {
                    out.write_str(if paragraph { "\n" } else { "<p>" })?;
                    inline_with(out, line, |out, text, image| {
                        self.reference(out, text, image)
                    })?;
                    paragraph = true;
                }
                _ => return Err(fmt::Error),
            }
        }
        close_paragraph(out, &mut paragraph)
    }
}
