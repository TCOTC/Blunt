use blunt_convert::to_html;
use std::hint::black_box;
use std::time::Instant;

fn sample(name: &str, source: &str) {
    let render = || drop(black_box(to_html(black_box(source)).unwrap()));
    let repeats = (256 * 1024 / source.len()).clamp(2, 512);
    let mut ns = [0; 11];
    for _ in 0..repeats {
        render();
    }
    for time in &mut ns {
        let start = Instant::now();
        for _ in 0..repeats {
            render();
        }
        *time = start.elapsed().as_nanos() / repeats as u128;
    }
    ns.sort_unstable();
    println!("{name},{},{}", source.len(), ns[ns.len() / 2]);
}

fn main() {
    let normal = "按 **Ctrl** 打开 [页面](/x)，输入 `ab`。\n\n".repeat(1024);
    sample("common", &normal);
    sample(
        "keys",
        &"按 <kbd>Ctrl</kbd> 和 <kbd>C</kbd>。\n\n".repeat(1024),
    );
    sample(
        "mixed",
        &"<kbd>`Ctrl`</kbd> 和 [<sup>1</sup>](/x)\n\n".repeat(1024),
    );
    sample(
        "deep",
        &format!("{}x{}", "<u>".repeat(4096), "</u>".repeat(4096)),
    );
    sample("open", &"<u>abc".repeat(4096));
    sample("late", &(normal + "<kbd>`</kbd> 和 <kbd>`</kbd>"));
    sample("ticks", &"<kbd>`</kbd> 和 <kbd>`</kbd>\n\n".repeat(1024));
    sample(
        "links",
        &"<kbd>[</kbd> 和 <kbd>](url)</kbd>\n\n".repeat(1024),
    );
}
