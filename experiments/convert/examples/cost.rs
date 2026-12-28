use blunt_convert::{Fragment, to_html, to_markdown};
use std::hint::black_box;

fn sample(name: &str, md: &str) {
    let html = to_html(md).unwrap();
    let fragment = Fragment::parse(&html).unwrap();
    let rebuilt = fragment.to_markdown().unwrap();
    assert_eq!(to_markdown(&html).unwrap(), rebuilt);
    assert_eq!(to_html(&rebuilt).unwrap(), html, "{name}");
    let run = |stage| match stage {
        "render" => drop(black_box(to_html(black_box(md)).unwrap())),
        "parse" => drop(black_box(Fragment::parse(black_box(&html)).unwrap())),
        "write" => drop(black_box(black_box(&fragment).to_markdown().unwrap())),
        "convert" => drop(black_box(to_markdown(black_box(&html)).unwrap())),
        "tree" => drop(black_box(
            Fragment::parse(black_box(&html))
                .unwrap()
                .to_markdown()
                .unwrap(),
        )),
        _ => unreachable!(),
    };
    let stages = ["render", "parse", "write", "convert", "tree"];
    #[cfg(feature = "measure-memory")]
    for stage in stages {
        let info = allocation_counter::measure(|| run(stage));
        println!(
            "{name},{stage},{},{},{},{},{}",
            md.len(),
            html.len(),
            info.count_total,
            info.bytes_total,
            info.bytes_max
        );
    }
    #[cfg(not(feature = "measure-memory"))]
    {
        let repeats = (131072 / md.len()).clamp(2, 512);
        for round in 0..25 {
            for i in 0..stages.len() {
                let stage = stages[(round + i) % stages.len()];
                let start = std::time::Instant::now();
                for _ in 0..repeats {
                    run(stage);
                }
                let time = start.elapsed().as_nanos();
                if round >= 5 {
                    println!(
                        "{name},{stage},{},{},{round},{repeats},{time}",
                        md.len(),
                        html.len()
                    );
                }
            }
        }
    }
}

fn main() {
    #[cfg(feature = "measure-memory")]
    println!("sample,stage,md_bytes,html_bytes,allocations,bytes,peak");
    #[cfg(not(feature = "measure-memory"))]
    println!("sample,stage,md_bytes,html_bytes,round,repeats,ns");
    sample("short", "开头 **粗体** 和 [链接](/doc) 结尾。");
    sample(
        "keys",
        &"按 <kbd>Ctrl</kbd> 和 <kbd>C</kbd>，x<sup>2</sup>。\n\n".repeat(1024),
    );
    sample("plain", &"普通文字🌏".repeat(4096));
    sample(
        "paragraphs",
        &"段落中的普通文字和数字 123。\n\n".repeat(1024),
    );
    sample(
        "mixed",
        &"开头 **粗体** 和 [链接](/doc) 结尾。\n\n".repeat(1024),
    );
    sample(
        "dense",
        "**粗体** *字* `code` [词](/x) ".repeat(1024).trim_end(),
    );
    sample("list", &"- 列表项 **粗体** 和正文\n".repeat(1024));
    sample(
        "late",
        &("开头 **粗体** 和 [链接](/doc) 结尾。\n\n".repeat(1024) + "## 末尾"),
    );
    sample("entity", &("普通文字🌏".repeat(4096) + " &amp; 结束"));
    sample(
        "late_nested",
        &("开头 **粗体** 和 [链接](/doc) 结尾。\n\n".repeat(1024) + "尾 **粗体 *斜体* 结束**。"),
    );
    sample("nested", &"前 **粗体 *斜体* 粗体** 后。\n\n".repeat(1024));
    sample(
        "code",
        &format!("```rust\n{}```\n", "    let count = a + b;\n".repeat(2048)),
    );
}
