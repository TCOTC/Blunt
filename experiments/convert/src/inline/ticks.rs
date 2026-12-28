use super::{Located, Openings, scoped, token};
use pulldown_cmark::Event;

enum Atom {
    Tag {
        kind: usize,
        close: bool,
        hidden: bool,
        paired: bool,
    },
    Run {
        at: usize,
        width: usize,
        escaped: bool,
    },
}

#[derive(Default)]
pub(super) struct Block {
    atoms: Vec<Atom>,
    hidden: bool,
    openings: Openings,
    parents: Vec<(usize, usize)>,
    restore: Vec<(usize, Option<usize>)>,
    next: Vec<Option<usize>>,
    partners: Vec<Option<usize>>,
}

impl Block {
    fn tag(&mut self, raw: &str, hidden: bool) {
        let Some((kind, close)) = token(raw) else {
            return;
        };
        self.hidden |= hidden;
        if close
            && !hidden
            && let [
                ..,
                Atom::Tag {
                    kind: previous,
                    close: true,
                    hidden: true,
                    ..
                },
                Atom::Run { .. },
            ] = self.atoms.as_slice()
            && *previous == kind
        {
            self.atoms.remove(self.atoms.len() - 2);
        }
        self.atoms.push(Atom::Tag {
            kind,
            close,
            hidden,
            paired: false,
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
            self.atoms.push(Atom::Run {
                at,
                width: pos - at,
                escaped,
            });
        }
    }

    pub(super) fn observe(
        &mut self,
        source: &str,
        (event, range): &Located,
        literal: &mut Vec<usize>,
    ) {
        match event {
            Event::InlineHtml(raw) => self.tag(raw, false),
            Event::Code(_) => self.runs(source, range.start, range.end, true),
            Event::Text(_) => self.runs(source, range.start, range.end, false),
            Event::Start(tag) if !scoped(tag.to_end()) => self.finish(literal),
            Event::End(tag) if !scoped(*tag) => self.finish(literal),
            _ => {}
        }
    }

    fn finish(&mut self, literal: &mut Vec<usize>) {
        if self.hidden {
            self.resolve(literal);
        }
        self.hidden = false;
        self.atoms.clear();
    }

    fn resolve(&mut self, literal: &mut Vec<usize>) {
        let openings = &mut self.openings;
        for i in 0..self.atoms.len() {
            if let Atom::Tag { kind, close, .. } = self.atoms[i] {
                if !close {
                    openings.push(kind, 0, i);
                } else if let Some(open) = openings.close(kind, 0) {
                    for index in [open, i] {
                        if let Atom::Tag { paired, .. } = &mut self.atoms[index] {
                            *paired = true;
                        }
                    }
                }
            }
        }
        openings.stack.clear();
        openings.last.fill(None);
        let parents = &mut self.parents;
        let next = &mut self.next;
        let partners = &mut self.partners;
        partners.resize(self.atoms.len(), None);
        for (i, atom) in self.atoms.iter().enumerate().rev() {
            match atom {
                Atom::Tag {
                    close: true,
                    paired: true,
                    ..
                } => parents.push((i, self.restore.len())),
                Atom::Tag {
                    close: false,
                    paired: true,
                    ..
                } => {
                    let (_, base) = parents.pop().expect("paired element");
                    while self.restore.len() > base {
                        let (width, previous) = self.restore.pop().unwrap();
                        next[width] = previous;
                    }
                }
                Atom::Run { width, .. } => {
                    if next.len() <= *width {
                        next.resize(*width + 1, None);
                    }
                    let previous = next[*width].replace(i);
                    partners[i] = if let Some(&(end, _)) = parents.last() {
                        self.restore.push((*width, previous));
                        previous.filter(|&j| j < end)
                    } else {
                        previous
                    };
                }
                _ => {}
            }
        }
        next.clear();
        let mut i = 0;
        while i < self.atoms.len() {
            if let Atom::Run {
                at, escaped: false, ..
            } = self.atoms[i]
            {
                if let Some(end) = partners[i] {
                    i = end + 1;
                    continue;
                }
                literal.push(at);
            }
            i += 1;
        }
    }
}
