use crate::{PairRun, Paragraph, Policy};
use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Emphasis(PairRun),
    Escape(usize),
    Code {
        open: usize,
        close: usize,
        width: usize,
    },
}

#[derive(Default)]
pub struct Inline {
    source: String,
    emphasis: Paragraph,
    cursor: usize,
    ticks: usize,
    open: usize,
    last: HashMap<usize, usize>,
}

#[derive(PartialEq)]
enum Pass {
    Append,
    End,
    Replay,
}

impl Inline {
    pub fn new(policy: Policy) -> Self {
        Self {
            emphasis: Paragraph::new(policy),
            ..Self::default()
        }
    }

    pub fn push(&mut self, chunk: &str, mut emit: impl FnMut(Event)) -> usize {
        self.source.push_str(chunk);
        self.scan(Pass::Append, &mut emit);
        self.emphasis.stable_end()
    }

    pub fn finish(mut self, mut emit: impl FnMut(Event)) -> String {
        self.scan(Pass::End, &mut emit);
        if self.open != 0 {
            self.cursor = self.emphasis.offset + self.open;
            self.open = 0;
            self.literal('`');
            self.scan(Pass::Replay, &mut emit);
        }
        debug_assert_eq!(self.emphasis.offset, self.source.len());
        self.emphasis
            .finish_runs(|pair| emit(Event::Emphasis(pair)));
        self.source
    }

    fn literal(&mut self, last: char) {
        self.emphasis.before = Some(last);
        self.emphasis.base = None;
        self.emphasis.offset = self.cursor;
    }

    fn scan(&mut self, pass: Pass, emit: &mut impl FnMut(Event)) {
        while self.cursor < self.source.len() || self.ticks != 0 {
            if self.ticks != 0 {
                let count = self.source.as_bytes()[self.cursor..]
                    .iter()
                    .take_while(|&&b| b == b'`')
                    .count();
                self.ticks += count;
                self.cursor += count;
                if self.cursor == self.source.len() && pass == Pass::Append {
                    return;
                }
                let width = std::mem::take(&mut self.ticks);
                let start = self.cursor - width;
                if self.open == 0 {
                    if pass == Pass::Replay
                        && self.last.get(&width).is_none_or(|&i| i < self.cursor)
                    {
                        self.literal('`');
                    } else {
                        self.open = width;
                    }
                } else if width == self.open {
                    emit(Event::Code {
                        open: self.emphasis.offset,
                        close: start,
                        width,
                    });
                    self.open = 0;
                    self.literal('`');
                } else if pass != Pass::Replay {
                    self.last.insert(width, start);
                }
                continue;
            }
            let rest = &self.source[self.cursor..];
            if self.open != 0 {
                let Some(i) = rest.find('`') else {
                    self.cursor = self.source.len();
                    return;
                };
                self.cursor += i + 1;
                self.ticks = 1;
                continue;
            }
            let len = if rest.len() < 16 {
                rest.as_bytes()
                    .iter()
                    .position(|&b| matches!(b, b'`' | b'\\'))
            } else {
                memchr::memchr2(b'`', b'\\', rest.as_bytes())
            }
            .unwrap_or(rest.len());
            if len != 0 {
                self.emphasis
                    .push_runs(&rest[..len], |pair| emit(Event::Emphasis(pair)));
                self.cursor += len;
                if len == rest.len() {
                    return;
                }
            }
            let rest = &rest[len..];
            let marker = rest.as_bytes()[0] as char;
            if self.emphasis.pending != 0 {
                self.emphasis
                    .resolve(marker, &mut |pair| emit(Event::Emphasis(pair)));
            }
            if marker == '`' {
                self.cursor += 1;
                self.ticks = 1;
            } else if rest.len() == 1 && pass == Pass::Append {
                return;
            } else if let Some(&next) = rest.as_bytes().get(1).filter(|b| b.is_ascii_punctuation())
            {
                emit(Event::Escape(self.cursor));
                self.cursor += 2;
                self.literal(next as char);
            } else {
                self.cursor += 1;
                self.literal('\\');
            }
        }
    }
}
