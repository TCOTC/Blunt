#[cfg(test)]
#[path = "edits/checks.rs"]
mod checks;
mod edits;

use blunt_convert::to_html;
use edits::{Mode, Session};

const GAP: &str = "无关🌏e\u{301}。";
const USE: &str = "[甲][Straße]，![乙][strasse]。";

struct Step<'a> {
    id: &'a str,
    at: Option<usize>,
    replacement: Option<&'a str>,
    scan: usize,
    rendered: Vec<usize>,
    changed: Vec<usize>,
    batches: usize,
}

fn step<'a>(id: &'a str, replacement: Option<&'a str>, affected: &[usize]) -> Step<'a> {
    Step {
        id,
        at: None,
        replacement,
        scan: 1,
        rendered: affected.to_vec(),
        changed: affected.to_vec(),
        batches: affected.len(),
    }
}

fn trace(name: &str, mut parts: Vec<String>, at: usize, steps: &[Step<'_>]) {
    let mut separate = Session::new(Mode::Separate);
    let mut adjacent = Session::new(Mode::Adjacent);
    let initial = to_html(&parts.join("\n\n")).unwrap();
    for session in [&mut separate, &mut adjacent] {
        let (html, work) = session.frame(&parts, None);
        assert!(!work.fallback, "{name}");
        assert_eq!(html.unwrap(), initial, "{name}");
    }
    let mut history = Vec::new();
    for step in steps {
        let row = if let Some(next) = step.replacement {
            let i = step.at.unwrap_or(at);
            history.push((i, std::mem::replace(&mut parts[i], next.to_owned())));
            i
        } else {
            let (i, previous) = history.pop().expect("undo");
            parts[i] = previous;
            i
        };
        let full = parts.join("\n\n");
        let expected = to_html(&full).unwrap();
        let (single, a) = separate.frame(&parts, Some(row));
        let (grouped, b) = adjacent.frame(&parts, Some(row));
        let id = step.id;
        for (html, work) in [(single, &a), (grouped, &b)] {
            assert!(!work.fallback, "{name}/{id}");
            assert_eq!(html.unwrap(), expected, "{name}/{id}");
            assert_eq!(work.scanned, step.scan, "{name}/{id}");
            assert_eq!(work.rendered, step.rendered, "{name}/{id}");
            assert_eq!(work.changed, step.changed, "{name}/{id}");
        }
        assert_eq!(a.scan_bytes, b.scan_bytes);
        assert_eq!(a.calls, step.rendered.len());
        assert_eq!(b.calls, step.batches);
        assert!(b.bytes <= a.bytes);
        println!(
            "{name},{id},{},{},{},{},{},{},{},{},{},{},{}",
            parts.len(),
            full.len(),
            a.scanned,
            a.scan_bytes,
            a.rendered.len(),
            a.calls,
            a.bytes,
            b.calls,
            b.bytes,
            a.changed.len(),
            a.cover()
        );
    }
}

fn main() {
    let n = std::env::args()
        .nth(1)
        .map_or(64, |s| s.parse::<usize>().unwrap());
    assert!((1..=4096).contains(&n));
    study(n);
}

fn study(n: usize) {
    println!(
        "trace,step,slots,full_bytes,scanned,scan_bytes,rendered,single_calls,single_bytes,adjacent_calls,adjacent_bytes,changed,cover"
    );
    let mut middle = vec![GAP.to_owned(); 2 * n + 1];
    middle[n] = "前👩‍💻e\u{301} **中 收尾".into();
    trace(
        "middle-ime",
        middle,
        n,
        &[
            step("commit", Some("前👩‍💻e\u{301} **输入法 收尾"), &[n]),
            step("finish", Some("前👩‍💻e\u{301} **输入法** 收尾"), &[n]),
            step("undo-finish", None, &[n]),
            step("undo-commit", None, &[n]),
        ],
    );

    let mut refs = vec![GAP.to_owned(); n + 2];
    refs[0] = USE.to_owned();
    refs[n + 1] = "[Straße]: /a \"甲\"\n[STRASSE]: /b \"乙\"\n".into();
    trace(
        "shadowed-definition",
        refs,
        n + 1,
        &[
            step(
                "inactive-target",
                Some("[Straße]: /a \"甲\"\n[STRASSE]: /c \"乙\"\n"),
                &[],
            ),
            step(
                "equal-length",
                Some("[Straße]: /x \"甲\"\n[STRASSE]: /c \"乙\"\n"),
                &[0],
            ),
            step(
                "promote-backup",
                Some("[gone]: /x \"甲\"\n[STRASSE]: /c \"乙\"\n"),
                &[0],
            ),
            step(
                "lose-backup",
                Some("[gone]: /x \"甲\"\n[other]: /c \"乙\"\n"),
                &[0],
            ),
            step("undo-lose", None, &[0]),
            step("undo-promote", None, &[0]),
        ],
    );

    let mut fenced = vec![GAP.to_owned(); n + 3];
    fenced[0] = "[远][r]".into();
    fenced[n + 1] = "```\n示例\n```".into();
    fenced[n + 2] = "[r]: /ok\n".into();
    let both = [0, n + 1];
    let hidden = "```\n示例\n``";
    trace(
        "fence",
        fenced,
        n + 1,
        &[
            Step {
                scan: 2,
                ..step("open-fence", Some(hidden), &both)
            },
            Step {
                at: Some(n + 2),
                ..step("hidden-target", Some("[r]: /no\n"), &[n + 1])
            },
            step("undo-hidden-target", None, &[n + 1]),
            Step {
                scan: 2,
                ..step("undo-open-fence", None, &both)
            },
        ],
    );

    let mut sparse = vec![GAP.to_owned(); n + 3];
    sparse[0] = "[首][r]".into();
    sparse[n + 1] = "[尾][r]".into();
    sparse[n + 2] = "[r]: /a".into();
    trace(
        "sparse",
        sparse,
        n + 2,
        &[
            step("replace", Some("[r]: /b"), &both),
            step("undo", None, &both),
            Step {
                changed: vec![],
                ..step("same-value", Some("[R]: /a"), &both)
            },
        ],
    );

    let mut dense = vec!["[读][r]".to_owned(); n + 1];
    dense.push("[r]: /a".into());
    let all: Vec<_> = (0..=n).collect();
    trace(
        "dense",
        dense,
        n + 1,
        &[Step {
            batches: 1,
            ..step("replace", Some("[r]: /b"), &all)
        }],
    );

    let mut long = vec![GAP.to_owned(); n + 3];
    long[0] = "```".into();
    long[n + 1] = "```".into();
    trace(
        "long-fence",
        long,
        1,
        &[step("edit-body", Some("改"), &[0])],
    );

    let mut suffix = vec![GAP.to_owned(); n + 1];
    suffix[0] = "```\n示例\n```".into();
    trace(
        "suffix-fence",
        suffix,
        0,
        &[
            Step {
                scan: n + 1,
                changed: all.clone(),
                ..step("open", Some(hidden), &[0])
            },
            Step {
                scan: n + 1,
                ..step("undo", None, &all)
            },
        ],
    );
    let runs = ["[甲][r]", "![乙][R]", GAP, "[丙][R]", "[丁][r]", "[r]: /a"];
    trace(
        "runs",
        runs.map(str::to_owned).to_vec(),
        5,
        &[
            Step {
                batches: 2,
                ..step("replace", Some("[r]: /b \"标🌏\""), &[0, 1, 3, 4])
            },
            Step {
                batches: 2,
                ..step("undo", None, &[0, 1, 3, 4])
            },
        ],
    );
    let mixed = ["[甲][r]", "[乙][s]", "[丙][r] [丁][s]", "[r]: /a\n[s]: /b"];
    trace(
        "mixed",
        mixed.map(str::to_owned).to_vec(),
        3,
        &[
            step("replace", Some("[r]: /c\n[s]: /d"), &[0, 1, 2]),
            step("undo", None, &[0, 1, 2]),
        ],
    );
}
