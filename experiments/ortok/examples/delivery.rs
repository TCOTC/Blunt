#[path = "support/note.rs"]
mod note;

use anyhow::{Context, Result, ensure};
use note::{Rendered, reopen, replay};
use ortok_notes::{
    block::Kind,
    document::{Document, Position, Selection, transfer::Slice},
};
use std::{borrow::Cow, hint::black_box};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Path {
    Raw,
    Fixed,
    Direct,
}

struct Sample {
    name: &'static str,
    md: String,
    text: String,
    bold: &'static str,
    raw: Option<&'static str>,
    breaks: usize,
}

fn samples() -> Vec<Sample> {
    let pad = "普通文字🌏e\u{301}。".repeat(128);
    let mut cases = vec![Sample {
        name: "break_context",
        md: "<br>\r\n**跨行正文**\r\n".into(),
        text: "\n跨行正文".into(),
        bold: "跨行正文",
        raw: Some("\n 跨行正文"),
        breaks: 1,
    }];
    for (name, md, text, breaks) in [
        ("plain", pad.clone(), pad.clone(), 0),
        ("soft", format!("甲\n乙{pad}"), format!("甲 乙{pad}"), 0),
        (
            "early",
            format!("甲<br> 乙{pad}"),
            format!("甲\n 乙{pad}"),
            1,
        ),
        (
            "late",
            format!("{pad}甲<br> 乙"),
            format!("{pad}甲\n 乙"),
            1,
        ),
        (
            "dense",
            "甲<br> 乙。".repeat(192),
            "甲\n 乙。".repeat(192),
            192,
        ),
    ] {
        cases.push(Sample {
            name,
            md: md + "**尾**",
            text: text + "尾",
            bold: "尾",
            raw: None,
            breaks,
        });
    }
    cases
}

#[derive(Debug, PartialEq, Eq)]
struct Sizes {
    fallback: bool,
    html: usize,
    input: usize,
    metadata: usize,
}

fn write(
    doc: &mut Document,
    slots: &[String],
    path: Path,
    mut mark: impl FnMut(usize),
) -> Result<Sizes> {
    let frame = Rendered::single(black_box(slots))?;
    mark(0);
    let html = if path == Path::Raw {
        Cow::Borrowed(frame.html.as_str())
    } else {
        frame.note_html()
    };
    let mut sizes = Sizes {
        fallback: frame.fallback,
        html: frame.html.len(),
        input: html.len(),
        metadata: 0,
    };
    mark(1);
    if path == Path::Direct {
        doc.paste_block(1, "", None, Some(&html))?;
        mark(4);
    } else {
        let body = Slice::from_html(&html).context("HTML import")?;
        drop(html);
        mark(2);
        let metadata = body.encode()?;
        sizes.metadata = metadata.len();
        mark(3);
        doc.paste_block(1, "", Some(&metadata), None)?;
        mark(4);
    }
    Ok(sizes)
}

fn check(doc: &Document, s: &Sample, path: Path, sizes: &Sizes, base: &Document) -> Result<()> {
    ensure!(sizes.fallback == (s.name != "plain"));
    let removed = if path == Path::Raw { 0 } else { s.breaks };
    ensure!(sizes.html == sizes.input + removed);
    ensure!((sizes.metadata == 0) == (path == Path::Direct));
    let text: &str = match (path, s.raw) {
        (Path::Raw, Some(raw)) => raw,
        _ => &s.text,
    };
    ensure!(doc.rows().len() == 2 && doc.revision() == 1 && doc.structure_revision() == 1);
    let row = &doc.rows()[1];
    ensure!(doc.id() == base.id() && row.id != base.rows()[1].id);
    ensure!(row.kind == Kind::Paragraph && row.text == text && text.ends_with(s.bold));
    ensure!(row.spans.len() == 1 && row.spans[0].bold);
    ensure!(row.spans[0].range == (text.len() - s.bold.len()..text.len()));
    ensure!(doc.selection == Selection::caret(doc.end()));
    ensure!(doc.can_replay(false) && !doc.can_replay(true));
    Ok(())
}

fn verify(base: &Document, cases: &[Sample]) -> Result<()> {
    let mut rejected = reopen(base)?;
    let err = write(&mut rejected, &["[坏](z:z)".into()], Path::Fixed, |_| {}).unwrap_err();
    ensure!(err.downcast_ref::<blunt_convert::Error>() == Some(&blunt_convert::Error::Destination));
    ensure!(rejected.rows() == base.rows() && rejected.selection == base.selection);
    ensure!(rejected.revision() == 0 && !rejected.can_replay(false));
    for s in cases {
        for path in [Path::Raw, Path::Fixed, Path::Direct] {
            let mut doc = reopen(base)?;
            let sizes = write(&mut doc, std::slice::from_ref(&s.md), path, |_| {})?;
            check(&doc, s, path, &sizes, base).with_context(|| format!("{} {path:?}", s.name))?;
            let text = &doc.rows()[1].text;
            let plain = text[..text.len() - s.bold.len()].replace('\n', "<br>");
            let html = format!("<p>{plain}<strong>{}</strong></p>", s.bold);
            ensure!(Some(doc.copy_block(1)?) == Slice::from_html(&html));
            let saved = reopen(&doc)?;
            replay(&mut doc, false, base, base.selection)?;
            ensure!(!doc.can_replay(false));
            replay(&mut doc, true, &saved, saved.selection)?;
            ensure!(!doc.can_replay(true));
        }
    }
    Ok(())
}

#[cfg(feature = "measure-memory")]
fn measure(doc: &mut Document, slots: &[String], path: Path, _: &str) -> Result<(Sizes, String)> {
    let mut result = None;
    let info = allocation_counter::measure(|| result = Some(write(doc, slots, path, |_| {})));
    let sizes = result.context("missing allocation sample")??;
    let fields = format!(
        "{},{},{},{}",
        info.count_total, info.bytes_total, info.bytes_max, info.bytes_current
    );
    Ok((sizes, fields))
}

#[cfg(not(feature = "measure-memory"))]
fn measure(
    doc: &mut Document,
    slots: &[String],
    path: Path,
    mode: &str,
) -> Result<(Sizes, String)> {
    use std::time::Instant;
    if mode == "--time" {
        let start = Instant::now();
        let sizes = write(doc, slots, path, |_| {})?;
        return Ok((sizes, start.elapsed().as_nanos().to_string()));
    }
    let mut end = [0; 5];
    let start = Instant::now();
    let sizes = write(doc, slots, path, |i| end[i] = start.elapsed().as_nanos())?;
    let f = start.elapsed().as_nanos();
    let [a, b, c, d, e] = end;
    let fields = if path == Path::Direct {
        format!("{a},{},,,{},{}", b - a, e - b, f - e)
    } else {
        format!("{a},{},{},{},{},{}", b - a, c - b, d - c, e - d, f - e)
    };
    Ok((sizes, fields))
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next();
    ensure!(args.next().is_none(), "only one mode at a time");
    let options = match mode.as_deref() {
        None => None,
        #[cfg(feature = "measure-memory")]
        Some("--memory") => Some((
            2,
            6,
            "allocations,allocated_bytes,peak_net_bytes,retained_net_bytes",
        )),
        #[cfg(not(feature = "measure-memory"))]
        Some("--time") => Some((6, 12, "total_ns")),
        #[cfg(not(feature = "measure-memory"))]
        Some("--stages") => Some((
            6,
            12,
            "frame_ns,compact_ns,slice_ns,encode_ns,paste_ns,drop_ns",
        )),
        Some(flag) => anyhow::bail!("unsupported in this build: {flag}"),
    };
    let mut cases = samples();
    let mut base = Document::new("V0")?;
    base.selection = Selection::caret(Position { row: 1, byte: 0 });
    verify(&base, &cases)?;
    let Some((warm, rounds, header)) = options else {
        println!(
            "verified {} samples, raw break_context excluded from measurements",
            cases.len()
        );
        return Ok(());
    };
    let mode = mode.context("sampling mode")?;
    println!(
        "case,path,round,md_bytes,breaks,fallback,html_bytes,input_bytes,metadata_bytes,{header}"
    );
    let reverse = mode == "--time" && std::env::var_os("BLUNT_DELIVERY_REVERSE").is_some();
    if reverse {
        cases.reverse();
    }
    for s in &cases {
        let modes = [Path::Fixed, Path::Direct, Path::Raw];
        let modes = &modes[..if s.raw.is_some() { 2 } else { 3 }];
        for round in 0..warm + rounds {
            for i in 0..modes.len() {
                let offset = if reverse { modes.len() - 1 - i } else { i };
                let path = modes[(offset + round) % modes.len()];
                let mut doc = reopen(&base)?;
                let (sizes, fields) = measure(&mut doc, std::slice::from_ref(&s.md), path, &mode)?;
                check(&doc, s, path, &sizes, &base)
                    .with_context(|| format!("{} {path:?} {round}", s.name))?;
                if round >= warm {
                    println!(
                        "{},{path:?},{round},{},{},{},{},{},{},{fields}",
                        s.name,
                        s.md.len(),
                        s.breaks,
                        sizes.fallback,
                        sizes.html,
                        sizes.input,
                        sizes.metadata
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn missing_slice_and_empty_block() -> Result<()> {
    let mut base = Document::new("V0")?;
    base.selection = Selection::caret(Position { row: 1, byte: 0 });
    assert!(Slice::from_html("<p></p>").is_some());
    for source in [String::new(), "> ".repeat(49) + "正文"] {
        let slots = std::slice::from_ref(&source);
        let mut doc = reopen(&base)?;
        let error = write(&mut doc, slots, Path::Fixed, |_| {}).unwrap_err();
        assert_eq!(error.to_string(), "HTML import");
        assert_eq!(doc.rows(), base.rows());
        assert_eq!(doc.selection, base.selection);
        assert_eq!(doc.revision(), 0);
        assert!(!doc.can_replay(false));

        let sizes = write(&mut doc, slots, Path::Direct, |_| {})?;
        assert_eq!(sizes.html == 0, source.is_empty());
        assert_eq!(doc.rows().len(), 2);
        assert_eq!(doc.rows()[1].kind, Kind::Paragraph);
        assert!(doc.rows()[1].text.is_empty());
        assert_ne!(doc.rows()[1].id, base.rows()[1].id);
        assert_eq!((doc.revision(), doc.structure_revision()), (1, 1));
        replay(&mut doc, false, &base, base.selection)?;
    }
    let mut doc = reopen(&base)?;
    doc.paste_rich("", None, Some(""))?;
    assert_eq!(doc.rows(), base.rows());
    assert_eq!(doc.revision(), 0);
    assert!(!doc.can_replay(false));
    Ok(())
}
