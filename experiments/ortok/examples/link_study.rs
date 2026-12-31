#[path = "../../convert/examples/edits/mod.rs"]
mod edits;

use anyhow::{Context, Result, ensure};
use edits::{Frame, Mode, Session, Work};
use ortok_notes::{
    block::WebAddress,
    document::{Document, Position, Selection, transfer::Slice},
    storage,
};

const ROW: usize = 2;
const SLOT: usize = 1;
const TEXT: &str = "前🌏e\u{301} 键盘 末";
const LEFT: &str = "前🌏e\u{301} ";
const RIGHT: &str = "前🌏e\u{301} 键盘";
const START: &str = "[Straße]: /a\n[STRASSE]: /b";
const SHADOW: &str = "[Straße]: /a\n[STRASSE]: /c";
const ACTIVE: &str = "[Straße]: /x\n[STRASSE]: /c";
const PROMOTED: &str = "[gone]: /x\n[STRASSE]: /c";
const CASE: &str = "[gone]: /x\n[strasse]: /c";

fn address(path: &str) -> WebAddress {
    WebAddress::parse(&format!("https://example.test{path}")).unwrap()
}

fn pos(row: usize, prefix: &str) -> Position {
    Position {
        row,
        byte: prefix.len(),
    }
}

fn restore(snapshot: &[u8], selection: Selection) -> Result<Document> {
    let store = storage::empty();
    store.import(snapshot)?;
    let mut doc = Document::open(store)?;
    doc.selection = selection;
    ensure!(!doc.can_replay(false) && !doc.can_replay(true));
    Ok(doc)
}

fn reverse() -> Selection {
    Selection {
        anchor: pos(ROW, RIGHT),
        head: pos(ROW, LEFT),
    }
}

fn inside() -> Selection {
    Selection::caret(pos(ROW, "前🌏e\u{301} 键"))
}

fn valid_target(doc: &Document, previous: &WebAddress) -> bool {
    let Some(row) = doc.rows().get(ROW) else {
        return false;
    };
    let selected = doc.selection == reverse();
    let caret = doc.selection == inside();
    row.text == TEXT
        && (selected || caret)
        && row.spans.len() == 1
        && row.spans[0].range == (LEFT.len()..RIGHT.len())
        && row.spans[0].href.as_ref() == Some(previous)
        && doc.web_link() == Some(previous)
}

fn projected_target<'a>(
    mut paragraphs: impl Iterator<Item = &'a str>,
) -> Option<(WebAddress, usize)> {
    let first = paragraphs.next()?;
    if first != "<p>首段</p>\n" {
        return None;
    }
    let row = paragraphs.next()?;
    let path = row
        .strip_prefix("<p>前🌏e\u{301} <a href=\"")?
        .strip_suffix("\">键盘</a> 末</p>\n")?;
    if !matches!(path, "/a" | "/x" | "/c") {
        return None;
    }
    Some((address(path), first.len() + row.len()))
}

#[derive(Clone, Copy)]
enum Action {
    Edit(&'static str),
    Undo,
    Redo,
}

fn write(doc: &mut Document, action: Action, target: &WebAddress) -> Result<()> {
    match action {
        Action::Edit(_) => doc.set_web_link(Some(target)),
        Action::Undo => doc.replay(false),
        Action::Redo => doc.replay(true),
    }
}

struct Trial {
    doc: Document,
    parser: Session,
    source: Vec<String>,
    history: Vec<(&'static str, WebAddress)>,
    at: usize,
    phase: Phase,
}

enum Phase {
    Ready(u64),
    Pending {
        revision: u64,
        action: Action,
        next: usize,
        href: WebAddress,
    },
    Invalid,
}

impl Trial {
    fn prepare(&mut self, action: Action) -> Result<(usize, Work, usize)> {
        let Phase::Ready(revision) = self.phase else {
            anyhow::bail!("pending edit or new baseline required")
        };
        ensure!(self.doc.revision() == revision);
        let (next, text) = match action {
            Action::Edit(text) => {
                ensure!(text != self.history[self.at].0);
                (self.at + 1, text)
            }
            Action::Undo => {
                let i = self.at.checked_sub(1).context("no undo")?;
                (i, self.history[i].0)
            }
            Action::Redo => {
                let i = self.at + 1;
                (i, self.history.get(i).context("no redo")?.0)
            }
        };
        self.phase = Phase::Invalid;
        let slot = self.source.len() - 1;
        self.source[slot] = text.into();
        let (frame, work) = self.parser.update(&self.source, Some(slot));
        let Frame::Local(fragments) = frame? else {
            anyhow::bail!("requires a complete rebuild")
        };
        let previous = &self.history[self.at].1;
        let (href, inspected) = match work.changed.as_slice() {
            [] => (previous.clone(), 0),
            [SLOT] => {
                projected_target(fragments.iter()).context("requires a non-local operation")?
            }
            _ => anyhow::bail!("unexpected changed rows"),
        };
        ensure!(work.changed.is_empty() || href != *previous);
        self.phase = Phase::Pending {
            revision,
            action,
            next,
            href,
        };
        Ok((fragments.bytes, work, inspected))
    }

    fn confirm(
        &mut self,
        deliver: fn(&mut Document, Action, &WebAddress) -> Result<()>,
    ) -> Result<()> {
        let Phase::Pending {
            revision,
            action,
            next,
            ref href,
        } = self.phase
        else {
            anyhow::bail!("no pending edit")
        };
        ensure!(self.doc.revision() == revision);
        let change = href != &self.history[self.at].1;
        if !matches!(action, Action::Edit(_)) {
            let (text, target) = self.history.get(next).context("missing history")?;
            ensure!(self.source.last().unwrap().as_str() == *text && href == target);
            ensure!(!change || self.doc.can_replay(matches!(action, Action::Redo)));
        }
        if change {
            ensure!(valid_target(&self.doc, &self.history[self.at].1));
        }
        let Phase::Pending { href, .. } = std::mem::replace(&mut self.phase, Phase::Invalid) else {
            unreachable!()
        };
        if change {
            deliver(&mut self.doc, action, &href)?;
            ensure!(self.doc.revision() == revision + 1 && valid_target(&self.doc, &href));
        }
        if let Action::Edit(text) = action {
            self.history.truncate(next);
            self.history.push((text, href));
        }
        self.at = next;
        self.phase = Phase::Ready(self.doc.revision());
        Ok(())
    }
}

fn verify<'a>(
    doc: &mut Document,
    source: &[String],
    fragments: impl Iterator<Item = &'a str>,
) -> Result<()> {
    let html = blunt_convert::to_html(&source.join("\n\n"))?;
    let mut remaining = html.as_str();
    for part in fragments {
        remaining = remaining
            .strip_prefix(part)
            .context("fragment differs from full conversion")?;
    }
    ensure!(remaining.is_empty());
    let projected = html.replace("href=\"/", "href=\"https://example.test/");
    let expected = Slice::from_html(&projected).context("projection")?;
    let selected = doc.selection;
    doc.selection = Selection {
        anchor: pos(1, ""),
        head: doc.end(),
    };
    let copied = doc.copy();
    doc.selection = selected;
    assert_eq!(copied?, Some(expected));
    Ok(())
}

fn fixture(gap: usize, selection: Selection) -> Result<(Trial, Document)> {
    let mut source = vec!["首段".to_owned(), "前🌏e\u{301} [键盘][Straße] 末".into()];
    source.extend(std::iter::repeat_n("间隔🌏".to_owned(), gap));
    source.push("尾段".into());
    source.push(START.into());

    let mut initial = Document::new("V0")?;
    initial.selection = Selection::caret(pos(1, ""));
    initial.paste_text(&format!("首段\n{TEXT}{}\n尾段", "\n间隔🌏".repeat(gap)))?;
    initial.selection = reverse();
    initial.set_web_link(Some(&address("/a")))?;
    let snapshot = initial.snapshot()?;
    let mut doc = restore(&snapshot, selection)?;
    let native = restore(&snapshot, selection)?;
    let mut session = Session::new(Mode::Adjacent);
    let (html, work) = session.frame(&source, None);
    ensure!(!work.fallback);
    verify(&mut doc, &source, std::iter::once(html?.as_str()))?;
    assert_eq!(LEFT.encode_utf16().count(), 6);
    assert_eq!(RIGHT.encode_utf16().count(), 8);
    assert_eq!((LEFT.len(), RIGHT.len()), (11, 17));

    let trial = Trial {
        phase: Phase::Ready(doc.revision()),
        doc,
        parser: session,
        source,
        history: vec![(START, address("/a"))],
        at: 0,
    };
    Ok((trial, native))
}

fn run(gap: usize, selection: Selection, name: &str) -> Result<()> {
    let (mut trial, mut native) = fixture(gap, selection)?;
    use Action::*;
    let mut active = address("/a");
    let mut revision = trial.doc.revision();
    let mut depth = 0usize;
    let mut history_len = 0;
    for (step, action, expected) in [
        ("inactive", Edit(SHADOW), "/a"),
        ("replace", Edit(ACTIVE), "/x"),
        ("promote", Edit(PROMOTED), "/c"),
        ("same", Edit(CASE), "/c"),
        ("undo-same", Undo, "/c"),
        ("undo-promote", Undo, "/x"),
        ("undo-replace", Undo, "/a"),
        ("undo-inactive", Undo, "/a"),
        ("redo-inactive", Redo, "/a"),
        ("redo-replace", Redo, "/x"),
        ("redo-promote", Redo, "/c"),
        ("redo-same", Redo, "/c"),
    ] {
        let (cached, work, consumed) = trial.prepare(action)?;
        let target = address(expected);
        let writes = usize::from(target != active);
        if writes == 1 && !matches!(action, Edit(_)) {
            trial.doc.selection = if selection == reverse() {
                inside()
            } else {
                reverse()
            };
            native.selection = trial.doc.selection;
        }
        trial.confirm(write)?;
        let doc = &mut trial.doc;
        assert_eq!(work.cover(), writes);
        if writes == 1 {
            match action {
                Edit(_) => {
                    depth += 1;
                    history_len = depth;
                }
                Undo => depth -= 1,
                Redo => depth += 1,
            }
            write(&mut native, action, &target)?;
            assert_eq!(doc.changed(), ROW..ROW + 1);
            assert_eq!(doc.changed(), native.changed());
        }
        assert_eq!(doc.revision() - revision, writes as u64);
        assert_eq!(doc.structure_revision(), 0);
        assert_eq!(doc.selection, selection);
        assert_eq!(doc.selection, native.selection);
        assert_eq!(doc.rows(), native.rows());
        assert!(valid_target(doc, &target));
        for redo in [false, true] {
            assert_eq!(doc.can_replay(redo), native.can_replay(redo));
        }
        assert_eq!(doc.can_replay(false), depth > 0);
        assert_eq!(doc.can_replay(true), depth < history_len);
        if matches!(step, "same" | "undo-same" | "redo-same") {
            assert_eq!((work.calls, work.bytes, consumed, writes), (0, 0, 0, 0));
        }
        let parts = trial
            .parser
            .fragments()
            .context("expected cached fragments")?;
        assert_eq!(cached, parts.iter().map(str::len).sum::<usize>());
        verify(doc, &trial.source, parts.iter())?;
        let projected_bytes = writes * doc.rows()[ROW].text.len();
        let utf16_prefix =
            usize::from(writes == 1 && matches!(action, Edit(_))) * RIGHT.encode_utf16().count();
        println!(
            "{name},{gap},{step},{},{},{},{},{},{},{},{},{}",
            work.scan_bytes,
            work.calls,
            work.bytes,
            cached,
            consumed,
            work.changed.len(),
            writes,
            projected_bytes,
            utf16_prefix
        );
        active = target;
        revision = doc.revision();
    }

    let reopened = restore(&trial.doc.snapshot()?, selection)?;
    assert_eq!(trial.doc.rows(), reopened.rows());
    let rejected = trial.prepare(Edit("[gone]: /x\n[other]: /c"));
    assert_eq!(
        rejected.err().context("unbound link accepted")?.to_string(),
        "requires a non-local operation"
    );
    let unbound = blunt_convert::to_html(&trial.source.join("\n\n"))?;
    assert!(unbound.contains("[键盘][Straße]"));
    assert!(trial.confirm(write).is_err());
    assert_eq!(trial.doc.revision(), revision);
    assert_eq!(trial.doc.rows(), reopened.rows());
    assert_eq!(trial.doc.selection, selection);
    Ok(())
}

fn main() -> Result<()> {
    let gap = std::env::args()
        .nth(1)
        .map(|s| s.parse::<usize>())
        .transpose()?
        .unwrap_or(64);
    ensure!(gap <= 1024);
    println!(
        "selection,gap,step,scan_bytes,convert_calls,convert_bytes,cached_html_bytes,inspected_html_bytes,changed_slots,model_writes,projected_text_bytes,mark_utf16_units"
    );
    run(gap, reverse(), "reverse")?;
    run(gap, inside(), "caret")
}

#[test]
fn undo_skips_changes_without_visible_effects() -> Result<()> {
    run(2, reverse(), "reverse")?;
    run(2, inside(), "caret")
}

#[test]
fn invisible_edits_and_undos_wait_for_confirmation() -> Result<()> {
    use Action::*;
    let (mut trial, original) = fixture(0, reverse())?;
    trial.prepare(Edit(PROMOTED))?;
    trial.confirm(write)?;
    let revision = trial.doc.revision();
    for (action, at, text) in [(Edit(CASE), 2, CASE), (Undo, 1, PROMOTED)] {
        let before = trial.at;
        trial.prepare(action)?;
        assert!(trial.prepare(Undo).is_err());
        assert_eq!(trial.at, before);
        trial.confirm(|_, _, _| unreachable!())?;
        assert_eq!(trial.at, at);
        assert_eq!(trial.history[at].0, text);
        assert_eq!(trial.source.last().unwrap(), text);
        assert_eq!(trial.doc.revision(), revision);
        assert!(valid_target(&trial.doc, &address("/c")));
    }
    trial.prepare(Undo)?;
    trial.doc.selection = Selection::caret(pos(ROW, ""));
    assert!(trial.confirm(write).is_err());
    assert!(trial.prepare(Redo).is_err());
    assert!(trial.prepare(Edit(ACTIVE)).is_err());
    assert_eq!((trial.at, trial.doc.revision()), (1, revision));
    trial.doc.selection = reverse();
    trial.confirm(write)?;
    assert_eq!((trial.at, trial.doc.revision()), (0, revision + 1));
    assert_eq!(trial.doc.rows(), original.rows());
    assert_eq!(trial.doc.selection, original.selection);
    assert!(!trial.doc.can_replay(false));
    Ok(())
}

#[test]
fn selection_rejection_preserves_one_pending_edit() -> Result<()> {
    let (mut trial, original) = fixture(0, reverse())?;
    trial.prepare(Action::Edit(ACTIVE))?;
    let partial = Selection {
        anchor: pos(ROW, LEFT),
        head: inside().head,
    };
    for at in [Selection::caret(pos(ROW, "")), partial] {
        trial.doc.selection = at;
        assert!(trial.confirm(write).is_err());
        assert!(trial.prepare(Action::Edit(ACTIVE)).is_err());
        assert!(trial.prepare(Action::Undo).is_err());
        assert_eq!(trial.doc.revision(), original.revision());
        assert_eq!(trial.doc.rows(), original.rows());
        assert_eq!(trial.doc.selection, at);
    }
    trial.doc.selection = inside();
    trial.confirm(write)?;
    assert!(trial.confirm(write).is_err());
    assert!(trial.prepare(Action::Edit(ACTIVE)).is_err());
    assert_eq!(trial.doc.revision(), original.revision() + 1);
    assert!(valid_target(&trial.doc, &address("/x")));
    Ok(())
}

#[test]
fn stale_revision_rejects_even_invisible_updates() -> Result<()> {
    for text in [ACTIVE, SHADOW] {
        let (mut trial, original) = fixture(0, reverse())?;
        trial.prepare(Action::Edit(text))?;
        for path in ["/c", "/a"] {
            trial.doc.set_web_link(Some(&address(path)))?;
        }
        let stale = trial.doc.revision();
        assert!(trial.confirm(write).is_err());
        assert_eq!(trial.doc.revision(), stale);
        assert_eq!(trial.doc.rows(), original.rows());
        assert_eq!(trial.at, 0);
    }
    Ok(())
}

#[test]
fn failure_after_host_write_requires_a_new_baseline() -> Result<()> {
    let (mut trial, _) = fixture(0, reverse())?;
    trial.prepare(Action::Edit(ACTIVE))?;
    let result = trial.confirm(|doc, action, href| {
        write(doc, action, href)?;
        anyhow::bail!("simulated failure after write")
    });
    assert!(result.is_err());
    assert!(valid_target(&trial.doc, &address("/x")));
    assert!(trial.confirm(write).is_err());
    assert!(trial.prepare(Action::Undo).is_err());
    assert!(trial.prepare(Action::Edit(PROMOTED)).is_err());
    assert_eq!((trial.at, trial.doc.revision()), (0, 1));
    Ok(())
}

#[test]
fn replay_checks_the_target_and_respects_source_branches() -> Result<()> {
    let (mut trial, _) = fixture(0, inside())?;
    trial.prepare(Action::Edit(ACTIVE))?;
    trial.confirm(write)?;
    trial.prepare(Action::Undo)?;
    trial.history[0].1 = address("/c");
    let revision = trial.doc.revision();
    assert!(trial.confirm(write).is_err());
    assert_eq!(trial.doc.revision(), revision);
    assert!(valid_target(&trial.doc, &address("/x")));
    assert!(!trial.doc.can_replay(true));
    trial.history[0].1 = address("/a");
    trial.confirm(write)?;
    trial.prepare(Action::Edit(SHADOW))?;
    trial.confirm(write)?;
    assert!(trial.doc.can_replay(true));
    assert!(trial.prepare(Action::Redo).is_err());
    for (action, expected) in [(Action::Undo, START), (Action::Redo, SHADOW)] {
        let before = trial.doc.revision();
        trial.prepare(action)?;
        trial.confirm(write)?;
        assert_eq!(trial.source.last().unwrap().as_str(), expected);
        assert_eq!(trial.doc.revision(), before);
        assert!(valid_target(&trial.doc, &address("/a")));
    }
    Ok(())
}

#[test]
fn whole_document_results_cannot_advance_local_history() -> Result<()> {
    for text in ["- 列表", "[坏](z:z)"] {
        let (mut trial, original) = fixture(0, reverse())?;
        assert!(trial.prepare(Action::Edit(text)).is_err());
        assert!(trial.confirm(write).is_err());
        assert!(trial.prepare(Action::Edit(ACTIVE)).is_err());
        assert_eq!(trial.doc.rows(), original.rows());
        assert_eq!(trial.doc.revision(), original.revision());
    }
    Ok(())
}
