mod address;
mod inline;
mod markdown;
mod simple;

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

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
struct Writes {
    appended: usize,
    undone: usize,
    rewinds: usize,
}

struct Output {
    #[cfg(test)]
    writes: Writes,
    #[cfg(test)]
    before_retry: Option<Writes>,
    html: String,
    budget: usize,
}

#[derive(Clone, Copy, Debug)]
struct Checkpoint {
    bytes: usize,
    budget: usize,
}

impl Output {
    fn new(source_len: usize) -> Self {
        Self {
            #[cfg(test)]
            writes: Writes::default(),
            #[cfg(test)]
            before_retry: None,
            html: String::with_capacity(source_len + "<p></p>\n".len()),
            budget: source_len.saturating_mul(32).max(1024 * 1024),
        }
    }

    fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            bytes: self.html.len(),
            budget: self.budget,
        }
    }

    fn rewind(&mut self, checkpoint: Checkpoint) {
        #[cfg(test)]
        {
            self.writes.rewinds += 1;
            self.writes.undone += self.html.len() - checkpoint.bytes;
        }
        self.html.truncate(checkpoint.bytes);
        self.budget = checkpoint.budget;
    }
}

impl Write for Output {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.budget = self.budget.checked_sub(text.len()).ok_or(fmt::Error)?;
        self.html.push_str(text);
        #[cfg(test)]
        {
            self.writes.appended += text.len();
        }
        Ok(())
    }
}

pub fn to_html(source: &str) -> Result<String, Error> {
    if source.is_empty() {
        return Ok(String::new());
    }
    let mut output = Output::new(source.len());
    let first = memchr::memchr(b'<', source.as_bytes());
    if let Err(fallback) = simple::blocks(&mut output, source, first) {
        fallback.render(&mut output)?;
    }
    Ok(output.html)
}

fn render_document(output: &mut Output, source: &str, first: Option<usize>) -> Result<(), Error> {
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let Some(first) = first else {
        return render(output, source.len(), Parser::new_ext(source, options));
    };
    let original_len = source.len();
    let prepared = inline::breaks::prepare(source, first, options);
    let source = prepared.as_ref();
    let parser = Parser::new_ext(source, options);
    let references = parser.reference_definitions().iter().next().is_some();
    let split = first > 0 && !references;
    let mut events = parser.into_offset_iter().peekable();
    let mut restart = 0;
    if split {
        let prefix = std::iter::from_fn(|| {
            let (_, range) = events.peek()?;
            if range.end > first {
                restart = source[..range.start]
                    .rfind(['\r', '\n'])
                    .map_or(0, |i| i + 1);
                return None;
            }
            events.next().map(|(event, _)| event)
        });
        render(output, original_len, prefix)?;
    }
    let original = events.map(|(event, range)| (event, range.start - restart..range.end - restart));
    inline::retry::render(
        output,
        original_len,
        &source[restart..],
        original,
        options,
        references,
    )
}

struct ReferenceBudget(usize);

impl ReferenceBudget {
    fn new(source_len: usize) -> Self {
        Self(source_len.max(100_000))
    }

    fn charge(&mut self, url: &str, title: &str) -> bool {
        self.0 = self.0.saturating_sub(url.len() + title.len());
        self.0 != 0
    }
}

fn reference(link_type: LinkType) -> bool {
    matches!(
        link_type,
        LinkType::Reference
            | LinkType::Collapsed
            | LinkType::Shortcut
            | LinkType::CollapsedUnknown
            | LinkType::ShortcutUnknown
            | LinkType::ReferenceUnknown
    )
}

fn render<'a>(
    output: &mut Output,
    source_len: usize,
    mut input: impl Iterator<Item = Event<'a>>,
) -> Result<(), Error> {
    let mut error = None;
    let mut references = ReferenceBudget::new(source_len);
    let mut code = false;
    let mut needs_lf = false;
    let mut close_code = false;
    let writer = address::Writer::new(output);
    let mut host = None;
    let mut images = 0usize;
    let normalized = std::iter::from_fn(|| {
        if let Some(patch) = host.take()
            && !writer.restore(patch)
        {
            error = Some(Error::Destination);
            return None;
        }
        if std::mem::take(&mut close_code) {
            return Some(Event::End(TagEnd::CodeBlock));
        }
        let event = match input.next()? {
            Event::Start(Tag::HtmlBlock) => Event::Start(Tag::Paragraph),
            Event::End(TagEnd::HtmlBlock) => Event::End(TagEnd::Paragraph),
            Event::Html(text) => Event::Text(text),
            other => other,
        };
        match &event {
            Event::Start(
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
            ) => {
                if !allowed(dest_url) {
                    error = Some(Error::Destination);
                    return None;
                }
                if reference(*link_type) && !references.charge(dest_url, title) {
                    error = Some(Error::Expansion);
                    return None;
                }
                let image = matches!(event, Event::Start(Tag::Image { .. }));
                if images == 0 {
                    host = writer.position(dest_url, image);
                }
                images += usize::from(image);
            }
            Event::End(TagEnd::Image) => images -= 1,
            Event::Start(Tag::CodeBlock(_)) => code = true,
            Event::Text(text) if code && !text.is_empty() => needs_lf = !text.ends_with('\n'),
            Event::End(TagEnd::CodeBlock) => {
                code = false;
                if std::mem::take(&mut needs_lf) {
                    close_code = true;
                    return Some(Event::Text("\n".into()));
                }
            }
            _ => {}
        }
        Some(event)
    });
    html::write_html_fmt(&writer, normalized.fuse()).map_err(|_| Error::Expansion)?;
    if host.is_some() {
        return Err(Error::Destination);
    }
    error.map_or(Ok(()), Err)
}
