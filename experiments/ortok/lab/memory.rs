#[path = "../examples/support/mod.rs"]
mod support;
use allocation_counter::measure;
use anyhow::{Result, ensure};
use blunt_emphasis::{Policy, styled::Composer};
use ortok_notes::document::{Document, Position, Selection};
use std::hint::black_box;

fn sample(name: &str, source: &str) -> Result<()> {
    let parts: Vec<_> = source.split_inclusive(' ').collect();
    let mut reference = Document::new("V0")?;
    reference.selection = Selection::caret(Position { row: 1, byte: 0 });
    reference.paste(source, None)?;
    for round in 0..10 {
        for i in 0..2 {
            let optimized = (round + i) % 2 == 0;
            let mut doc = Document::new("V0")?;
            doc.selection = Selection::caret(Position { row: 1, byte: 0 });
            let mut result = Ok(());
            let info = measure(|| {
                result = if optimized {
                    let mut composer = Composer::new(Policy::Cjk);
                    for part in &parts {
                        black_box(composer.push(part));
                    }
                    let output = composer.finish();
                    doc.submit_styles(&output.text, &output.bold, &output.italic)
                } else {
                    let (input, pairs) = support::parse(&parts);
                    let (plain, data) = support::clipboard(&input, &pairs).expect("valid source");
                    doc.paste(&plain, Some(&data))
                };
            });
            result?;
            ensure!(
                doc.rows()[1].text == reference.rows()[1].text
                    && doc.rows()[1].spans == reference.rows()[1].spans
            );
            if round >= 2 {
                let mode = if optimized { "stream" } else { "clipboard" };
                println!(
                    "{name},{mode},{round},{},{},{},{}",
                    info.count_total, info.bytes_total, info.bytes_max, info.bytes_current
                );
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    println!("sample,mode,round,allocations,allocated_bytes,peak_net_bytes,retained_net_bytes");
    support::samples(&[4, 16, 64], sample)
}
