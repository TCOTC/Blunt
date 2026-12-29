use memchr::memrchr3;
use pulldown_cmark::{Event, Tag, TagEnd};

enum Container {
    Quote,
    Item(usize),
}

fn item_width(source: &[u8], start: usize) -> usize {
    let marker = source[start..]
        .iter()
        .position(|b| matches!(b, b'-' | b'+' | b'*' | b'.' | b')'))
        .expect("list marker")
        + 1;
    let mut prefix = Prefix {
        bytes: start + marker,
        spare: 0,
    };
    let padding = prefix.spaces(source, 5);
    let blank = || {
        source[prefix.bytes..]
            .iter()
            .find(|&&b| !matches!(b, b' ' | b'\t' | 11 | 12))
            .is_none_or(|&b| matches!(b, b'\r' | b'\n'))
    };
    if padding > 4 || blank() {
        marker + 1
    } else {
        marker + padding
    }
}

#[derive(Clone, Copy, Default)]
struct Prefix {
    bytes: usize,
    spare: usize,
}

impl Prefix {
    fn spaces(&mut self, line: &[u8], limit: usize) -> usize {
        while self.spare < limit {
            match line.get(self.bytes) {
                Some(b' ') => self.spare += 1,
                Some(b'\t') => {
                    let stop =
                        memrchr3(b'\r', b'\n', b'\t', &line[..self.bytes]).map_or(0, |at| at + 1);
                    self.spare += 4 - (self.bytes - stop) % 4;
                }
                _ => break,
            }
            self.bytes += 1;
        }
        let count = limit.min(self.spare);
        self.spare -= count;
        count
    }

    fn consume(mut self, line: &[u8], container: &Container) -> Option<Self> {
        match *container {
            Container::Quote => {
                self.spaces(line, 3);
                if line.get(self.bytes) != Some(&b'>') {
                    return None;
                }
                self.bytes += 1;
                self.spaces(line, 1);
            }
            Container::Item(width) if self.spaces(line, width) != width => return None,
            Container::Item(_) => {}
        }
        Some(self)
    }
}

#[derive(Default)]
pub(super) struct Containers(Vec<Container>);

impl Containers {
    pub(super) fn observe(&mut self, source: &str, event: &Event<'_>, start: usize) {
        match event {
            Event::Start(Tag::BlockQuote(_)) => self.0.push(Container::Quote),
            Event::Start(Tag::Item) => self
                .0
                .push(Container::Item(item_width(source.as_bytes(), start))),
            Event::End(TagEnd::BlockQuote(_) | TagEnd::Item) => {
                self.0.pop();
            }
            _ => {}
        }
    }

    pub(super) fn continuation(&self, line: &[u8], out: &mut String) -> usize {
        let mut prefix = Prefix::default();
        for container in &self.0 {
            let Some(next) = prefix.consume(line, container) else {
                break;
            };
            prefix = next;
        }
        out.extend(std::iter::repeat_n(' ', prefix.spare));
        prefix.bytes
    }
}
