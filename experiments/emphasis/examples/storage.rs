use blunt_emphasis::{Paragraph, Policy};
use std::{hint::black_box, time::Instant};

fn sample(name: &str, text: &str, expected: usize) {
    let mut parser = Paragraph::new(Policy::Cjk);
    let mut events = 0;
    parser.push(text, |_| events += 1);
    let reserved = parser.stack_bytes();
    parser.finish(|_| events += 1);
    assert_eq!(events, expected);
    let repeats = (524288 / text.len()).max(1);
    for round in 0..16 {
        let start = Instant::now();
        for _ in 0..repeats {
            let mut parser = Paragraph::new(Policy::Cjk);
            let emit = |mark| {
                black_box(mark);
            };
            parser.push(black_box(text), emit);
            black_box(parser.stable_end());
            parser.finish(emit);
        }
        let elapsed = start.elapsed().as_nanos();
        if round >= 4 {
            println!(
                "{name},{},{events},{reserved},{round},{repeats},{elapsed}",
                text.len()
            );
        }
    }
}

fn main() {
    println!("sample,bytes,events,stack_bytes,round,repeats,elapsed_ns");
    for n in [1024, 16384, 65536] {
        sample("paired", &"前**文，**字".repeat(n), n);
        sample(
            "split",
            &format!("{}文{}", "*a ".repeat(n), "*".repeat(n)),
            n,
        );
        sample("run", &format!("{}文{}", "**".repeat(n), "**".repeat(n)), n);
        sample(
            "mismatch",
            &format!("{}{}", "*a ".repeat(n), "b**c* ".repeat(n)),
            n,
        );
    }
}
