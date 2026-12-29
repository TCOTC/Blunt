use super::Output;
use pulldown_cmark_escape::{FmtWriter, escape_href};
use std::cell::RefCell;
use std::fmt::{self, Write};
use std::net::Ipv6Addr;

struct Authority<'a> {
    prefix: &'a str,
    literal: &'a str,
    suffix: &'a str,
    address: Ipv6Addr,
}

fn ipv6(url: &str) -> Option<Authority<'_>> {
    if !url.contains('[') {
        return None;
    }
    let (scheme, rest) = url.split_once("//")?;
    if !scheme.is_empty()
        && !scheme.eq_ignore_ascii_case("https:")
        && !scheme.eq_ignore_ascii_case("http:")
    {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('\\') {
        return None;
    }
    let endpoint = authority.rsplit('@').next()?;
    let (literal, port) = endpoint.strip_prefix('[')?.split_once(']')?;
    if !port.is_empty() {
        let digits = port.strip_prefix(':')?;
        if !digits.bytes().all(|b| b.is_ascii_digit()) || digits.parse::<u16>().is_err() {
            return None;
        }
    }
    let start = scheme.len() + 2 + (authority.len() - endpoint.len());
    Some(Authority {
        prefix: &url[..start],
        literal,
        suffix: &url[start + literal.len() + 2..],
        address: literal.parse().ok()?,
    })
}

pub(super) fn markdown(out: &mut String, url: &str) {
    if let Some(Authority {
        prefix,
        literal,
        suffix,
        ..
    }) = ipv6(url)
    {
        escape_href(&mut *out, prefix).unwrap();
        write!(out, "[{literal}]").unwrap();
        escape_href(out, suffix).unwrap();
    } else {
        escape_href(out, url).unwrap();
    }
}

struct Length(usize);

impl Write for Length {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        self.0 += part.len();
        Ok(())
    }
}

pub(super) struct Host {
    start: usize,
    tag: &'static str,
    at: usize,
    width: usize,
    address: Ipv6Addr,
}

pub(super) struct Writer<'a>(RefCell<&'a mut Output>);

impl Write for &Writer<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.borrow_mut().write_str(text)
    }
}

impl<'a> Writer<'a> {
    pub(super) fn new(output: &'a mut Output) -> Self {
        Self(RefCell::new(output))
    }

    pub(super) fn position(&self, url: &str, image: bool) -> Option<Host> {
        let authority = ipv6(url)?;
        let mut out = self.0.borrow_mut();
        let start = out.html.len();
        let tag = if image { "<img src=\"" } else { "<a href=\"" };
        let mut offset = Length(start + tag.len());
        escape_href(FmtWriter(&mut offset), authority.prefix).unwrap();
        out.budget = out.budget.saturating_add(4);
        Some(Host {
            start,
            tag,
            at: offset.0,
            width: authority.literal.len() + 6,
            address: authority.address,
        })
    }

    pub(super) fn restore(&self, host: Host) -> bool {
        let mut out = self.0.borrow_mut();
        let end = host.at + host.width;
        let address = out
            .html
            .get(host.at..end)
            .and_then(|s| s.strip_prefix("%5B"))
            .and_then(|s| s.strip_suffix("%5D"))
            .and_then(|s| s.parse::<Ipv6Addr>().ok());
        if !out.html[host.start..].starts_with(host.tag) || address != Some(host.address) {
            return false;
        }
        out.html.replace_range(end - 3..end, "]");
        out.html.replace_range(host.at..host.at + 3, "[");
        true
    }
}
