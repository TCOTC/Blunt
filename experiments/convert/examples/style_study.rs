use blunt_convert::to_html;
use pulldown_cmark::{Options, Parser, html};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::process::ExitCode;

const MARKS: &[&str] = &["*", "**", "***", "_", "__", "___", "~", "~~"];
const EDGES: &[&str] = &[
    "", " ", "。", "x", "中", "「", "」", "\u{a0}", "\u{2003}", "\u{3000}", "\u{200b}", "💡", "!",
    "'", "\\*", "&amp;", "\t",
];

#[derive(Default)]
struct Stats {
    cases: usize,
    differences: usize,
}

#[derive(Default)]
struct Study {
    groups: BTreeMap<(&'static str, &'static str), Stats>,
}

impl Study {
    fn check(&mut self, group: &'static str, template: &str) {
        let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
        let mut control = String::new();
        html::push_html(&mut control, Parser::new_ext(template, options));
        let (before, after) = control.split_once('@').expect("visible placeholder");
        for (condition, input, rendered, alt) in [
            ("nested", "*<u>*+*</u>*", "<em><u><em>+</em></u></em>", "+"),
            (
                "orphan",
                "<kbd>*</kbd><u>*+*</u>",
                "<kbd>*</kbd><u><em>+</em></u>",
                "*+",
            ),
        ] {
            let source = template.replace('@', input);
            let body = if before.ends_with("alt=\"") {
                alt
            } else {
                rendered
            };
            let expected = format!("{before}{body}{after}");
            let actual = to_html(&source);
            let stats = self.groups.entry((condition, group)).or_default();
            stats.cases += 1;
            if actual.as_ref() != Ok(&expected) {
                stats.differences += 1;
                if stats.differences == 1 {
                    eprintln!(
                        "{condition}/{group} input={source:?} expected={expected:?} actual={actual:?}"
                    );
                }
            }
        }
    }

    fn surround(&mut self, a: &str, b: &str, text: &str) {
        for left in EDGES {
            for right in EDGES {
                self.check("unicode", &format!("@ {left}{a}{text}{b}{right}"));
            }
        }
        for br in [
            "\n", "\r", "\r\n", "  \n", "\\\n", "\n  ", "\n\t", "\n>", "\n> ", "\n>   ", "\n>\t",
        ] {
            let prefix = if br.contains('>') { "> " } else { "- " };
            for body in [
                format!("{a}{text}{br}{b}z"),
                format!("{a}{text}{br}{b}"),
                format!("{a}x{br}{b}{text}{b}z{a}"),
                format!("{a}x{br}{b}{text}{b} {a}"),
            ] {
                self.check("lines", &format!("{prefix}@ {body}"));
            }
        }
        for template in [
            format!("@ [{a}{text}{b}](/x)"),
            format!("[@ {a}{text}{b}](/x)"),
            format!("![@ {a}{text}{b}](/x)"),
            format!("[@ ![{a}{text}{b}](/pic)](/link)"),
            format!("![@ [{a}{text}{b}](/link)](/pic)"),
            format!("@ {a}[{b}{text}{b}](/x){a}"),
            format!("@ {a}![{b}{text}{b}](/x){a}"),
            format!("@ [{a}![{b}{text}{b}](/x){a}][r]\n\n[r]: /a"),
        ] {
            self.check("links", &template);
        }
        for cells in [
            format!("@ <u>{a}{text}{b}</u><kbd>x</kbd>"),
            format!("@ {a}{text}{b}"),
            format!("@|{a}{text}{b}"),
            format!("{a}{text}{b}|@"),
        ] {
            self.check("tables", &format!("|h|i|\n|-|-|\n|{cells}|"));
        }
        for body in [
            format!("{a}{b}{text}{b}{a}"),
            format!("{a}{text} {b}x{b} x{a}"),
            format!("{a}{text} {b}x{a}x{b}"),
            format!("{a}{text}{b} {b}{text}{a}"),
        ] {
            self.check("runs", &format!("@ {body}"));
        }
    }
}

fn main() -> ExitCode {
    let mut study = Study::default();
    for a in MARKS {
        for b in MARKS {
            for text in ["x", "+", "中文", "💡", "\\*", "`x`", "[a](/a)", "&amp;"] {
                study.surround(a, b, text);
            }
        }
    }
    let mut summary = String::from("condition,group,cases,differences\n");
    let mut failed = study.groups.is_empty();
    for ((condition, group), Stats { cases, differences }) in study.groups {
        writeln!(summary, "{condition},{group},{cases},{differences}").unwrap();
        failed |= differences != 0;
    }
    print!("{summary}");
    if !std::env::args().any(|arg| arg == "--verify") {
        return ExitCode::SUCCESS;
    }
    let snapshot = include_str!("../styles.csv");
    if !summary.lines().eq(snapshot.lines()) {
        eprintln!("分组结果与 styles.csv 不符");
        return ExitCode::FAILURE;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
