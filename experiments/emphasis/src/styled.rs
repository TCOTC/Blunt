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
        let mut visible = self.source.len();
        let mut start = self.source.len();
        let mut flat = true;
        let mut previous_end = 0;
        for pair in &self.pairs {
            visible -= 2 * pair.len;
            start = start.min(pair.open);
            flat &= previous_end <= pair.open;
            previous_end = pair.close + pair.len;
        }
        let (offset, source, text) = if self.source.len() - start <= visible / 2 {
            (start, self.source.split_off(start), self.source)
        } else {
            (0, self.source, String::with_capacity(visible))
        };
        let mut output = StyledText {
            text,
            ..StyledText::default()
        };
        let mut bold = Level::default();
        let mut italic = Level::default();
        let mut at = 0;
        let mut emit = |pos: usize, len: usize, opening: bool| {
            let pos = pos - offset;
            output.text.push_str(&source[at..pos]);
            if len >= 2 {
                bold.update(opening, output.text.len(), &mut output.bold);
            }
            if len % 2 == 1 {
                italic.update(opening, output.text.len(), &mut output.italic);
            }
            at = pos + len;
        };
        if flat {
            for pair in &self.pairs {
                emit(pair.open, pair.len, true);
                emit(pair.close, pair.len, false);
            }
        } else {
            let order = opening_order(&self.pairs);
            let mut opens = order.iter().map(|&i| &self.pairs[i]).peekable();
            for pair in &self.pairs {
                while let Some(open) = opens.next_if(|p| p.open < pair.close) {
                    emit(open.open, open.len, true);
                }
                emit(pair.close, pair.len, false);
            }
        }
        debug_assert_eq!((bold.depth, italic.depth), (0, 0));
        output.text.push_str(&source[at..]);
        debug_assert_eq!(output.text.len(), visible);
        output
    }
}

fn opening_order(pairs: &[PairRun]) -> Vec<usize> {
    let mut order = vec![0usize; pairs.len()];
    let mut depth = 0;
    let mut first = pairs.len();
    for (i, pair) in pairs.iter().enumerate().rev() {
        while depth != 0 && pairs[order[depth - 1]].open > pair.close {
            depth -= 1;
            first -= 1;
            order[first] = order[depth];
        }
        order[depth] = i;
        depth += 1;
    }
    debug_assert_eq!(first, depth);
    order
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
