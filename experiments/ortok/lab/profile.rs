#[path = "../examples/support/mod.rs"]
mod support;
use anyhow::{Context, Result, ensure};
use blunt_emphasis::{
    Policy,
    styled::{Composer, StyledText},
};
use ortok_notes::document::{
    Document, Position, Selection,
    transfer::{
        Slice,
        probe::{self, Mode},
    },
};
use std::{hint::black_box, time::Instant};

fn body() -> Result<Document> {
    let mut doc = Document::new("V0")?;
    doc.selection = Selection::caret(Position { row: 1, byte: 0 });
    Ok(doc)
}

fn compare(doc: &Document, reference: &Document) -> Result<()> {
    ensure!(doc.rows().len() == reference.rows().len());
    let row = &doc.rows()[1];
    let expected = &reference.rows()[1];
    ensure!(row.kind == expected.kind && row.text == expected.text && row.props == expected.props);
    ensure!(
        row.spans == expected.spans,
        "different spans {:?} vs {:?}",
        row.spans,
        expected.spans
    );
    Ok(())
}

fn verify(doc: &mut Document, reference: &Document, persisted: bool) -> Result<()> {
    compare(doc, reference)?;
    ensure!(doc.selection == reference.selection && doc.selection == Selection::caret(doc.end()));
    ensure!(
        doc.changed() == reference.changed()
            && doc.structure_revision() == reference.structure_revision()
    );
    if persisted {
        compare(&doc.reopen()?, reference)?;
    }
    doc.replay(false)?;
    ensure!(doc.rows()[1].text.is_empty() && doc.rows()[1].spans.is_empty());
    ensure!(!doc.can_replay(false) && doc.can_replay(true));
    ensure!(doc.selection == Selection::caret(Position { row: 1, byte: 0 }));
    doc.replay(true)?;
    compare(doc, reference)?;
    ensure!(doc.selection == reference.selection);
    Ok(())
}

fn sample(name: &str, source: &str) -> Result<()> {
    let parts: Vec<_> = source.split_inclusive(' ').collect();
    let compose = || {
        let mut composer = Composer::new(Policy::Cjk);
        for part in &parts {
            black_box(composer.push(black_box(part)));
        }
        composer.finish()
    };
    let styled = compose();
    let submit = |doc: &mut Document, data: &StyledText| {
        doc.submit_styles(&data.text, &data.bold, &data.italic)
    };
    let slice = Slice::from_markdown(source).context("no reference")?;
    let json = slice.encode()?;
    let mut reference = body()?;
    probe::begin(Mode::Original);
    reference.paste(source, None)?;
    let text = &reference.rows()[1].text;
    let modes = [
        ("metadata", Mode::Original),
        ("direct", Mode::Original),
        ("split", Mode::Split),
        ("merged", Mode::Merged),
        ("ranges", Mode::Original),
        ("stream", Mode::Original),
        ("clipboard", Mode::Original),
        ("paste", Mode::Original),
    ];
    for round in 0..48 {
        for i in 0..modes.len() {
            let (label, mode) = modes[(round + i) % modes.len()];
            let mut doc = body()?;
            probe::begin(mode);
            let start = Instant::now();
            match label {
                "metadata" => doc.paste(text, Some(black_box(&json)))?,
                "ranges" => submit(&mut doc, black_box(&styled))?,
                "stream" => submit(&mut doc, &compose())?,
                "clipboard" => {
                    let (received, pairs) = support::parse(black_box(&parts));
                    let (plain, metadata) = support::clipboard(&received, &pairs)?;
                    doc.paste(&plain, Some(&metadata))?;
                }
                "paste" => doc.paste(black_box(source), None)?,
                _ => doc.submit(black_box(&slice))?,
            }
            let total = start.elapsed().as_nanos();
            let [write, edit, projection, commit] = probe::times();
            verify(&mut doc, &reference, round == 0)?;
            if round >= 8 {
                println!(
                    "{name},{label},{round},{write},{},{projection},{commit},{total}",
                    edit.saturating_sub(write)
                );
            }
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    println!("sample,mode,round,write_ns,other_edit_ns,projection_ns,commit_ns,total_ns");
    support::samples(&[4, 16, 64], sample)
}
