use std::io;
use std::path::Path;

pub fn read() -> io::Result<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("../../.tmp/commonmark-spec/spec.txt"))?;
    Ok(text.replace("\r\n", "\n"))
}

pub fn examples(spec: &str) -> impl Iterator<Item = (&str, String, String)> {
    let fence = "`".repeat(32);
    let mut lines = spec.lines();
    let mut section = "";
    std::iter::from_fn(move || {
        while let Some(line) = lines.next() {
            if line.starts_with('#') {
                section = line.trim_start_matches('#').trim();
            }
            if line.strip_prefix(&fence) != Some(" example") {
                continue;
            }
            let mut part = |stop: &str| {
                let mut s = String::new();
                for line in lines.by_ref() {
                    if line == stop {
                        return s.replace('→', "\t");
                    }
                    s.push_str(line);
                    s.push('\n');
                }
                panic!("样例截断");
            };
            return Some((section, part("."), part(&fence)));
        }
        None
    })
}
