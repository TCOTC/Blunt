#[path = "../../../convert/examples/edits/mod.rs"]
mod edits;

use anyhow::{Result, ensure};
use edits::{Mode, Session};
use ortok_notes::{
    document::{Document, Selection},
    storage,
};
use std::borrow::Cow;

pub(super) struct Rendered {
    pub html: String,
    pub fallback: bool,
}

impl Rendered {
    pub fn single(slots: &[String]) -> Result<Self> {
        ensure!(slots.len() == 1);
        let (html, work) = Session::new(Mode::Adjacent).frame(slots, None);
        let html = html?;
        ensure!(work.scanned == 1 && work.calls == 1 && work.bytes == slots[0].len());
        ensure!(work.cover() == usize::from(!work.fallback));
        ensure!(
            html.len() <= 8 * 1024 * 1024,
            "Ortok HTML input exceeds 8 MiB"
        );
        Ok(Self {
            html,
            fallback: work.fallback,
        })
    }

    pub fn note_html(&self) -> Cow<'_, str> {
        if !self.html.contains("<br />\n") {
            return Cow::Borrowed(&self.html);
        }
        let mut compact = String::with_capacity(self.html.len());
        for line in self.html.split_inclusive('\n') {
            compact.push_str(if line.ends_with("<br />\n") {
                &line[..line.len() - 1]
            } else {
                line
            });
        }
        Cow::Owned(compact)
    }
}

pub(super) fn reopen(doc: &Document) -> Result<Document> {
    let store = storage::empty();
    store.import(&doc.snapshot()?)?;
    let mut saved = Document::open(store)?;
    assert_eq!(saved.rows(), doc.rows());
    assert!(!saved.can_replay(false) && !saved.can_replay(true));
    saved.selection = doc.selection;
    Ok(saved)
}

pub(super) fn replay(
    doc: &mut Document,
    redo: bool,
    target: &Document,
    expected: Selection,
) -> Result<()> {
    let revision = doc.revision();
    assert!(doc.can_replay(redo));
    doc.selection = Selection::default();
    assert_ne!(doc.selection, expected);
    doc.replay(redo)?;
    assert_eq!(doc.revision(), revision + 1);
    assert_eq!(doc.selection, expected);
    assert_eq!(doc.rows(), target.rows());
    reopen(doc)?;
    Ok(())
}
