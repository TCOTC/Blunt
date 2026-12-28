use unicode_general_category::{GeneralCategory, get_general_category};

mod cjk;
pub mod inline;
pub mod styled;
pub mod transitions;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mark {
    pub open: usize,
    pub close: usize,
    pub width: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PairRun {
    pub open: usize,
    pub close: usize,
    pub len: usize,
}

impl PairRun {
    pub fn expand(self, mut emit: impl FnMut(Mark)) {
        let mut consumed = 0;
        while consumed < self.len {
            let width = 2.min(self.len - consumed);
            emit(Mark {
                open: self.open + self.len - consumed - width,
                close: self.close + consumed,
                width,
            });
            consumed += width;
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub enum Policy {
    #[default]
    Flanking,
    IgnorePunctuation,
    Cjk,
}

fn whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0c')
        || (!c.is_ascii() && get_general_category(c) == GeneralCategory::SpaceSeparator)
}

fn punctuation(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_punctuation()
    } else {
        matches!(
            get_general_category(c).abbreviation().as_bytes()[0],
            b'P' | b'S'
        )
    }
}

impl Policy {
    fn directions(self, before: char, after: char, base: Option<char>) -> (bool, bool) {
        if matches!(self, Self::Cjk) {
            return cjk::directions(before, after, base);
        }
        let left_space = whitespace(before);
        let right_space = whitespace(after);
        if left_space || right_space || matches!(self, Self::IgnorePunctuation) {
            return (!right_space, !left_space);
        }
        let left = punctuation(before);
        let right = punctuation(after);
        (!right || left, !left || right)
    }
}

struct Opener {
    start: usize,
    end: usize,
    link: usize,
}

impl Opener {
    fn new(start: usize, end: usize, class: usize, previous: usize) -> Self {
        const { assert!(size_of::<Self>() >= 8) };
        debug_assert!(previous <= usize::MAX >> 3 && class < 6);
        Self {
            start,
            end,
            link: previous << 3 | class,
        }
    }

    fn class(&self) -> usize {
        self.link & 7
    }

    fn previous(&self) -> usize {
        self.link >> 3
    }
}

pub const SCAN: u8 = 0;
pub const BOUNDED: u8 = 1;
pub const INDEXED: u8 = 2;

pub type Paragraph = Parser<INDEXED>;

#[derive(Default)]
pub struct Parser<const SEARCH: u8> {
    policy: Policy,
    offset: usize,
    before: Option<char>,
    base: Option<char>,
    pending: usize,
    stack: Vec<Opener>,
    positions: [usize; 6],
}

impl<const SEARCH: u8> Parser<SEARCH> {
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            ..Self::default()
        }
    }

    pub fn stable_end(&self) -> usize {
        self.stack
            .first()
            .map_or(self.offset - self.pending, |o| o.start)
    }

    pub fn stack_bytes(&self) -> usize {
        self.stack.capacity() * size_of::<Opener>()
    }

    pub fn push(&mut self, chunk: &str, mut emit: impl FnMut(Mark)) {
        self.push_runs(chunk, |pair| pair.expand(&mut emit));
    }

    pub fn push_runs(&mut self, mut chunk: &str, mut emit: impl FnMut(PairRun)) {
        const { assert!(matches!(SEARCH, SCAN | BOUNDED | INDEXED)) };
        while !chunk.is_empty() {
            let stars = chunk.as_bytes().iter().take_while(|&&b| b == b'*').count();
            self.pending += stars;
            self.offset += stars;
            chunk = &chunk[stars..];
            let Some(next) = chunk.chars().next() else {
                break;
            };
            let follows_run = self.pending != 0;
            if follows_run {
                self.resolve(next, &mut emit);
            }
            let len = chunk.find('*').unwrap_or(chunk.len());
            let mut chars = chunk[..len].chars().rev();
            let last = chars.next();
            self.base = if matches!(last, Some('\u{fe00}'..='\u{fe0e}')) {
                chars
                    .next()
                    .or(if follows_run { Some('*') } else { self.before })
            } else {
                None
            };
            self.before = last;
            self.offset += len;
            chunk = &chunk[len..];
        }
    }

    pub fn finish(self, mut emit: impl FnMut(Mark)) {
        self.finish_runs(|pair| pair.expand(&mut emit));
    }

    pub fn finish_runs(mut self, mut emit: impl FnMut(PairRun)) {
        if self.pending != 0 {
            self.resolve(' ', &mut emit);
        }
    }

    fn resolve(&mut self, after: char, emit: &mut impl FnMut(PairRun)) {
        let len = std::mem::take(&mut self.pending);
        let mut cursor = self.offset - len;
        let (open, close) = self
            .policy
            .directions(self.before.unwrap_or(' '), after, self.base);
        if close {
            while cursor < self.offset {
                let Some(index) = self.matching_opener(len % 3, open, cursor) else {
                    break;
                };
                while self.stack.len() > index + 1 {
                    self.pop();
                }
                let opener = &mut self.stack[index];
                let width = (opener.end - opener.start).min(self.offset - cursor);
                opener.end -= width;
                emit(PairRun {
                    open: opener.end,
                    close: cursor,
                    len: width,
                });
                cursor += width;
                if opener.end == opener.start {
                    self.pop();
                }
            }
        }
        if open && cursor < self.offset {
            let class = len % 3 + 3 * usize::from(close);
            let previous = if SEARCH == INDEXED {
                self.positions[class]
            } else {
                0
            };
            self.stack
                .push(Opener::new(cursor, self.offset, class, previous));
            if SEARCH == INDEXED {
                self.positions[class] = self.stack.len();
            }
        }
    }

    fn matching_opener(
        &mut self,
        remainder: usize,
        can_open: bool,
        cursor: usize,
    ) -> Option<usize> {
        let top = self.stack.last()?;
        let eligible =
            |class: usize| remainder == 0 || (!can_open && class < 3) || class % 3 + remainder != 3;
        if SEARCH == SCAN {
            return self
                .stack
                .iter()
                .rposition(|opener| eligible(opener.class()));
        }
        if SEARCH == BOUNDED {
            let floor = &mut self.positions[remainder + 3 * usize::from(can_open)];
            for (index, opener) in self.stack.iter().enumerate().rev() {
                if opener.start < *floor {
                    break;
                }
                if eligible(opener.class()) {
                    return Some(index);
                }
            }
            *floor = cursor;
            return None;
        }
        if eligible(top.class()) {
            return Some(self.stack.len() - 1);
        }
        self.positions
            .iter()
            .enumerate()
            .filter_map(|(class, &head)| eligible(class).then_some(head))
            .max()?
            .checked_sub(1)
    }

    fn pop(&mut self) {
        let opener = self.stack.pop().unwrap();
        if SEARCH == INDEXED {
            self.positions[opener.class()] = opener.previous();
        }
    }
}
