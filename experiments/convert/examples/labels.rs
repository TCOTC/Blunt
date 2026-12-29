mod verification;

use blunt_convert::to_html;
use std::collections::BTreeSet;
use std::process::ExitCode;

const DEFINITIONS: &str = "[1]: /one\n[t]: /tag\n[ref]: /ref";
type Piece = (&'static str, &'static str, &'static str);

fn pieces(defined: bool) -> Vec<Piece> {
    let mut cases: Vec<_> = [
        "[",
        "]",
        "[x",
        "x](/x)",
        "](/x)",
        "![",
        "][]",
        "t]",
        "[1",
        "1]",
        "[1][missing]",
    ]
    .into_iter()
    .map(|text| (text, text, text))
    .collect();
    cases.extend([
        (r"\[", "[", "["),
        (r"\]", "]", "]"),
        ("![k](/img)", r#"<img src="/img" alt="k" />"#, "k"),
        ("[k](/a)", r#"<a href="/a">k</a>"#, "k"),
        (
            "<https://a.org>",
            r#"<a href="https://a.org">https://a.org</a>"#,
            "https://a.org",
        ),
        (
            "[![x](/img)](/a)",
            r#"<a href="/a"><img src="/img" alt="x" /></a>"#,
            "x",
        ),
        ("[[y](/x)](/a)", r#"[<a href="/x">y</a>](/a)"#, "[y](/a)"),
        (
            "[<https://a.org>](/x)",
            r#"[<a href="https://a.org">https://a.org</a>](/x)"#,
            "[https://a.org](/x)",
        ),
    ]);
    for (source, html, alt) in [
        ("[1]", r#"<a href="/one">1</a>"#, "1"),
        ("[1][]", r#"<a href="/one">1</a>"#, "1"),
        ("[t][ref]", r#"<a href="/ref">t</a>"#, "t"),
        ("][ref]", r#"]<a href="/ref">ref</a>"#, "]ref"),
        ("x][ref]", r#"x]<a href="/ref">ref</a>"#, "x]ref"),
        ("[1][", r#"<a href="/one">1</a>["#, "1["),
        ("[a][1]", r#"<a href="/one">a</a>"#, "a"),
        ("![t]", r#"<img src="/tag" alt="t" />"#, "t"),
        ("![1][]", r#"<img src="/one" alt="1" />"#, "1"),
        ("![1][ref]", r#"<img src="/ref" alt="1" />"#, "1"),
        ("![1][", r#"<img src="/one" alt="1" />["#, "1["),
    ] {
        cases.push(if defined {
            (source, html, alt)
        } else {
            (source, source, source)
        });
    }
    if defined {
        cases.extend([
            (r"[1]\[", r#"<a href="/one">1</a>["#, "1["),
            (r"![1]\[", r#"<img src="/one" alt="1" />["#, "1["),
            (
                "[x [1]](/a)",
                r#"[x <a href="/one">1</a>](/a)"#,
                "[x 1](/a)",
            ),
        ]);
    } else {
        cases.extend([
            (r"[1]\[", "[1][", "[1]["),
            (r"![1]\[", "![1][", "![1]["),
            ("[x [1]](/a)", r#"<a href="/a">x [1]</a>"#, "x [1]"),
        ]);
    }
    cases
}

#[derive(Default)]
struct Report {
    counts: verification::Counts,
    shown: BTreeSet<&'static str>,
}

impl Report {
    fn check(
        &mut self,
        position: &'static str,
        group: &'static str,
        source: &str,
        body: &str,
    ) -> bool {
        let md = match position {
            "before" => format!("{DEFINITIONS}\n\n{source}"),
            "after" => format!("{source}\n\n{DEFINITIONS}"),
            _ => source.to_owned(),
        };
        let expected = format!("<p>{body}</p>\n");
        let actual = to_html(&md);
        let (total, differences) = self.counts.entry((position, group)).or_default();
        *total += 1;
        if actual.as_ref() == Ok(&expected) {
            return true;
        }
        *differences += 1;
        if self.shown.insert(group) {
            eprintln!("{group} input={md:?} expected={expected:?} actual={actual:?}");
        }
        false
    }

    fn compare(&mut self, position: &'static str) {
        let defined = position != "none";
        let cases = pieces(defined);
        let [left, middle, right] = ["kbd", "sup", "mark"].map(|tag| {
            cases
                .iter()
                .filter_map(|&(raw, html, alt)| {
                    let md = format!("<{tag}>{raw}</{tag}>");
                    let body = format!("<{tag}>{html}</{tag}>");
                    self.check(position, "isolated", &md, &body)
                        .then_some((md, body, alt))
                })
                .collect::<Vec<_>>()
        });
        for (a, x, _) in &left {
            for (b, y, _) in &middle {
                self.check(position, "adjacent", &format!("{a}{b}"), &format!("{x}{y}"));
                for (c, z, _) in &right {
                    self.check(
                        position,
                        "siblings",
                        &format!("{a} 和 {b} 或 {c}"),
                        &format!("{x} 和 {y} 或 {z}"),
                    );
                }
            }
        }

        for (md, html, alt) in middle {
            for (target, url, fallback) in [
                ("(/out)", "/out", "(/out)"),
                ("[ref]", "/ref", r#"<a href="/ref">ref</a>"#),
            ] {
                if !defined && target == "[ref]" {
                    continue;
                }
                let link = if html.contains("<a ") {
                    format!("[{html}]{fallback}")
                } else {
                    format!(r#"<a href="{url}">{html}</a>"#)
                };
                self.check(position, "outer_link", &format!("[{md}]{target}"), &link);
                self.check(
                    position,
                    "outer_image",
                    &format!("![{md}]{target}"),
                    &format!(r#"<img src="{url}" alt="{alt}" />"#),
                );
            }
        }
    }
}

fn main() -> ExitCode {
    let mut report = Report::default();
    for position in ["none", "before", "after"] {
        report.compare(position);
    }
    println!("definitions,group,cases,differences");
    for ((position, group), (total, differences)) in &report.counts {
        println!("{position},{group},{total},{differences}");
    }
    if report.shown.is_empty() && verification::verify("labels", report.counts) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
