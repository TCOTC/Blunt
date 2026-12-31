mod grammar;

use blunt_convert::{Error, to_html};
use grammar::{Role, classify};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Separate,
    Adjacent,
}

#[derive(Default)]
pub struct Work {
    pub scanned: usize,
    pub scan_bytes: usize,
    pub rendered: Vec<usize>,
    pub calls: usize,
    pub bytes: usize,
    pub changed: Vec<usize>,
    pub fallback: bool,
}

impl Work {
    fn convert(&mut self, md: &str) -> Result<String, Error> {
        self.calls += 1;
        self.bytes += md.len();
        to_html(md)
    }

    pub fn cover(&self) -> usize {
        match self.changed.as_slice() {
            [] => 0,
            rows => rows[rows.len() - 1] - rows[0] + 1,
        }
    }
}

pub struct Fragments<'a> {
    slots: &'a [Slot],
    pub bytes: usize,
}

impl Fragments<'_> {
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &str> {
        self.slots.iter().map(|slot| slot.html.as_str())
    }
}

pub enum Frame<'a> {
    Local(Fragments<'a>),
    Full(String),
}

pub struct Session {
    mode: Mode,
    cache: Option<Cache>,
}

impl Session {
    pub fn new(mode: Mode) -> Self {
        Self { mode, cache: None }
    }

    pub fn frame(
        &mut self,
        source: &[String],
        edit: Option<usize>,
    ) -> (Result<String, Error>, Work) {
        let (frame, work) = self.update(source, edit);
        let html = frame.map(|frame| match frame {
            Frame::Local(parts) => {
                let mut html = String::with_capacity(parts.bytes);
                html.extend(parts.iter());
                html
            }
            Frame::Full(html) => html,
        });
        (html, work)
    }

    pub fn fragments(&self) -> Option<Fragments<'_>> {
        self.cache.as_ref().map(|cache| Fragments {
            slots: &cache.slots,
            bytes: cache.html_bytes,
        })
    }

    pub fn update(
        &mut self,
        source: &[String],
        edit: Option<usize>,
    ) -> (Result<Frame<'_>, Error>, Work) {
        let mut work = Work::default();
        if edit.is_none() {
            self.cache = Some(Cache::new(source.len()));
        }
        if let Some(cache) = &mut self.cache
            && cache.slots.len() == source.len()
            && edit.is_none_or(|i| i < source.len())
            && cache.update(source, edit, self.mode, &mut work).is_some()
        {
            return (Ok(Frame::Local(self.fragments().unwrap())), work);
        }
        self.cache = None;
        work.fallback = true;
        work.changed.clear();
        (work.convert(&source.join("\n\n")).map(Frame::Full), work)
    }
}

struct Slot {
    role: Role,
    html: String,
    debit: usize,
}

#[derive(Default)]
struct Cache {
    slots: Vec<Slot>,
    definitions: Index,
    readers: Index,
    reference_bound: usize,
    html_bytes: usize,
}

type Index = BTreeMap<String, BTreeSet<usize>>;

fn track<'a>(index: &mut Index, keys: impl Iterator<Item = &'a String>, row: usize, add: bool) {
    for key in keys {
        if add {
            index.entry(key.clone()).or_default().insert(row);
        } else if let Some(rows) = index.get_mut(key) {
            rows.remove(&row);
            if rows.is_empty() {
                index.remove(key);
            }
        }
    }
}

impl Cache {
    fn new(count: usize) -> Self {
        let slots = (0..count)
            .map(|_| Slot {
                role: Role::Definitions(BTreeMap::new()),
                html: String::new(),
                debit: 0,
            })
            .collect();
        Self {
            slots,
            ..Self::default()
        }
    }

    fn winner(&self, key: &str) -> Option<&str> {
        let row = *self.definitions.get(key)?.first()?;
        let Role::Definitions(lines) = &self.slots[row].role else {
            unreachable!()
        };
        lines.get(key).map(String::as_str)
    }

    fn invalidate(
        &mut self,
        source: &[String],
        edit: Option<usize>,
        work: &mut Work,
    ) -> Option<BTreeSet<usize>> {
        let mut dirty = BTreeSet::new();
        let mut before = BTreeMap::new();
        let start = edit.unwrap_or(0);
        let mut context = start
            .checked_sub(1)
            .and_then(|i| self.slots[i].role.outgoing());
        for (i, text) in source.iter().enumerate().skip(start) {
            work.scanned += 1;
            work.scan_bytes += text.len();
            if i + 1 < source.len() && text.ends_with('\n') {
                return None;
            }
            let next = classify(i, text, context)?;
            let old = &self.slots[i].role;
            dirty.insert(i);
            for (add, role) in [(false, old), (true, &next)] {
                match role {
                    Role::Fence { owner, .. } => {
                        dirty.insert(*owner);
                    }
                    Role::Paragraph(keys) => track(&mut self.readers, keys.keys(), i, add),
                    Role::Definitions(lines) => {
                        for key in lines.keys() {
                            before
                                .entry(key.clone())
                                .or_insert_with(|| self.winner(key).map(str::to_owned));
                        }
                        track(&mut self.definitions, lines.keys(), i, add);
                    }
                }
            }
            context = next.outgoing();
            let stable = context == old.outgoing();
            self.slots[i].role = next;
            if edit.is_some() && stable {
                break;
            }
        }
        for (key, previous) in before {
            if !grammar::same_winner(previous.as_deref(), self.winner(&key))
                && let Some(readers) = self.readers.get(&key)
            {
                dirty.extend(readers);
            }
        }
        Some(dirty)
    }

    fn check_budget(&mut self, dirty: &BTreeSet<usize>) -> Option<()> {
        for &i in dirty {
            let slot = &self.slots[i];
            self.reference_bound = self.reference_bound.checked_sub(slot.debit)?;
            self.html_bytes = self.html_bytes.checked_sub(slot.html.len())?;
        }
        for &i in dirty {
            let debit = match &self.slots[i].role {
                Role::Paragraph(keys) => keys.iter().try_fold(0usize, |total, (key, count)| {
                    let len = self.winner(key).map_or(0, str::len);
                    total.checked_add(count.checked_mul(len)?)
                })?,
                _ => 0,
            };
            self.reference_bound = self.reference_bound.checked_add(debit)?;
            if self.reference_bound >= 100_000 {
                return None;
            }
            self.slots[i].debit = debit;
        }
        Some(())
    }

    fn single_key(&self, i: usize) -> Option<&str> {
        let Role::Paragraph(keys) = &self.slots[i].role else {
            return None;
        };
        let mut winners = keys.keys().filter(|k| self.winner(k).is_some());
        let first = winners.next()?;
        winners.next().is_none().then_some(first.as_str())
    }

    fn update(
        &mut self,
        source: &[String],
        edit: Option<usize>,
        mode: Mode,
        work: &mut Work,
    ) -> Option<()> {
        let dirty = self.invalidate(source, edit, work)?;
        self.check_budget(&dirty)?;
        let mut queue = dirty.into_iter().peekable();
        while let Some(start) = queue.next() {
            let mut end = start + 1;
            if mode != Mode::Separate
                && let Some(key) = self.single_key(start)
            {
                while queue.peek() == Some(&end) && self.single_key(end) == Some(key) {
                    queue.next();
                    end += 1;
                }
            }
            let md = match &self.slots[start].role {
                Role::Paragraph(keys) => {
                    let mut md = source[start..end].join("\n\n");
                    for raw in keys.keys().filter_map(|k| self.winner(k)) {
                        md.push_str("\n\n");
                        md.push_str(raw);
                    }
                    md
                }
                Role::Fence { owner, .. } if *owner == start => {
                    let mut stop = end;
                    while stop < source.len() && self.slots[stop - 1].role.outgoing() == Some(start)
                    {
                        stop += 1;
                    }
                    source[start..stop].join("\n\n")
                }
                _ => {
                    self.publish(start, String::new(), work)?;
                    continue;
                }
            };
            work.rendered.extend(start..end);
            let output = work.convert(&md).ok()?;
            if end == start + 1 {
                self.publish(start, output, work)?;
            } else {
                let mut rows = output.split_inclusive('\n');
                for i in start..end {
                    let line = rows.next()?;
                    if !line.starts_with("<p>") || !line.ends_with("</p>\n") {
                        return None;
                    }
                    self.publish(i, line.to_owned(), work)?;
                }
                if rows.next().is_some() {
                    return None;
                }
            }
        }
        Some(())
    }

    fn publish(&mut self, i: usize, html: String, work: &mut Work) -> Option<()> {
        self.html_bytes = self.html_bytes.checked_add(html.len())?;
        if self.html_bytes > 1024 * 1024 {
            return None;
        }
        if self.slots[i].html != html {
            self.slots[i].html = html;
            work.changed.push(i);
        }
        Some(())
    }
}
