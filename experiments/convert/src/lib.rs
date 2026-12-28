mod inline;
mod markdown;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd, html};
use std::fmt::{self, Display, Write};

pub use markdown::{Fragment, to_markdown};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Depth,
    Expansion,
    Destination,
    Unsupported(String),
    AmbiguousInline,
}

impl Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Depth => f.write_str("HTML 嵌套过深"),
            Self::Expansion => f.write_str("引用展开超出输出预算"),
            Self::Destination => f.write_str("链接或图片地址超出支持范围"),
            Self::Unsupported(tag) => write!(f, "暂不支持转换 <{tag}>"),
            Self::AmbiguousInline => f.write_str("行内语法冲突超出重试预算"),
        }
    }
}

impl std::error::Error for Error {}

fn allowed(url: &str) -> bool {
    let scheme = url
        .trim_start()
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    match scheme.split_once(':') {
        None => true,
        Some((name, _)) => ["https", "http", "mailto"]
            .iter()
            .any(|s| s.eq_ignore_ascii_case(name)),
    }
}

struct Output {
    html: String,
    budget: usize,
}

impl Write for Output {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.budget = self.budget.checked_sub(text.len()).ok_or(fmt::Error)?;
        self.html.push_str(text);
        Ok(())
    }
}

pub fn to_html(source: &str) -> Result<String, Error> {
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let mut output = Output {
        html: String::with_capacity(source.len()),
        budget: source.len().saturating_mul(32).max(1024 * 1024),
    };
    let parser = Parser::new_ext(source, options);
    let Some(first) = memchr::memchr(b'<', source.as_bytes()) else {
        render(&mut output, source.len(), parser)?;
        return Ok(output.html);
    };
    let split = first > 0 && parser.reference_definitions().iter().next().is_none();
    let mut events = parser.into_offset_iter().peekable();
    let mut restart = 0;
    if split {
        let prefix = std::iter::from_fn(|| {
            let (_, range) = events.peek()?;
            if range.end > first {
                restart = source[..range.start].rfind('\n').map_or(0, |i| i + 1);
                return None;
            }
            events.next().map(|(event, _)| event)
        });
        render(&mut output, source.len(), prefix)?;
    }
    let checkpoint = output.html.len();
    let budget = output.budget;
    let mut current = std::borrow::Cow::Borrowed(&source[restart..]);
    let mut original =
        Some(events.map(|(event, range)| (event, range.start - restart..range.end - restart)));
    for _ in 0..4 {
        let mut conflicts = inline::Conflicts::default();
        let result = if let Some(events) = original.take() {
            render(
                &mut output,
                source.len(),
                inline::resolve(&source[restart..], events, &mut conflicts),
            )
        } else {
            let parser = Parser::new_ext(&current, options);
            render(
                &mut output,
                source.len(),
                inline::resolve(&current, parser.into_offset_iter(), &mut conflicts),
            )
        };
        let Some(next) = conflicts.escaped(&current) else {
            result?;
            return Ok(output.html);
        };
        output.html.truncate(checkpoint);
        output.budget = budget;
        current = std::borrow::Cow::Owned(next);
    }
    Err(Error::AmbiguousInline)
}

fn render<'a>(
    output: &mut Output,
    source_len: usize,
    input: impl Iterator<Item = Event<'a>>,
) -> Result<(), Error> {
    let mut error = None;
    let mut references = source_len.max(100_000);
    let events = input.map_while(|event| {
        if let Event::Start(
            Tag::Link {
                link_type,
                dest_url,
                title,
                ..
            }
            | Tag::Image {
                link_type,
                dest_url,
                title,
                ..
            },
        ) = &event
        {
            if !allowed(dest_url) {
                error = Some(Error::Destination);
                return None;
            }
            if matches!(
                link_type,
                LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut
            ) {
                references = references.saturating_sub(dest_url.len() + title.len());
                if references == 0 {
                    error = Some(Error::Expansion);
                    return None;
                }
            }
        }
        Some(match event {
            Event::Start(Tag::HtmlBlock) => Event::Start(Tag::Paragraph),
            Event::End(TagEnd::HtmlBlock) => Event::End(TagEnd::Paragraph),
            Event::Html(text) => Event::Text(text),
            other => other,
        })
    });
    let mut code = false;
    let mut needs_lf = false;
    let normalized = events.fuse().flat_map(|event| {
        let mut prefix = None;
        match &event {
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::Text(text) if code && !text.is_empty() => needs_lf = !text.ends_with('\n'),
            Event::End(TagEnd::CodeBlock) => {
                if needs_lf {
                    prefix = Some(Event::Text("\n".into()));
                }
                code = false;
                needs_lf = false;
            }
            _ => {}
        }
        prefix.into_iter().chain(std::iter::once(event))
    });
    html::write_html_fmt(output, normalized).map_err(|_| Error::Expansion)?;
    if let Some(error) = error {
        return Err(error);
    }
    Ok(())
}
