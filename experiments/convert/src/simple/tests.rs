use super::blocks;
use crate::{Error, Output, render_document, to_html};

#[path = "../../examples/verification/spec.rs"]
mod spec;

fn compare(source: &str) -> bool {
    let first = source.find('<');
    let mut normal = Output::new(source.len());
    let mut fast = Output::new(source.len());
    let expected = render_document(&mut normal, source, first).map(|()| normal.html);
    let accepted = blocks(&mut fast, source, first).is_ok();
    if accepted {
        assert_eq!(Ok(fast.html), expected, "{source:?}");
        assert_eq!(fast.budget, normal.budget, "{source:?}");
    }
    assert_eq!(to_html(source), expected, "{source:?}");
    accepted
}

#[test]
#[ignore = "需要 BLUNT_CORPUS 指向按清单验证过的冻结语料"]
fn forward_coverage() {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::{env, fs};

    let root = PathBuf::from(env::var_os("BLUNT_CORPUS").expect("缺少 BLUNT_CORPUS"));
    let project = Path::new(option_env!("CARGO_MANIFEST_DIR").unwrap_or("."));
    let manifest = fs::read_to_string(project.join("research/documents.tsv")).unwrap();
    let mut totals = BTreeMap::<_, (usize, usize, usize)>::new();
    println!("\nid,forward,source_bytes,discarded_html_bytes,unguarded_html_bytes");
    for line in manifest.lines().skip(1) {
        let id = line.split_once('\t').unwrap().0;
        let source = fs::read_to_string(root.join("inputs").join(format!("{id}.md"))).unwrap();
        let first = source.find('<');
        let mut trial = Output::new(source.len());
        let mut bypass = Output::new(source.len());
        let direct = blocks(&mut trial, &source, first).is_ok();
        let mut normal = Output::new(source.len());
        let expected = render_document(&mut normal, &source, first);
        assert_eq!(
            to_html(&source).as_ref(),
            expected.as_ref().map(|()| &normal.html),
            "{id}"
        );
        let route = if direct {
            assert_eq!(expected, Ok(()), "{id}");
            assert_eq!(trial.html, normal.html, "{id}");
            assert_eq!(trial.budget, normal.budget, "{id}");
            "direct"
        } else if first.is_some_and(|at| super::element(&source[at..]).is_none()) {
            assert!(trial.html.is_empty());
            if blocks(&mut bypass, &source, None).is_ok() {
                assert_eq!(expected, Ok(()), "{id}");
                assert_eq!(bypass.html, normal.html, "{id}");
                assert_eq!(bypass.budget, normal.budget, "{id}");
                "guard-only"
            } else {
                "guard"
            }
        } else {
            "body"
        };
        let discarded = if direct { 0 } else { trial.html.len() };
        println!(
            "{id},{route},{},{discarded},{}",
            source.len(),
            bypass.html.len()
        );
        let (docs, bytes, wasted) = totals.entry(route).or_default();
        *docs += 1;
        *bytes += source.len();
        *wasted += discarded;
    }
    assert!(!totals.is_empty());
    for (route, (docs, bytes, wasted)) in totals {
        println!("{route} documents={docs} source_bytes={bytes} discarded_html_bytes={wasted}");
    }
}

#[test]
fn loose_lists_trigger_fallback_at_either_end() {
    let body = "## <kbd>F</kbd> 查找\n请查看 **站名** 和 [换乘](/map)。\n\n";
    for (list, direct) in [("- item\n\n", true), ("- item\n\n- next\n\n", false)] {
        assert_eq!(compare(&format!("{list}{body}")), direct);
        assert_eq!(compare(&format!("{body}{list}")), direct);
    }
}

#[test]
fn paragraph_boundaries() {
    assert!(compare("甲\r\n乙\n\nA  B\n"));
    assert!(compare(
        "a**甲**b *x* `[x](z:z)` [乙](?a=1&b=2) ![\"图\"](i)"
    ));
    for next in [
        "x",
        "## t",
        "    x",
        "- a",
        "1) a",
        "2. a",
        "000000001. a",
        "1234567890. a",
        "===",
        "---",
        "* * *",
        "> q",
        "~~~",
        "|---|",
        "[x]: u",
        "\u{feff}x",
        "\tx",
        "a  ",
    ] {
        for before in ["", "a\n", "a\r\n\r\n"] {
            compare(&format!("{before}{next}\nb"));
        }
    }
}

#[test]
fn delimiters_and_text() {
    let ascii = (0u8..=127).map(char::from);
    for c in ascii.chain("中ⓐ。\u{a0}\u{200b}🙂".chars()) {
        compare(&format!("a{c}b"));
        compare(&format!("x*{c}*y"));
        compare(&format!("`a{c}b`"));
        compare(&format!("![a{c}b](u)"));
        compare(&format!("[x](a{c}b)"));
        compare(&format!("## <kbd>a{c}b</kbd>"));
    }
    let pieces = [
        "x",
        "!",
        "\\",
        "*",
        "*a*",
        "**中**",
        "`**`",
        "`[x](z:z)`",
        "[x](?a=1&b=2)",
        "![\"'](图)",
        "[x](u*v*)",
        "[x](//[::1])",
        "<u>中</u>",
        "# 一",
        "&amp;",
        "\n",
    ];
    for a in pieces {
        for b in pieces {
            compare(&format!("{a}{b}"));
        }
    }
}

#[test]
fn headings_and_elements() {
    for source in [
        "甲\r\n乙\r\n# 一\r\n## 二\r\n丙\r\n丁\r\n\r\n末",
        "## Route 1\n\n### 站台与换乘\n\n",
        "按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 查找 **站名**，再点击 [换乘](/map)。",
        "## <kbd>Ctrl</kbd> 和 <kbd>F</kbd>\n输入 `abc`。\n###### **标题** [资料](/x)",
        "<u></u>\n<del>   </del>\n\nH<sub>2</sub>O，x<sup>2</sup>",
    ] {
        assert!(compare(source), "{source:?}");
    }
    for tail in [
        "###",
        "#无空格",
        "#  两个空格",
        "####### x",
        "## x ##",
        "# x ",
        "# [x]",
        "a\n---",
        "***",
        "- a",
        "> a",
        "```\n# code",
        "x|y\n-|-",
        "    # 内容",
        "<u>a</ins>",
        "<u>\nx</u>",
        "<kbd onclick='x'>x</kbd>",
        "<div>x</div>",
        "## <kbd>**x**</kbd>",
        "# [<u>x</u>](/a)",
        "![<kbd>x</kbd>](/i)",
        "`<u>x</u>`",
        "<kbd>`</kbd> 和 <kbd>`</kbd>",
        "*<u>*+*</u>*",
        "<u>[1][</u>]\n\n[1]: /one\n[</u>]: /wrong",
        "[x](z:z)",
    ] {
        assert!(
            !compare(&format!("## <kbd>F</kbd>\n正文\n{tail}")),
            "{tail:?}"
        );
    }
}

#[test]
fn late_fallback() {
    let prefix = "已写入\n\n[x](u) `z` **b**\n\n";
    assert!(compare(prefix));
    assert!(!compare(&format!("{prefix}[a]\n\n[a]: /u")));
    for end in [
        "[a](javascript&colon;x)",
        "![y](z:z)",
        "[x](/u \"标题\")",
        "[x](a\\)b)",
        "[x](a&#x00003a;b)",
        "` a `",
        "a\rz",
        "a\n---",
    ] {
        compare(&format!("{prefix}{end}"));
    }
}

#[test]
fn fallback_keeps_the_document_reference_budget() {
    for (size, result) in [(49_997, Ok(())), (49_998, Err(Error::Expansion))] {
        let title = "t".repeat(size);
        let md = format!("已写入\n\n[a] ![a][]\n\n[a]: /a \"{title}\"");
        assert_eq!(to_html(&md).map(drop), result, "{size}");
    }
    let prefix = "x".repeat(50_000);
    let title = "t".repeat(49_998);
    let md = format!("{prefix}\n\n[a] ![a][] [z]\n\n[a]: /a \"{title}\"\n[z]: /z");
    assert!(
        to_html(&md)
            .unwrap()
            .ends_with("<a href=\"/z\">z</a></p>\n")
    );
}

#[test]
#[ignore = "需要本机 CommonMark 规范"]
fn commonmark() -> std::io::Result<()> {
    let text = spec::read()?;
    let mut total = 0usize;
    let mut accepted = 0usize;
    let mut with_angle = 0usize;
    for (_, md, _) in spec::examples(&text) {
        total += 1;
        with_angle += usize::from(md.contains('<'));
        accepted += usize::from(compare(&md));
    }
    assert!(with_angle > 0 && with_angle < total);
    assert!(accepted > 0 && accepted < total);
    eprintln!("CommonMark 对照 {total} 例，含左尖括号 {with_angle} 例，直接写出 {accepted} 例");
    Ok(())
}

#[test]
fn tight_rows_and_border_cases() {
    for md in [
        "- a",
        "- *a*\n- **b**\n",
        "# 标题\r\n\r\n- [a](/x)\r\n- ![图](i)\r\n",
        "- a\n\nb\n\n- c\n",
        "- a\n\n# 分隔\n- b",
        "- `[1]: /code`\n- `**a***b*`",
        "- **甲**[说明](/x)`*`",
        "- `a|b`\n- `---|---`",
        "`a|b`\n`-|-`",
    ] {
        assert!(compare(md), "{md:?}");
    }
    for md in [
        "- ",
        "-\n- a",
        "- a\n- ",
        "- a\n\n- b",
        "- a\n\n\n- b",
        "- a\n\n  - b",
        "- a\n\n  b",
        "- a\nb",
        "- a\n# 标题",
        "a\n- b",
        "-   a",
        "- \tb",
        "- - b",
        "- * b",
        "- 1. b",
        "- # h",
        "- > q",
        "- - -",
        "- ***",
        "- ** **",
        "- ___",
        "- `a|b`\n- | -",
        "`a|b`\n-|-",
        "`a|b`\n:-|--:",
        "- [x]\n\n[x]: /u",
        "- a\n\n[x]: /u\n- [x]",
        "- a\n- [x](bad:x)",
        "- `unclosed\n- end`",
    ] {
        assert!(!compare(md), "{md:?}");
    }
}

#[test]
fn list_context_cross_product() {
    for lead in [
        "",
        "p\n",
        "p\n\n",
        "# h\n",
        "- a\n",
        "- a\n\n",
        "- a\n\n# h\n",
    ] {
        for item in [
            "a", "*a*", "**字**", "**", "- b", "[x](i)", "`a|b`", "`[x]`", "#", "\t", " ",
        ] {
            for end in [
                "",
                "\n- b",
                "\n\n- b",
                "\n  b",
                "\n==",
                "\n---",
                "\n- | -",
                "\n\nb\n\n- c",
            ] {
                compare(&format!("{lead}- {item}{end}"));
            }
        }
    }
}

#[test]
fn item_context_and_rollback() {
    for source in [
        "- <u></u>\n- <kbd>F</kbd> **确认** [文档](/x)",
        "## <kbd>F</kbd>\r\n- `[x](z:z)`\r\n- ![图片](i)\r\n",
        "- <del>甲</del>\n\n# 乙\n- <mark>丙</mark>",
        "- <sup>2</sup>\n\n正文\n\n- <sub>2</sub>",
    ] {
        assert!(compare(source), "{source:?}");
    }
    for tail in [
        "- ",
        "- # 标题",
        "- - -",
        "- <u>x</u>\n\n\n- b",
        "- <u>x</u>\n  ===",
        "- <kbd>F</kbd>\n  > 引用",
        "- <u>x</u>\n<kbd>F</kbd>",
        "- `<u>` `</u><u>` `</u>`",
        "- <code>[x](z:z)</code>",
        "- <code>x\n- [x](z:z)</code>",
        "- `a|b`\n  -|-\n  x|y",
        "- `a|b`\n- | -",
        "- `a\\|b`",
        "- [x](a|b)",
        "- [x]\n\n[x]: z:z",
    ] {
        assert!(
            !compare(&format!("## <kbd>F</kbd>\n- 首项\n{tail}")),
            "{tail:?}"
        );
    }
}

#[test]
fn accepted_code_pipes() {
    for source in [
        "- <kbd>F</kbd> `a|b`\n- `-|-`",
        "# `a|b`\n- `|`\n- `[x](z:z)|y`",
        "`a|b`\n:---",
    ] {
        assert!(compare(source), "{source:?}");
    }
}

#[test]
fn same_width_code_runs() {
    for width in [2, 3, 24, 33] {
        let outer = "`".repeat(width);
        for inner in [width - 1, width + 1] {
            let middle = "`".repeat(inner);
            let unit = format!("{outer}甲{middle}乙{middle}丙{outer}");
            let source = format!("例 {unit} {unit} end\n");
            assert!(compare(&source), "{source:?}");
        }
    }
    let outer = "`".repeat(24);
    let inner = "`".repeat(23);
    let unit = format!("{outer}x{inner}y{outer} ");
    assert!(compare(&format!("例 {}end\n", unit.repeat(64))));
    for source in [
        "``x`y``",
        "## ``[坏](z:z)``\r\n",
        "- ``a`b``\n- `c`",
        "前 **甲**``A & B > C``[站](/map)",
        "按 <kbd>K</kbd> 和 ``x`y``",
        "例 ``[x](z:z)`` 后",
    ] {
        assert!(compare(source), "{source:?}");
    }
}

#[test]
fn ambiguous_code_runs_fall_back() {
    for source in [
        "例 `` a``",
        "例 ``a ``",
        "例 ``  ``",
        "例 ``a|b``",
        "例 ``a\\`b``",
        "例 ``a\rb``",
        "例 ``a\0b``",
        "例 ``a\nb``",
        "例 ``a\r\nb``",
        "例 ``a```",
        "例 ``a```b`",
        "例 ``x`y``[x](z:z)",
        "例 ``a`b``\n---",
        "例 ``a|b``\n-|-",
        "- ``a|b``\n- | -",
        "例 ``<u>x</u>``",
        "<kbd>``x``</kbd>",
        "<u>``</u> 和 <u>``</u>",
        "```rust\nx\n```",
        "- ```\n  x\n  ```",
        "前 `a\n例 ``x`y`` 末`",
        "前 ``a\n例 `x` 末``",
    ] {
        assert!(!compare(source), "{source:?}");
    }
}

#[test]
fn code_run_contexts_match_full_rendering() {
    for lead in ["", "前 ", "- ", "# ", "前\n", "`前\n", "``前\n", "例 `x`"] {
        for middle in ["", "a", "a`b", "a```b", "a|b", "a\\|b", "` a `", "a\nb"] {
            for tail in ["", "`", "``", "\n-|-", "\n---", "\n``", "[站](z:z)"] {
                compare(&format!("{lead}``{middle}``{tail}"));
            }
        }
    }
}

fn scalar_stop(b: u8) -> bool {
    b < 32 || b"[]\\`|<*_~&>!".contains(&b)
}

#[test]
fn all_bytes_at_each_lane_and_tail() {
    for byte in 0..=u8::MAX {
        for align in 0..4 {
            for at in 0..12 {
                let mut data = [0x80; 24];
                data[align + at] = byte;
                data[align + at + 2] = b'&';
                for suffix in 0..=4 {
                    let bytes = &data[align..align + at + 1 + suffix];
                    let expected = bytes
                        .iter()
                        .copied()
                        .position(scalar_stop)
                        .unwrap_or(bytes.len());
                    assert_eq!(super::text_len(bytes), expected, "{align} {bytes:x?}");
                }
            }
        }
    }
    assert_eq!(super::text_len(b""), 0);
}

#[test]
fn first_of_multiple_stops() {
    for mask in 0..=u8::MAX {
        let bytes: [u8; 8] = std::array::from_fn(|i| {
            if mask & (1 << i) != 0 {
                b"*[`_&<]\\"[i]
            } else {
                b'A'
            }
        });
        assert_eq!(super::text_len(&bytes), mask.trailing_zeros() as usize);
    }
}

#[test]
fn utf8_may_straddle_a_group() {
    for head in ["", "x", "é", "中", "🚆", "𠀋字", "a\u{301}👩🏽‍💻"] {
        for align in 0..4 {
            for byte in 0..=127u8 {
                let text = format!("{}{head}{}末尾🙂", "b".repeat(align), char::from(byte));
                let end = if scalar_stop(byte) {
                    align + head.len()
                } else {
                    text.len()
                };
                assert_eq!(super::split_text(&text), text.split_at(end), "{text:?}");
            }
        }
    }
}

#[test]
fn accepted_text_and_full_document_fallback() {
    for head in ["", "x", "xx", "xxx", "跨越边界", "🙂乘客"] {
        let body = format!("{head}中");
        for input in [
            format!("## {body} `a|b`\r\n- <kbd>{body}</kbd>\n- *甲{body}尾*"),
            format!("{body} [{body}](/x) ![\"{body}\"](i) <mark>{body}</mark>"),
        ] {
            assert!(compare(&input), "{input:?}");
        }
        for tail in [
            "<u>**x**</u>",
            "[a](z:z)",
            "[a](a&#58;b)",
            "![x](a b)",
            "\r行",
            "\0",
            "\\*",
            "`<u>x</u>`",
            "a|b\n-|-",
            "<kbd>x</mark>",
        ] {
            let input = format!("# 顶\n- 前段\n- {body}{tail}");
            assert!(!compare(&input), "{input:?}");
        }
    }
}

#[test]
fn group_entry_and_late_stops() {
    for prefix in ["a", "é", "列", "🚆", "A\"#$%'()=?^}", "字a"] {
        let head = prefix.repeat(12);
        for pad in 0..4 {
            for mark in ["", "[", "!", "*", "&", "`", "|", "\\", "<", "\r", "\0"] {
                let body = format!("{head}{}{mark}后续🚆", "x".repeat(pad));
                let expected = if mark.is_empty() {
                    body.len()
                } else {
                    head.len() + pad
                };
                assert_eq!(
                    super::split_text(&body),
                    body.split_at(expected),
                    "{body:?}"
                );
            }
        }
    }
    for len in [0, 1, 3, 4, 7, 8, 9, 11, 12, 15, 16, 31, 32, 33, 65] {
        let body = format!("{}[尾](/x)", "x".repeat(len));
        assert_eq!(super::text_len(body.as_bytes()), len);
        assert!(compare(&body));
    }
}

#[test]
fn short_runs_alternating_with_long_text() {
    let long = "地铁服务 Public transport 🚆 ".repeat(12);
    for markers in [
        "[a](/a).",
        "a*x*",
        "[Route 1](/route/1) · [时刻表](/schedule/1)",
        "按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 查找 **站名**。",
        "使用 `route_id` 查询 `next_stop()`。",
    ] {
        let input = format!("{}{}{}", markers.repeat(8), long, markers.repeat(8));
        assert!(compare(&input), "{markers}");
        assert!(!compare(&format!("{input} [x](z:z)")), "{markers}");
        assert!(!compare(&format!("{input}\n\n- a\n\n- b")), "{markers}");
    }
}
