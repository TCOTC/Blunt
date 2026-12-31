use crate::{Error, Output, Writes, render_document, simple::blocks};

mod proof;

struct Replay {
    candidate: Option<(usize, usize)>,
    kept: usize,
    partial: String,
    before: Writes,
    result: Result<(), Error>,
    output: Output,
}

impl Replay {
    #[track_caller]
    fn hit(&self, cut: usize, bytes: usize) {
        assert_eq!(self.candidate, Some((cut, bytes)));
        assert_eq!(self.kept, bytes);
    }
}

#[track_caller]
fn replay(md: &str, limit: Option<usize>) -> Replay {
    let first = md.find('<');
    let mut output = Output::new(md.len());
    let mut full = Output::new(md.len());
    if let Some(limit) = limit {
        output.budget = limit;
        full.budget = limit;
    }
    let fallback = blocks(&mut output, md, first).unwrap_err();
    let outer = fallback.point.bytes;
    let candidate = fallback.restart.as_ref().map(|r| {
        let cut = md.len() - r.source.len();
        assert_eq!(r.source, &md[cut..]);
        assert!(first.is_none() && output.before_retry.is_none());
        assert!(r.source.len() < fallback.source.len() && r.bytes > outer);
        (cut, r.bytes)
    });
    let partial = output.html.clone();
    let before = output.writes;
    let result = fallback.render(&mut output);
    let kept = if first.is_none() {
        assert_eq!(output.writes.rewinds, before.rewinds + 1);
        partial.len() - (output.writes.undone - before.undone)
    } else {
        outer
    };
    assert!(kept == outer || candidate.is_some_and(|(_, j)| j == kept));
    assert_eq!(result, render_document(&mut full, md, first));
    assert_eq!(output.html, full.html);
    assert_eq!(output.budget, full.budget);
    Replay {
        candidate,
        kept,
        partial,
        before,
        result,
        output,
    }
}

#[test]
fn late_failure_reuses_complete_items() {
    let row = "*   站点 *东门*\n    行车时间\n";
    let md = format!("{}\n*   末班车\n    _", row.repeat(512));
    let run = replay(&md, None);
    run.hit(18_907, 27_599);
    assert_eq!(
        proof::reverse_cut(&md, md.len(), &run.partial, "*   "),
        run.candidate
    );
    run.result.unwrap();
    assert_eq!((md.len(), md[18_907..].len()), (18_964, 57));
    assert_eq!(run.before.undone, 23_039);
    assert_eq!(run.partial.len(), 27_671);
    assert_eq!(run.output.html.len(), 27_689);
    assert_eq!(run.output.writes.appended, 50_800);
    assert_eq!(run.output.writes.rewinds, 2);
    assert_eq!(run.output.writes.undone, 23_039 + 72);
}

#[test]
fn a_real_gap_and_a_direct_paragraph_are_both_required() {
    let md = "+    a\r\n\r\n+    b\n+    c\n     续\r\n\n\r\n+    d\n     _";
    let run = replay(md, None);
    run.hit(md.find("+    c").unwrap(), 45);
    run.result.unwrap();
    let rule = replay("P\n\n* a\n* b\n\n* **", None);
    assert_eq!(rule.candidate, Some((7, 34)));
    assert_eq!(rule.kept, 9);
    rule.result.unwrap();
    for md in [
        "- a\n\n- b\n  _",
        "- a\n  b\n\n- c\n  _",
        "- a\n- b\n- c\n  _",
        "- a\n- b\n\n+ c\n  _",
        "- a\n- b\n\n- c\n  _ <kbd>x</kbd>",
    ] {
        let run = replay(md, None);
        assert_eq!(run.candidate, None);
        run.result.unwrap();
    }
    for tail in ["x\n  - nested\n    _", "[x](//[::1])", "[x][k]\n\n[k]: /u"] {
        let run = replay(&format!("- a\n- b\n\n- {tail}"), None);
        run.hit(4, 25);
        run.result.unwrap();
    }
}

#[test]
fn the_table_decides_which_urls_are_visible() {
    for (row, expected) in [("|-|-|", Err(Error::Destination)), ("|a|b|", Ok(()))] {
        let md = format!("- a\n- b\n\n- `a|[x](z:z)`\n  {row}");
        let run = replay(&md, None);
        run.hit(4, 25);
        assert!(run.partial.ends_with("<code>a|[x](z:z)</code>\n"));
        assert_eq!(run.result, expected);
    }
}

#[test]
fn escaping_the_retained_url_can_change_the_first_error() {
    for (cols, rows, width, limit) in [(2, 1, 1, Some(286)), (128, 239, 1203, None)] {
        let head = vec!["x"; cols].join("|");
        let rule = vec![":-"; cols].join("|");
        let body = "  x\n".repeat(rows);
        for (ch, factor, error) in [("x", 1, Error::Destination), ("'", 6, Error::Expansion)] {
            let url = ch.repeat(width);
            let md = format!("- [p](/{url})\n- b\n\n- {head}\n  {rule}\n{body}\n[z](z:z)");
            let run = replay(&md, limit);
            run.hit(9 + width, 41 + factor * width);
            assert_eq!(run.result, Err(error));
        }
    }
}

#[test]
fn classifying_a_marker_does_not_commit_its_open_tag() {
    let peak = replay("- a\n- b\n\n- c", Some(21));
    assert_eq!(peak.candidate, None);
    assert_eq!((peak.before.undone, peak.partial.len()), (21, 14));
    assert_eq!(peak.result, Err(Error::Expansion));

    let md = "- a\n- h\n- k\n\n- _";
    for limit in [54, 72, 73] {
        let run = replay(md, Some(limit));
        run.hit(8, 45);
        assert_eq!(run.result, Err(Error::Expansion));
        let guess = proof::reverse_cut(md, md.len(), &run.partial, "- ");
        assert_eq!(guess, Some((8, if limit < 73 { 25 } else { 45 })));
    }
    let run = replay("- a\n- `&`\n\n- `&`", Some(81));
    run.hit(4, 25);
    assert!(run.partial.ends_with("<code>&amp;"));
    assert_eq!(run.result, Err(Error::Expansion));
}

#[test]
#[ignore = "需要准备冻结语料"]
fn the_frozen_list_fragment_and_its_document_have_different_entries() {
    let inputs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../inputs");
    let doc = std::fs::read_to_string(inputs.join("016.md")).unwrap();
    let lines: Vec<_> = doc.split_inclusive('\n').collect();
    let fragment = lines[143..165].concat();
    let prefix = lines[143..161].concat();
    let mut full = Output::new(prefix.len());
    render_document(&mut full, &prefix, None).unwrap();
    let j = full.html.strip_suffix("</ul>\n").unwrap().len();
    let run = replay(&fragment, None);
    run.hit(prefix.len(), j);
    run.result.unwrap();
    assert_eq!((fragment.len(), prefix.len(), j), (1088, 918, 918));
    assert_eq!((run.before.undone, run.partial.len()), (553, 1061));
    assert_eq!(run.output.html.len(), 1125);
    assert_eq!(run.output.writes.appended, 1821);
    assert!(run.partial.ends_with("\nbackticks ("));
    let portable = std::fs::read_to_string(inputs.join("013.md")).unwrap();
    let other = portable.split_inclusive('\n').skip(20).take(11).collect();
    for md in [lines[109..142].concat(), other, doc] {
        let run = replay(&md, None);
        assert_eq!(run.candidate, None);
        run.result.unwrap();
    }
}
