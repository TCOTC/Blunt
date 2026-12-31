#[path = "../examples/support/note.rs"]
mod note;

use anyhow::{Context, Result, ensure};
use note::{Rendered, reopen, replay};
use ortok_notes::{
    block::{Kind, WebAddress},
    document::{Document, Position, Selection, transfer::Slice},
};
use std::process::Command;

struct Frame {
    source: String,
    html: String,
    body: Slice,
    fallback: bool,
}

fn project(source: String) -> Result<Frame> {
    let rendered = Rendered::single(std::slice::from_ref(&source))?;
    let body = Slice::from_html(&rendered.note_html()).context("unsupported note content")?;
    Ok(Frame {
        source,
        html: rendered.html,
        body,
        fallback: rendered.fallback,
    })
}

fn reverse(doc: &Document) -> Selection {
    Selection {
        anchor: doc.end(),
        head: Position { row: 1, byte: 0 },
    }
}

fn verify(doc: &Document, frame: &Frame) -> Result<Document> {
    let mut saved = reopen(doc)?;
    saved.selection = reverse(&saved);
    if saved.selection.anchor == saved.selection.head {
        assert_eq!(saved.copy_block(1)?, frame.body);
    } else {
        assert_eq!(saved.copy()?.as_ref(), Some(&frame.body));
    }
    saved.selection = doc.selection;
    Ok(saved)
}

fn install(doc: &mut Document, frame: &Frame) -> Result<Document> {
    assert_eq!(doc.rows().len(), 2);
    let revision = doc.revision();
    let original = doc.rows()[1].id.clone();
    let root = doc.id().to_owned();
    doc.paste_block(1, "", Some(&frame.body.encode()?), None)?;
    assert_eq!(doc.revision(), revision + 1);
    assert_eq!(doc.id(), root);
    assert!(doc.rows()[1..].iter().all(|b| b.id != original));
    assert_eq!(doc.selection, Selection::caret(doc.end()));
    verify(doc, frame)
}

fn fixture(frame: &Frame) -> Result<Document> {
    let mut doc = Document::new("V0")?;
    doc.enter(false)?;
    let blank = reopen(&doc)?;
    let saved = install(&mut doc, frame)?;
    replay(&mut doc, false, &blank, blank.selection)?;
    assert!(!doc.can_replay(false));
    replay(&mut doc, true, &saved, saved.selection)?;
    assert!(!doc.can_replay(true));
    Ok(saved)
}

#[test]
fn hard_break_matches_native_markdown() -> Result<()> {
    let native = Slice::from_markdown("甲\\\n**乙**").context("native hard break")?;
    for md in [
        "甲\\\n**乙**",
        "甲  \n**乙**",
        "甲<br>**乙**",
        "甲<br>\r\n**乙**",
    ] {
        let f = project(md.into())?;
        assert_eq!(f.html, "<p>甲<br />\n<strong>乙</strong></p>\n");
        let mut raw = Document::new("V0")?;
        raw.enter(false)?;
        raw.paste_rich("", None, Some(&f.html))?;
        assert_eq!(raw.rows()[1].text, "甲\n 乙");
        assert_eq!(raw.rows()[1].spans[0].range, "甲\n ".len().."甲\n 乙".len());
        reopen(&raw)?;
        assert_eq!(f.body, native);
        let doc = fixture(&f)?;
        let row = &doc.rows()[1];
        assert_eq!(row.text, "甲\n乙");
        assert_eq!(row.spans.len(), 1);
        assert!(row.spans[0].bold);
        assert_eq!(row.spans[0].range, "甲\n".len()..row.text.len());
    }
    let bad = project("[坏](z:z)".into())
        .err()
        .context("invalid scheme accepted")?;
    assert_eq!(
        bad.downcast_ref::<blunt_convert::Error>(),
        Some(&blunt_convert::Error::Destination)
    );
    Ok(())
}

#[test]
fn preserve_user_spaces_and_code() -> Result<()> {
    let mut doc = Document::new("V0")?;
    doc.enter(false)?;
    doc.input("甲")?;
    doc.enter(true)?;
    doc.input(" 乙")?;
    assert_eq!(doc.rows()[1].text, "甲\n 乙");
    let native = reopen(&doc)?.copy_block(1)?;
    let plain = native.html(|_| String::new());
    assert_eq!(plain, "<p>甲<br> 乙</p>");
    for html in [plain, native.clipboard_html(|_| String::new())] {
        assert_eq!(Slice::from_html(&html).as_ref(), Some(&native));
    }
    for (md, text) in [
        ("甲<br> 乙", "甲\n 乙"),
        ("甲<br>&#32;乙", "甲\n 乙"),
        ("甲<br>&nbsp;乙", "甲\n\u{a0}乙"),
        ("甲<br>\u{3000}乙", "甲\n\u{3000}乙"),
        ("甲\n乙", "甲 乙"),
        ("甲<br><br>乙", "甲\n\n乙"),
        ("甲<br>", "甲\n"),
        ("甲<em>乙<br></em>丙", "甲乙\n丙"),
        ("甲<br>🌏e\u{301}", "甲\n🌏e\u{301}"),
        ("甲 \t 乙", "甲 乙"),
    ] {
        let f = project(md.into())?;
        assert_eq!(f.body == native, text == "甲\n 乙", "{md:?}");
        let fixed = fixture(&f)?;
        let p = &fixed.rows()[1];
        assert_eq!((p.kind, p.text.as_str()), (Kind::Paragraph, text), "{md:?}");
    }
    let code = fixture(&project("~~~\n<br />\n  乙\n~~~".into())?)?;
    assert_eq!(code.rows()[1].kind, Kind::Code);
    assert_eq!(code.rows()[1].text, "<br />\n  乙\n");
    doc.paste_block(1, "", None, Some("<pre>甲<br />\n乙</pre>"))?;
    assert_eq!(doc.rows()[1].text, "甲\n\n乙");
    Ok(())
}

#[test]
fn attribute_and_body_breaks_are_distinct() -> Result<()> {
    for (md, expected, hard_breaks) in [
        ("a<br>&#10;b", "<p>a<br> b</p>", 1),
        (
            "[a<br>b](https://example.org/)",
            "<p><a href=\"https://example.org/\">a<br>b</a></p>",
            1,
        ),
        ("![a<br>b](/img)", "<p>a b</p>", 0),
        (
            "- a<br>**b**\n- c",
            "<ul><li>a<br><strong>b</strong></li><li>c</li></ul>",
            1,
        ),
        (
            "- <br>\n  - b",
            "<ul><li><br><ul><li>b</li></ul></li></ul>",
            1,
        ),
        ("> a<br>b", "<blockquote><p>a<br>b</p></blockquote>", 1),
    ] {
        let frame = project(md.into())?;
        assert_eq!(
            frame.html.matches("<br />\n").count(),
            hard_breaks,
            "{md:?} -> {:?}",
            frame.html
        );
        let expected = Slice::from_html(expected).context("expected native content")?;
        assert_eq!(frame.body, expected, "{md:?}");
    }
    Ok(())
}

#[test]
fn table_cell_break_survives_projection_without_extra_space() -> Result<()> {
    let frame = project("| 说明 |\n| --- |\n| 甲<br>乙 |".into())?;
    assert!(frame.body.html(|_| unreachable!()).contains("甲<br>乙"));
    assert_eq!(
        frame.body.markdown(|_| unreachable!()),
        "| 说明 |\n| --- |\n| 甲 乙 |"
    );
    Ok(())
}

#[test]
fn native_markdown_preserves_code_spaces_and_empty_link_labels() -> Result<()> {
    for (source, html, original, imported) in [
        ("`a  b`", "<p><code>a  b</code></p>\n", "a  b", "a b"),
        (
            "[`a  b`](https://e.co/)",
            "<p><a href=\"https://e.co/\"><code>a  b</code></a></p>\n",
            "a  b",
            "a b",
        ),
        (
            "[](https://e.co/)",
            "<p><a href=\"https://e.co/\"></a></p>\n",
            "https://e.co/",
            "",
        ),
    ] {
        let native = Slice::from_markdown(source).context("Markdown import")?;
        let frame = project(source.into())?;
        assert_eq!(frame.html, html);
        assert_eq!(Slice::from_html(html).as_ref(), Some(&frame.body));
        assert_ne!(frame.body, native);
        let clipboard = native.clipboard_html(|_| String::new());
        assert_eq!(Slice::from_html(&clipboard).as_ref(), Some(&native));
        let projected = fixture(&frame)?;
        let projected_row = &projected.rows()[1];
        assert_eq!(projected_row.text, imported);
        if imported.is_empty() {
            assert!(projected_row.spans.is_empty());
        } else {
            assert_eq!(projected_row.spans.len(), 1);
            let span = &projected_row.spans[0];
            assert_eq!(span.range, 0..imported.len());
            assert!(span.code);
            assert_eq!(span.href.is_some(), source.starts_with('['));
        }
        assert_eq!(projected.copy_block(1)?, frame.body);
        let mut doc = Document::new("V0")?;
        doc.paste_block(1, "", Some(&native.encode()?), None)?;
        let saved = reopen(&doc)?;
        let row = &saved.rows()[1];
        assert_eq!(row.text, original);
        assert_eq!(row.spans.len(), 1);
        assert_eq!(row.spans[0].range, 0..original.len());
        assert_eq!(row.spans[0].code, source.contains('`'));
        assert_eq!(row.spans[0].href.is_some(), source.starts_with('['));
        assert_eq!(saved.copy_block(1)?, native);
    }
    Ok(())
}

#[test]
fn strikethrough_in_notes_stops_at_inline_code() -> Result<()> {
    for (md, html, note) in [
        (
            r"<kbd>~</kbd> ~a\~~b",
            "<p><kbd>~</kbd> <del>a~</del>b</p>\n",
            "<p><code>~</code> <s>a~</s>b</p>",
        ),
        (
            "~<code>~~+~~</code>~",
            "<p><del><code>~~+~~</code></del></p>\n",
            "<p><code>~~+~~</code></p>",
        ),
        (
            "~甲<code>x</code>乙~",
            "<p><del>甲<code>x</code>乙</del></p>\n",
            "<p><s>甲</s><code>x</code><s>乙</s></p>",
        ),
    ] {
        let frame = project(md.into())?;
        assert_eq!(frame.html, html, "{md}");
        let doc = fixture(&frame)?;
        let body = doc.copy_block(1)?;
        let exported = body.html(|_| unreachable!());
        assert_eq!(exported, note, "{md}");
        for html in [exported, body.clipboard_html(|_| unreachable!())] {
            assert_eq!(Slice::from_html(&html).as_ref(), Some(&body), "{md}");
        }
    }
    Ok(())
}

#[test]
fn literal_breaks_never_match_the_writer_token() -> Result<()> {
    for md in [
        "<!--\n<br />\n-->",
        "<pre>\n<br />\n</pre>",
        "~~~\n<br />\n~~~",
        "[a](/u \"x<br />\ny\")",
        "![a](/img \"x<br />\ny\")",
    ] {
        let frame = project(md.into())?;
        let html = frame.html;
        assert!(html.contains("&lt;br /&gt;"), "{md:?} -> {html:?}");
        assert!(!html.contains("<br />\n"), "{md:?} -> {html:?}");
        assert_eq!(
            frame.body,
            Slice::from_html(&html).context("direct import")?,
            "{md:?}"
        );
    }
    Ok(())
}

#[test]
fn pasted_reference_preserves_the_url_and_replays_the_selection() -> Result<()> {
    let literal = project("前🌏 [题][id] 后".into())?;
    let initial = fixture(&literal)?;
    let at = |prefix: &str| Position {
        row: 1,
        byte: prefix.len(),
    };
    let selected = Selection {
        anchor: at("前🌏 [题][id]"),
        head: at("前🌏 "),
    };
    let caret = at("前🌏 题");
    for (raw, encoded, stored) in [
        ("路^x", "%E8%B7%AF^x", "%E8%B7%AF%5Ex"),
        ("路`x", "%E8%B7%AF%60x", "%E8%B7%AF%60x"),
    ] {
        let definition = format!("\n\n[id]: https://host.test/{raw}");
        let expected = project(format!("{}{definition}", literal.source))?;
        let html = blunt_convert::to_html(&format!("[题][id]{definition}"))?;
        assert_eq!(
            html,
            format!("<p><a href=\"https://host.test/{encoded}\">题</a></p>\n")
        );
        let metadata = serde_json::json!({"gpui_html": html}).to_string();
        let mut doc = reopen(&initial)?;
        doc.selection = selected;
        assert_eq!(doc.selected(), "[题][id]");
        doc.paste_rich("题", Some(&metadata), Some(&html))?;
        assert_eq!((doc.revision(), doc.structure_revision()), (1, 0));
        assert_eq!(doc.changed(), 1..2);
        let row = &doc.rows()[1];
        assert_eq!(row.id, initial.rows()[1].id);
        assert_eq!(row.text, "前🌏 题 后");
        assert_eq!(row.spans.len(), 1);
        assert_eq!(row.spans[0].range, selected.head.byte..caret.byte);
        let address = format!("https://host.test/{stored}");
        assert_eq!(doc.selection, Selection::caret(caret));
        assert_eq!(doc.web_link().context("missing link")?.as_str(), address);
        let saved = verify(&doc, &expected)?;
        let body = doc.copy_block(1)?;
        let markdown = body.markdown(|_| unreachable!());
        assert_eq!(markdown, format!("前🌏 [题]({address}) 后"));
        assert_eq!(Slice::from_markdown(&markdown).as_ref(), Some(&body));
        replay(&mut doc, false, &initial, selected)?;
        assert!(!doc.can_replay(false));
        replay(&mut doc, true, &saved, saved.selection)?;
        assert!(!doc.can_replay(true));
    }
    Ok(())
}

fn trace(rows: &[(String, String, String)], name: &str, steps: &str) -> Result<Vec<Frame>> {
    let mut steps = steps.split_ascii_whitespace();
    let mut frames = Vec::new();
    let prefix = format!("{name}/");
    for (key, md, expected) in rows {
        if let Some(id) = key.strip_prefix(&prefix) {
            assert_eq!(Some(id), steps.next(), "{key}");
            let f = project(md.clone()).with_context(|| key.clone())?;
            assert_eq!(&f.html, expected, "{key}");
            assert!(f.fallback, "{key}");
            frames.push(f);
        }
    }
    assert_eq!(steps.next(), None, "missing {name} frames");
    Ok(frames)
}

fn middle_ime(f: &[Frame], distance: usize) -> Result<()> {
    assert_eq!(f[4].body, f[0].body);
    assert_eq!(f[3].body, f[1].body);
    assert_ne!(f[2].body, f[1].body);
    let mut doc = fixture(&f[0])?;
    let row = distance + 1;
    assert_eq!(doc.rows()[row].text, "前👩‍💻e\u{301} **中 收尾");
    let at = |byte| Position { row, byte };
    doc.selection = Selection {
        anchor: at(23),
        head: at(20),
    };
    assert_eq!(doc.selected(), "中");
    let old = reopen(&doc)?;
    doc.replace("输入法")?;
    assert_eq!(doc.revision(), old.revision() + 1);
    assert_eq!(doc.changed(), row..row + 1);
    assert_eq!(doc.rows()[row].id, old.rows()[row].id);
    assert_eq!(doc.rows()[row].text, "前👩‍💻e\u{301} **输入法 收尾");
    assert_eq!(doc.selection, Selection::caret(at(29)));
    let saved = verify(&doc, &f[1])?;
    replay(&mut doc, false, &old, old.selection)?;
    assert!(!doc.can_replay(false));
    replay(&mut doc, true, &saved, saved.selection)?;
    assert!(!doc.can_replay(true));
    Ok(())
}

fn fence(f: &[Frame]) -> Result<()> {
    let mut doc = fixture(&f[0])?;
    assert_eq!(doc.rows()[1].kind, Kind::Paragraph);
    assert_eq!(doc.rows()[1].text, "<br");
    assert!(doc.rows()[1].spans.is_empty());
    let mut states = Vec::new();
    for frame in &f[1..=3] {
        doc.selection = reverse(&doc);
        states.push(install(&mut doc, frame)?);
    }
    assert_eq!(states[1].rows().len(), 2);
    let code = &states[1].rows()[1];
    assert_eq!(code.kind, Kind::Code);
    assert_eq!(code.text, "x\n<br>\n**跨行正文**\n");
    assert!(code.spans.is_empty());
    assert_eq!(states[2].rows()[1].kind, Kind::Code);
    assert_eq!(states[2].rows()[1].text, "x\n");
    assert!(states[2].rows()[1].spans.is_empty());
    for (i, row) in [(0, 1), (2, 2)] {
        assert_eq!(states[i].rows().len(), row + 1);
        let p = &states[i].rows()[row];
        assert_eq!((p.kind, p.text.as_str()), (Kind::Paragraph, "\n跨行正文"));
        assert_eq!(p.spans.len(), 1);
        assert!(p.spans[0].bold);
        assert_eq!(p.spans[0].range, 1..p.text.len());
    }
    for (undo, target) in [(4, 2), (5, 1)] {
        assert_eq!(f[undo].source, f[target].source);
        assert_eq!(f[undo].html, f[target].html);
        let saved = &states[target - 1];
        replay(&mut doc, false, saved, reverse(saved))?;
    }
    for saved in &states[1..] {
        replay(&mut doc, true, saved, saved.selection)?;
    }
    assert!(!doc.can_replay(true));
    Ok(())
}

fn wide_list(f: &[Frame], distance: usize) -> Result<()> {
    assert_ne!(f[0].source, f[1].source);
    assert_eq!(f[0].html, f[1].html);
    assert_ne!(f[2].html, f[3].html);
    assert_eq!(f[2].source, f[4].source);
    assert_eq!(f[2].html, f[4].html);
    let mut doc = fixture(&f[0])?;
    let old = reopen(&doc)?;
    let end = old.rows().len();
    assert_eq!(end, distance + 3);
    assert_eq!(old.rows()[1].text, "序");
    assert_eq!(old.rows()[2].text, "甲 续");
    for b in &old.rows()[2..] {
        assert_eq!((b.kind, b.depth), (Kind::Bullet, 1));
    }
    assert!(old.rows()[3..].iter().all(|b| b.text == "乙"));
    let mut full = None;
    for (i, pair) in f.windows(2).enumerate() {
        let changed = pair[0].body != pair[1].body;
        assert_eq!(changed, i == 1);
        if changed {
            let (_, tail) = pair[1].html.rsplit_once("<li>").context("last bullet")?;
            let append = format!("<p></p><ul><li>{tail}");
            doc.paste_rich("", None, Some(&append))?;
        }
        let added = i >= 1;
        assert_eq!(doc.revision(), u64::from(added));
        assert_eq!(doc.can_replay(false), added);
        assert!(!doc.can_replay(true));
        assert_eq!(doc.selection, Selection::caret(doc.end()));
        assert_eq!(doc.rows().len(), end + usize::from(added));
        assert_eq!(doc.id(), old.id());
        assert_eq!(&doc.rows()[1..end], &old.rows()[1..]);
        if added {
            let last = &doc.rows()[end];
            assert_eq!((last.kind, last.text.as_str()), (Kind::Bullet, "丙"));
            assert!(old.rows().iter().all(|b| b.id != last.id));
        }
        let saved = verify(&doc, &pair[1])?;
        if changed {
            full = Some(saved);
        } else {
            assert_eq!(doc.rows(), full.as_ref().unwrap_or(&old).rows());
        }
    }
    let full = full.context("missing list insertion")?;
    replay(&mut doc, false, &old, old.selection)?;
    assert!(!doc.can_replay(false));
    replay(&mut doc, true, &full, full.selection)?;
    assert!(!doc.can_replay(true));
    Ok(())
}

fn reference_shadow(frames: &[Frame]) -> Result<()> {
    let [initial, promoted, restored] = frames else {
        anyhow::bail!("missing reference trace")
    };
    assert_eq!(initial.body, restored.body);
    assert_ne!(initial.body, promoted.body);
    let mut doc = fixture(initial)?;
    let p = &doc.rows()[1];
    assert_eq!(p.text, "甲、乙");
    assert_eq!(p.spans.len(), 2);
    let first = WebAddress::parse("https://example.org/a").context("first address")?;
    let other = WebAddress::parse("https://example.org/b").context("other address")?;
    let backup = WebAddress::parse("https://example.org/c").context("backup address")?;
    assert!(p.spans[0].code);
    assert_eq!(p.spans[0].range, 0.."甲".len());
    assert_eq!(p.spans[0].href.as_ref(), Some(&first));
    assert_eq!(p.spans[1].href.as_ref(), Some(&other));
    doc.selection = Selection {
        anchor: Position {
            row: 1,
            byte: "甲".len(),
        },
        head: Position { row: 1, byte: 0 },
    };
    assert_eq!(doc.web_link(), Some(&first));
    let old = reopen(&doc)?;
    doc.set_web_link(Some(&backup))?;
    assert_eq!(doc.changed(), 1..2);
    assert_eq!(doc.rows()[1].id, old.rows()[1].id);
    assert_eq!(doc.rows()[1].text, old.rows()[1].text);
    assert_eq!(doc.rows()[1].spans[1], old.rows()[1].spans[1]);
    assert_eq!(doc.web_link(), Some(&backup));
    let updated = verify(&doc, promoted)?;
    replay(&mut doc, false, &old, old.selection)?;
    verify(&doc, restored)?;
    replay(&mut doc, true, &updated, updated.selection)
}

#[test]
#[ignore = "requires Node to replay the browser fixtures"]
fn browser_traces_in_native_model() -> Result<()> {
    let distance: usize = 64;
    let output = Command::new("node")
        .arg("../compare/browser/traces/emit.mjs")
        .arg(distance.to_string())
        .arg("--frames")
        .output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows: Vec<_> = serde_json::from_slice(&output.stdout)?;
    let middle = trace(
        &rows,
        "middle-ime",
        "initial commit finish undo-finish undo-commit",
    )?;
    middle_ime(&middle, distance)?;
    let breaks = trace(
        &rows,
        "break-context",
        "initial complete inside-fence close-before-break undo-close-before-break undo-inside-fence",
    )?;
    fence(&breaks)?;
    let list = trace(
        &rows,
        "wide-list-tail",
        "initial blank next-item remove-blank undo-remove-blank",
    )?;
    wide_list(&list, distance)?;
    let links = trace(
        &rows,
        "ascii-reference-shadow",
        "initial promote-backup undo-promote-backup",
    )?;
    reference_shadow(&links)
}
