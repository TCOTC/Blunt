use blunt_emphasis::inline::Inline;
use std::{hint::black_box, time::Instant};

fn measure(name: &str, source: &str, chunk: usize) {
    let mut rest = source;
    let mut parts = Vec::new();
    while !rest.is_empty() {
        let (front, tail) = rest.split_at(rest.floor_char_boundary(chunk.min(rest.len())));
        parts.push(front);
        rest = tail;
    }
    for round in 0..15 {
        let mut append = 0;
        let mut finish = 0;
        let repeats = 16;
        let mut held = 0;
        let mut count = 0;
        for _ in 0..repeats {
            let start = Instant::now();
            let mut parser = Inline::default();
            let mut emit = |event| {
                black_box(event);
                count += 1;
            };
            for part in &parts {
                held = source.len() - black_box(parser.push(black_box(part), &mut emit));
            }
            let end = Instant::now();
            black_box(parser.finish(emit));
            append += end.duration_since(start).as_nanos();
            finish += end.elapsed().as_nanos();
        }
        if round >= 3 {
            println!(
                "{name},{},{chunk},{round},{repeats},{held},{},{append},{finish}",
                source.len(),
                count / repeats
            );
        }
    }
}

fn main() {
    println!("sample,bytes,chunk,round,repeats,held,events,append_ns,finish_ns");
    let plain = "这是普通文字 with spaces 🙂 ".repeat(2048);
    let mixed = "正文 **粗体** `**代码**` \\* 后续 ".repeat(2048);
    let pending = format!("``{mixed}");
    let unique = (1..=400)
        .map(|i| format!("{}a", "`".repeat(i)))
        .collect::<String>();
    for (name, source) in [
        ("plain", plain),
        ("mixed", mixed),
        ("pending", pending),
        ("unique", unique),
    ] {
        for chunk in [8, 64, source.len()] {
            measure(name, &source, chunk);
        }
    }
}
