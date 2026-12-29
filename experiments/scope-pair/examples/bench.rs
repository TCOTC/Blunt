use scope_pair::{
    Ambiguity::{PreserveAnchors, TagsFirst},
    Layout::{Jump, Rollback},
    pair,
};
use std::hint::black_box;

fn sample(name: &str, source: &str, [tags, anchors]: [usize; 2]) {
    let bytes = source.len();
    if tags == anchors {
        let plain = pair(source, Jump, TagsFirst).unwrap();
        let recovered = pair(source, Jump, PreserveAnchors).unwrap();
        assert!(plain.events().eq(recovered.events()), "{name} {bytes}");
    }
    for (ambiguity, events) in [(TagsFirst, tags), (PreserveAnchors, anchors)] {
        let jump = pair(source, Jump, ambiguity).unwrap();
        let rollback = pair(source, Rollback, ambiguity).unwrap();
        assert!(
            jump.events().eq(rollback.events()),
            "{name} {bytes} {ambiguity:?}"
        );
        assert_eq!(
            jump.events().count(),
            events,
            "{name} {bytes} {ambiguity:?}"
        );
    }

    let modes = [
        (Jump, TagsFirst, tags),
        (Rollback, TagsFirst, tags),
        (Jump, PreserveAnchors, anchors),
        (Rollback, PreserveAnchors, anchors),
    ];
    let run = |layout, ambiguity| {
        let plan = pair(black_box(source), layout, ambiguity).unwrap();
        for event in plan.events() {
            black_box(event);
        }
    };
    #[cfg(feature = "measure-memory")]
    for (layout, ambiguity, events) in modes {
        let info = allocation_counter::measure(|| run(layout, ambiguity));
        assert_eq!(info.bytes_current, 0);
        println!(
            "{name},{layout:?},{ambiguity:?},{bytes},{events},{},{},{}",
            info.count_total, info.bytes_total, info.bytes_max
        );
    }
    #[cfg(not(feature = "measure-memory"))]
    {
        let repeats = (131072 / bytes).clamp(2, 512);
        for round in 0..6 * modes.len() {
            for i in 0..modes.len() {
                let (layout, ambiguity, events) = modes[(round + i) % modes.len()];
                let start = std::time::Instant::now();
                for _ in 0..repeats {
                    run(layout, ambiguity);
                }
                let ns = start.elapsed().as_nanos();
                if round >= modes.len() {
                    println!(
                        "{name},{layout:?},{ambiguity:?},{bytes},{events},{round},{repeats},{ns}"
                    );
                }
            }
        }
    }
}

fn main() {
    #[cfg(feature = "measure-memory")]
    println!("sample,layout,ambiguity,input_bytes,events,allocations,bytes,peak");
    #[cfg(not(feature = "measure-memory"))]
    println!("sample,layout,ambiguity,input_bytes,events,round,repeats,ns");

    let mixed = "按 <kbd>Ctrl</kbd> 和 <kbd>`S`</kbd> 保存 **草稿**，见 [示例](/demo) 中的 `x`<sup>2</sup>。";
    sample("short", mixed, [8; 2]);
    sample("plain", &"普通文字🌏".repeat(4096), [0; 2]);
    let paragraph = mixed.repeat(512);
    sample("mixed", &paragraph, [4096; 2]);
    sample("late", &(paragraph + "<var>"), [4096; 2]);
    sample(
        "escaped",
        &r"\``x\` 和 `` a ` b ``。".repeat(1024),
        [2048; 2],
    );

    for n in [128, 1024, 8192] {
        sample(
            "siblings",
            &"<kbd>`</kbd> 和 <kbd>`</kbd>。".repeat(n),
            [6 * n; 2],
        );
        sample("fake", &"<kbd>键 `<kbd>`</kbd> ".repeat(n), [2 * n, 3 * n]);
        let deep = "<u>`x`".repeat(n) + &"</u>".repeat(n);
        sample("deep", &deep, [3 * n; 2]);
        let deep_tail = "<u>".repeat(n) + &"`x`</u>".repeat(n);
        sample("deep_tail", &deep_tail, [3 * n; 2]);
    }
    for n in [1024, 65535, 262144] {
        let run = "`".repeat(n);
        sample("isolated", &run, [1; 2]);
        sample("long_pair", &format!("{run}x{run}"), [1; 2]);
    }
    let mut widths = String::new();
    for width in 1..=512 {
        widths.extend(std::iter::repeat_n('`', width));
        widths.push(' ');
        if matches!(width, 32 | 128 | 512) {
            sample("widths", &widths, [width; 2]);
        }
    }
}
