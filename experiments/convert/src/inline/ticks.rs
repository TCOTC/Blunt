use super::{Located, Openings, boundary, token};
use pulldown_cmark::Event;
use std::ops::Range;

const NONE: usize = usize::MAX;

#[derive(Clone, Copy)]
enum Kind {
    Tag {
        id: usize,
        close: bool,
        quoted: bool,
        original: usize,
    },
    Run {
        at: usize,
        width: usize,
        escaped: bool,
    },
}

struct Atom {
    kind: Kind,
    mate: usize,
}

#[derive(Default)]
struct Next {
    dense: Vec<usize>,
    sparse: Vec<(usize, usize)>,
    limit: usize,
}

impl Next {
    fn slot(&mut self, width: usize) -> &mut usize {
        if width <= self.limit {
            if self.dense.len() <= width {
                self.dense.resize(width + 1, NONE);
            }
            return &mut self.dense[width];
        }
        let index = self
            .sparse
            .iter()
            .position(|&(w, _)| w == width)
            .unwrap_or_else(|| {
                self.sparse.push((width, NONE));
                self.sparse.len() - 1
            });
        &mut self.sparse[index].1
    }

    fn clear(&mut self) {
        self.dense.clear();
        self.sparse.clear();
    }

    fn scope(&mut self, atoms: &mut [Atom], start: usize, end: usize) {
        let mut i = end;
        while i > start {
            i -= 1;
            let atom = &mut atoms[i];
            match atom.kind {
                Kind::Tag { close: true, .. } if atom.mate != NONE => i = atom.mate,
                Kind::Run { width, escaped, .. } => {
                    let old = std::mem::replace(self.slot(width), i);
                    let next = if escaped { *self.slot(width - 1) } else { old };
                    atom.mate = if i < next && next < end { next } else { NONE };
                }
                _ => {}
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Block {
    atoms: Vec<Atom>,
    hidden: bool,
    openings: Openings,
    next: Next,
    ticks: usize,
}

impl Block {
    fn tag(&mut self, raw: &str, hidden: bool) {
        let Some((kind, close)) = token(raw) else {
            return;
        };
        self.hidden |= hidden;
        self.atoms.push(Atom {
            kind: Kind::Tag {
                id: kind,
                close,
                quoted: false,
                original: NONE,
            },
            mate: NONE,
        });
    }

    fn runs(&mut self, source: &str, start: usize, end: usize, code: bool) {
        let mut pos = start;
        let bytes = source.as_bytes();
        while pos < end {
            let Some(delta) = memchr::memchr2(b'`', b'<', &bytes[pos..end]) else {
                break;
            };
            pos += delta;
            if bytes[pos] == b'<' {
                let from = pos;
                pos += 1;
                if code {
                    while pos < end && !matches!(bytes[pos], b'<' | b'>' | b'`') {
                        pos += 1;
                    }
                    if pos < end && bytes[pos] == b'>' {
                        self.tag(&source[from..=pos], true);
                        pos += 1;
                    }
                }
                continue;
            }
            let at = pos;
            while pos < end && bytes[pos] == b'`' {
                pos += 1;
            }
            let escaped = bytes[..at]
                .iter()
                .rev()
                .take_while(|&&c| c == b'\\')
                .count()
                % 2
                == 1;
            self.ticks += pos - at;
            if let Some(Atom {
                kind: Kind::Run {
                    at: before, width, ..
                },
                ..
            }) = self.atoms.last_mut()
                && *before + *width == at
            {
                *width += pos - at;
            } else {
                self.atoms.push(Atom {
                    kind: Kind::Run {
                        at,
                        width: pos - at,
                        escaped,
                    },
                    mate: NONE,
                });
            }
        }
    }

    pub(super) fn observe(
        &mut self,
        source: &str,
        (event, range): &Located,
        shield: &mut Vec<Range<usize>>,
    ) {
        match event {
            Event::InlineHtml(raw) => self.tag(raw, false),
            Event::Code(_) if source.as_bytes().get(range.start) == Some(&b'`') => {
                self.runs(source, range.start, range.end, true)
            }
            Event::Text(_) => self.runs(source, range.start, range.end, false),
            other if boundary(other) => self.finish(shield),
            _ => {}
        }
    }

    pub(super) fn finish(&mut self, shield: &mut Vec<Range<usize>>) {
        if self.hidden {
            self.resolve(shield);
        }
        self.hidden = false;
        self.atoms.clear();
        self.ticks = 0;
    }

    fn mark_quotes(&mut self) -> bool {
        let mut quoted_any = false;
        let len = self.atoms.len();
        self.next.scope(&mut self.atoms, 0, len);
        self.next.clear();
        let mut i = 0;
        while i < len {
            let atom = &self.atoms[i];
            if !matches!(atom.kind, Kind::Run { .. }) || atom.mate == NONE {
                i += 1;
                continue;
            }
            let end = atom.mate;
            let mut depth = 0isize;
            let span = &mut self.atoms[i + 1..end];
            let mut split = None;
            for (offset, atom) in span.iter().enumerate() {
                if let Kind::Tag { close, .. } = atom.kind {
                    if close {
                        depth -= 1;
                    } else if depth < 0 {
                        split = Some(i + 1 + offset);
                        break;
                    } else {
                        depth += 1;
                    }
                }
            }
            if let Some(next) = split {
                i = next;
                continue;
            }
            for inner in span {
                if let Kind::Tag { quoted, .. } = &mut inner.kind {
                    *quoted = true;
                    quoted_any = true;
                }
            }
            i = end + 1;
        }
        quoted_any
    }

    fn pair_tags(&mut self, protect: bool) {
        for i in 0..self.atoms.len() {
            let atom = &mut self.atoms[i];
            let Kind::Tag {
                id,
                close,
                quoted,
                original,
            } = &mut atom.kind
            else {
                continue;
            };
            *original = std::mem::replace(&mut atom.mate, NONE);
            if protect && *quoted {
                continue;
            }
            if !*close {
                self.openings.push(*id, i);
            } else if let Some(open) = self.openings.close(*id) {
                self.atoms[open].mate = i;
                self.atoms[i].mate = open;
            }
        }
        self.openings.clear();
    }

    fn merges_siblings(&self, left: usize, end: usize) -> bool {
        let Kind::Tag {
            original: right, ..
        } = self.atoms[end].kind
        else {
            unreachable!()
        };
        left < right
            && right != NONE
            && self.atoms[left].mate == NONE
            && self.atoms[right].mate == NONE
    }

    fn preserve_boundaries(&mut self) {
        let mut start = 0;
        while start < self.atoms.len() {
            let mut end = start + 1;
            let mut i = start;
            let mut valid = true;
            while i < end {
                let atom = &self.atoms[i];
                if let Kind::Tag {
                    original,
                    quoted,
                    close,
                    ..
                } = atom.kind
                {
                    if original != NONE {
                        end = end.max(original + 1);
                        valid &= quoted || atom.mate != NONE;
                    }
                    if atom.mate != NONE {
                        end = end.max(atom.mate + 1);
                        valid &= close || !self.merges_siblings(original, atom.mate);
                    }
                }
                i += 1;
            }
            if !valid {
                for atom in &mut self.atoms[start..end] {
                    if let Kind::Tag { original, .. } = atom.kind {
                        atom.mate = original;
                    }
                }
            }
            start = end;
        }
    }

    fn resolve(&mut self, shield: &mut Vec<Range<usize>>) {
        self.next.limit = self.ticks.isqrt().max(8);
        let quoted = self.mark_quotes();
        self.pair_tags(false);
        if quoted {
            self.pair_tags(true);
            self.preserve_boundaries();
        }
        let len = self.atoms.len();
        self.next.scope(&mut self.atoms, 0, len);
        for i in 0..len {
            if let Atom {
                kind: Kind::Tag { close: false, .. },
                mate,
            } = self.atoms[i]
                && mate != NONE
            {
                self.next.scope(&mut self.atoms, i + 1, mate);
            }
        }
        self.next.clear();
        let mut i = 0;
        while i < len {
            if let Atom {
                kind: Kind::Run { at, width, escaped },
                mate,
            } = self.atoms[i]
            {
                if mate != NONE {
                    let opening = width - usize::from(escaped);
                    for atom in &self.atoms[i + 1..mate] {
                        if let Kind::Run { at, width, .. } = atom.kind
                            && width == opening
                        {
                            shield.push(at..at + width);
                        }
                    }
                    i = mate + 1;
                    continue;
                }
                if !escaped || width > 1 {
                    shield.push(at + usize::from(escaped)..at + width);
                }
            }
            i += 1;
        }
    }
}
