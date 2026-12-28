use allocation_counter::measure;
use blunt_emphasis::{Policy, styled::Composer};
use std::{hint::black_box, time::Instant};

fn prepare(parts: &[&str]) -> Composer {
    let mut input = Composer::new(Policy::Cjk);
    for part in parts {
        black_box(input.push(black_box(part)));
    }
    input
}

fn sample(name: &str, text: &str) {
    let mut parts = Vec::new();
    let mut tail = text;
    while !tail.is_empty() {
        let (part, next) = tail.split_at(tail.floor_char_boundary(64.min(tail.len())));
        parts.push(part);
        tail = next;
    }
    let mut result = None;
    let info = measure(|| result = Some(prepare(&parts).finish()));
    let expected = result.unwrap();
    assert_eq!(prepare(&[text]).finish(), expected);
    let input = prepare(&parts);
    let finish = measure(|| {
        black_box(input.finish());
    });
    let repeats = (65536 / text.len()).clamp(2, 512);
    for round in 0..20 {
        let mut prepare_ns = 0;
        let mut finish_ns = 0;
        for _ in 0..repeats {
            let start = Instant::now();
            let input = prepare(&parts);
            let end = Instant::now();
            let result = black_box(input).finish();
            finish_ns += end.elapsed().as_nanos();
            prepare_ns += end.duration_since(start).as_nanos();
            assert_eq!(result, expected);
        }
        if round >= 4 {
            println!(
                "{name},{},{},{},{},{round},{repeats},{prepare_ns},{finish_ns},{},{},{},{}",
                text.len(),
                expected.text.len(),
                expected.bold.len(),
                expected.italic.len(),
                finish.count_total,
                finish.bytes_total,
                info.bytes_total,
                info.bytes_max
            );
        }
    }
}

fn main() {
    println!(
        "sample,bytes,visible,bold,italic,round,repeats,append_ns,finish_ns,finish_allocations,finish_bytes,total_bytes,peak_bytes"
    );
    sample("short", "前文 **粗体** 接着 *斜体* 后文。");
    sample("plain", &"普通文字🌏".repeat(4096));
    sample(
        "sparse",
        &format!("{} **粗体** 接着 *斜体* 后文。", "普通文字🌏".repeat(4096)),
    );
    sample("flat", &"前 **粗体** *斜体* ".repeat(2048));
    sample("mixed", &"前文 **粗体 *斜体* 粗体** 后文。".repeat(1536));
    sample(
        "nested",
        &format!("{}x{}", "**a ".repeat(8192), " b**".repeat(8192)),
    );
    sample("unmatched", &"**a ".repeat(16384));
    sample("one_pair", &format!("{}**x**", "**a ".repeat(16384)));
    sample(
        "single_run",
        &format!("{}文{}", "*".repeat(32768), "*".repeat(32768)),
    );
    sample("partial", &"***a*b** x **a*b*** ".repeat(3072));
}
