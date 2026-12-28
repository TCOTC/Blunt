use std::{
    collections::{BTreeSet, HashMap},
    ops::Range,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    Strong(Range<usize>),
    FenceStart(Range<usize>),
    FenceEnd(Range<usize>),
    Definition(Range<usize>),
    Link {
        text: Range<usize>,
        end: usize,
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

struct Occurrence {
    text: Range<usize>,
    end: usize,
}

#[derive(Default)]
struct Label {
    pending: Vec<Occurrence>,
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
    in_fence: bool,
    bracket: Option<usize>,
    references: References,
}

impl Stream {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn display_end(&self) -> usize {
        if matches!(&self.source[self.line..], "`" | "``" | "```" | "```\r") {
            self.line
        } else if self.in_fence {
            self.source.len()
        } else {
            self.strong.stable_end()
        }
    }

    pub fn stable_end(&self) -> usize {
        let end = self
            .display_end()
            .min(self.bracket.unwrap_or(self.source.len()));
        self.references
            .unresolved
            .first()
            .map_or(end, |&start| end.min(start))
    }

    pub fn push(&mut self, chunk: &str, mut emit: impl FnMut(Event)) {
        for part in chunk.split_inclusive('\n') {
            if !self.in_fence {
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
        if self.in_fence {
            emit(Event::FenceEnd(self.line..self.line));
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
            if self.in_fence {
                emit(Event::FenceEnd(start..self.line));
                self.strong = Strong {
                    offset: self.line,
                    ..Strong::default()
                };
            } else {
                emit(Event::FenceStart(start..self.line));
            }
            self.in_fence = !self.in_fence;
        } else if self.bracket.take().is_some() {
            self.references.complete_line(text, start..self.line, emit);
        }
    }
}

impl References {
    fn complete_line(&mut self, text: &str, line: Range<usize>, emit: &mut impl FnMut(Event)) {
        if let Some((label, destination)) = text.strip_prefix('[').and_then(|s| s.split_once("]:"))
            && !label.trim().is_empty()
            && !label.contains(['[', ']'])
            && let url = destination.trim()
            && !url.is_empty()
            && !url.contains(char::is_whitespace)
        {
            let start = line.start + text.len() - destination.trim_start().len();
            let entry = self.labels.entry(label.to_owned()).or_default();
            emit(Event::Definition(line));
            if entry.url.is_none() {
                let url = start..start + url.len();
                if let Some(first) = entry.pending.first() {
                    self.unresolved.remove(&(first.text.start - 1));
                }
                for occurrence in std::mem::take(&mut entry.pending) {
                    emit(Event::Link {
                        text: occurrence.text,
                        end: occurrence.end,
                        url: url.clone(),
                    });
                }
                entry.url = Some(url);
            }
            return;
        }

        let mut code = code_spans(text).into_iter().peekable();
        let bytes = text.as_bytes();
        let mut open = None;
        let mut title: Option<Range<usize>> = None;
        let mut i = 0;
        while i < bytes.len() {
            if let Some(span) = code.next_if(|span| span.start == i) {
                i = span.end;
                continue;
            }
            match bytes[i] {
                b'\\' if bytes.get(i + 1).is_some_and(u8::is_ascii_punctuation) => i += 1,
                b'[' => {
                    if open.is_some() {
                        title = None;
                    }
                    open = Some(i + 1);
                }
                b']' => {
                    let Some(start) = open.take() else {
                        i += 1;
                        continue;
                    };
                    let content = start..i;
                    let next = bytes.get(i + 1);
                    let (body, label) = if let Some(body) = title.take() {
                        let label = if content.is_empty() {
                            body.clone()
                        } else {
                            content
                        };
                        (body, label)
                    } else if !content.is_empty() && next == Some(&b'[') {
                        title = Some(content);
                        i += 1;
                        continue;
                    } else if content.is_empty() || next == Some(&b'(') {
                        i += 1;
                        continue;
                    } else {
                        (content.clone(), content)
                    };
                    if !text[label.clone()].trim().is_empty() {
                        let occurrence = Occurrence {
                            text: line.start + body.start..line.start + body.end,
                            end: line.start + i + 1,
                        };
                        self.reference(&text[label], occurrence, emit);
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    fn reference(&mut self, label: &str, occurrence: Occurrence, emit: &mut impl FnMut(Event)) {
        let entry = match self.labels.get_mut(label) {
            Some(entry) => entry,
            None => self.labels.entry(label.to_owned()).or_default(),
        };
        if let Some(url) = &entry.url {
            emit(Event::Link {
                text: occurrence.text,
                end: occurrence.end,
                url: url.clone(),
            });
        } else {
            if entry.pending.is_empty() {
                self.unresolved.insert(occurrence.text.start - 1);
            }
            entry.pending.push(occurrence);
        }
    }
}

fn code_spans(text: &str) -> Vec<Range<usize>> {
    use blunt_emphasis::inline::{Event::Code, Inline};
    let mut spans = Vec::new();
    if text.contains('`') {
        let mut parser = Inline::default();
        let mut collect = |event| {
            if let Code { open, close, width } = event {
                spans.push(open..close + width);
            }
        };
        parser.push(text, &mut collect);
        parser.finish(collect);
    }
    spans
}
