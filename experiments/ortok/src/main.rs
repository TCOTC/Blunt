use anyhow::{Result, ensure};
use blunt_append::{Stream, Strong};
use ortok_notes::document::{Document, Position, Selection};
use std::{hint::black_box, time::Instant};

fn body() -> Result<Document> {
    let mut doc = Document::new("V0")?;
    doc.selection = Selection::caret(Position { row: 1, byte: 0 });
    Ok(doc)
}

fn bold(doc: &mut Document, text: &str) -> Result<()> {
    doc.toggle("bold")?;
    doc.input(text)?;
    doc.end_input();
    Ok(())
}

fn verify(doc: &mut Document, text: &str) -> Result<()> {
    ensure!(doc.rows().len() == 2 && doc.rows()[1].text == text);
    let spans = &doc.rows()[1].spans;
    ensure!(spans.len() == 1 && spans[0].bold && spans[0].range == (0..text.len()));
    ensure!(doc.selection == Selection::caret(doc.end()));
    doc.replay(false)?;
    ensure!(doc.rows()[1].text.is_empty() && doc.rows()[1].spans.is_empty());
    ensure!(!doc.can_replay(false) && doc.can_replay(true));
    ensure!(doc.selection == Selection::caret(Position { row: 1, byte: 0 }));
    doc.replay(true)?;
    ensure!(doc.rows()[1].text == text && doc.rows()[1].spans[0].bold);
    Ok(())
}

fn formatted(sample: &str, content: &str, round: usize) -> Result<()> {
    let source = format!("**{content}**");
    let modes = ["native", "scan", "paste"];
    for i in 0..modes.len() {
        let mode = modes[(round + i) % modes.len()];
        let mut doc = body()?;
        let now = Instant::now();
        match mode {
            "native" => bold(&mut doc, black_box(content))?,
            "scan" => {
                let mut region = None;
                Strong::default().push(black_box(&source), |range| region = Some(range));
                let range = region.ok_or_else(|| anyhow::anyhow!("missing strong range"))?;
                bold(&mut doc, &source[range])?;
            }
            _ => doc.paste(black_box(&source), None)?,
        }
        let ns = now.elapsed().as_nanos();
        verify(&mut doc, content)?;
        if round >= 12 {
            println!("{sample},{},{mode},{round},1,{ns}", content.len());
        }
    }
    Ok(())
}

fn typing(base: &str, round: usize) -> Result<()> {
    let chars = ["中", "文", "🙂", "a"].repeat(8);
    for i in 0..2 {
        let scan = (i + round) % 2 == 0;
        let mut doc = body()?;
        doc.input(base)?;
        doc.end_input();
        let mut state = Strong::default();
        let now = Instant::now();
        for ch in &chars {
            if scan {
                state.push(black_box(ch), |span| {
                    black_box(span);
                });
            }
            doc.input(ch)?;
        }
        doc.end_input();
        let ns = now.elapsed().as_nanos();
        let expected = format!("{base}{}", chars.concat());
        ensure!(doc.rows()[1].text == expected && doc.rows()[1].spans.is_empty());
        ensure!(doc.selection == Selection::caret(doc.end()));
        doc.replay(false)?;
        ensure!(doc.rows()[1].text == base);
        if round >= 12 {
            let mode = if scan { "scan" } else { "native" };
            println!("typing,{},{mode},{round},{},{ns}", base.len(), chars.len());
        }
    }
    Ok(())
}

fn stream_writes(source: &str, round: usize) -> Result<()> {
    let sizes = [40, 320, source.len()];
    for i in 0..sizes.len() {
        let size = sizes[(round + i) % sizes.len()];
        let mut doc = body()?;
        let mut stream = Stream::default();
        let mut written = 0;
        let now = Instant::now();
        for start in (0..source.len()).step_by(40) {
            stream.push(black_box(&source[start..start + 40]), |_| unreachable!());
            let len = stream.source().len();
            if len - written >= size {
                doc.input(&stream.source()[written..])?;
                written = len;
            }
        }
        let text = stream.finish(|_| unreachable!());
        doc.end_input();
        let ns = now.elapsed().as_nanos();
        ensure!(text == source && written == source.len());
        ensure!(doc.rows()[1].text == source && doc.rows()[1].spans.is_empty());
        ensure!(doc.selection == Selection::caret(doc.end()));
        doc.replay(false)?;
        ensure!(doc.rows()[1].text.is_empty() && !doc.can_replay(false));
        doc.replay(true)?;
        ensure!(doc.rows()[1].text == source);
        if round >= 12 {
            println!(
                "stream,{},batch{size},{round},{},{ns}",
                source.len(),
                source.len() / size
            );
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    println!("sample,bytes,mode,round,actions,ns");
    for count in [8, 1024] {
        let text = "中文🌏".repeat(count);
        for round in 0..132 {
            formatted("bold", &text, round)?;
            typing(&text, round)?;
            if count == 1024 {
                stream_writes(&text, round)?;
            }
        }
    }
    Ok(())
}

#[test]
fn plain_stream_finishes_without_copying_the_source() -> Result<()> {
    use blunt_emphasis::{Policy, styled::Composer};

    let mut input = Composer::new(Policy::Cjk);
    for part in ["中文", "🌏", "正文"] {
        input.push(part);
    }
    let mut output = None;
    let allocation = allocation_counter::measure(|| output = Some(input.finish()));
    let output = output.unwrap();
    assert_eq!(allocation.count_total, 0);
    assert!(output.bold.is_empty() && output.italic.is_empty());
    let mut doc = body()?;
    doc.input(&output.text)?;
    doc.end_input();
    ensure!(doc.rows()[1].text == "中文🌏正文" && doc.rows()[1].spans.is_empty());
    doc.replay(false)?;
    ensure!(doc.rows()[1].text.is_empty());
    Ok(())
}
