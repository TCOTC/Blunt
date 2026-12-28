use crate::{PairRun, Paragraph, Policy};
use std::ops::Range;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct StyledText {
    pub text: String,
    pub bold: Vec<Range<usize>>,
    pub italic: Vec<Range<usize>>,
}

#[derive(Default)]
pub struct Composer {
    parser: Paragraph,
    source: String,
    pairs: Vec<PairRun>,
}

impl Composer {
    pub fn new(policy: Policy) -> Self {
        Self {
            parser: Paragraph::new(policy),
            ..Self::default()
        }
    }

    pub fn push(&mut self, chunk: &str) -> usize {
        self.source.push_str(chunk);
        self.parser.push_runs(chunk, |pair| self.pairs.push(pair));
        self.parser.stable_end()
    }

    pub fn finish(mut self) -> StyledText {
        self.parser.finish_runs(|pair| self.pairs.push(pair));
        if self.pairs.is_empty() {
            return StyledText {
                text: self.source,
                ..StyledText::default()
            };
        }
        let mut boundaries = Vec::with_capacity(self.pairs.len() * 2);
        for pair in self.pairs {
            boundaries.push((pair.open, pair.len, true));
            boundaries.push((pair.close, pair.len, false));
        }
        boundaries.sort_unstable_by_key(|b| b.0);
        let mut output = StyledText {
            text: String::with_capacity(self.source.len()),
            ..StyledText::default()
        };
        let mut bold = Level::default();
        let mut italic = Level::default();
        let mut at = 0;
        for (pos, len, opening) in boundaries {
            output.text.push_str(&self.source[at..pos]);
            if len >= 2 {
                bold.update(opening, output.text.len(), &mut output.bold);
            }
            if len % 2 == 1 {
                italic.update(opening, output.text.len(), &mut output.italic);
            }
            at = pos + len;
        }
        output.text.push_str(&self.source[at..]);
        output
    }
}

#[derive(Default)]
struct Level {
    depth: usize,
    from: usize,
}

impl Level {
    fn update(&mut self, opening: bool, pos: usize, ranges: &mut Vec<Range<usize>>) {
        if opening {
            if self.depth == 0 {
                self.from = pos;
            }
            self.depth += 1;
        } else {
            self.depth -= 1;
            if self.depth == 0 && self.from < pos {
                if let Some(last) = ranges.last_mut()
                    && last.end == self.from
                {
                    last.end = pos;
                } else {
                    ranges.push(self.from..pos);
                }
            }
        }
    }
}
