mod verification;

use blunt_convert::{Fragment, to_html, to_markdown};
use html5ever::{Attribute, QualName, local_name, ns, parse_fragment, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use std::collections::BTreeMap;

const SEMANTIC: &[&str] = &["u", "ins", "sup", "sub", "kbd", "mark", "var", "samp"];
const MARKED: &[&str] = &["em", "strong", "del"];
const CONTAINERS: &[&str] = &[
    "u", "ins", "sup", "sub", "kbd", "mark", "var", "samp", "em", "strong", "del", "a",
];
const PLAIN: &[&str] = &[
    "甲",
    "乙",
    "a1",
    "文。",
    "！",
    "🙂",
    "　",
    " ",
    "ⓐ",
    "́",
    "\\",
    "`",
    "*",
    "**",
    "_",
    "~~",
    "[]",
    "[文](/u)",
    "\\`",
    "&lt;kbd&gt;",
    "&amp;#x2A;",
    "#",
    "-",
    "+",
    "1.",
    "=",
    "!",
    "||",
    "。9",
    "①",
    "\\*",
    "\\~",
];
const CODE: &[&str] = &[
    "字",
    "  ",
    " a ",
    "",
    "`",
    "``",
    "```",
    "`a`",
    " ` ",
    "a`b`c",
    "<kbd>",
    "</kbd>",
    "<kbd>文本</kbd>",
    "</code>",
    "1\n2",
    "a\n\nb",
    "a\tb",
    "&lt;",
    "[甲](/x)",
    "x\\",
    "\\`",
    "|",
    "\\|",
    "\\\\|",
    "`|`",
    "**甲**",
    "<em>乙</em>",
    "_甲_",
    "![]()",
    "\\*",
];
const ATTRS: &[&str] = &[
    "空格",
    " a ",
    "  ",
    "![](/i)",
    "``",
    "**甲**",
    "a\nb",
    "a\n\nb",
    "[x](",
    "]",
    "\\",
    "\\\\",
    "&amp;",
    "&lt;",
    "<kbd>",
    "*~_[]!&'\"<>`\\|",
    "\t",
    "\\|",
    "a|b",
    "</code>",
    "!",
    "![",
    "x#",
    "/url",
];

fn text(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn attr(input: &str) -> String {
    text(input).replace('\'', "&#39;").replace('"', "&quot;")
}

fn wrap(tag: &str, body: &str) -> String {
    match tag {
        "a" => format!("<a href=\"/doc\">{body}</a>"),
        _ => format!("<{tag}>{body}</{tag}>"),
    }
}

#[derive(Default)]
struct View {
    elements: Vec<(usize, QualName, usize)>,
    boundaries: Vec<usize>,
    text: String,
    attributes: Vec<Attribute>,
}

impl View {
    fn parse(html: &str) -> Self {
        let dom = parse_fragment(
            RcDom::default(),
            Default::default(),
            QualName::new(None, ns!(html), local_name!("body")),
            vec![],
            false,
        )
        .one(html);
        let mut view = Self::default();
        view.read(&dom.document, 0);
        view
    }

    fn read(&mut self, node: &Handle, depth: usize) {
        let mut after_break = false;
        for child in node.children.borrow().iter() {
            match &child.data {
                NodeData::Element { name, attrs, .. } => {
                    let mut attrs = attrs.borrow().clone();
                    attrs.sort_by(|a, b| a.name.local.cmp(&b.name.local));
                    self.elements.push((depth, name.clone(), attrs.len()));
                    self.attributes.extend(attrs);
                    self.boundaries.push(self.text.len());
                    self.read(child, depth + 1);
                    self.boundaries.push(self.text.len());
                    after_break = name.local == local_name!("br");
                }
                NodeData::Text { contents } => {
                    let s = contents.borrow();
                    self.text.push_str(if after_break {
                        s.strip_prefix('\n').unwrap_or(&s)
                    } else {
                        &s
                    });
                    after_break = false;
                }
                _ => {}
            }
        }
    }
}

fn differences(expected: &str, actual: &str) -> (bool, bool) {
    if expected == actual {
        return (false, false);
    }
    let a = View::parse(expected);
    let b = View::parse(actual);
    let format = a.elements != b.elements || (a.text == b.text && a.boundaries != b.boundaries);
    let content = a.text != b.text || a.attributes != b.attributes;
    (format, content)
}

#[derive(Default)]
struct Stats {
    total: usize,
    failed: usize,
    format: usize,
    content: usize,
    unstable: usize,
    divergent: usize,
    rejected: usize,
}

#[derive(Default)]
struct Study {
    results: BTreeMap<&'static str, Stats>,
}

impl Study {
    fn run(&mut self, class: &'static str, input: &str, expected: &str) {
        let stats = self.results.entry(class).or_default();
        stats.total += 1;
        let md = to_markdown(input);
        let tree = Fragment::parse(input).and_then(|dom| dom.to_markdown());
        let rendered = md.as_deref().ok().map(to_html);
        let html = rendered.as_ref().and_then(|r| r.as_deref().ok());
        let again = html.map(to_markdown);
        let (format, content) = html.map_or((false, false), |s| differences(expected, s));
        let divergent = md != tree;
        let unstable = again
            .as_ref()
            .is_some_and(|next| next.is_ok() && next != &md);
        let rejected = html.is_none() || again.as_ref().is_some_and(Result::is_err);

        if !format && !content && !unstable && !divergent && !rejected {
            return;
        }
        stats.failed += 1;
        let mut first = false;
        for (found, count) in [
            (format, &mut stats.format),
            (content, &mut stats.content),
            (unstable, &mut stats.unstable),
            (divergent, &mut stats.divergent),
            (rejected, &mut stats.rejected),
        ] {
            if found {
                *count += 1;
                first |= *count == 1;
            }
        }
        if first {
            eprintln!(
                "{class}#{} input={input:?} expected={expected:?} md={md:?} html={rendered:?} again={again:?}",
                stats.total
            );
            if divergent {
                eprintln!("tree={tree:?}");
            }
        }
    }

    fn paragraph(&mut self, class: &'static str, body: &str) {
        let html = format!("<p>{body}</p>\n");
        self.run(class, &html, &html);
    }

    fn table(&mut self, class: &'static str, body: &str) {
        let html = format!(
            "<table><thead><tr><th>示例</th></tr></thead><tbody>\n<tr><td>{body}</td></tr>\n</tbody></table>\n"
        );
        self.run(class, &html, &html);
    }

    fn boundaries(&mut self) {
        for tag in CONTAINERS {
            for edge in [
                "前",
                "。",
                "🌏",
                "!",
                "A",
                "9",
                "　",
                " ",
                "ⓐ",
                "́",
                "‍",
                "✊",
                "字\u{fe0f}",
            ] {
                for body in PLAIN {
                    self.paragraph("flank", &format!("前{edge}{}{edge}后", wrap(tag, body)));
                }
            }
            for body in [
                "",
                "<br />",
                "<br /><br />",
                "x<br />",
                "<br />y",
                "x<br />y",
                "<kbd></kbd>",
                "<em></em>",
            ] {
                let wrapped = wrap(tag, body);
                for value in [
                    wrapped.clone(),
                    format!("前{wrapped}"),
                    format!("{wrapped}后"),
                    format!("前{wrapped}后"),
                ] {
                    self.paragraph("empty_break", &value);
                }
            }
        }
        for tag in SEMANTIC.iter().chain(["a"].iter()) {
            for body in [
                "",
                " ",
                " 乙",
                "乙 ",
                " 乙 ",
                " <strong>X</strong> ",
                "<kbd> 乙 </kbd>",
                " <code> b </code> ",
            ] {
                self.paragraph("space", &format!("前{}后", wrap(tag, body)));
            }
            for body in ["  乙  ", " \t乙\n ", "\u{000c} 乙\t"] {
                self.run(
                    "collapse",
                    &format!("<p>前{}后</p>", wrap(tag, body)),
                    &format!("<p>前{}后</p>\n", wrap(tag, " 乙 ")),
                );
            }
        }
        for body in [
            "<br />",
            "<br /><br />",
            "甲<br />",
            "<br />甲",
            "甲<br /><br />",
            "甲<br />乙<br />",
            "<br /><br />甲",
            "<kbd></kbd><br />",
        ] {
            self.paragraph("break", body);
            self.table("break_table", body);
        }
    }

    fn combinations(&mut self) {
        for a in CONTAINERS {
            for b in CONTAINERS {
                for body in [
                    "甲",
                    "！",
                    "*",
                    "`",
                    "_",
                    "~",
                    "<code>A</code>",
                    "<kbd>X</kbd>",
                ] {
                    let siblings = format!("{}{}", wrap(a, body), wrap(b, body));
                    self.paragraph("siblings", &siblings);
                    self.paragraph("siblings", &format!("前{siblings}后"));
                    self.paragraph("siblings", &wrap("kbd", &siblings));
                    if *a == "a" && *b == "a" {
                        continue;
                    }
                    let inside = wrap(b, body);
                    for middle in [
                        inside.clone(),
                        format!("甲{inside}乙"),
                        format!("！{inside}。"),
                    ] {
                        self.paragraph("nested", &format!("前{}后", wrap(a, &middle)));
                    }
                }
                for c in CONTAINERS {
                    if [*a, *b, *c].iter().filter(|&&t| t == "a").count() > 1 {
                        continue;
                    }
                    for body in ["文", "。", "*", "`", "　", "<code>`</code>"] {
                        let inside = wrap(c, body);
                        let dense = wrap(a, &wrap(b, &inside));
                        let mixed = wrap(a, &format!("甲{}乙", wrap(b, &format!("前{inside}后"))));
                        self.paragraph("triple", &format!("前{dense}后"));
                        self.paragraph("triple", &format!("前{mixed}后"));
                    }
                }
            }
        }
        for a in MARKED {
            for b in MARKED {
                for c in MARKED {
                    let x = wrap(a, "甲");
                    let y = wrap(b, "乙");
                    let z = wrap(c, "丙");
                    for body in [
                        format!("{x}{y}{z}"),
                        wrap(c, &format!("{x}{y}")),
                        wrap(a, &format!("{y}中{z}")),
                        wrap(a, &format!("{y}!{z}")),
                        wrap(a, &format!("{y} {z}")),
                    ] {
                        self.paragraph("delimiters", &format!("前{body}后"));
                    }
                }
            }
        }
    }

    fn literals(&mut self) {
        for raw in CODE {
            let code = wrap("code", &text(raw));
            self.paragraph("code", &code);
            self.table("code_table", &code);
            for body in CODE {
                self.paragraph(
                    "code_siblings",
                    &format!("{code}{}", wrap("code", &text(body))),
                );
            }
            for tag in CONTAINERS {
                self.paragraph("code_nesting", &wrap(tag, &code));
                self.paragraph("code_nesting", &wrap(tag, &format!("前{code}后")));
            }
        }
        for value in ATTRS {
            let escaped = attr(value);
            let img = format!("<img src=\"/img\" alt=\"{escaped}\" />");
            let titled = format!("<a href=\"/q?a=1&amp;b=2\" title=\"{escaped}\">甲</a>");
            let titled_img = format!("<img src=\"/img\" alt=\"甲\" title=\"{escaped}\" />");
            for body in [&img, &titled, &titled_img] {
                self.paragraph("attrs", body);
                self.table("attrs_table", body);
                for tag in SEMANTIC {
                    self.paragraph("attrs_nesting", &wrap(tag, body));
                }
            }
        }
        for hidden in ["script", "style", "template"] {
            let body = format!("甲<{hidden}>隐藏</{hidden}>乙");
            self.run(
                "hidden",
                &format!("<p><code>{body}</code></p>"),
                "<p><code>甲乙</code></p>\n",
            );
            self.run(
                "hidden",
                &format!("<pre><code>{body}</code></pre>"),
                "<pre><code>甲乙\n</code></pre>\n",
            );
        }
        for tag in SEMANTIC {
            self.run(
                "attributes_removed",
                &format!("<p><{tag} class=\"hey\" data-id=\"4\">**词**</{tag}></p>"),
                &format!("<p>{}</p>\n", wrap(tag, "**词**")),
            );
        }
    }

    fn blocks(&mut self) {
        for body in [
            "<br />",
            "甲<br />乙",
            "甲<br />",
            "<br /><br />",
            "<kbd><br /></kbd>",
            "<em></em>",
            "<em>文。</em><strong>乙</strong>",
            "A<del>ⓐ</del>上",
            "<code>&lt;kbd&gt;</code>",
            "<code>&lt;水</code><code>漫&gt;</code>",
            "<code>甲\n乙</code>",
            "<code>``</code>",
            "<code>\\|</code>",
            "<code>`|`</code>",
            "<kbd>*</kbd><kbd>*</kbd>",
            "<a href=\"/doc\"><img src=\"/q\" alt=\"[*]\" /></a>",
            "<img src=\"/doc\" alt=\"[\\|]\" title=\"A\nB\" />",
            "<a href=\"/q?a=1&amp;b=2\" title=\"a\nb\">甲</a>",
            "||",
            "# 标题",
            "数字 123.",
            "x ##",
        ] {
            for (group, html) in [
                ("heading", format!("<h2>{body}</h2>\n")),
                (
                    "list",
                    format!("<ul>\n<li>{body}</li>\n<li>后</li>\n</ul>\n"),
                ),
                (
                    "quote",
                    format!("<blockquote>\n<p>{body}</p>\n<p>后</p>\n</blockquote>\n"),
                ),
                (
                    "columns",
                    format!(
                        "<table><thead><tr><th>{body}</th><th>甲</th></tr></thead><tbody>\n<tr><td>{body}</td><td>乙</td></tr>\n</tbody></table>\n"
                    ),
                ),
            ] {
                self.run(group, &html, &html);
            }
        }
        for (raw, encoded) in [
            ("/空 格", "/%E7%A9%BA%20%E6%A0%BC"),
            ("/a\\b", "/a%5Cb"),
            ("/a`b", "/a%60b"),
            ("/a|b", "/a%7Cb"),
            ("/a&lt;b&gt;", "/a%3Cb%3E"),
            ("/a#[]", "/a#%5B%5D"),
            ("/a%2Fb", "/a%2Fb"),
            ("/a&amp;lt;", "/a&amp;lt;"),
            ("/a(b)", "/a(b)"),
            ("mailto:a@b.net", "mailto:a@b.net"),
        ] {
            let links = |url: &str| {
                format!("<p>!<a href=\"{url}\">甲</a><img src=\"{url}\" alt=\"乙\" /></p>\n")
            };
            self.run("destinations", &links(raw), &links(encoded));
        }
        for tag in MARKED {
            self.run(
                "mark_space",
                &format!("<p>甲<{tag}>\t 乙\n </{tag}>丙</p>"),
                &format!("<p>甲 <{tag}>乙</{tag}> 丙</p>\n"),
            );
        }
        self.run(
            "code_break",
            "<p><code>甲<br>乙</code></p><pre><code>甲<br>乙</code></pre>",
            "<p><code>甲\n乙</code></p>\n<pre><code>甲\n乙\n</code></pre>\n",
        );
    }

    fn random(&mut self) {
        let mut seed = 0x3952f364ac33u64;
        let mut choose = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 32) as usize % n
        };
        for _ in 0..20000 {
            let mut paragraph = String::new();
            for _ in 0..(1 + choose(6)) {
                let mut body = match choose(6) {
                    0 => wrap("code", &text(CODE[choose(CODE.len())])),
                    1 => format!(
                        "<img src=\"/img\" alt=\"{}\" />",
                        attr(ATTRS[choose(ATTRS.len())])
                    ),
                    _ => PLAIN[choose(PLAIN.len())].to_string(),
                };
                for _ in 0..choose(4) {
                    let tags = if body.contains("<a ") {
                        &CONTAINERS[..CONTAINERS.len() - 1]
                    } else {
                        CONTAINERS
                    };
                    let tag = tags[choose(tags.len())];
                    body = wrap(tag, &body);
                }
                paragraph.push_str(&body);
            }
            self.paragraph("random", &paragraph);
        }
    }
}

fn main() {
    let mut study = Study::default();
    study.boundaries();
    study.combinations();
    study.literals();
    study.blocks();
    study.random();
    println!("case,total,failed,format,content,unstable,divergent,rejected");
    for (class, stats) in &study.results {
        let Stats {
            total,
            failed,
            format,
            content,
            unstable,
            divergent,
            rejected,
        } = stats;
        println!("{class},{total},{failed},{format},{content},{unstable},{divergent},{rejected}");
    }
    if std::env::args().any(|arg| arg == "--verify") {
        let counts = study
            .results
            .into_iter()
            .map(|(group, stats)| (("", group), (stats.total, stats.failed)))
            .collect();
        if !verification::verify("import", counts) {
            std::process::exit(1);
        }
    }
}

#[test]
fn compare_text_ranges_and_attributes_separately() {
    assert_eq!(
        differences("<p>甲<br>乙</p>", "<p>甲<br />\n乙</p>"),
        (false, false)
    );
    for html in [
        "<p>甲<br />\n\n乙</p>",
        "<p>甲<br />\u{a0}乙</p>",
        "<p>甲<br />\x0b乙</p>",
    ] {
        assert_eq!(
            differences("<p>甲<br>乙</p>", html),
            (false, true),
            "{html:?}"
        );
    }
    assert_eq!(
        differences("<p>甲<br><em>乙</em></p>", "<p>甲<br><em>\n乙</em></p>"),
        (false, true)
    );
    assert_eq!(differences("<em>甲</em>乙", "甲<em>乙</em>"), (true, false));
    assert_eq!(
        differences("<code>甲\n乙</code>", "<code>甲 乙</code>"),
        (false, true)
    );
    assert_eq!(
        differences("<a href='/x'>甲</a>", "<a href='/y'>甲</a>"),
        (false, true)
    );
    assert_eq!(differences("<kbd>&gt;</kbd>", "<u>&lt;</u>"), (true, true));
}
