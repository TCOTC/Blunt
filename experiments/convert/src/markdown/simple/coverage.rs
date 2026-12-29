use super::blocks;
use crate::{Fragment, markdown::tag, to_markdown};
use markup5ever_rcdom::Handle;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{env, fs};

fn features(node: &Handle, parent: &str, found: &mut BTreeSet<&'static str>) {
    let name = tag(node);
    if parent == "li" && matches!(name, "ul" | "ol") {
        found.insert("nested-list");
    }
    match name {
        "ol" => found.insert("ordered"),
        "table" => found.insert("table"),
        "pre" if parent == "li" => found.insert("list-pre"),
        "pre" => found.insert("pre"),
        "code" if parent != "pre" => found.insert("inline-code"),
        _ => false,
    };
    for child in node.children.borrow().iter() {
        features(child, name, found);
    }
}

#[test]
#[ignore = "需要 BLUNT_CORPUS 指向已核对首轮 HTML 的冻结语料"]
fn document_coverage() {
    let root = PathBuf::from(env::var_os("BLUNT_CORPUS").expect("缺少 BLUNT_CORPUS"));
    let dir = root.join("current");
    let mut files = fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("{} {err}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "h1"))
        .collect::<BTreeSet<_>>();
    assert!(!files.is_empty(), "{} 缺少首轮 HTML", dir.display());
    let project = Path::new(option_env!("CARGO_MANIFEST_DIR").unwrap_or("."));
    let manifest = fs::read_to_string(project.join("research/documents.tsv")).unwrap();
    let mut lines = manifest.lines();
    let header = lines.next().unwrap();
    let columns = ["id", "bytes", "stage", "error", "group"]
        .map(|key| header.split('\t').position(|col| col == key).expect(key));
    let mut totals = BTreeMap::<_, (usize, u64, usize)>::new();
    println!("\nid,source_bytes,html_bytes,history,route,features");
    for (index, line) in lines.enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, bytes, stage, error, history] = columns.map(|i| fields[i]);
        assert_eq!(id.parse::<usize>(), Ok(index + 1), "清单编号异常 {id}");
        let source = root.join("inputs").join(format!("{id}.md"));
        let source_bytes = fs::metadata(&source)
            .unwrap_or_else(|err| panic!("{} {err}", source.display()))
            .len();
        assert_eq!(bytes.parse::<u64>(), Ok(source_bytes), "{id} 原文字节数");
        let mut found = BTreeSet::new();
        let (route, html_bytes) = match (stage, error) {
            ("h1", "Destination") => ("forward-rejected", 0),
            ("ok", "") => {
                let path = dir.join(format!("{id}.h1"));
                assert!(files.remove(&path), "缺少 {}", path.display());
                let html = fs::read_to_string(&path).unwrap();
                let actual = to_markdown(&html);
                let expected = Fragment::parse(&html).and_then(|fragment| {
                    features(&fragment.0, "", &mut found);
                    fragment.to_markdown()
                });
                assert!(actual == expected, "{id} 自动导入与建树结果不同");
                let md = actual.unwrap_or_else(|err| panic!("{id} 意外拒绝 {err:?}"));
                let route = if let Some(trial) = blocks(&html) {
                    assert!(trial == md, "{id} 直接试写结果不同");
                    "direct"
                } else {
                    "fallback"
                };
                (route, html.len())
            }
            _ => panic!("{id} 未知清单状态 {stage} {error}"),
        };
        let names = found.into_iter().collect::<Vec<_>>().join("+");
        println!("{id},{source_bytes},{html_bytes},{history},{route},{names}");
        let (docs, source, rendered) = totals.entry(route).or_default();
        *docs += 1;
        *source += source_bytes;
        *rendered += html_bytes;
    }
    assert!(files.is_empty(), "未匹配清单的首轮 HTML {files:?}");
    for (route, (docs, source, html)) in &totals {
        println!("{route} documents={docs} source_bytes={source} html_bytes={html}");
    }
    if env::var_os("BLUNT_REQUIRE_DIRECT").is_some() {
        assert!(!totals.contains_key("fallback"), "部分文档改走建树");
    }
}
