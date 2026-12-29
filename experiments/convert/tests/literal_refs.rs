use blunt_convert::{Error, to_html};

fn input(body: &str, target: &str) -> String {
    let title = "t".repeat(49_998);
    format!("{body}\n\n[a]: /a \"{title}\"\n[z]: {target}")
}

#[test]
fn swallowed_references_do_not_hide_targets() {
    for text in ["[a] [a]", "![a] [a][]", "![i][a] [x][a]", "[a]"] {
        let code = format!("<code>{text}</code>");
        let body = format!("{code} [z]");
        let title = if text == "[a]" { 99_998 } else { 49_998 };
        let docs = |url: &str| format!("{body}\n\n[a]: /a \"{}\"\n[z]: {url}", "t".repeat(title));
        assert_eq!(to_html(&docs("z:z")), Err(Error::Destination), "{text}");
        assert_eq!(
            to_html(&docs("/z")),
            Ok(format!("<p>{code} <a href=\"/z\">z</a></p>\n")),
            "{text}"
        );
    }
}

#[test]
fn hidden_and_visible_references_share_a_name() {
    let title = "t".repeat(49_998);
    let link = format!("<a href=\"/a\" title=\"{title}\">a</a>");
    for (body, output) in [
        ("[a] <code>[a]</code>", format!("{link} <code>[a]</code>")),
        ("<code>[a]</code> [a]", format!("<code>[a]</code> {link}")),
    ] {
        let body = format!("{body} [z]");
        assert_eq!(
            to_html(&input(&body, "/z")),
            Ok(format!("<p>{output} <a href=\"/z\">z</a></p>\n"))
        );
        assert_eq!(to_html(&input(&body, "z:z")), Err(Error::Destination));
    }
    assert_eq!(
        to_html(&input("<code>[a]</code> [a] [a]", "/z")),
        Err(Error::Expansion)
    );
}

#[test]
fn all_code_bodies_are_protected_in_one_retry() {
    for source in [
        "<code>[a] [a]</code> ".repeat(12),
        "<code>![a][] [x][a]</code> ".repeat(12),
    ] {
        let body = format!("{source}[z]");
        assert_eq!(
            to_html(&input(&body, "/z")),
            Ok(format!("<p>{source}<a href=\"/z\">z</a></p>\n"))
        );
        assert_eq!(to_html(&input(&body, "z:z")), Err(Error::Destination));
    }
}

#[test]
fn containers_and_other_retries() {
    let key = "`<u>`</u>`";
    let masked = "`<u>^</u>`";
    for body in [
        "- <code>[a] [a]</code>\n- [z]",
        "> - <code>[a]\n>   [a]</code>\n> - [z]",
        "| x | y |\n|-|-|\n|<code>[a] [a]</code>|[z]|",
        "<code>[a] [a]</code> <u>[1][</u>] [z]\n\n[1]: /one\n[</u>]: /wrong",
        &format!("[{key}] <code>[a] [a]</code> [z]\n\n[{key}]: /real\n[{masked}]: /fake"),
        &format!("<code>[a] [a]</code> [{key}] [z]\n\n[{key}]: /real\n[{masked}]: /fake"),
    ] {
        let control = body.replace("[a]", "&#91;a]");
        let expected = to_html(&input(&control, "/z")).unwrap();
        assert!(expected.contains("<a href=\"/z\">z</a>"), "{body}");
        assert_eq!(to_html(&input(body, "/z")), Ok(expected), "{body}");
        assert_eq!(
            to_html(&input(body, "z:z")),
            Err(Error::Destination),
            "{body}"
        );
    }
}

fn document(body: &str) -> String {
    let title = "t".repeat(if body.contains("[b]") { 49_995 } else { 49_998 });
    format!("{body}\n\n[h]: /h\n[z]: z:z\n[a]: /a \"{title}\"\n[b]: /bb\n[1]: /one\n[</u>]: z:z")
}

#[test]
fn invalid_destinations_precede_later_expansion() {
    for body in [
        "<code>[h]</code> [z] [a] [a]",
        "<code>[h]</code> [x](z:z) [a] [a]",
        "[z] <code>[h]</code> [a] [a]",
        "<code>[h]</code> [a] [a] [b] [z]",
        "<code>[h]</code> [a] [a] [b] ![z][]",
        "<code>[h]</code> [a] [a] [b] [x][z]",
        "- <code>![h][]</code>\n- [z] [a] [a]",
        "| x | y |\n|-|-|\n| <code>[i][h]</code> | [z] [a] [a] |",
    ] {
        let control = body.replace("[h]", "&#91;h]");
        assert_eq!(
            to_html(&document(&control)),
            Err(Error::Destination),
            "{control}"
        );
        assert_eq!(to_html(&document(body)), Err(Error::Destination), "{body}");
    }
}

#[test]
fn legitimate_expansion_still_wins() {
    for body in [
        "<code>[h]</code> [a] [a] [z]",
        "<code>[h]</code> [a] [a] [x](z:z)",
        "<code>[h]</code> [a] [a] ![z][]",
        "<code>[h]</code> <u>[1][</u>] [a] [a]",
    ] {
        assert_eq!(to_html(&document(body)), Err(Error::Expansion), "{body}");
    }
}

#[test]
fn preserved_markers_and_labels_converge() {
    let defs = "[h]: /h\n[1]: /one\n[</u>]: /wrong";
    let ticks = "`<u>`</u>`";
    let marker = "<u>[1][</u>]";
    let bracket = "<kbd>[</kbd>";
    let tail = format!("{ticks} {marker} {bracket}");
    for code in [
        "<code>[h]</code>",
        "<code>![h][]</code>",
        "<code>[x][h]</code>",
    ] {
        let control = code.replace("[h]", "&#91;h]");
        for (before, after) in [
            ("".to_string(), format!(" {tail}")),
            (format!("{ticks} "), format!(" {marker} {bracket}")),
            ("- ".to_string(), format!("\n- {tail}")),
            ("> ".to_string(), format!(" {tail}")),
            ("|".to_string(), format!("|{tail}|\n|-|-|")),
        ] {
            let doc = |body: &str| format!("{before}{body}{after}\n\n{defs}");
            let expected = to_html(&doc(&control)).unwrap();
            assert!(expected.contains("<a href=\"/one\">1</a>"), "{expected}");
            assert!(expected.contains("<kbd>[</kbd>"), "{expected}");
            assert_eq!(to_html(&doc(code)), Ok(expected), "{before}{code}{after}");
        }
    }
}

#[test]
fn labels_in_definitions_and_explicit_code_stay_distinct() {
    for body in [
        "<code>[h]</code> [<u>文</u>] [h] [<code>*</code>]",
        "<code>![h][]</code> [<code>*</code>] [<u>文</u>]",
        "<code>[h]</code> [x][<u>文</u>] ![<code>*</code>][]",
    ] {
        let defs = "[h]: /h\n[<u>文</u>]: /text\n[<code>*</code>]: /star\n[<code>x</code>]: z:z";
        let control = body.replacen("[h]", "&#91;h]", 1);
        let expected = to_html(&format!("{control}\n\n{defs}")).unwrap();
        assert!(expected.contains("/text"), "{expected}");
        assert!(expected.contains("/star"), "{expected}");
        assert_eq!(
            to_html(&format!("{body}\n\n{defs}")),
            Ok(expected),
            "{body}"
        );
    }
}
