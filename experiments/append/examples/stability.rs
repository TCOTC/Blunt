use blunt_append::Stream;
use std::{hint::black_box, time::Instant};

fn peak_wait(parts: &[&str]) -> usize {
    let mut stream = Stream::default();
    let mut peak = 0;
    for part in parts {
        stream.push(part, |_| {});
        peak = peak.max(stream.source().len() - stream.display_end());
    }
    peak
}

fn run<const QUERY: bool>(parts: &[&str], repeats: usize) -> u128 {
    let start = Instant::now();
    for _ in 0..repeats {
        let mut stream = Stream::default();
        for part in parts {
            stream.push(part, |event| {
                black_box(event);
            });
            if QUERY {
                black_box(stream.display_end());
            }
        }
        black_box(stream.finish(|event| {
            black_box(event);
        }));
    }
    start.elapsed().as_nanos()
}

fn measure(name: &str, source: &str, step: usize) {
    let len = source.len();
    let parts: Vec<_> = source
        .as_bytes()
        .chunks(step)
        .map(|chunk| str::from_utf8(chunk).unwrap())
        .collect();
    let repeats = 262144 / len;
    let peak = peak_wait(&parts);
    for round in 0..14 {
        let (base, query) = if round % 2 == 0 {
            let base = run::<false>(&parts, repeats);
            (base, run::<true>(&parts, repeats))
        } else {
            let query = run::<true>(&parts, repeats);
            (run::<false>(&parts, repeats), query)
        };
        if round >= 2 {
            println!("{name},{len},{step},{peak},{round},{repeats},{base},{query}");
        }
    }
}

fn main() {
    println!("sample,bytes,step,peak_held,round,repeats,base_ns,query_ns");
    for n in [8192, 65536] {
        for step in [1, 64] {
            measure("plain", &"a".repeat(n), step);
            measure("strong", &format!("**{}**", "a".repeat(n - 4)), step);
            measure(
                "fence",
                &format!("```\n{}```\n", "**abc**\n".repeat((n - 8) / 8)),
                step,
            );
            measure(
                "late",
                &format!("[a][x]\n{}\n[x]: u\n", "a".repeat(n - 15)),
                step,
            );
        }
    }
}
