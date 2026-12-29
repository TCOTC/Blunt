use super::{Atom, Kind, Layout, NONE, runs};

pub(super) const ELEMENTS: [&str; 8] = ["u", "ins", "sup", "sub", "kbd", "mark", "samp", "var"];

pub(super) fn scan(source: &[u8], mut pos: usize) -> Option<(Kind, usize)> {
    let closing = source.get(pos) == Some(&b'/');
    pos += usize::from(closing);
    let start = pos;
    while source.get(pos).is_some_and(u8::is_ascii_alphabetic) {
        pos += 1;
    }
    let name = &source[start..pos];
    let id = ELEMENTS
        .iter()
        .position(|s| name.eq_ignore_ascii_case(s.as_bytes()))? as u8;
    while source.get(pos).is_some_and(u8::is_ascii_whitespace) {
        pos += 1;
    }
    (source.get(pos) == Some(&b'>')).then_some((
        if closing {
            Kind::Close(id)
        } else {
            Kind::Open(id)
        },
        pos + 1,
    ))
}

fn unwind(atoms: &mut [Atom], heads: &mut [u32], from: u32) {
    for head in heads {
        while *head != NONE && *head >= from {
            *head = std::mem::replace(&mut atoms[*head as usize].mate, NONE);
        }
    }
}

pub(super) fn pair(atoms: &mut [Atom]) -> usize {
    let mut heads = [NONE; ELEMENTS.len()];
    let mut pairs = 0;
    for i in 0..atoms.len() {
        match atoms[i].kind {
            Kind::Open(id) => {
                atoms[i].mate = std::mem::replace(&mut heads[id as usize], i as u32);
            }
            Kind::Close(id) => {
                atoms[i].mate = NONE;
                let top = heads[id as usize];
                if top == NONE {
                    continue;
                }
                if heads.iter().any(|&h| h != NONE && h > top) {
                    unwind(atoms, &mut heads, top);
                    continue;
                }
                let open = &mut atoms[top as usize];
                heads[id as usize] = std::mem::replace(&mut open.mate, i as u32);
                atoms[i].mate = top;
                pairs += 1;
            }
            _ => {}
        }
    }
    unwind(atoms, &mut heads, 0);
    pairs
}

fn is_tag(kind: Kind) -> bool {
    matches!(kind, Kind::Open(_) | Kind::Close(_))
}

struct Boundaries {
    unmatched: [bool; ELEMENTS.len()],
    nearest: u32,
}

impl Boundaries {
    fn new() -> Self {
        Self {
            unmatched: [false; ELEMENTS.len()],
            nearest: NONE,
        }
    }

    fn enter(&mut self, id: u8, i: usize, mate: u32, scratch: &mut Atom) {
        let available = &mut self.unmatched[id as usize];
        if mate == NONE {
            *available = true;
        } else if !*available {
            scratch.mate = std::mem::replace(&mut self.nearest, i as u32);
        }
    }

    fn leave(&mut self, mate: u32, scratch: &[Atom]) {
        if mate != NONE && mate == self.nearest {
            self.nearest = scratch[mate as usize].mate;
        }
    }
}

fn restrict_candidates(raw: &mut [Atom], alt: &mut [Atom]) {
    let mut open = Boundaries::new();
    for (i, a) in raw.iter_mut().enumerate() {
        match a.kind {
            Kind::Open(id) => open.enter(id, i, a.mate, &mut alt[i]),
            Kind::Close(_) => open.leave(a.mate, alt),
            _ => a.mate = open.nearest,
        }
    }

    let mut close = Boundaries::new();
    for (i, a) in raw.iter().enumerate().rev() {
        match a.kind {
            Kind::Close(id) => close.enter(id, i, a.mate, &mut alt[i]),
            Kind::Open(_) => close.leave(a.mate, alt),
            _ if alt[i].mate != NONE => {
                let end = alt[i].mate;
                let start = raw[end as usize].mate;
                if end >= close.nearest || (start != NONE && start as usize > i) {
                    alt[i].mate = NONE;
                }
            }
            _ => {}
        }
    }
    for atom in raw {
        if !is_tag(atom.kind) {
            atom.mate = NONE;
        }
    }
}

fn conserved(raw: &[Atom], alt: &[Atom], i: usize) -> bool {
    let before = raw[i].mate;
    if before == NONE {
        return true;
    }
    let a = alt[i];
    let b = alt[before as usize];
    match (a.kind == Kind::Hidden, b.kind == Kind::Hidden) {
        (true, true) => a.mate == b.mate,
        (false, false) => a.mate == before,
        _ => {
            let visible = if a.kind == Kind::Hidden { b } else { a };
            visible.mate != NONE && raw[visible.mate as usize].mate == NONE
        }
    }
}

fn hide_code(alt: &mut [Atom]) {
    let mut cursor = 0;
    while cursor < alt.len() {
        let atom = alt[cursor];
        if matches!(atom.kind, Kind::Tick | Kind::Escaped) && atom.mate != NONE {
            let end = atom.mate as usize;
            for covered in &mut alt[cursor + 1..=end] {
                if is_tag(covered.kind) {
                    covered.kind = Kind::Hidden;
                    covered.mate = cursor as u32;
                } else {
                    covered.mate = NONE;
                }
            }
            cursor = end + 1;
        } else {
            cursor += 1;
        }
    }
}

fn select(atoms: &[Atom], alt: &mut [Atom]) -> bool {
    let mut start = 0;
    let mut changed = false;
    while start < atoms.len() {
        let mut end = start + 1;
        let mut valid = true;
        let mut better = false;
        let mut i = start;
        while i < end {
            let a = atoms[i];
            let b = alt[i];
            for j in [a.mate, b.mate] {
                if j != NONE {
                    end = end.max(j as usize + 1);
                }
            }
            if is_tag(a.kind) {
                valid &= conserved(atoms, alt, i);
                better |= a.mate == NONE && is_tag(b.kind) && b.mate != NONE;
            }
            i += 1;
        }
        if better && valid {
            changed = true;
            for (candidate, raw) in alt[start..end].iter_mut().zip(&atoms[start..end]) {
                if candidate.kind == Kind::Hidden {
                    candidate.kind = raw.kind;
                    candidate.mate = NONE;
                }
            }
        } else {
            alt[start..end].copy_from_slice(&atoms[start..end]);
        }
        start = end;
    }
    changed
}

pub(super) fn prefer_visible(
    source: &[u8],
    atoms: &mut [Atom],
    layout: Layout,
) -> Option<Vec<Atom>> {
    let mut alt = atoms.to_vec();
    runs::flat(source, &mut alt);
    restrict_candidates(atoms, &mut alt);
    hide_code(&mut alt);
    pair(&mut alt);
    if !select(atoms, &mut alt) {
        return None;
    }
    runs::assign(source, &mut alt, layout);
    hide_code(&mut alt);
    (0..atoms.len())
        .all(|i| !is_tag(atoms[i].kind) || conserved(atoms, &alt, i))
        .then_some(alt)
}
