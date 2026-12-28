use std::{
    collections::{BTreeSet, HashMap},
    ops::Range,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    Strong(Range<usize>),
    Fence(Range<usize>),
    Link {
        text: Range<usize>,
        url: Range<usize>,
    },
}

#[derive(Default)]
pub struct Strong {
    escaped: bool,
    star: bool,
    open: Option<usize>,
    offset: usize,
}

impl Strong {
    fn stable_end(&self) -> usize {
        match self.open {
            Some(text) => text - 2,
            None => self.offset - usize::from(self.star),
        }
    }

    pub fn push(&mut self, chunk: &str, mut emit: impl FnMut(Range<usize>)) {
        for byte in chunk.bytes() {
            let i = self.offset;
            self.offset += 1;
            if byte == b'\n' {
                self.open = None;
            }
            if self.escaped {
                self.escaped = false;
            } else if byte == b'\\' {
                self.escaped = true;
            } else if byte == b'*' {
                if !self.star {
                    self.star = true;
                    continue;
                }
                if let Some(start) = self.open.take() {
                    if start < i - 1 {
                        emit(start..i - 1);
                    }
                } else {
                    self.open = Some(i + 1);
                }
            }
            self.star = false;
        }
    }
}

#[derive(Default)]
struct Label {
    pending: Vec<Range<usize>>,
    url: Option<Range<usize>>,
}

#[derive(Default)]
struct References {
    labels: HashMap<String, Label>,
    unresolved: BTreeSet<usize>,
}

#[derive(Default)]
pub struct Stream {
    source: String,
    line: usize,
    strong: Strong,
    fence_header: Option<Range<usize>>,
    bracket: Option<usize>,
    references: References,
}

impl Stream {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn stable_end(&self) -> usize {
        let end = if let Some(header) = &self.fence_header {
            header.start
        } else if matches!(&self.source[self.line..], "`" | "``" | "```" | "```\r") {
            self.line
        } else {
            self.strong
                .stable_end()
                .min(self.bracket.unwrap_or(self.source.len()))
        };
        self.references
            .unresolved
            .first()
            .map_or(end, |&start| end.min(start))
    }

    pub fn push(&mut self, chunk: &str, mut emit: impl FnMut(Event)) {
        for part in chunk.split_inclusive('\n') {
            if self.fence_header.is_none() {
                if self.bracket.is_none() {
                    self.bracket = part.find('[').map(|i| self.source.len() + i);
                }
                self.strong.push(part, |span| emit(Event::Strong(span)));
            }
            self.source.push_str(part);
            if part.ends_with('\n') {
                self.complete_line(&mut emit);
            }
        }
    }

    pub fn finish(mut self, mut emit: impl FnMut(Event)) -> String {
        if self.line < self.source.len() {
            self.complete_line(&mut emit);
        }
        if let Some(header) = self.fence_header {
            emit(Event::Fence(header.end..self.source.len()));
        }
        self.source
    }

    fn complete_line(&mut self, emit: &mut impl FnMut(Event)) {
        let start = self.line;
        self.line = self.source.len();
        let raw = &self.source[start..];
        let text = raw
            .strip_suffix("\r\n")
            .or_else(|| raw.strip_suffix('\n'))
            .unwrap_or(raw);
        if text == "```" {
            if let Some(header) = self.fence_header.take() {
                emit(Event::Fence(header.end..start));
                self.strong = Strong {
                    offset: self.line,
                    ..Strong::default()
                };
            } else {
                self.fence_header = Some(start..self.line);
            }
        } else if self.bracket.take().is_some() {
            self.references.complete_line(text, start, emit);
        }
    }
}

impl References {
    fn complete_line(&mut self, text: &str, base: usize, emit: &mut impl FnMut(Event)) {
        if let Some((label, url)) = text.strip_prefix('[').and_then(|s| s.split_once("]: "))
            && !label.is_empty()
            && !label.contains(['[', ']'])
            && !url.is_empty()
        {
            let entry = self.labels.entry(label.to_owned()).or_default();
            if entry.url.is_none() {
                let end = base + text.len();
                let url = end - url.len()..end;
                if let Some(first) = entry.pending.first() {
                    self.unresolved.remove(&(first.start - 1));
                }
                for text in std::mem::take(&mut entry.pending) {
                    emit(Event::Link {
                        text,
                        url: url.clone(),
                    });
                }
                entry.url = Some(url);
            }
            return;
        }

        let mut open = None;
        let mut title = None;
        for (i, byte) in text.bytes().enumerate() {
            match byte {
                b'[' => {
                    if open.is_some()
                        || title
                            .as_ref()
                            .is_some_and(|r: &Range<usize>| r.end + 1 != i)
                    {
                        title = None;
                    }
                    open = Some(i + 1);
                }
                b']' => {
                    let Some(start) = open.take() else { continue };
                    if start == i {
                        title = None;
                    } else if let Some(range) = title.take() {
                        let label = &text[start..i];
                        let text = base + range.start..base + range.end;
                        let entry = match self.labels.get_mut(label) {
                            Some(entry) => entry,
                            None => self.labels.entry(label.to_owned()).or_default(),
                        };
                        if let Some(url) = &entry.url {
                            emit(Event::Link {
                                text,
                                url: url.clone(),
                            });
                        } else {
                            if entry.pending.is_empty() {
                                self.unresolved.insert(text.start - 1);
                            }
                            entry.pending.push(text);
                        }
                    } else {
                        title = Some(start..i);
                    }
                }
                _ => {}
            }
        }
    }
}
