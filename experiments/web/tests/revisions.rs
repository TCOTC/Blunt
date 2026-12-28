use blunt_web_check::revisions::Revisions;

fn render(input: &str) -> String {
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(input));
    html
}

#[test]
fn whitespace_in_a_label_separates_words() {
    let mut index = Revisions::new();
    assert!(index.define("[a b]: /a"));
    assert_eq!(
        index.paragraph("见 [ab] [a b] [ a b]").unwrap().trim_end(),
        r#"<p>见 [ab] <a href="/a">a b</a> <a href="/a"> a b</a></p>"#
    );
}

fn apply(index: &mut Revisions, rows: &mut [String]) -> Vec<usize> {
    let bytes = index.flush(usize::MAX).unwrap();
    let mut rest = &bytes[..];
    let mut changed = vec![];
    while !rest.is_empty() {
        let id = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
        let html = str::from_utf8(&rest[8..8 + len]).unwrap();
        assert_ne!(rows[id], html);
        rows[id] = html.to_owned();
        changed.push(id);
        rest = &rest[8 + len..];
    }
    changed
}

#[test]
fn merges_updates_without_rereading_unrelated_paragraphs() {
    let mut index = Revisions::new();
    let mut rows = vec![index.paragraph("前 [x] [x] 和 [y]。").unwrap()];
    for _ in 0..4096 {
        rows.push(index.paragraph("普通文字").unwrap());
    }
    rows.push(index.paragraph("见 [x]").unwrap());
    rows.push(index.paragraph("`[x]`").unwrap());
    let last = rows.len() - 2;
    assert_eq!(index.retained(), 2);
    assert!(!index.define("[x]:"));
    assert!(!index.define("[x]: /old\n\n另一段"));
    assert!(index.define("[x]: /a"));
    assert!(!index.define("[X]: /ignored"));
    assert!(index.define("[y]: /b"));
    assert_eq!(apply(&mut index, &mut rows), [0, last]);
    assert_eq!(index.visited(), 2);
    assert_eq!(index.retained(), 0);
    assert_eq!(
        rows[0].trim_end(),
        r#"<p>前 <a href="/a">x</a> <a href="/a">x</a> 和 <a href="/b">y</a>。</p>"#
    );
    assert_eq!(rows[last].trim_end(), r#"<p>见 <a href="/a">x</a></p>"#);
    assert!(index.flush(usize::MAX).unwrap().is_empty());
    assert_eq!(index.visited(), 0);
    assert_eq!(
        index.paragraph("见 [X]").unwrap(),
        rows[last].replace(">x<", ">X<")
    );
}

#[test]
fn equivalent_after_each_definition_in_any_order() {
    let sources = [
        "前 **文字 [链接**][1]。",
        "前 [a [b][1]](/outer)",
        "前 [a [b][1]][2]",
        "前 [文][1] 后 [文][] 与 [文]",
        "引 [a  b] 与 [A\tB]",
        "见 [ab] [a b] [ a b]。",
        "前 [ß] [ẞ] [SS]",
        "前 [名][a\\]b]",
        "行一 *强调\n行二 [文*][2]",
        "前 `[1]` 与 \\[1] 和 [1](/direct)",
    ];
    let mut defs = [
        "[1]: /a",
        "[2]: /b",
        "[文]: /c",
        "[A B]: /d",
        "[ab]: /other",
        "[ss]: /e",
        "[a\\]b]: /f",
    ];
    for _ in 0..defs.len() {
        let mut index = Revisions::new();
        let mut rows: Vec<_> = sources
            .iter()
            .map(|s| index.paragraph(s).unwrap())
            .collect();
        let mut full = sources.join("\n\n");
        assert_eq!(rows.concat(), render(&full));
        for definition in defs {
            assert!(index.define(definition), "{definition}");
            full.push_str("\n\n");
            full.push_str(definition);
            apply(&mut index, &mut rows);
            assert_eq!(rows.concat(), render(&full), "{definition}");
        }
        defs.rotate_left(1);
    }
}
