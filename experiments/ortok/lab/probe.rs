use super::*;
use std::{cell::Cell, time::Instant};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Original,
    Split,
    Merged,
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Original) };
    static TIMES: Cell<[u64;4]> = const { Cell::new([0;4]) };
}

pub fn begin(mode: Mode) {
    TIMES.set([0; 4]);
    MODE.set(mode);
}

pub fn record(index: usize, clock: Instant) {
    let mut times = TIMES.get();
    times[index] += clock.elapsed().as_nanos() as u64;
    TIMES.set(times);
}

pub fn times() -> [u64; 4] {
    TIMES.get()
}

impl Document {
    pub fn submit_styles(
        &mut self,
        text: &str,
        bold: &[Range<usize>],
        italic: &[Range<usize>],
    ) -> Result<()> {
        let at = self.selection.head;
        ensure!(self.selection == Selection::caret(at) && at.row > 0 && at.byte == 0);
        let row = self.rows.get(at.row).context("无效位置")?;
        ensure!(row.kind == Kind::Paragraph && row.text.is_empty() && row.end == at.row + 1);
        ensure!(!text.is_empty() && !text.contains(['\n', '\r']));
        let styles = [("bold", bold), ("italic", italic)];
        for (_, ranges) in styles {
            let mut end = 0;
            for range in ranges {
                ensure!(
                    end <= range.start
                        && range.start < range.end
                        && text.get(range.clone()).is_some()
                );
                end = range.end;
            }
        }
        self.transact(Change::Structure, |edit| {
            let target = edit.writable(at.row)?;
            ensure!(target.is_empty());
            let clock = Instant::now();
            target.insert(0, text)?;
            for (key, ranges) in styles {
                for range in ranges {
                    target.mark_utf8(range.clone(), key, true)?;
                }
            }
            record(0, clock);
            Ok(Selection::caret(Position {
                row: at.row,
                byte: text.len(),
            }))
        })
    }

    pub fn merge_snapshots(a: &[u8], b: &[u8]) -> Result<Self> {
        let doc = storage::empty();
        doc.import(a)?;
        doc.import(b)?;
        Document::open(doc)
    }

    pub fn submit(&mut self, slice: &Slice) -> Result<()> {
        self.insert_slice(slice, true)
    }
    pub fn reopen(&self) -> Result<Document> {
        let doc = storage::empty();
        doc.import(&self.snapshot()?)?;
        Document::open(doc)
    }
}

pub(super) fn write_fragment(part: &Fragment, target: &LoroText) -> Result<()> {
    let clock = Instant::now();
    let mode = MODE.get();
    let result = if mode == Mode::Original
        || part.kind != Kind::Paragraph
        || !target.is_empty()
        || part.content.iter().any(|run| {
            run.marks
                .keys()
                .any(|key| !matches!(key.as_str(), "bold" | "italic"))
        }) {
        append_delta(target, part.content.iter().map(Run::delta).collect())
    } else {
        bulk(part, target, mode)
    };
    record(0, clock);
    result
}

fn bulk(part: &Fragment, target: &LoroText, mode: Mode) -> Result<()> {
    let mut body = String::with_capacity(part.len());
    for run in &part.content {
        body.push_str(&run.text);
    }
    target.insert(0, &body)?;
    for key in ["bold", "italic"] {
        let mut start = None;
        let mut at = 0;
        for run in &part.content {
            let end = at + run.text.len();
            if run.marks.contains_key(key) {
                if mode == Mode::Split {
                    target.mark_utf8(at..end, key, true)?;
                } else {
                    start.get_or_insert(at);
                }
            } else if let Some(from) = start.take() {
                target.mark_utf8(from..at, key, true)?;
            }
            at = end;
        }
        if let Some(from) = start {
            target.mark_utf8(from..at, key, true)?;
        }
    }
    Ok(())
}
