#[path = "../../.tmp/compose-baseline.rs"]
mod baseline;
#[path = "examples/support/mod.rs"]
mod support;

use blunt_emphasis::{PairRun, Paragraph, Policy, styled};
use std::{hint::black_box, time::Instant};

fn compare(name: &str, source: &str) {
    let mut parts = Vec::new();
    let mut rest = source;
    while !rest.is_empty() {
        let (head, tail) = rest.split_at(rest.floor_char_boundary(rest.len().min(64)));
        parts.push(head);
        rest = tail;
    }

    let repeats = (262144 / source.len()).clamp(4, 2048);
    for round in 0..30 {
        let mut old_ns = 0;
        let mut new_ns = 0;
        for i in 0..repeats {
            let mut old = baseline::Composer::new(Policy::Cjk);
            let mut new = styled::Composer::new(Policy::Cjk);
            for &part in &parts {
                assert_eq!(old.push(part), new.push(part));
            }
            let start = Instant::now();
            let (a, b) = if (i + round) % 2 == 0 {
                let a = black_box(old).finish();
                let middle = Instant::now();
                let b = black_box(new).finish();
                new_ns += middle.elapsed().as_nanos();
                old_ns += middle.duration_since(start).as_nanos();
                (a, b)
            } else {
                let b = black_box(new).finish();
                let middle = Instant::now();
                let a = black_box(old).finish();
                old_ns += middle.elapsed().as_nanos();
                new_ns += middle.duration_since(start).as_nanos();
                (a, b)
            };
            assert_eq!(a.text, b.text);
            assert_eq!(a.bold, b.bold);
            assert_eq!(a.italic, b.italic);
        }
        if round >= 6 {
            println!(
                "{name},{},{round},{repeats},{old_ns},{new_ns}",
                source.len()
            );
        }
    }
}

fn main() {
    println!("sample,bytes,round,repeats,sort_ns,linear_ns");
    support::samples(compare);
}
