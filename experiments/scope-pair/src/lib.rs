mod runs;
mod tags;

pub use runs::Layout;
use tags::ELEMENTS;

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Open(u8),
    Close(u8),
    Tick,
    Escaped,
    Hidden,
}

#[derive(Clone, Copy, Debug)]
struct Atom {
    at: u32,
    mate: u32,
    len: u16,
    kind: Kind,
}

impl Atom {
    fn width(self, source: &[u8]) -> usize {
        if self.len < u16::MAX {
            return self.len as usize;
        }
        let suffix = &source[self.at as usize..];
        match self.kind {
            Kind::Tick | Kind::Escaped => suffix.iter().take_while(|&&b| b == b'`').count(),
            _ => memchr::memchr(b'>', suffix).map_or(suffix.len(), |end| end + 1),
        }
    }

    fn push(atoms: &mut Vec<Self>, at: usize, len: usize, kind: Kind) {
        atoms.push(Self {
            at: at as u32,
            mate: NONE,
            len: len.min(u16::MAX as usize) as u16,
            kind,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ambiguity {
    TagsFirst,
    PreserveAnchors,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Open {
        name: &'static str,
        at: usize,
        end: usize,
        close: usize,
    },
    Close {
        name: &'static str,
        at: usize,
        end: usize,
    },
    Code {
        open: usize,
        close: usize,
        width: usize,
    },
    Literal {
        at: usize,
        width: usize,
    },
}

pub struct Plan<'a> {
    source: &'a [u8],
    atoms: Vec<Atom>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLong;

pub fn pair(inline: &str, layout: Layout, ambiguity: Ambiguity) -> Result<Plan<'_>, TooLong> {
    let source = inline.as_bytes();
    if source.len() > u32::MAX as usize {
        return Err(TooLong);
    }
    let mut atoms = Vec::new();
    let mut cursor = 0;
    let mut tags = 0;
    while let Some(skip) = memchr::memchr2(b'`', b'<', &source[cursor..]) {
        let at = cursor + skip;
        let escaped = source[..at]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count()
            % 2
            == 1;
        cursor = at + 1;
        if source[at] == b'`' {
            while source.get(cursor) == Some(&b'`') {
                cursor += 1;
            }
            let kind = if escaped { Kind::Escaped } else { Kind::Tick };
            Atom::push(&mut atoms, at, cursor - at, kind);
        } else if !escaped && let Some((kind, end)) = tags::scan(source, cursor) {
            Atom::push(&mut atoms, at, end - at, kind);
            cursor = end;
            tags += 1;
        }
    }
    let unresolved = tags != 0 && tags::pair(&mut atoms) * 2 != tags;
    if atoms.len() - tags > 1 {
        if unresolved
            && ambiguity == Ambiguity::PreserveAnchors
            && let Some(candidate) = tags::prefer_visible(source, &mut atoms, layout)
        {
            atoms = candidate;
        } else {
            runs::assign(source, &mut atoms, layout);
        }
    }
    Ok(Plan { source, atoms })
}

impl Plan<'_> {
    pub fn events(&self) -> impl Iterator<Item = Event> + '_ {
        let mut i = 0;
        std::iter::from_fn(move || {
            while let Some(&atom) = self.atoms.get(i) {
                i += 1;
                let at = atom.at as usize;
                let width = atom.width(self.source);
                let end = at + width;
                let mate = atom.mate as usize;
                match atom.kind {
                    Kind::Open(id) if atom.mate != NONE => {
                        return Some(Event::Open {
                            name: ELEMENTS[id as usize],
                            at,
                            end,
                            close: self.atoms[mate].at as usize,
                        });
                    }
                    Kind::Close(id) if atom.mate != NONE => {
                        return Some(Event::Close {
                            name: ELEMENTS[id as usize],
                            at,
                            end,
                        });
                    }
                    Kind::Tick | Kind::Escaped => {
                        let escape = usize::from(atom.kind == Kind::Escaped);
                        if width == escape {
                            continue;
                        }
                        if atom.mate != NONE {
                            i = mate + 1;
                            return Some(Event::Code {
                                open: at + escape,
                                close: self.atoms[mate].at as usize,
                                width: width - escape,
                            });
                        }
                        return Some(Event::Literal {
                            at: at + escape,
                            width: width - escape,
                        });
                    }
                    _ => {}
                }
            }
            None
        })
    }
}
