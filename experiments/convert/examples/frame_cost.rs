mod edits;

use allocation_counter::{AllocationInfo, measure};
use blunt_convert::to_html;
use edits::{Frame, Mode, Session, Work};
use std::hint::black_box;

struct Sample {
    work: Work,
    update: AllocationInfo,
    peak: u64,
}

fn advance(session: &mut Session, rows: &[String], flat: bool) -> (Option<String>, Work) {
    let at = Some(rows.len() - 1);
    if flat {
        let (html, work) = session.frame(rows, at);
        return (Some(html.unwrap()), work);
    }
    let (frame, work) = session.update(rows, at);
    let Ok(Frame::Local(parts)) = frame else {
        panic!("expected local fragments")
    };
    black_box(parts.bytes);
    let mut iter = parts.iter();
    let mut next = 0;
    for &i in &work.changed {
        black_box(iter.nth(i - next).unwrap());
        next = i + 1;
    }
    (None, work)
}

fn sample(mode: Mode, before: &[String], rows: &[String], expected: &str, flat: bool) -> Sample {
    let setup = || {
        let mut session = Session::new(mode);
        let (html, work) = session.frame(before, None);
        assert!(html.is_ok() && !work.fallback);
        session
    };
    let mut session = setup();
    let mut result = None;
    let update = measure(|| result = Some(black_box(advance(&mut session, rows, flat))));
    let (owned, work) = result.unwrap();
    assert!(!work.fallback);
    if flat {
        assert_eq!(owned.as_deref(), Some(expected));
    }
    let parts = session.fragments().unwrap();
    assert_eq!(parts.bytes, expected.len());
    assert_eq!(parts.iter().len(), rows.len());
    let mut rest = expected;
    for part in parts.iter() {
        rest = rest.strip_prefix(part).unwrap();
    }
    assert!(rest.is_empty());
    let life = measure(|| {
        let mut fresh = setup();
        drop(black_box(advance(&mut fresh, rows, flat)));
    });
    assert_eq!((life.count_current, life.bytes_current), (0, 0));
    Sample {
        work,
        update,
        peak: life.bytes_max,
    }
}

fn main() {
    println!(
        "adjacent,readers,case,html_bytes,calls,changed,flat_alloc,view_alloc,flat_bytes,view_bytes,flat_peak,view_peak"
    );
    for mode in [Mode::Separate, Mode::Adjacent] {
        let adjacent = mode == Mode::Adjacent;
        let mut fixed = None;
        for n in [1, 64, 1024] {
            let mut before = vec!["[a][r]".to_owned(); n];
            before.push("[r]: /a".into());
            for (name, line) in [
                ("same", "[r]: /a"),
                ("case", "[R]: /a"),
                ("path", "[R]: /b"),
            ] {
                let mut rows = before.clone();
                rows[n] = line.into();
                let html = to_html(&rows.join("\n\n")).unwrap();
                assert_eq!(html.len(), 26 * n);
                let a = sample(mode, &before, &rows, &html, true);
                let b = sample(mode, &before, &rows, &html, false);
                let changed = if name == "path" { n } else { 0 };
                for work in [&a.work, &b.work] {
                    assert_eq!((work.scanned, work.scan_bytes), (1, line.len()));
                    assert!(work.changed.iter().copied().eq(0..changed));
                    assert_eq!(work.rendered, work.changed);
                    assert_eq!(work.cover(), changed);
                    let (calls, bytes) = if adjacent && changed > 0 {
                        (1, 8 * n + 7)
                    } else {
                        (changed, 15 * changed)
                    };
                    assert_eq!((work.calls, work.bytes), (calls, bytes));
                }
                assert_eq!(a.update.count_total, b.update.count_total + 1);
                assert_eq!(
                    a.update.bytes_total,
                    b.update.bytes_total + html.len() as u64
                );
                assert!(b.peak <= a.peak);
                if changed == 0 {
                    let alloc = (b.update.count_total, b.update.bytes_total);
                    assert_eq!(*fixed.get_or_insert(alloc), alloc);
                }
                println!(
                    "{adjacent},{n},{name},{},{},{changed},{},{},{},{},{},{}",
                    html.len(),
                    b.work.calls,
                    a.update.count_total,
                    b.update.count_total,
                    a.update.bytes_total,
                    b.update.bytes_total,
                    a.peak,
                    b.peak
                );
            }
        }
    }
}
