use blunt_emphasis::{BOUNDED, INDEXED, Parser};
use std::{hint::black_box, time::Instant};

fn last<const SEARCH: u8>(source: &str, next: &str, expected: usize) -> u128 {
    let mut parser = Parser::<SEARCH>::default();
    parser.push(source, |_| panic!("early match"));
    let mut count = 0;
    let start = Instant::now();
    parser.push(black_box(next), |event| {
        black_box(event);
        count += 1;
    });
    black_box(parser.stable_end());
    let time = start.elapsed().as_nanos();
    assert_eq!(count, expected);
    time
}

fn main() {
    println!("case,openers,round,indexed_ns,bounded_ns");
    for n in [1023, 8191, 65535, 262143] {
        let lead = "*a ".repeat(n);
        for (case, source, next, expected) in [
            ("miss", format!("{lead}b**"), "c", 0),
            ("close", format!("{lead}b{}", "*".repeat(n)), " ", n),
        ] {
            for i in 0..18 {
                let mut times = [0; 2];
                let methods = [last::<INDEXED>, last::<BOUNDED>];
                for j in [i % 2, 1 - i % 2] {
                    times[j] = methods[j](&source, next, expected);
                }
                if i >= 4 {
                    println!("{case},{n},{i},{},{}", times[0], times[1]);
                }
            }
        }
    }
}
