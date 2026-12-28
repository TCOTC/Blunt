use anyhow::{Result, ensure};
use ortok_notes::{
    document::{Document, Position, Selection},
    storage,
};
use std::time::Instant;

fn at(byte: usize) -> Position {
    Position { row: 1, byte }
}

fn paragraph(source: &str) -> Result<Document> {
    let mut doc = Document::new("V0")?;
    doc.selection = Selection::caret(at(0));
    doc.paste(source, None)?;
    Ok(doc)
}

fn sample(name: &str, prefix: &str, suffix: &str) -> Result<()> {
    let old = "🙂旧";
    let original = paragraph(&format!("{prefix}{old}{suffix}"))?;
    let bytes = original.snapshot()?;
    let expected = paragraph(&format!("{prefix}**新**{suffix}"))?;
    let selected = Selection {
        anchor: at(prefix.len() + old.len()),
        head: at(prefix.len()),
    };
    for round in 0..36 {
        let store = storage::empty();
        store.import(&bytes)?;
        let mut doc = Document::open(store)?;
        doc.selection = selected;
        let start = Instant::now();
        doc.paste("**新**", None)?;
        let ns = start.elapsed().as_nanos();
        for redo in [false, true] {
            if redo {
                doc.replay(false)?;
                ensure!(doc.selection == selected && doc.rows() == original.rows());
                doc.replay(true)?;
            }
            ensure!(doc.selection == Selection::caret(at(prefix.len() + "新".len())));
            ensure!(doc.copy_block(1)? == expected.copy_block(1)?);
        }
        if round >= 6 {
            println!("{name},{round},{ns}");
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    println!("sample,round,total_ns");
    let plain = "普通文字 🌏 ".repeat(1024) + "尾";
    sample("short", "前 ", " 后")?;
    sample("prefix", &plain, " 后")?;
    sample("suffix", "前 ", &plain)?;
    sample("styled", "前 ", &" 甲 *乙* 丙 ~~丁~~".repeat(128))
}
