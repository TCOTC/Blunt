use crate::{Error, to_html};
use std::cell::RefCell;
use std::fmt::Write;
use std::fs;
use std::path::Path;

type Record = (&'static str, usize, usize);

thread_local! {
    static TRACE: RefCell<Option<Vec<Record>>> = const { RefCell::new(None) };
}

pub(crate) fn record(kind: &'static str, a: usize, b: usize) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(trace) = trace {
            trace.push((kind, a, b));
        }
    });
}

fn case(out: &mut String, id: &str, source: &str, expected: Result<String, Error>) {
    TRACE.with_borrow_mut(|t| assert!(t.replace(Vec::new()).is_none()));
    let actual = to_html(source);
    let events = TRACE.with_borrow_mut(|t| t.take().unwrap());
    assert_eq!(actual, expected, "{id}");
    let status = match actual {
        Ok(_) => "ok",
        Err(Error::Destination) => "Destination",
        _ => unreachable!(),
    };
    writeln!(out, "{id}\t{status}\t{}\t0", source.len()).unwrap();
    for (kind, a, b) in events {
        writeln!(out, "{id}\t{kind}\t{a}\t{b}").unwrap();
    }
}

#[test]
#[ignore]
fn frozen() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = String::from("id\tkind\ta\tb\n");
    let manifest = fs::read_to_string(root.join("research/documents.tsv")).unwrap();
    let mut lines = manifest.lines();
    let error = lines
        .next()
        .unwrap()
        .split('\t')
        .position(|k| k == "error")
        .unwrap();
    for line in lines {
        let id = line.split_once('\t').unwrap().0;
        let source = fs::read_to_string(root.join(format!("cases/{id}.md"))).unwrap();
        let expected = match line.split('\t').nth(error).unwrap() {
            "" => Ok(fs::read_to_string(root.join(format!("cases/{id}.h1"))).unwrap()),
            "Destination" => Err(Error::Destination),
            other => panic!("{id} {other}"),
        };
        case(&mut out, id, &source, expected);
    }
    case(
        &mut out,
        "hidden",
        "<u>`</u>[x](z:z`)",
        Err(Error::Destination),
    );
    case(
        &mut out,
        "literal",
        "x `<u32>`",
        Ok("<p>x <code>&lt;u32&gt;</code></p>\n".into()),
    );
    let mut prefix = String::new();
    case(
        &mut prefix,
        "prefix",
        "[x](z:z)\n\n<q>",
        Err(Error::Destination),
    );
    assert!(prefix.ends_with("prefix\tprefix_error\t0\t0\n"));
    let mut file = fs::File::create_new(root.join("prefix.tsv")).unwrap();
    std::io::Write::write_all(&mut file, prefix.as_bytes()).unwrap();
    let mut file = fs::File::create_new(root.join("trace.tsv")).unwrap();
    std::io::Write::write_all(&mut file, out.as_bytes()).unwrap();
}
