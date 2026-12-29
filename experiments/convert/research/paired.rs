use Version::{Baseline, Candidate};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::{env, fs};

#[derive(Clone, Copy, Debug)]
enum Version {
    Baseline,
    Candidate,
}

fn convert(version: Version, markdown: bool, text: &str) -> Result<String, String> {
    match (version, markdown) {
        (Baseline, true) => baseline::to_html(text).map_err(|e| format!("{e:?}")),
        (Baseline, false) => baseline::to_markdown(text).map_err(|e| format!("{e:?}")),
        (Candidate, true) => candidate::to_html(text).map_err(|e| format!("{e:?}")),
        (Candidate, false) => candidate::to_markdown(text).map_err(|e| format!("{e:?}")),
    }
}

fn compare(path: &Path, stages: &str, a: &str, b: &str) {
    if a == b {
        return;
    }
    let offset = a
        .bytes()
        .zip(b.bytes())
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(b.len()));
    panic!(
        "{} {stages} 首个差异的字节偏移为 {offset}，值 {:?} / {:?}，总长度 {} / {}",
        path.display(),
        a.as_bytes().get(offset),
        b.as_bytes().get(offset),
        a.len(),
        b.len(),
    );
}

fn check(path: &Path, markdown: bool, text: &str) -> usize {
    let run = |version| {
        convert(version, markdown, text)
            .unwrap_or_else(|err| panic!("{} {version:?} {err}", path.display()))
    };
    let before = run(Baseline);
    let after = run(Candidate);
    compare(path, "baseline/candidate", &before, &after);
    if !markdown && env::var_os("BLUNT_TREE").is_some() {
        let tree = candidate::Fragment::parse(text)
            .and_then(|fragment| fragment.to_markdown())
            .unwrap_or_else(|err| panic!("{} Fragment {err:?}", path.display()));
        compare(path, "candidate/Fragment", &after, &tree);
    }
    before.len()
}

fn exercise(version: Version, markdown: bool, sources: &[String]) {
    for text in sources {
        drop(black_box(
            convert(version, markdown, black_box(text)).unwrap(),
        ));
    }
}

#[cfg(feature = "measure-memory")]
fn report(name: &str, markdown: bool, sources: &[String], bytes: usize, out: usize) {
    for (version, label) in [(Baseline, "before"), (Candidate, "after")] {
        let info = allocation_counter::measure(|| exercise(version, markdown, sources));
        assert_eq!(
            (info.count_current, info.bytes_current),
            (0, 0),
            "{name} {label}"
        );
        println!(
            "{name},{label},{bytes},{out},{},{},{}",
            info.count_total, info.bytes_total, info.bytes_max
        );
    }
}

#[cfg(not(feature = "measure-memory"))]
fn report(name: &str, markdown: bool, sources: &[String], bytes: usize, out: usize) {
    use std::time::Instant;

    let run = |version, count: usize| {
        let start = Instant::now();
        for _ in 0..count {
            exercise(version, markdown, sources);
        }
        start.elapsed().as_nanos()
    };
    let rounds = env::var("BLUNT_PAIRS")
        .unwrap_or_else(|_| "12".to_owned())
        .parse::<usize>()
        .expect("BLUNT_PAIRS 需要正整数");
    assert!(rounds > 0, "BLUNT_PAIRS 需要正整数");
    let reverse = env::var_os("BLUNT_REVERSE").is_some();
    let warm = run(Candidate, 1).max(run(Baseline, 1));
    let repeat = (1_300_000 / warm.max(1)).clamp(1, 2048) as usize;
    for round in 0..rounds {
        let (order, before, after) = if round % 2 == usize::from(reverse) {
            ("ab", run(Baseline, repeat), run(Candidate, repeat))
        } else {
            let after = run(Candidate, repeat);
            ("ba", run(Baseline, repeat), after)
        };
        println!("{name},{bytes},{out},{round},{order},{repeat},{before},{after}");
    }
}

fn files(path: &Path) -> std::io::Result<Vec<PathBuf>> {
    if !path.is_dir() {
        return Ok(vec![path.to_owned()]);
    }
    let mut entries = Vec::new();
    for item in fs::read_dir(path)? {
        entries.push(item?.path());
    }
    entries.sort();
    assert!(!entries.is_empty(), "空样本目录 {}", path.display());
    Ok(entries)
}

fn sample(path: &Path) {
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .expect("需要 UTF-8 样本名");
    assert!(
        !name.contains([',', '"', '\r', '\n']),
        "无效的 CSV 样本名 {name:?}"
    );
    let markdown = match path.extension().and_then(|s| s.to_str()) {
        Some("md") => true,
        Some("html") => false,
        _ => panic!("需要 .md 或 .html 样本 {}", path.display()),
    };
    let paths = files(path).unwrap_or_else(|err| panic!("{} {err}", path.display()));
    let mut sources = Vec::with_capacity(paths.len());
    let mut bytes = 0;
    let mut out = 0;
    for file in paths {
        let text =
            fs::read_to_string(&file).unwrap_or_else(|err| panic!("{} {err}", file.display()));
        bytes += text.len();
        out += check(&file, markdown, &text);
        sources.push(text);
    }
    report(name, markdown, &sources, bytes, out);
}

fn main() {
    let mut paths = env::args_os().skip(1).peekable();
    assert!(paths.peek().is_some(), "需要至少一个样本路径");
    #[cfg(feature = "measure-memory")]
    println!("case,version,bytes,out,allocations,total,peak");
    #[cfg(not(feature = "measure-memory"))]
    println!("case,bytes,out,round,order,repeat,baseline_ns,candidate_ns");
    for path in paths {
        sample(Path::new(&path));
    }
}
