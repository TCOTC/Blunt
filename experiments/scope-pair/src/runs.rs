use super::{Atom, Kind, NONE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Jump,
    Rollback,
}

struct Next {
    short: [u32; 16],
    dense: Vec<u32>,
    sparse: Vec<(u32, u32)>,
    threshold: usize,
}

impl Next {
    fn new(bytes: usize) -> Self {
        Self {
            short: [NONE; 16],
            dense: Vec::new(),
            sparse: Vec::new(),
            threshold: bytes.isqrt(),
        }
    }

    fn slot(&mut self, width: usize) -> &mut u32 {
        if width < self.short.len() {
            return &mut self.short[width];
        }
        if width <= self.threshold {
            if self.dense.len() <= width {
                self.dense.resize(width + 1, NONE);
            }
            return &mut self.dense[width];
        }
        let i = self
            .sparse
            .iter()
            .position(|&(w, _)| w as usize == width)
            .unwrap_or_else(|| {
                self.sparse.push((width as u32, NONE));
                self.sparse.len() - 1
            });
        &mut self.sparse[i].1
    }

    fn insert(&mut self, atom: &mut Atom, source: &[u8], i: usize, end: usize) -> (u32, u32) {
        let width = atom.width(source);
        let prior = std::mem::replace(self.slot(width), i as u32);
        let next = if atom.kind == Kind::Escaped {
            *self.slot(width - 1)
        } else {
            prior
        };
        atom.mate = if i < next as usize && (next as usize) < end {
            next
        } else {
            NONE
        };
        (width as u32, prior)
    }
}

fn scope(source: &[u8], atoms: &mut [Atom], next: &mut Next, begin: usize, end: usize) {
    let mut i = end;
    while i > begin {
        i -= 1;
        let atom = &mut atoms[i];
        match atom.kind {
            Kind::Close(_) if atom.mate != NONE => i = atom.mate as usize,
            Kind::Tick | Kind::Escaped => {
                next.insert(atom, source, i, end);
            }
            _ => {}
        }
    }
}

pub(super) fn flat(source: &[u8], atoms: &mut [Atom]) {
    let mut next = Next::new(source.len());
    for i in (0..atoms.len()).rev() {
        let end = atoms.len();
        if matches!(atoms[i].kind, Kind::Tick | Kind::Escaped) {
            next.insert(&mut atoms[i], source, i, end);
        }
    }
}

pub(super) fn assign(source: &[u8], atoms: &mut [Atom], layout: Layout) {
    let mut next = Next::new(source.len());
    let n = atoms.len();
    match layout {
        Layout::Jump => {
            scope(source, atoms, &mut next, 0, n);
            for i in 0..n {
                if let Atom {
                    kind: Kind::Open(_),
                    mate,
                    ..
                } = atoms[i]
                    && mate != NONE
                {
                    scope(source, atoms, &mut next, i + 1, mate as usize);
                }
            }
        }
        Layout::Rollback => {
            let mut parents = Vec::new();
            let mut restore = Vec::new();
            for i in (0..n).rev() {
                let atom = &mut atoms[i];
                match atom.kind {
                    Kind::Close(_) if atom.mate != NONE => parents.push((i, restore.len())),
                    Kind::Open(_) if atom.mate != NONE => {
                        if let Some((_, base)) = parents.pop() {
                            for (width, before) in restore.drain(base..).rev() {
                                *next.slot(width as usize) = before;
                            }
                        }
                    }
                    Kind::Tick | Kind::Escaped => {
                        let end = parents.last().map_or(n, |&(end, _)| end);
                        let change = next.insert(atom, source, i, end);
                        if !parents.is_empty() {
                            restore.push(change);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
