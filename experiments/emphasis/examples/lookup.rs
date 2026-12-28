use blunt_emphasis::{BOUNDED, INDEXED, Mark, Parser, SCAN};
use std::{hint::black_box, time::Instant};

fn trace<const SEARCH: u8>(source: &str) -> (Vec<Mark>, Vec<usize>) {
    let mut parser = Parser::<SEARCH>::default();
    let mut marks = Vec::new();
    let mut bounds = Vec::new();
    for part in source.as_bytes().chunks(64) {
        parser.push(str::from_utf8(part).unwrap(), |e| marks.push(e));
        bounds.push(parser.stable_end());
    }
    parser.finish(|e| marks.push(e));
    (marks, bounds)
}

fn measure<const SEARCH: u8>(parts: &[&str], repeats: usize) -> u128 {
    let start = Instant::now();
    for _ in 0..repeats {
        let mut parser = Parser::<SEARCH>::default();
        let mut emit = |mark| {
            black_box(mark);
        };
        for part in parts {
            parser.push(part, &mut emit);
            black_box(parser.stable_end());
        }
        parser.finish(emit);
    }
    start.elapsed().as_nanos()
}

fn compare(sample: &str, source: &str, repeats: usize) {
    let expected = trace::<INDEXED>(source);
    assert_eq!(expected, trace::<SCAN>(source));
    assert_eq!(expected, trace::<BOUNDED>(source));
    let events = expected.0;
    let parts: Vec<_> = source
        .as_bytes()
        .chunks(64)
        .map(|s| str::from_utf8(s).unwrap())
        .collect();
    let methods = [measure::<SCAN>, measure::<BOUNDED>, measure::<INDEXED>];
    for round in 0..15 {
        let mut samples = [0; 3];
        for shift in 0..3 {
            let index = (round + shift) % 3;
            samples[index] = methods[index](&parts, repeats);
        }
        let [scan, bounded, indexed] = samples;
        if round >= 3 {
            println!(
                "{sample},{},{},{round},{repeats},{indexed},{bounded},{scan}",
                source.len(),
                events.len()
            );
        }
    }
}

fn main() {
    println!("sample,bytes,events,round,repeats,indexed_ns,bounded_ns,scan_ns");
    for n in [1024, 2048, 4096, 8192] {
        compare("paired", &"a **bc** ".repeat(n), 16);
        compare(
            "nested",
            &format!("{}{}", "*a ".repeat(n), " b*".repeat(n)),
            8,
        );
        compare(
            "mismatch",
            &format!("{}{}", "*a ".repeat(n), "b**c* ".repeat(n)),
            1,
        );
    }
}
