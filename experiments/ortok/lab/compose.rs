#[path = "../../compose-baseline.rs"]
mod baseline;
use anyhow::{Result, ensure};
use blunt_emphasis::{PairRun, Paragraph, Policy, styled};
use ortok_notes::document::{Document, Position, Selection};
use std::{hint::black_box, time::Instant};

fn sample(name: &str, source: &str, rounds: usize) -> Result<()> {
    let parts: Vec<_> = source.split_inclusive(' ').collect();
    let at = Selection::caret(Position { row: 1, byte: 0 });
    let mut reference = None;
    for round in 0..rounds + 8 {
        for linear in [round % 2 == 0, round % 2 != 0] {
            let mut doc = Document::new("V0")?;
            doc.selection = at;
            let start = Instant::now();
            let (text, bold, italic) = if linear {
                let mut parser = styled::Composer::new(Policy::Cjk);
                for part in &parts {
                    black_box(parser.push(black_box(part)));
                }
                let result = parser.finish();
                (result.text, result.bold, result.italic)
            } else {
                let mut parser = baseline::Composer::new(Policy::Cjk);
                for part in &parts {
                    black_box(parser.push(black_box(part)));
                }
                let result = parser.finish();
                (result.text, result.bold, result.italic)
            };
            let parsed = start.elapsed().as_nanos();
            doc.submit_styles(&text, &bold, &italic)?;
            drop((text, bold, italic));
            let total = start.elapsed().as_nanos();
            let slice = doc.copy_block(1)?;
            if let Some(expected) = &reference {
                ensure!(&slice == expected);
            }
            ensure!(doc.selection == Selection::caret(doc.end()));
            doc.replay(false)?;
            ensure!(doc.rows()[1].text.is_empty() && doc.selection == at);
            doc.replay(true)?;
            ensure!(doc.copy_block(1)? == slice);
            reference = Some(slice);
            if round >= 8 {
                println!("{name},{},{round},{linear},{parsed},{total}", source.len());
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let rounds = std::env::args()
        .nth(1)
        .map(|arg| arg.parse())
        .transpose()?
        .unwrap_or(48);
    println!("sample,bytes,round,linear,parse_ns,total_ns");
    sample("short", "前文 **粗体** 接着 *斜体* 后文。", rounds)?;
    sample(
        "sparse",
        &format!("{} **粗体** 接着 *斜体* 后文。", "普通文字🌏".repeat(4096)),
        rounds,
    )?;
    sample(
        "mixed",
        &"前文 **粗体 *斜体* 粗体** 后文。".repeat(64),
        rounds,
    )?;
    sample(
        "nested",
        &format!("{}x{}", "**a ".repeat(4096), " b**".repeat(4096)),
        rounds,
    )?;
    Ok(())
}
