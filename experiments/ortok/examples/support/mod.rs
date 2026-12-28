use anyhow::Result;
use blunt_emphasis::{PairRun, Paragraph, Policy};
use serde::Serialize;
use std::hint::black_box;

#[derive(Serialize)]
struct Style {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    italic: bool,
}

#[derive(Serialize)]
struct Run<'a> {
    text: &'a str,
    marks: Style,
}

pub fn parse(parts: &[&str]) -> (String, Vec<PairRun>) {
    let mut parser = Paragraph::new(Policy::Cjk);
    let mut pairs = Vec::new();
    let mut source = String::new();
    for part in parts {
        source.push_str(part);
        parser.push_runs(part, |pair| pairs.push(pair));
        black_box(parser.stable_end());
    }
    parser.finish_runs(|pair| pairs.push(pair));
    (source, pairs)
}

pub fn clipboard(source: &str, pairs: &[PairRun]) -> Result<(String, String)> {
    let mut edges = Vec::with_capacity(2 * pairs.len());
    for pair in pairs {
        edges.push((pair.open, pair.len, 1isize));
        edges.push((pair.close, pair.len, -1));
    }
    edges.sort_unstable_by_key(|edge| edge.0);
    let mut runs = Vec::with_capacity(edges.len() + 1);
    let mut plain = String::with_capacity(source.len());
    let (mut bold, mut italic) = (0isize, 0isize);
    let mut at = 0;
    for (pos, len, delta) in edges.into_iter().chain([(source.len(), 0, 0)]) {
        if at < pos {
            plain.push_str(&source[at..pos]);
            runs.push(Run {
                text: &source[at..pos],
                marks: Style {
                    bold: bold > 0,
                    italic: italic > 0,
                },
            });
        }
        if len >= 2 {
            bold += delta;
        }
        if len % 2 == 1 {
            italic += delta;
        }
        at = pos + len;
    }
    let mut json = Vec::with_capacity(source.len() + runs.len() * 38);
    json.extend_from_slice(
        br#"{"ortokNotes":1,"blocks":[{"kind":"Paragraph","props":{},"children":[],"content":"#,
    );
    serde_json::to_writer(&mut json, &runs)?;
    json.extend_from_slice(b"}]}");
    Ok((plain, String::from_utf8(json)?))
}

pub fn samples(counts: &[usize], mut sample: impl FnMut(&str, &str) -> Result<()>) -> Result<()> {
    sample("short", "前文 **粗体** 接着 *斜体* 后文。")?;
    sample(
        "sparse",
        &format!("{} **粗体** 接着 *斜体* 后文。", "普通文字 🌏 ".repeat(512)),
    )?;
    for &count in counts {
        sample(
            &format!("mixed{count}"),
            &"前文 **粗体 *斜体* 粗体** 后文。".repeat(count),
        )?;
    }
    Ok(())
}
