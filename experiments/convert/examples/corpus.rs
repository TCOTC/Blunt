use blunt_convert::{Fragment, to_html, to_markdown};
use html5ever::{QualName, local_name, ns, parse_fragment, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

fn fragment(source: &str) -> Handle {
    parse_fragment(
        RcDom::default(),
        Default::default(),
        QualName::new(None, ns!(html), local_name!("body")),
        vec![],
        false,
    )
    .one(source)
    .document
}

fn collapsed(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c') {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn equivalent(a: &Handle, b: &Handle, spaces: bool) -> bool {
    let spaces = match (&a.data, &b.data) {
        (NodeData::Document, NodeData::Document) => spaces,
        (
            NodeData::Element { name, attrs, .. },
            NodeData::Element {
                name: other,
                attrs: flags,
                ..
            },
        ) if name == other && *attrs.borrow() == *flags.borrow() => {
            spaces
                && !matches!(
                    &*name.local,
                    "pre" | "code" | "textarea" | "script" | "style"
                )
        }
        (NodeData::Text { contents: x }, NodeData::Text { contents: y }) => {
            return *x.borrow() == *y.borrow()
                || spaces && collapsed(&x.borrow()) == collapsed(&y.borrow());
        }
        (NodeData::Comment { contents: x }, NodeData::Comment { contents: y }) => return x == y,
        _ => return false,
    };
    let left = a.children.borrow();
    let right = b.children.borrow();
    left.len() == right.len()
        && left
            .iter()
            .zip(right.iter())
            .all(|(x, y)| equivalent(x, y, spaces))
}

fn compare(expected: &str, actual: &str) -> &'static str {
    if expected == actual {
        return "exact";
    }
    let a = fragment(expected);
    let b = fragment(actual);
    if equivalent(&a, &b, false) {
        "dom"
    } else if equivalent(&a, &b, true) {
        "whitespace"
    } else {
        "different"
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let spec = std::fs::read_to_string(root.join("../../.tmp/commonmark-spec/spec.txt"))?
        .replace("\r\n", "\n");
    let verify = std::env::args().nth(1).as_deref() == Some("--verify");
    let saved = if verify {
        std::fs::read_to_string(root.join("corpus.csv"))?
    } else {
        String::new()
    };
    let mut baseline = saved.lines().skip(1);
    let fence = "`".repeat(32);
    let mut count = 0;
    let mut lines = spec.lines();
    let mut section = "";
    if !verify {
        println!("case,section,forward,reverse,stable");
    }
    while let Some(line) = lines.next() {
        if line.starts_with('#') {
            section = line.trim_start_matches('#').trim();
        }
        if line.strip_prefix(&fence) != Some(" example") {
            continue;
        }
        count += 1;
        let mut part = |stop: &str| {
            let mut s = String::new();
            for line in lines.by_ref() {
                if line == stop {
                    return s.replace('→', "\t");
                }
                s.push_str(line);
                s.push('\n');
            }
            panic!("样例截断");
        };
        let md = part(".");
        let expected = part(&fence);
        let forward = to_html(&md).map_or("rejected", |html| compare(&expected, &html));
        let candidate = to_markdown(&expected);
        let reference = Fragment::parse(&expected).and_then(|dom| dom.to_markdown());
        assert_eq!(
            candidate, reference,
            "样例 {count} 的直接输出与建树结果不同"
        );
        let (reverse, stable) = match candidate {
            Err(_) => ("unsupported", false),
            Ok(rebuilt) => match to_html(&rebuilt) {
                Err(_) => ("rejected", false),
                Ok(html) => {
                    let stable = to_markdown(&html).is_ok_and(|text| text == rebuilt);
                    (compare(&expected, &html), stable)
                }
            },
        };
        let row = format!("{count},\"{section}\",{forward},{reverse},{stable}");
        if verify {
            if baseline.next() != Some(&row) {
                return Err(format!("样例 {count} 的结果已变化，当前记录为 {row}").into());
            }
        } else {
            println!("{row}");
        }
    }
    assert!(count > 0);
    if verify {
        assert!(baseline.next().is_none());
        println!("已核对 {count} 个双向转换样例的分类");
    }
    Ok(())
}

#[test]
fn comparison_keeps_inline_boundaries_and_literal_whitespace() {
    assert_eq!(compare("<p>&quot;</p>", "<p>\"</p>"), "dom");
    assert_eq!(compare("<p>a\nb</p>", "<p>a b</p>"), "whitespace");
    assert_eq!(
        compare("<code>a\nb</code>", "<code>a b</code>"),
        "different"
    );
    assert_eq!(
        compare("<p>a <b>b</b></p>", "<p>a<b>b</b></p>"),
        "different"
    );
    assert_eq!(
        compare("<a href='/x'>a</a>", "<a href='/y'>a</a>"),
        "different"
    );
    assert_eq!(compare("<em>a</em>", "<strong>a</strong>"), "different");
}
