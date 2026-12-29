use blunt_convert::to_html;
use std::hint::black_box;

fn fnv1a(html: &str) -> u64 {
    html.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

fn sample(name: &str, md: &str) {
    let html = to_html(md).unwrap();
    let summary = format!("{name},{},{},{:016x}", md.len(), html.len(), fnv1a(&html));
    drop(html);
    let render = || drop(black_box(to_html(black_box(md)).unwrap()));
    #[cfg(feature = "measure-memory")]
    {
        let info = allocation_counter::measure(render);
        assert_eq!((info.count_current, info.bytes_current), (0, 0), "{name}");
        println!(
            "{summary},{},{},{}",
            info.count_total, info.bytes_total, info.bytes_max
        );
    }
    #[cfg(not(feature = "measure-memory"))]
    {
        let repeats = (65536 / md.len()).max(1);
        for round in 0..=11 {
            let start = std::time::Instant::now();
            for _ in 0..repeats {
                render();
            }
            let ns = start.elapsed().as_nanos();
            if round > 0 {
                println!("{summary},{round},{repeats},{ns}");
            }
        }
    }
}

fn masked_references() {
    let label = "<kbd>`</kbd> 和 <kbd>`</kbd>";
    let projected = "[<kbd>^</kbd> 和 <kbd>^</kbd>]: /shadow \"投影\"";
    let definitions = format!("{projected}\n[{label}]: /doc \"文档\"");
    assert_eq!(
        to_html(&format!("参见 [{label}]。\n\n{projected}")).unwrap(),
        format!("<p>参见 [{label}]。</p>\n")
    );
    for (name, suffix, refs) in [
        ("masked_references", "[ref]", "[ref]: /doc \"文档\""),
        ("recovered_references", "", definitions.as_str()),
    ] {
        let paragraph = format!("参见 [{label}]{suffix}。\n\n");
        assert_eq!(
            to_html(&format!("{paragraph}{refs}")).unwrap(),
            format!("<p>参见 <a href=\"/doc\" title=\"文档\">{label}</a>。</p>\n"),
            "{name}"
        );
        sample(name, &(paragraph.repeat(1024) + refs));
    }
}

fn main() {
    #[cfg(feature = "measure-memory")]
    println!("sample,md_bytes,html_bytes,html_fnv1a,allocations,bytes,peak");
    #[cfg(not(feature = "measure-memory"))]
    println!("sample,md_bytes,html_bytes,html_fnv1a,round,repeats,ns");

    sample("short", "按 <kbd>Ctrl</kbd> 打开 [页面](/x)，输入 `ab`。");
    sample(
        "common",
        &"按 **Ctrl** 打开 [页面](/x)，输入 `ab`。\n\n".repeat(1024),
    );
    sample(
        "mixed",
        &"<kbd>`Ctrl`</kbd> 和 [<sup>1</sup>](/x)\n\n".repeat(1024),
    );
    let nested = format!("{}x{}", "<u>".repeat(4096), "</u>".repeat(4096));
    sample("deep", &nested);
    sample("wrapped", &format!("**{nested}**"));
    sample("siblings", &format!("**{}**", "<u>x</u>".repeat(16384)));
    sample("open", &"<u>abc".repeat(4096));
    sample(
        "code",
        &"<code>`**x**` 与 [a](/url)</code>\n\n".repeat(1024),
    );
    sample(
        "references",
        &("参见 [<sup>1</sup>][ref]。\n\n".repeat(1024) + "[ref]: /doc \"文档\""),
    );
    masked_references();
    let tail = "*x* ".repeat(4096);
    sample("tight_missing", &format!("- <code>{tail}"));
    sample("tight_early", &format!("- <code>x</code> {tail}"));
    sample("tight_wrapped", &format!("- <code>{tail}</code>"));
    sample("tight_sibling", &format!("- <code>{tail}\n- </code>"));
    sample(
        "ipv6",
        &"[文](https://[::1]/a) ![图](//[::2]/p)\n\n".repeat(1024),
    );
    sample("ticks", &"<kbd>`</kbd> 和 <kbd>`</kbd>\n\n".repeat(1024));
    sample(
        "links",
        &"<kbd>[</kbd> 和 <kbd>](url)</kbd>\n\n".repeat(1024),
    );
}
