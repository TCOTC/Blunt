use blunt_web_check::revisions::Revisions;
use pulldown_cmark::{Parser, html};
use std::{hint::black_box, time::Instant};

fn full(source: &str) -> String {
    let mut text = String::new();
    html::push_html(&mut text, Parser::new(black_box(source)));
    text
}

fn measure(stride: usize) {
    let rows: Vec<_> = (0..1024)
        .map(|i| {
            if i % stride == 0 {
                "见 [文档][x] 以及 [y]，前 **强调 [后**][x]。"
            } else {
                "普通文字和 **强调** 以及 `行内代码`。"
            }
        })
        .collect();
    let source = rows.join("\n\n");
    let final_source = format!("{source}\n\n[x]: /one\n[y]: /two");
    for round in 0..30 {
        let mut times = [0; 4];
        let mut output = Vec::new();
        let mut original = String::new();
        let mut complete = String::new();
        let mut initial = Vec::new();
        for local in [round % 2 == 0, round % 2 != 0] {
            let start = Instant::now();
            if local {
                let mut index = Revisions::new();
                initial = rows
                    .iter()
                    .map(|row| index.paragraph(black_box(row)).unwrap())
                    .collect();
                times[0] = start.elapsed().as_nanos();
                let update = Instant::now();
                assert!(index.define("[x]: /one"));
                assert!(index.define("[y]: /two"));
                output = index.flush(usize::MAX).unwrap();
                times[1] = update.elapsed().as_nanos();
                assert_eq!(index.visited(), rows.len() / stride);
            } else {
                original = full(&source);
                times[2] = start.elapsed().as_nanos();
                let update = Instant::now();
                complete = full(&final_source);
                times[3] = update.elapsed().as_nanos();
            }
        }
        assert_eq!(initial.concat(), original);
        let mut rest = &output[..];
        while !rest.is_empty() {
            let id = u32::from_le_bytes(rest[0..4].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
            initial[id] = str::from_utf8(&rest[8..8 + len]).unwrap().to_owned();
            rest = &rest[8 + len..];
        }
        assert_eq!(initial.concat(), complete);
        if round >= 6 {
            let [index, patch, first, last] = times;
            println!(
                "{},{round},{},{},{},{index},{patch},{first},{last}",
                rows.len() / stride,
                source.len(),
                output.len(),
                complete.len()
            );
        }
    }
}

fn main() {
    println!(
        "affected,round,input_bytes,patch_bytes,full_bytes,register_ns,patch_ns,first_ns,full_ns"
    );
    for stride in [1024, 64, 4, 1] {
        measure(stride);
    }
}
