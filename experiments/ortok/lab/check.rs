use anyhow::{Result, ensure};
use blunt_emphasis::{Policy, styled::Composer};
use ortok_notes::document::{Document, Position, Selection};

fn caret(byte: usize) -> Selection {
    Selection::caret(Position { row: 1, byte })
}

fn paragraph(input: &str, optimized: bool) -> Result<Document> {
    let mut doc = Document::new("V0")?;
    doc.selection = caret(0);
    if optimized {
        let mut composer = Composer::new(Policy::Cjk);
        for (offset, c) in input.char_indices() {
            composer.push(&input[offset..offset + c.len_utf8()]);
        }
        let output = composer.finish();
        doc.submit_styles(&output.text, &output.bold, &output.italic)?;
    } else {
        doc.paste(input, None)?;
    }
    Ok(doc)
}

fn same(a: &Document, b: &Document) -> Result<()> {
    ensure!(a.rows().len() == b.rows().len());
    for (left, right) in a.rows().iter().zip(b.rows()) {
        ensure!(left.kind == right.kind && left.text == right.text && left.spans == right.spans);
        ensure!(left.props == right.props && left.depth == right.depth);
    }
    Ok(())
}

#[test]
fn edits_at_every_boundary() -> Result<()> {
    for text in [
        "前文 **粗体 *斜体* 粗体** 后文。",
        "***中文🌏***",
        "*one **two** three*",
        "**a** 中 *b*",
        "前 **𠮷🙂** 字",
    ] {
        let reference = paragraph(text, false)?;
        let doc = paragraph(text, true)?;
        same(&reference, &doc)?;
        same(&reference, &doc.reopen()?)?;
        let content = &doc.rows()[1].text;
        for byte in content
            .char_indices()
            .map(|(i, _)| i)
            .chain([content.len()])
        {
            let mut a = reference.reopen()?;
            let mut b = doc.reopen()?;
            for current in [&mut a, &mut b] {
                current.selection = caret(byte);
                current.input("测")?;
                current.end_input();
            }
            same(&a, &b)?;
            ensure!(a.selection == b.selection);
            for redo in [false, true] {
                a.replay(redo)?;
                b.replay(redo)?;
                same(&a, &b)?;
                ensure!(a.selection == b.selection);
            }
        }
    }
    Ok(())
}

#[test]
fn simultaneous_edits_converge() -> Result<()> {
    let mut reference = None;
    for optimized in [false, true] {
        let doc = paragraph("**前 *中* 后**", optimized)?;
        let mut a = doc.reopen()?;
        let mut b = doc.reopen()?;
        a.selection = caret(4);
        b.selection = caret(7);
        a.input("左")?;
        b.input("右")?;
        a.end_input();
        b.end_input();
        let left = a.snapshot()?;
        let right = b.snapshot()?;
        let merged = Document::merge_snapshots(&left, &right)?;
        same(&merged, &Document::merge_snapshots(&right, &left)?)?;
        ensure!(merged.rows()[1].text == "前 左中右 后");
        same(&merged, &merged.reopen()?)?;
        if let Some(expected) = &reference {
            same(&merged, expected)?;
        } else {
            reference = Some(merged);
        }
    }
    Ok(())
}

#[test]
fn invalid_targets_and_ranges_leave_document_intact() -> Result<()> {
    let mut doc = Document::new("V0")?;
    let before = doc.revision();
    ensure!(doc.submit_styles("文", &[], &[]).is_err());
    doc.selection = caret(0);
    for invalid in [0..1, 0..7, 3..3] {
        ensure!(
            doc.submit_styles("中文", std::slice::from_ref(&invalid), &[])
                .is_err()
        );
    }
    ensure!(doc.submit_styles("中文", &[0..6, 3..6], &[]).is_err());
    ensure!(doc.revision() == before && doc.rows()[1].text.is_empty() && !doc.can_replay(false));
    doc.input("保留")?;
    doc.end_input();
    doc.selection = caret(0);
    ensure!(doc.submit_styles("文", &[], &[]).is_err());
    ensure!(doc.rows()[1].text == "保留");
    Ok(())
}
