use blunt_convert::{to_html, to_markdown};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum Form {
    Tag(&'static str),
    Em,
    Strong,
    Strike,
    Code,
    Link,
    Reference,
    Image,
}

use Form::*;

const FORMS: &[Form] = &[
    Tag("u"),
    Tag("ins"),
    Tag("sup"),
    Tag("sub"),
    Tag("kbd"),
    Tag("mark"),
    Tag("var"),
    Tag("samp"),
    Em,
    Strong,
    Strike,
    Code,
    Link,
    Reference,
    Image,
];

impl Form {
    fn syntax(self, body: &str, inner: bool) -> String {
        match self {
            Tag(tag) => format!("<{tag}>{body}</{tag}>"),
            Em if inner => format!("_{body}_"),
            Em => format!("*{body}*"),
            Strong if inner => format!("__{body}__"),
            Strong => format!("**{body}**"),
            Strike => format!("~~{body}~~"),
            Code if body.contains('`') => format!("``{body}``"),
            Code => format!("`{body}`"),
            Link => format!("[{body}](/link)"),
            Reference => format!("[{body}][ref]"),
            Image => format!("![{body}](/img)"),
        }
    }
    fn html(self, body: &str) -> String {
        match self {
            Tag(tag) => format!("<{tag}>{body}</{tag}>"),
            Em => format!("<em>{body}</em>"),
            Strong => format!("<strong>{body}</strong>"),
            Strike => format!("<del>{body}</del>"),
            Code => format!("<code>{body}</code>"),
            Link => format!("<a href=\"/link\">{body}</a>"),
            Reference => format!("<a href=\"/ref\">{body}</a>"),
            Image => format!("<img src=\"/img\" alt=\"{body}\" />"),
        }
    }
}

#[test]
fn every_ordered_pair_has_an_expected_rendering() {
    let mut differences = Vec::new();
    for &outer in FORMS {
        for &inner in FORMS {
            let inner_source = inner.syntax("甲", true);
            let source = outer.syntax(&format!("左 {inner_source} 右"), false);
            let rendered = to_html(&format!("{source}\n\n[ref]: /ref")).unwrap();
            let content = format!("左 {} 右", inner.html("甲"));
            let expected = match (outer, inner) {
                (Code, _) => outer.html(
                    &format!("左 {inner_source} 右")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;"),
                ),
                (Image, _) => outer.html("左 甲 右"),
                (Link, Link | Reference) => outer.syntax(&content, false),
                (Reference, Link | Reference) => format!("[{content}]{}", Reference.html("ref")),
                _ => outer.html(&content),
            };
            if rendered != format!("<p>{expected}</p>\n") {
                differences.push(format!(
                    "{source} => {} instead of {expected}",
                    rendered.trim()
                ));
            }
            let rebuilt = to_markdown(&rendered).unwrap();
            let roundtrip = to_html(&rebuilt).unwrap();
            if roundtrip != rendered {
                differences.push(format!("{source} -> {rebuilt:?} -> {roundtrip:?}"));
            }
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn sibling_elements_are_independent_delimiter_scopes() {
    for &outer in FORMS {
        if !matches!(outer, Tag(_)) {
            continue;
        }
        for marker in ["*", "**", "_", "__", "~", "~~"] {
            let left = outer.syntax(marker, false);
            let right = outer.syntax(marker, false);
            let md = format!("{left} 或 {right}");
            assert_eq!(to_html(&md).unwrap(), format!("<p>{md}</p>\n"), "{md}");
        }
    }
}

#[test]
fn sibling_code_and_bracket_combinations_roundtrip() {
    let cases = [
        ("`", "`"),
        ("``", "``"),
        ("`X`", "<code>X</code>"),
        ("``X`Y``", "<code>X`Y</code>"),
        ("\\`", "`"),
        ("[", "["),
        ("](/doc)", "](/doc)"),
        ("[1](/doc)", "<a href=\"/doc\">1</a>"),
    ];
    let mut differences = Vec::new();
    for &(a, a_html) in &cases {
        for &(b, b_html) in &cases {
            for &(c, c_html) in &cases {
                let source = format!("<kbd>{a}</kbd> 或 <sup>{b}</sup> 和 <kbd>{c}</kbd>");
                let expected = format!(
                    "<p><kbd>{a_html}</kbd> 或 <sup>{b_html}</sup> 和 <kbd>{c_html}</kbd></p>\n"
                );
                let actual = to_html(&source);
                if actual.as_ref() != Ok(&expected) {
                    differences.push(format!("{source} => {actual:?}"));
                }
                let md = to_markdown(&expected).unwrap();
                let rebuilt = to_html(&md);
                if rebuilt.as_ref() != Ok(&expected) {
                    differences.push(format!("{md:?} => {rebuilt:?}"));
                }
            }
        }
    }
    assert!(
        differences.is_empty(),
        "{} failures, first {:?}",
        differences.len(),
        differences.first()
    );
}

#[test]
fn late_closers_do_not_propagate_across_siblings() {
    let controls = "<kbd>`X`</kbd> ".repeat(2048);
    let expected = "<kbd><code>X</code></kbd> ".repeat(2048);
    let input = format!("<kbd>`</kbd> {controls}<sup>`</sup>");
    assert_eq!(
        to_html(&input).unwrap(),
        format!("<p><kbd>`</kbd> {expected}<sup>`</sup></p>\n")
    );
}
