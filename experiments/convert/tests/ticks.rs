use blunt_convert::{Error, to_html};

#[test]
fn retry_restores_ticks_in_link_and_image_destinations() {
    for (label, expected) in [
        ("[x]", r#"<a href="/%60">x</a>"#),
        ("![x]", r#"<img src="/%60" alt="x" />"#),
    ] {
        assert_eq!(
            to_html(&format!("<u>`</u>{label}(/`)")).unwrap(),
            format!("<p><u>`</u>{expected}</p>\n")
        );
        assert_eq!(
            to_html(&format!("<u>`</u>{label}(z:z`)")),
            Err(Error::Destination)
        );
    }
}

#[test]
fn parent_code_skips_ticks_in_complete_children() {
    for width in [1, 2, 3, 7, 15, 32] {
        let ticks = "`".repeat(width);
        let other = "`".repeat(width + 1);
        for body in [
            "<u>!</u>",
            " ^^<kbd>^!^</kbd> ^",
            " <u>!</u> ",
            "a<mark><u>!</u></mark>b",
            "<u>a\\|b!^</u>",
            "<u>!</u><sup>!</sup>",
            "a<u>!\\\\</u>b",
        ] {
            let body = body.replace('!', &ticks);
            for shell in [
                "a@z",
                "**@**",
                "<u>@</u>",
                "[x @](/x)",
                "![x @](/x)",
                "|h|i|\n|-|-|\n|@|b|",
                "- a@z",
                "a@z `x`",
                "a@z <code>`</code> and <code>`</code>",
            ] {
                let input = shell.replace('@', &format!("{ticks}{body}{ticks}"));
                let expected = shell.replace('@', &format!("{other}{body}{other}"));
                assert_eq!(
                    to_html(&input),
                    to_html(&expected),
                    "{input:?} => {expected:?}"
                );
            }
        }
        for (prefix, continuation) in [("> a", "> "), ("- a", "  "), ("a", "")] {
            let body = format!(" a <u>\r\n{continuation} ^{ticks}^ \n{continuation}</u>b ");
            let input = format!("{prefix}{ticks}{body}{ticks}z");
            let expected = format!("{prefix}{other}{body}{other}z");
            assert_eq!(to_html(&input), to_html(&expected), "{input:?}");
        }
    }
}

#[test]
fn automatic_links_restore_the_address_and_label_on_retry() {
    for (label, href) in [
        ("https://a`", "https://a%60"),
        ("https://a^甲`乙^", "https://a^%E7%94%B2%60%E4%B9%99^"),
        ("a^`@b.c", "mailto:a^%60@b.c"),
        ("`a@b.c", "mailto:%60a@b.c"),
        ("mailto:a`@b.c", "mailto:a%60@b.c"),
    ] {
        let link = format!("<a href=\"{href}\">{label}</a>");
        for (input, prefix) in [
            ("x `<u>`", "x <code>&lt;u&gt;</code>"),
            ("x <u>`</u>", "x <u>`</u>"),
        ] {
            let md = format!("{input} <{label}>");
            assert_eq!(
                to_html(&md),
                Ok(format!("<p>{prefix} {link}</p>\n")),
                "{md}"
            );
        }
    }
}

#[test]
fn retry_keeps_automatic_and_reference_targets_distinct() {
    let md = "x `<u>` <https://a^`> [b][k]\r\n\r\n[k]: /dest^";
    assert_eq!(
        to_html(md).unwrap(),
        concat!(
            "<p>x <code>&lt;u&gt;</code> ",
            "<a href=\"https://a^%60\">https://a^`</a> ",
            "<a href=\"/dest^\">b</a></p>\n"
        )
    );
    assert_eq!(to_html("x `<u>` ![<zz:a`>](/ok)"), Err(Error::Destination));
}

#[test]
fn identical_code_events_can_hide_different_raw_tags() {
    use pulldown_cmark::{Options, Parser};

    fn check(failing: &str, safe: &str, html: &str) {
        let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
        let left = Parser::new_ext(failing, options).into_offset_iter();
        let right = Parser::new_ext(safe, options).into_offset_iter();
        assert_eq!(failing.len(), safe.len());
        assert_eq!(left.collect::<Vec<_>>(), right.collect::<Vec<_>>());
        assert_eq!(to_html(safe).unwrap(), html);
        assert_eq!(to_html(failing), Err(Error::Destination));
    }

    let a = "> x <u>`</u\n>k\n[x](z:z`)";
    let b = "> x <u>`</u\nk\n>[x](z:z`)";
    let html = "<blockquote>\n<p>x &lt;u&gt;<code>&lt;/u k [x](z:z</code>)</p>\n</blockquote>\n";
    check(a, b, html);
    check(
        &format!("{b}\n\n{a}"),
        &format!("{b}\n\n{b}"),
        &html.repeat(2),
    );
    check(
        "> x `<u\n>k\nz` <https://a`> `[x](z:z)`",
        "> x `<u\nk\n>z` <https://a`> `[x](z:z)`",
        concat!(
            "<blockquote>\n<p>x <code>&lt;u k z</code> ",
            "<a href=\"https://a%60\">https://a`</a> ",
            "<code>[x](z:z)</code></p>\n</blockquote>\n"
        ),
    );
}
