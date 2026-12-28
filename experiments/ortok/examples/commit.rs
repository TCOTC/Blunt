use anyhow::{Context, Result, ensure};
use blunt_emphasis::{PairRun, Paragraph, Policy};
use ortok_notes::document::{Document, Position, Selection, transfer::Slice};
use serde::Serialize;
use std::{hint::black_box, time::Instant};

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

fn parse(parts: &[&str]) -> (String, Vec<PairRun>) {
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

fn clipboard(source: &str, pairs: &[PairRun]) -> Result<(String, String)> {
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

fn document() -> Result<Document> {
    let mut doc = Document::new("V0")?;
    doc.selection = Selection::caret(Position { row: 1, byte: 0 });
    Ok(doc)
}

fn verify(doc: &mut Document, reference: &Document) -> Result<()> {
    for redo in [false, true] {
        if redo {
            doc.replay(false)?;
            ensure!(!doc.can_replay(false) && doc.can_replay(true));
            ensure!(
                doc.rows().len() == 2
                    && doc.rows()[1].text.is_empty()
                    && doc.rows()[1].spans.is_empty()
            );
            ensure!(doc.selection == Selection::caret(Position { row: 1, byte: 0 }));
            doc.replay(true)?;
        }
        ensure!(doc.rows().len() == 2);
        let row = &doc.rows()[1];
        let expected = &reference.rows()[1];
        ensure!(
            row.text == expected.text && row.kind == expected.kind && row.spans == expected.spans
        );
        ensure!(
            doc.selection == Selection::caret(doc.end()) && doc.selection == reference.selection
        );
    }
    Ok(())
}

fn sample(name: &str, source: &str) -> Result<()> {
    let parts: Vec<_> = source.split_inclusive(' ').collect();
    let (received, pairs) = parse(&parts);
    ensure!(received == source);
    let (plain, template) = clipboard(source, &pairs)?;
    let expected = Slice::from_markdown(source).context("missing reference")?;
    ensure!(
        Slice::decode(&template).as_ref() == Some(&expected),
        "slice mismatch in {name}"
    );
    let mut reference = document()?;
    reference.paste(source, None)?;
    ensure!(reference.rows()[1].spans.iter().any(|s| s.bold));
    ensure!(reference.rows()[1].spans.iter().any(|s| s.italic));
    ensure!(plain == reference.rows()[1].text);
    ensure!(!plain.contains('*'));
    let modes = ["markdown", "prepared", "stream", "decode"];
    for round in 0..36 {
        for i in 0..modes.len() {
            let mode = modes[(i + round) % modes.len()];
            if mode == "decode" {
                let start = Instant::now();
                let decoded = Slice::decode(black_box(&template)).context("invalid metadata")?;
                let ns = start.elapsed().as_nanos();
                ensure!(decoded == expected);
                if round >= 6 {
                    println!(
                        "{name},{},{},{mode},{round},0,{ns},0,{ns}",
                        source.len(),
                        template.len()
                    );
                }
                continue;
            }
            let mut doc = document()?;
            let start = Instant::now();
            let (mut parse_ns, mut convert_ns) = (0, 0);
            match mode {
                "markdown" => doc.paste(black_box(source), None)?,
                "prepared" => doc.paste(&plain, Some(black_box(&template)))?,
                _ => {
                    let (received, pairs) = parse(black_box(&parts));
                    parse_ns = start.elapsed().as_nanos();
                    let (text, data) = clipboard(&received, &pairs)?;
                    convert_ns = start.elapsed().as_nanos() - parse_ns;
                    doc.paste(&text, Some(&data))?;
                }
            }
            let total = start.elapsed().as_nanos();
            verify(&mut doc, &reference)?;
            if round >= 6 {
                println!(
                    "{name},{},{},{mode},{round},{parse_ns},{convert_ns},{},{total}",
                    source.len(),
                    template.len(),
                    total - parse_ns - convert_ns
                );
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    println!("sample,bytes,metadata_bytes,mode,round,parse_ns,convert_ns,apply_ns,total_ns");
    sample("short", "前文 **粗体** 接着 *斜体* 后文。")?;
    sample(
        "sparse",
        &format!("{} **粗体** 接着 *斜体* 后文。", "普通文字 🌏 ".repeat(512)),
    )?;
    for count in [4, 16, 32, 64] {
        sample(
            &format!("mixed{count}"),
            &"前文 **粗体 *斜体* 粗体** 后文。".repeat(count),
        )?;
    }
    Ok(())
}

#[test]
fn commits_cjk_punctuation_and_nested_styles() -> Result<()> {
    let (source, pairs) = parse(&["前*", "**文", "，**", "*字"]);
    let (text, data) = clipboard(&source, &pairs)?;
    ensure!(text == "前文，字");
    let mut doc = document()?;
    doc.paste(&text, Some(&data))?;
    for redo in [false, true] {
        if redo {
            doc.replay(false)?;
            ensure!(doc.rows()[1].text.is_empty() && !doc.can_replay(false));
            doc.replay(true)?;
        }
        let row = &doc.rows()[1];
        ensure!(row.text == text && row.spans.len() == 1);
        let span = &row.spans[0];
        ensure!(span.range == (3..9) && span.bold && span.italic);
        ensure!(doc.selection == Selection::caret(doc.end()));
    }
    Ok(())
}
