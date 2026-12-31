use blunt_convert::{Error, to_html};

const TEXT: &str = "[a<u>]</u>]";
const KEY: &str = "[a<u>&#93;</u>]";

#[test]
fn nested_aliases_are_released_even_after_a_destination_error() {
    for (layers, error) in [(10, Error::Destination), (11, Error::AmbiguousInline)] {
        let alias = format!("{}a<u>]</u>{}", "[".repeat(layers), "]".repeat(layers));
        let mut defs = String::new();
        for layer in 0..layers {
            let open = "&#91;".repeat(layer);
            let close = "&#93;".repeat(layer);
            defs.push_str(&format!("[{open}a<u>&#93;</u>{close}]: /fake\n"));
        }
        let expected = Err(error);
        for body in [
            format!("{alias} [x](bad:x)"),
            format!("[x](bad:x)\n\n{alias}"),
        ] {
            assert_eq!(to_html(&format!("{body}\n\n{defs}")), expected, "{body}");
        }
    }
}

#[test]
fn visible_references_share_the_budget_across_blocks_and_replays() {
    for (len, error) in [(49_997, Error::Destination), (49_998, Error::Expansion)] {
        let title = "t".repeat(len);
        let direct = format!("[h]\n\n[h] <u> [x](z:z)\n\n[h]: /h \"{title}\"");
        let replay = format!("[h]\n\n<code>[h]</code> [h] [z]\n\n[h]: /h \"{title}\"\n[z]: z:z");
        let expected = Err(error);
        assert_eq!(to_html(&direct), expected, "first pass {len}");
        assert_eq!(to_html(&replay), expected, "replay {len}");
    }
}

#[test]
fn repairing_strikethrough_keeps_original_reference_names_and_hidden_links() {
    let label = "~<code>~~+~~</code>~";
    let alias = "~<code>xx+xx</code>~";
    let link = format!("[{label}]\n\n[{label}]: /doc\n[{alias}]: z:z");
    let html = "<p><a href=\"/doc\"><del><code>~~+~~</code></del></a></p>\n";
    assert_eq!(to_html(&link), Ok(html.into()));

    let source = format!("{label} ~<code>~~+~~[h]</code>~ [z]\n\n[h]: z:z\n[z]: /ok");
    let html = "<p><del><code>~~+~~</code></del> <del><code>~~+~~[h]</code></del> <a href=\"/ok\">z</a></p>\n";
    assert_eq!(to_html(&source), Ok(html.into()));
}

#[test]
fn an_invalid_link_in_alt_text_precedes_a_later_budget_error() {
    let title = "t".repeat(49_998);
    let md = format!("![a [x](z:z)](/pic)\n\nx <u>y</u> [h] [h]\n\n[h]: /h \"{title}\"");
    assert_eq!(to_html(&md), Err(Error::Destination));
}

#[test]
fn only_bracket_edits_seen_before_expansion_can_trigger_replay() {
    let target = "u".repeat(49_999);
    let links = "[a][x] ![[a][x]][z]";
    for (body, error) in [
        (
            format!("```\n<\n```\n\n]\\[\n\n{links}"),
            Error::Destination,
        ),
        (format!("{links}\n\nx <br> ]\\["), Error::Expansion),
    ] {
        let mut md = format!("{body}\n\n[x]: /{target}\n[z]: z:z\n\n");
        md.push_str(&"p".repeat(100_000 - md.len()));
        assert_eq!(to_html(&md), Err(error), "{body}");
    }
}

#[test]
fn only_authored_definitions_can_hide_text_or_bind_a_name() {
    let source = format!(
        "{KEY}: /first\n{KEY}: /second\n{TEXT}: /visible\n\n&#32;{TEXT}: /space\n\n[x]{KEY}"
    );
    let html = format!(
        "<p>{TEXT}: /visible</p>\n<p> {TEXT}: /space</p>\n<p><a href=\"/first\">x</a></p>\n"
    );
    assert_eq!(to_html(&source), Ok(html));
}

#[test]
fn a_rewritten_bracket_preserves_the_original_block() {
    for source in [
        "[a<u>]</u>]: /x\n[b]: /text\n[b]",
        "> - [a<u>]</u>]: /x\n> - b",
        "> [a\n> <u>]</u>]: /x",
        "[a<u>]</u>`]: /x`",
        "[a<u>]</u>|b]: /x\n---|---",
        "[d]: /<code>\\()]</code>",
    ] {
        let control = source.replacen('[', "\\[", 1);
        let expected = to_html(&control).unwrap();
        assert!(expected.contains("]: /"), "{expected}");
        assert_eq!(to_html(source), Ok(expected), "{source}");
    }
}

#[test]
fn a_later_colon_does_not_disable_the_first_link() {
    let source = format!("{TEXT}[z] `]: /text`\n\n[z]: /ok");
    let html = "<p><a href=\"/ok\">a<u>]</u></a> <code>]: /text</code></p>\n";
    assert_eq!(to_html(&source).unwrap(), html);
}

#[test]
fn code_cannot_turn_a_continuation_into_a_title() {
    for (open, entity, close) in [
        ("\"", "&#34;", '"'),
        ("'", "&#39;", '\''),
        ("(", "&#40;", ')'),
    ] {
        let doc = |marker: &str| {
            format!("[d]: /url\n{marker}<code>[h]\\{close}\n</code> tail\n\n[h]: /x\n\n[d]")
        };
        let expected = to_html(&doc(entity)).unwrap();
        assert!(expected.contains("<code>[h]") && expected.contains("href=\"/url\""));
        assert_eq!(to_html(&doc(open)), Ok(expected), "{open}");
    }
}

#[test]
fn releasing_a_closing_tag_recomputes_the_later_code_span() {
    let source = "前 <code>[h]</code> <u>[1][</u>] <kbd>[</kbd> `<u>`</u>`\n\n\
                  [1]: /one\n[</u>]: /cross\n[h]: /hidden";
    let html = "<p>前 <code>[h]</code> <u><a href=\"/one\">1</a>[</u>] \
                <kbd>[</kbd> <code>&lt;u&gt;`&lt;/u&gt;</code></p>\n";
    assert_eq!(to_html(source).unwrap(), html);
}

#[test]
fn a_later_bracket_cannot_hide_an_invalid_destination() {
    let body = r"`a<u>`</u>[x](bad:`)]\[<code>[h]</code>`<u>`</u>`b` <kbd>[</kbd>";
    assert_eq!(
        to_html(&format!("{body}\n\n[h]: /hidden")),
        Err(Error::Destination)
    );
}

#[test]
fn only_the_original_input_length_sets_the_expansion_limit() {
    let title = "t".repeat(49_998);
    let source = format!("{TEXT}: /kept\n\n[x] [x] [bad]\n\n[x]: /x \"{title}\"\n[bad]: bad:x\n\n");
    let input = format!("{source}{}", "a".repeat(100_000 - source.len()));
    assert_eq!(to_html(&input), Err(Error::Expansion));
    assert_eq!(to_html(&format!("{input}a")), Err(Error::Destination));
}

#[test]
fn hidden_references_leave_the_first_visible_error_intact() {
    let title = "t".repeat(49_998);
    let code = "<code>[h] [h]</code>";
    let count = 12;
    let hidden = format!("{code}\n\n").repeat(count);
    let doc = |body: &str| {
        format!("{TEXT}\n\n{body}\n\n{KEY}: /alias\n[h]: /h \"{title}\"\n[z]: /z\n[bad]: bad:x")
    };
    let paragraphs = format!("<p>{code}</p>\n").repeat(count);
    let html = format!("<p>{TEXT}</p>\n{paragraphs}<p><a href=\"/z\">z</a></p>\n");
    assert_eq!(to_html(&doc(&format!("{hidden}[z]"))), Ok(html));
    for (tail, error) in [
        ("[bad] [h] [h]", Error::Destination),
        ("[h] [h] [bad]", Error::Expansion),
    ] {
        assert_eq!(
            to_html(&doc(&format!("{hidden}{tail}"))),
            Err(error),
            "{tail}"
        );
    }
    let cells = "| <code>[h] [h] | </code> [bad] |\n|---|---|";
    assert_eq!(to_html(&doc(cells)), Err(Error::Expansion));
}

#[test]
fn late_references_keep_their_original_name_and_destination() {
    let title = "t".repeat(49_998);
    let key = "`<u>`</u>`";
    let wide = "``<u>`</u>``";
    let name = format!("Straße  {key}");
    let display = format!("Straße  {wide}");
    let links = format!("[{name}] ![{name}][] [shown][{name}]");
    let control = format!("[{display}](/right) ![{display}](/right) [shown](/right)");
    for table in [false, true] {
        let layout = |fake: &str, tail: &str| {
            if table {
                format!("| {fake} {fake} | {tail} |\n|---|---|")
            } else {
                format!("{fake} {fake} {tail}")
            }
        };
        let safe = layout("[b<u>&#93;</u>", &control);
        let expected = to_html(&format!("\\[a<u>](x:x)</u>\n\n[{wide}](/head)\n\n{safe}")).unwrap();
        assert_eq!(expected.matches("/right").count(), 3);
        for alias in ["", "\n[STRASSE `<u>^</u>`]: /other"] {
            let doc = |tail: &str, url: &str| {
                let body = layout("[b<u>]</u>", tail);
                format!(
                    "[a<u>](x:x)</u>\n\n[{key}]\n\n{body}\n\n\
                     [{key}]: /head\n[b<u>]: /b \"{title}\"\n[STRASSE\n  {key}]: {url}{alias}"
                )
            };
            let actual = to_html(&doc(&links, "/right"));
            assert_eq!(
                actual.as_ref(),
                Ok(&expected),
                "table={table} alias={alias:?}"
            );
            let bad = doc(&format!("[{name}]"), "bad:x");
            assert_eq!(
                to_html(&bad),
                Err(Error::Destination),
                "table={table} alias={alias:?}"
            );
        }
    }
}

const INLINE_KEY: &str = "`<u>`</u>`<sup>";
const ALTERNATE: &str = "`<u>^</u>`<sup>";

fn callback_order(target: &str) {
    let title = "t".repeat(49_998);
    let source = |close: &str, alias: bool, split: bool| {
        let prefix = format!("[a<u>{close}(x:x)</u>");
        let temporary = format!("[{INLINE_KEY}{close}</sup>");
        let extra = if alias {
            format!("\n[{ALTERNATE}]: <>")
        } else {
            String::new()
        };
        let gap = if split { "\n\n" } else { " " };
        format!(
            "{prefix}\n\n{temporary} {temporary}{gap}[tail][<u>]</u>\n\n\
             [{INLINE_KEY}]: /b \"{title}\"\n[<u>]: {target}{extra}"
        )
    };
    for split in [false, true] {
        let expected = to_html(&source("&#93;", false, split));
        if target == "z:z" {
            assert_eq!(expected, Err(Error::Destination));
        } else {
            let html = expected.as_ref().unwrap();
            assert!(html.contains("<a href=\"/real\">tail</a>"), "{html}");
        }
        for alias in [true, false] {
            assert_eq!(
                to_html(&source("]", alias, split)),
                expected,
                "split={split}, alias={alias}"
            );
        }
    }
}

#[test]
fn early_callbacks_preserve_visible_links_and_errors() {
    callback_order("/real");
    callback_order("z:z");
}

#[test]
fn a_placeholder_callback_restores_missing_links_and_images_at_start() {
    let key = "`<u>`</u>`";
    let wide = "``<u>`</u>``";
    let long = "t".repeat(49_998);
    let defs = format!("[{key}]: /ok\n[`<u>^</u>`]: /a \"{long}\"");
    for marker in ["", "!"] {
        for suffix in ["", "[]"] {
            for space in ["", "  "] {
                let body = format!("[{key}] [{key}] {marker}[z{space}{key}]{suffix}");
                let control = format!(
                    "[{wide}](/ok) [{wide}](/ok) {marker}[z{space}{wide}](/real \"A &amp; B\")"
                );
                let expected = to_html(&control).unwrap();
                assert!(expected.contains("/real") && expected.contains("A &amp; B"));
                let normalized = if space.is_empty() { "" } else { " " };
                let source = |url: &str| {
                    format!("{body}\n\n{defs}\n[z{normalized}{key}]: {url} \"A &amp; B\"")
                };
                assert_eq!(to_html(&source("/real")), Ok(expected), "{body}");
                assert_eq!(to_html(&source("z:z")), Err(Error::Destination), "{body}");
            }
        }
    }
}
