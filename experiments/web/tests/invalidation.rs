use blunt_web_check::revisions::{Revisions, render_references};
use std::collections::BTreeSet;

struct Pending {
    epoch: Option<u64>,
    rows: BTreeSet<usize>,
}

impl Pending {
    fn new() -> Self {
        Self {
            epoch: Some(0),
            rows: BTreeSet::new(),
        }
    }

    fn cancel(&mut self) {
        self.epoch = self.epoch.and_then(|n| n.checked_add(1));
    }

    fn update(&mut self, changed: &[usize], mut matches: impl FnMut(usize) -> bool) -> Option<u64> {
        self.cancel();
        let epoch = self.epoch?;
        for &id in changed {
            if !self.rows.insert(id) && matches(id) {
                self.rows.remove(&id);
            }
        }
        Some(epoch)
    }

    fn deliver(
        &mut self,
        epoch: u64,
        id: usize,
        write: impl FnOnce() -> Result<bool, ()>,
    ) -> Result<bool, ()> {
        if self.epoch.ok_or(())? != epoch || !self.rows.contains(&id) {
            return Ok(false);
        }
        self.epoch = None;
        let written = write()?;
        if written {
            self.rows.remove(&id);
        }
        self.epoch = Some(epoch);
        Ok(written)
    }
}

#[test]
fn late_definitions_and_undo_after_partial_delivery() {
    let body = ["首🌏 [r]", "普通", "中 [r] 和 [s]", "次 [s]", "尾 [R]"];
    let defs = ["[r]: /a", "[R]: /ignored", "[s]: /b"];
    let mut index = Revisions::new();
    let mut visible = body.map(|s| index.paragraph(s).unwrap());
    let mut previous = visible.concat();
    assert_eq!(previous, render_references(&body.join("\n\n")));
    let mut pending = Pending::new();
    let mut registered = 0;
    for (step, count, reads, writes) in [
        ("late", 1, (3, 0), &[4][..]),
        ("shadow", 2, (2, 0), &[]),
        ("second", 3, (3, 1), &[3]),
        ("undo-second", 2, (3, 1), &[3]),
        ("undo-shadow", 1, (2, 0), &[]),
        ("undo-late", 0, (3, 2), &[]),
        ("redo-late", 1, (3, 1), &[0, 2]),
    ] {
        let source = body.join("\n\n") + "\n\n" + &defs[..count].join("\n");
        let full = render_references(&source);
        let rows: Vec<_> = full.split_inclusive('\n').collect();
        assert_eq!(rows.len(), body.len());
        let changed: Vec<_> = previous
            .split_inclusive('\n')
            .enumerate()
            .filter(|&(i, old)| old != rows[i])
            .map(|(i, _)| i)
            .collect();
        if count > registered {
            assert_eq!(index.define(defs[registered]), step != "shadow");
            registered += 1;
            let mut packet = Vec::new();
            for &i in &changed {
                packet.extend((i as u32).to_le_bytes());
                packet.extend((rows[i].len() as u32).to_le_bytes());
                packet.extend(rows[i].as_bytes());
            }
            assert_eq!(index.flush(usize::MAX).unwrap(), packet, "{step}");
            assert_eq!(index.pending(), 0);
        }

        let mut union = pending.rows.clone();
        union.extend(changed.iter().copied());
        let inspected = union.len();
        union.retain(|&i| visible[i] != rows[i]);

        let mut compared = 0;
        let epoch = pending
            .update(&changed, |i| {
                compared += 1;
                visible[i] == rows[i]
            })
            .unwrap();
        assert_eq!((inspected, compared), reads, "{step}");
        assert_eq!(pending.rows, union, "{step}");
        for &id in writes {
            let written = pending.deliver(epoch, id, || {
                rows[id].clone_into(&mut visible[id]);
                Ok(true)
            });
            assert_eq!(written, Ok(true), "{step}");
        }
        let remaining: BTreeSet<_> = (0..body.len()).filter(|&i| visible[i] != rows[i]).collect();
        assert_eq!(pending.rows, remaining, "{step}");
        if step == "late" {
            assert!(!remaining.is_empty());
            assert!(index.flush(1).unwrap().is_empty());
        }
        if let Some(&id) = remaining.first() {
            pending.cancel();
            assert_eq!(pending.deliver(epoch, id, || unreachable!()), Ok(false));
        }
        previous = full;
    }
    assert!(pending.rows.is_empty());
    assert_eq!(visible.concat(), previous);
}

#[test]
fn refused_writes_can_retry_but_uncertain_results_stop_delivery() {
    let mut pending = Pending::new();
    let first = pending.update(&[0, 1], |_| unreachable!()).unwrap();
    assert_eq!(pending.deliver(first, 0, || Ok(false)), Ok(false));
    assert_eq!(pending.deliver(first, 0, || Ok(true)), Ok(true));
    assert_eq!(pending.deliver(first, 0, || unreachable!()), Ok(false));

    let next = pending.update(&[], |_| unreachable!()).unwrap();
    assert_eq!(pending.deliver(first, 1, || unreachable!()), Ok(false));
    let mut applied = false;
    let result = pending.deliver(next, 1, || {
        applied = true;
        Err(())
    });
    assert!(applied);
    assert_eq!(result, Err(()));
    assert_eq!(pending.deliver(next, 1, || unreachable!()), Err(()));
    assert_eq!(pending.update(&[], |_| unreachable!()), None);
}
