use baseline::Error;
use std::collections::BTreeMap;
use std::path::Path;
use std::{env, fs};

type Output = Result<String, Error>;

fn baseline_error(error: candidate::Error) -> Error {
    match error {
        candidate::Error::Depth => Error::Depth,
        candidate::Error::Expansion => Error::Expansion,
        candidate::Error::Destination => Error::Destination,
        candidate::Error::Unsupported(tag) => Error::Unsupported(tag),
        candidate::Error::AmbiguousInline => Error::AmbiguousInline,
    }
}

fn check(group: &str, index: usize, pair: &str, expected: &Output, actual: &Output) {
    if expected == actual {
        return;
    }
    let summary = |output: &Output| match output {
        Ok(html) => format!("html({})", html.len()),
        Err(error) => format!("{error:?}"),
    };
    let offset = match (expected, actual) {
        (Ok(a), Ok(b)) => Some(
            a.bytes()
                .zip(b.bytes())
                .position(|(x, y)| x != y)
                .unwrap_or(a.len().min(b.len())),
        ),
        _ => None,
    };
    panic!(
        "{group} #{index} {pair} {} vs {} first_byte={offset:?}",
        summary(expected),
        summary(actual)
    );
}

#[derive(Default)]
struct Panel {
    groups: BTreeMap<&'static str, usize>,
    outcomes: BTreeMap<&'static str, usize>,
}

impl Panel {
    fn fences(&mut self) {
        let tsx = "```tsx\n<Streamdown>\n<br>\n~ ]\\[ `</u>`\n</Streamdown>\n```";
        let chart = "```mermaid\nC[\"甲<br/>乙\"]\nD[\"<code>_</code>\"]\n```";
        let error = "x <u>`</u>[x](z:z`)";
        let tilde = "[~](/) ~a\\~~b";
        let compact = "```tsx\n<X/>\n```";
        self.sample(
            "061-tsx",
            &format!("# 页面\n\n{tsx}\n\n**组件**\n\n{compact}\n\n```css\n.a {{}}\n```\n\n末尾"),
        );
        self.sample(
            "061-offset",
            &format!("# {}\n\n{compact}\n\n{error}", "长题".repeat(40)),
        );
        self.sample(
            "022-chart",
            &format!("[甲][k]\n\n[k]: /doc\n\n|字|码|\n|-|-|\n|乙|`_`|\n\n{chart}\n\n{tsx}\n\n[k]"),
        );
        self.sample(
            "fence-break",
            &format!("{tsx}\n\n<br>\n\n# <br>\n\n{chart}"),
        );
        self.sample(
            "fence-code",
            &format!("{chart}\n\nx <code>[x](z:z)</code>\n\n{tsx}"),
        );
        self.sample(
            "fence-error",
            &format!("[r]\n\n{chart}\n\n{tsx}\n\n{error}\n\n[r]: /a"),
        );
        self.sample(
            "fence-tilde",
            &format!("[r]: /a\n\n{compact}\n\n{tilde}\n\n{chart}"),
        );
        self.sample(
            "fence-once",
            &format!("[r]: /a\n\n{tilde}\n\n{compact}\n\n{error}"),
        );
        self.sample(
            "fence-quote",
            &format!("[r]: /a\n\n{compact}\n\n> [r]\n>\n> <code>甲\n> 乙</code>"),
        );
        self.sample(
            "fence-list",
            &format!("[r]: /a\n\n- [r]\n  ```tsx\n  <X>\n  ```\n  <code>[x](z:z)</code>\n- 尾"),
        );
        self.sample(
            "fence-indent",
            &format!("   ```tsx\n   <X>\n   ```\n\n    <br>\n\t乙\n\n{error}"),
        );
        self.sample(
            "fence-width",
            &format!("````tsx\n<X>\n```\n{error}\n````\n\nx <code>[x](z:z)</code>"),
        );
        self.sample("fence-eof", &format!("{chart}\n\n~~~tsx\n<X/>\n{error}"));
        self.sample("fence-lone-cr", "```\r\r<br>\r`\n\nx <u>甲</u>");
        let url = "u".repeat(49_999);
        for ch in [']', 'p'] {
            let tail = format!("{ch}\\[\n\n[a][x] ![[a][x]][z]\n\n[x]: /{url}\n[z]: z:z\n\n<q>");
            let pad = "p".repeat(100_000 - compact.len() - 2 - tail.len());
            self.compare("fence-bracket", &format!("{compact}\n\n{pad}{tail}"), None);
        }
    }

    fn compare(&mut self, group: &'static str, md: &str, oracle: Option<Output>) {
        let index = self.groups.entry(group).or_default();
        *index += 1;
        let before = baseline::to_html(md);
        if let Some(known) = oracle {
            check(group, *index, "fixture/baseline", &known, &before);
        }
        let after = candidate::to_html(md).map_err(baseline_error);
        check(group, *index, "baseline/candidate", &before, &after);
        let outcome = match before {
            Ok(_) => "html",
            Err(Error::Depth) => "Depth",
            Err(Error::Expansion) => "Expansion",
            Err(Error::Destination) => "Destination",
            Err(Error::Unsupported(_)) => "Unsupported",
            Err(Error::AmbiguousInline) => "AmbiguousInline",
        };
        *self.outcomes.entry(outcome).or_default() += 1;
    }

    fn sample(&mut self, group: &'static str, md: &str) {
        self.compare(group, md, None);
        if md.contains('\n') && !md.contains('\r') {
            self.compare(group, &md.replace('\n', "\r\n"), None);
        }
    }

    fn fixtures(&mut self, cases: &Path) {
        for id in 1..=69 {
            let stem = cases.join(format!("{id:03}"));
            let md = fs::read_to_string(stem.with_extension("md")).expect("frozen Markdown");
            let expected = if id == 50 {
                Err(Error::Destination)
            } else {
                Ok(fs::read_to_string(stem.with_extension("h1")).expect("frozen H1"))
            };
            self.compare("frozen", &md, Some(expected));
        }
        for url in [
            "https://a`",
            "https://host.test/路`x",
            "a`@b.c",
            "a^`@b.c",
            r"\!a`@b.c",
            "https://example.org/^``a`?a=b&c=d",
            "https://a`?q=^",
            "mailto:user`@example.org",
            "`a@b.c",
        ] {
            for head in ["x `<v>` ", "x `<u>` ", "x <u>`</u> "] {
                self.compare("autolink", &format!("{head}<{url}>"), None);
            }
        }
        for name in ['u', 'v'] {
            let pad = "a".repeat(1212);
            let head = ["x"; 128].join("|");
            let rule = [":-"; 128].join("|");
            let rows = "x\n".repeat(239);
            self.compare(
                "autolink",
                &format!("{pad}x `<{name}>` <https://a`>\n\n{head}\n{rule}\n{rows}\n[z](z:z)"),
                None,
            );
        }
    }

    fn ticks(&mut self) {
        for width in [1_usize, 2, 3, 7, 16] {
            let open = "`".repeat(width);
            for end in [width - 1, width, width + 1] {
                let close = "`".repeat(end);
                for n in 0..=3 {
                    let slash = "\\".repeat(n);
                    for tag in [
                        "<u>",
                        "</U>",
                        "<u/>",
                        "<u />",
                        "<u32>",
                        "</U\x0c>",
                        "</U\u{a0}>",
                        "<<sUp\t>",
                        "<q a='</U\t >'>",
                        "</u\n>",
                        "<code>",
                        "<br/>",
                        "<",
                        "&lt;u&gt;",
                    ] {
                        self.sample(
                            "ticks",
                            &format!("x {slash}{open}{tag}{close} <https://a`> `[x](z:z)`"),
                        );
                        self.sample("raw", &format!("x <u>{open}{tag}{slash}[x](z:z{close})"));
                    }
                    for body in [
                        "<u>", "</kbd>", "<sub>", "<mark>", "<samp>", "<em>", "<strong>", "<del>",
                    ] {
                        self.sample(
                            "ticks-parent",
                            &format!("x {open}a{body}{slash}{close}b{open} y"),
                        );
                    }
                }
            }
        }
    }

    fn blocks(&mut self) {
        for body in [
            "<br>",
            "<BR \t/>",
            "<br />x",
            "<br",
            "<!-- <u> -->",
            "<kbd>a</kbd>",
            "x <u>`</u>[x](z:z`)",
            "x `<u>` <a`@b.c>",
            "`a\\|<u>` <https://a`>",
            "<code>[x](z:z)</code>",
            "<code>&amp;`\\|</code>",
            "&#96; &grave; &#x60; &lt;u&gt;",
            "&#0; &#xD800; &broken; <U>",
            "\\`x <u>`",
            "\\``a` </u>",
            "[a][r] <q>",
            "*<u>*+*</u>*",
            "![<u>甲</u>](/a)",
            "x <u>`</u>\n[bad](z:z`)",
        ] {
            for shell in [
                "{}",
                "# {}\n",
                "{}\n---\n尾",
                "{}\n|---|\n|y|",
                "|a|b|\n|-|-|\n|{}|x|\n|z|",
                "- {}\n  -\n- 末",
                "1. {}\n   延续\n2. x",
                "> - {}\n>   后文",
                "a\\\n{}\n",
                "    {}\n\nx `<u>`",
                "```md\n{}\n```",
                "<p>\n{}\n\nx `</u>` <https://a`>",
                "~~~\n{}\n~~~\n\n<br>",
                "<!-- -->\n{}\n",
                "x\n\n{}\n\n[r]: /r",
            ] {
                self.sample("blocks", &shell.replace("{}", body));
            }
        }
        for md in [
            "```\r\r<br>\r`\n\n后文",
            "a\r<br>\r尾",
            "- # h\n  <br>\n\n<br>",
            "> x <u>`</u\n>k\n[x](z:z`)",
            "> x <u>`</u\nk\n>[x](z:z`)",
            "> x `<u\n>k\nz` <https://a`> `[x](z:z)`",
            "> x `<u\nk\n>z` <https://a`> `[x](z:z)`",
            "> - <code>a\r\n*词*\n>   [x](z:z)\r>   </code> **后**",
            "- <code>a\n  |[x](z:z)</code>|\n  |---|",
            "- <code>a\n  ~~~\n  </code>\n  ~~~",
            "- <code>a\n  ===\n  [x](z:z)</code>",
        ] {
            self.sample("boundary", md);
        }
    }

    fn references(&mut self) {
        for head in [
            "[a][r]",
            "[r][]",
            "![a][r]",
            "[![a][r]](/outer)",
            "[a [r]](/outer)",
            "[r]\\[",
            "[r]\\\\[",
            "[r]\\[x",
            "x~ [a~](/t)",
            "x～ [a～](/t)",
            "*_ **[r]**",
            "&#60;u&#62; &#96; &#91;r&#93;",
            "[x](z:z)",
            "![x](z:z)",
            "`[x](z:z)`",
            "# 标题 [r]",
            "> [r]\n> - *a*\n>   - [r]",
            "- [r]\n  - 续\n- **[r]**",
            "| [r] | a |\n|---|---|\n|`\\|`|[r]|\n|y|",
            "a\n===\n\n[r]",
        ] {
            for tail in [
                "<q> [r]",
                "<br>\n---",
                "# <br>",
                "<p>\n<br>\n\nx `</U>` <a`@b.c>",
                "```mermaid\nx<br/> <code>_</code>\n```\n\n[r]",
                "<u>[r][</u>] [r]",
                "x `<u>` <https://a^`>",
                "<u>`</u>[x](z:z`)",
                "<code>[h]</code> [r]",
                "`a<u>`</u>[x](bad:`)]\\[<code>[h]</code>`<u>`</u>`b`",
                "- <code>a\n  > [x](z:z)</code>",
                "x *<kbd>*+*</kbd>* [r]",
            ] {
                let defs = "[r]: /first\n[r]: z:z\n[h]: z:z";
                self.sample(
                    "prefix-early",
                    &format!("{defs}\n\n{head}\n\n{tail}\n\n[</u>]: /cross"),
                );
                self.sample(
                    "prefix-late",
                    &format!("{head}\n\n{tail}\n\n{defs}\n[</u>]: /cross"),
                );
            }
        }
        for name in ["u", "v", "U", "u/", "u ", "u\u{a0}"] {
            let key = format!("</u>`<{name}>`");
            let md = format!("x <u>[a][{key}] <https://a`> `[x](z:z)`\n\n[a]: /a\n[{key}]: /k");
            self.sample("released", &md);
        }
        for layers in [1, 9, 10, 11, 12] {
            let alias = format!("{}a<u>]</u>{}", "[".repeat(layers), "]".repeat(layers));
            let mut defs = String::new();
            for n in 0..layers {
                let left = "&#91;".repeat(n);
                let right = "&#93;".repeat(n);
                defs.push_str(&format!("[{left}a<u>&#93;</u>{right}]: /fake\n"));
            }
            self.sample("late-error", &format!("{alias} [x](bad:x)\n\n{defs}"));
            self.sample("early-error", &format!("[x](bad:x)\n\n{alias}\n\n{defs}"));
        }
    }

    fn budget(&mut self) {
        let title = "t".repeat(49_998);
        for body in [
            "[h]\n\n<q> [h] [x](z:z)",
            "[h]\n\n<code>[h]</code> [h] [z]",
            "[h]\n\n<code>[h]</code> [z] [h]",
            "[x](z:z)\n\n<q> [h] [h]",
        ] {
            for nl in ["\n", "\r\n"] {
                let md = format!("{body}\n\n[h]: /h \"{title}\"\n[z]: z:z\n\n").replace('\n', nl);
                for size in [99_999, 100_000, 100_001] {
                    let input = format!("{md}{}", "p".repeat(size - md.len()));
                    self.compare("budget", &input, None);
                }
            }
        }
        let url = "u".repeat(49_999);
        for marker in ["]\\[", "a\\[", "]\\\\["] {
            let tail = format!("{marker}\n\n[a][x] ![[a][x]][z]\n\n[x]: /{url}\n[z]: z:z\n\n<q>");
            for size in [99_998, 100_000, 100_001] {
                let input = format!("{}{tail}", "p".repeat(size - tail.len()));
                self.compare("bracket-budget", &input, None);
            }
        }
    }
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let mut panel = Panel::default();
    let [cases] = args.as_slice() else {
        panic!("panel cases-directory")
    };
    panel.fixtures(Path::new(cases));
    for md in ["<u>`</u>[x](z:z`)", "[x](z:z)\n\n<q>"] {
        panel.compare("control", md, Some(Err(Error::Destination)));
    }
    panel.compare(
        "control",
        "x `<u32>`",
        Some(Ok("<p>x <code>&lt;u32&gt;</code></p>\n".into())),
    );
    panel.ticks();
    panel.blocks();
    panel.references();
    panel.budget();
    panel.fences();
    let count: usize = panel.groups.values().sum();
    assert_eq!(count, panel.outcomes.values().sum::<usize>());
    println!("groups={:?}", panel.groups);
    println!("outcomes={:?}", panel.outcomes);
    println!("matched={count} conversions={}", 2 * count);
}
