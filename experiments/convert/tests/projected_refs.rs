use blunt_convert::{Error, to_html};

const KEY: &str = "`<u>`</u>`";
const MASKED: &str = "`<u>^</u>`";
const WIDE: &str = "``<u>`</u>``";

fn equivalent(source: &str, control: &str) {
    let expected = to_html(control).unwrap();
    assert_eq!(to_html(source).unwrap(), expected, "{source:?}");
}

#[test]
fn normalizing_a_line_break_preserves_the_parser_reference_budget() {
    let title = "t".repeat(49_998);
    for (name, spaces, suffix) in [("br", " ", ">"), ("BR", "\t", "/>")] {
        let padding = spaces.repeat(50_000);
        let prefix = format!("<{name}{padding}{suffix}\n\n");
        let control = format!("<{name}{suffix}\n{padding}\n");
        assert_eq!(prefix.len(), control.len());
        let body = format!("[a] [a] [z]\n\n[a]: /a \"{title}\"\n[z]: ");
        let expected = to_html(&format!("{control}{body}/z")).unwrap();
        assert!(expected.ends_with("<a href=\"/z\">z</a></p>\n"));
        assert_eq!(to_html(&format!("{prefix}{body}/z")), Ok(expected));
        assert_eq!(
            to_html(&format!("{prefix}{body}z:z")),
            Err(Error::Destination)
        );
    }
}

#[test]
fn references_use_the_original_key_and_title() {
    let code = "<code>&lt;u&gt;`&lt;/u&gt;</code>";
    for (prefix, key) in [("Straße", "STRASSE"), ("Σ", "ς"), ("a  中", "A 中")] {
        let real = format!("[{key}{KEY}]: /real \"T ^` &\"");
        let fake = format!("[{key}{MASKED}]: /wrong");
        let label = format!("[{prefix}{KEY}]");
        for (source, body) in [
            (
                label.clone(),
                format!(r#"<a href="/real" title="T ^` &amp;">{prefix}{code}</a>"#),
            ),
            (
                format!("!{label}[]"),
                format!(
                    r#"<img src="/real" alt="{prefix}&lt;u&gt;`&lt;/u&gt;" title="T ^` &amp;" />"#
                ),
            ),
            (
                format!("[Z]{label}"),
                r#"<a href="/real" title="T ^` &amp;">Z</a>"#.to_owned(),
            ),
        ] {
            for input in [
                format!("{source}\n\n{real}"),
                format!("{fake}\n{real}\n\n{source}"),
                format!("{source}\n\n{real}\n{fake}"),
            ] {
                assert_eq!(
                    to_html(&input).unwrap(),
                    format!("<p>{body}</p>\n"),
                    "{input}"
                );
            }
        }
    }
    let source = format!("[{KEY}]\n\n[{MASKED}]: /wrong\n[{KEY}]: z:z");
    assert_eq!(to_html(&source), Err(Error::Destination));
}

#[test]
fn both_spellings_remain_independently_addressable() {
    equivalent(
        &format!("[{KEY}] ![{MASKED}][]\n\n[{KEY}]: /real\n[{MASKED}]: /second"),
        &format!("[{WIDE}](/real) ![{MASKED}](/second)"),
    );
}

#[test]
fn synthetic_keys_cannot_capture_links_or_images() {
    for (raw, projected, safe) in [
        (KEY, MASKED, WIDE),
        ("<code>*</code>*", "<code>x</code>*", "<code>&#42;</code>*"),
        (
            "<u>`</u><u>`</u>",
            "<u>&#96;</u><u>&#96;</u>",
            r"<u>\`</u><u>\`</u>",
        ),
    ] {
        for pattern in ["[@]", "![@]", "[@][]", "![@][]", "[Z][@]", "![Z][@]"] {
            let input = pattern.replace('@', raw);
            let control = pattern.replace('@', safe);
            equivalent(&format!("{input}\n\n[{projected}]: /wrong"), &control);
        }
    }
}

#[test]
fn enclosing_links_survive_reference_recovery() {
    for pattern in [
        "[前[@]后][o]",
        "[前![@][]后](/outer)",
        "![前[@][]后][o]",
        "<sup><u>[@]</u></sup>",
        "<code>*</code>* [@]",
        "> - ![@][]",
        "# [@]",
        "| [@] |\n|---|",
    ] {
        let input = pattern.replace('@', KEY);
        let control = pattern.replace('@', WIDE);
        let fake = format!("[{MASKED}]: z:z\n[o]: /outer");
        equivalent(
            &format!("{fake}\n\n{input}"),
            &format!("[o]: /outer\n\n{control}"),
        );
        equivalent(
            &format!("{fake}\n[{KEY}]: /real\n\n{input}"),
            &format!("[o]: /outer\n[{WIDE}]: /real\n\n{control}"),
        );
    }
}

#[test]
fn escaped_or_split_labels_stay_literal() {
    for (body, key) in [
        (r"\[@]", "@"),
        (r"![@\]", "@"),
        ("<u>[@</u>]", "@</u>"),
        ("> [A\n> > @]", "A @"),
        ("- [A\n- @]", "A @"),
        ("> [A\n> @]", "A > @"),
    ] {
        let input = body.replace('@', KEY);
        let definition = key.replace('@', KEY);
        equivalent(&format!("{input}\n\n[{definition}]: /wrong"), &input);
    }
}

#[test]
fn reference_expansion_never_silently_discards_trailing_links() {
    let long = "t".repeat(49_998);
    let input = |real: &str, alias: &str| {
        format!(
            "[{KEY}] ![{KEY}][] [z]\n\n[{KEY}]: /a \"{real}\"\n[{MASKED}]: /b \"{alias}\"\n[z]: /z"
        )
    };
    assert_eq!(to_html(&input(&long, "s")), Err(Error::Expansion));
    equivalent(
        &input("s", &long),
        &format!(r#"[{WIDE}](/a "s") ![{WIDE}](/a "s") [z](/z)"#),
    );
    equivalent(
        &format!("[{KEY}] ![{KEY}][] [z]\n\n[{MASKED}]: /b \"{long}\"\n[z]: /z"),
        &format!("[{WIDE}] ![{WIDE}][] [z](/z)"),
    );
}

#[test]
fn successive_collisions_keep_literal_aliases_and_unrelated_definitions() {
    let long = "t".repeat(40_000);
    let source = format!(
        "{}{}[a{MASKED}] [z] [last][odd\\ ]\n\n\
         [a{KEY}]: /a\n[b{KEY}]: /b\n\
         [a{MASKED}]: /alias \"{long}\"\n[b{MASKED}]: /unused \"{long}\"\n\
         [z]: /z\n[odd\\ ]: /slash",
        format!("[a{KEY}] ").repeat(3),
        format!("![b{KEY}][] ").repeat(3),
    );
    let control = format!(
        "{}{}[a{MASKED}](/alias \"{long}\") [z](/z) [last](/slash)",
        format!("[a{WIDE}](/a) ").repeat(3),
        format!("![b{WIDE}](/b) ").repeat(3),
    );
    equivalent(&source, &control);
}

#[test]
fn references_cannot_hide_an_enclosing_end_tag_during_recovery() {
    let long = "t".repeat(49_998);
    let links = format!("[{KEY}] ![{KEY}][]");
    let safe = format!("[{WIDE}](/a) ![{WIDE}](/a)");
    for image in ["", "!"] {
        let nested = format!("<u>{image}[1][</u>]");
        let control = format!("<u>{image}[1](/one)[</u>]");
        for (body, expected) in [
            (format!("{links} {nested}"), format!("{safe} {control}")),
            (format!("{nested} {links}"), format!("{control} {safe}")),
        ] {
            for title in ["t", &long] {
                let input = format!(
                    "{body}\n\n[{KEY}]: /a\n[{MASKED}]: /b \"{title}\"\n[1]: /one\n[</u>]: z:z"
                );
                equivalent(&input, &expected);
            }
        }
    }
}

fn alias_test(prefix: &str, source: &str, key: &str, url: &str) {
    let body = format!("{prefix}{}[z]\n\n[h]: /h\n[z]: {url}", source.repeat(5));
    let expected = to_html(&body);
    if url == "z:z" {
        assert_eq!(expected, Err(Error::Destination));
    } else {
        assert!(expected.as_ref().unwrap().contains("<a href=\"/z\">z</a>"));
    }
    for target in ["/wrong", "z:bad!"] {
        for len in [0, 49_994] {
            let title = "t".repeat(len);
            let input = format!("{body}\n[{key}]: {target} \"{title}\"");
            assert_eq!(to_html(&input), expected, "{body:?}, {target}, {len}");
        }
    }
}

#[test]
fn rewritten_keys_cannot_exhaust_real_references() {
    for prefix in ["", "<code>[h]</code> ", "<code>![h][]</code> "] {
        for url in ["/z", "z:z"] {
            alias_test(prefix, "[a<u>]</u>] ", "a<u>&#93;</u>", url);
            alias_test(prefix, "![a<u>]</u>][] ", "a<u>&#93;</u>", url);
        }
    }
}

#[test]
fn projected_keys_do_not_capture_surviving_originals() {
    let key = "`<u>`</u>`";
    let alias = "`<u>^</u>`";
    let wide = "``<u>`</u>``";
    let title = "t".repeat(49_998);
    for code in ["<code>[h]</code>", "<code>![h][]</code>"] {
        let defs = format!("[h]: /h\n[{alias}]: /a \"{title}\"\n[{key}]: /ok");
        let body = format!("{code} [{key}] ![{key}][] [{alias}] [z]");
        let control =
            format!("{code} [{wide}](/ok) ![{wide}](/ok) [{alias}](/a \"{title}\") [z](/z)");
        let expected = to_html(&control).unwrap();
        assert_eq!(
            to_html(&format!("{body}\n\n{defs}\n[z]: /z")),
            Ok(expected),
            "{body}"
        );
        assert_eq!(
            to_html(&format!("{body}\n\n{defs}\n[z]: z:z")),
            Err(Error::Destination),
            "{body}"
        );
    }
}

#[test]
fn remasking_after_bracket_changes_restores_hidden_references() {
    let title = "t".repeat(49_998);
    let defs = format!("[a]: /a \"{title}\"\n[z]: /z");
    for code in ["<code>[a] [a]</code>", "<code>![a][] [x][a]</code>"] {
        for tail in ["<kbd>[</kbd>", "<u>[1][</u>]\n\n[1]: /one\n[</u>]: /wrong"] {
            let body = format!("{code} [z] {tail}\n\n{defs}");
            let control = code.replace("[a]", "&#91;a]");
            let expected = to_html(&format!("{control} [z] {tail}\n\n{defs}")).unwrap();
            assert!(expected.contains("<a href=\"/z\">z</a>"));
            assert_eq!(to_html(&body), Ok(expected), "{code}, {tail}");
        }
    }
}
