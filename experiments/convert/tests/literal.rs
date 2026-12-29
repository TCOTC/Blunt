use blunt_convert::{Error, to_html};

fn equivalent(source: &str, control: &str) {
    assert_eq!(
        to_html(source).unwrap(),
        to_html(control).unwrap(),
        "{source:?}"
    );
}

#[test]
fn standalone_breaks_stay_inside_headings() {
    assert_eq!(
        to_html("- <br>\n  -\n- 末").unwrap(),
        "<ul>\n<li>\n<h2><br />\n</h2>\n</li>\n<li>末</li>\n</ul>\n"
    );
    assert_eq!(to_html("# <br>").unwrap(), "<h1><br />\n</h1>\n");
}

#[test]
fn tight_list_code_stays_in_its_inline_block() {
    for tail in [
        "~~~\n  </code>\n  ~~~",
        "- [x](/a)</code>",
        "# </code>",
        "***\n  *a*</code>",
        "# h\n  <code>*x*</code>",
    ] {
        equivalent(
            &format!("- <code>*x*\n  {tail}"),
            &format!("- &lt;code&gt;*x*\n  {tail}"),
        );
    }
    for head in ["# h", "```\n  a\n  ```"] {
        equivalent(
            &format!("- {head}\n  <code>[x](z:z)</code>"),
            &format!("- {head}\n  <code>&#91;x&#93;(z:z)</code>"),
        );
    }
    for marker in ["- ", "  - ", "  # "] {
        equivalent(
            &format!("- <code>*x*\n{marker}</code> **后** <code>*y*</code>"),
            &format!("- &lt;code&gt;*x*\n{marker}&lt;/code&gt; **后** <code>*y*</code>"),
        );
    }
}

#[test]
fn tight_list_code_keeps_lazy_and_explicit_quote_continuations() {
    let input = "> - <code>a\r\n*词*\n>   [x](z:z)\r>   </code> **后**";
    assert_eq!(
        to_html(input).unwrap(),
        "<blockquote>\n<ul>\n<li><code>a\n*词*\n[x](z:z)\n</code> <strong>后</strong></li>\n</ul>\n</blockquote>\n"
    );
}

#[test]
fn tight_list_code_cannot_hide_invalid_links_in_later_blocks() {
    for (start, tail) in [
        ("- ", "  > [x](z:z)</code>"),
        ("- ", "  |[x](z:z)</code>|\n  |---|"),
        ("- ", "  ===\n  [x](z:z)</code>"),
        ("- ", "\n  [x](z:z)</code>"),
        ("> - ", ">   > [x](z:z)</code>"),
        ("- > - # h\n  >   ", "> [x](z:z)</code>"),
    ] {
        let input = format!("{start}<code>a\n{tail}");
        assert_eq!(to_html(&input), Err(Error::Destination), "{input:?}");
    }
}

#[test]
fn tight_list_code_preserves_styles_and_later_code() {
    equivalent(
        "- <code>a\n  b</code><code>c\n  d</code>",
        "- <code>a&#10;b</code><code>c&#10;d</code>",
    );
    let styles = " *x*".repeat(128);
    let rendered = " <em>x</em>".repeat(128);
    assert_eq!(
        to_html(&format!("- <code>*a*</code>{styles} <code>[y](z:z)</code>")).unwrap(),
        format!("<ul>\n<li><code>*a*</code>{rendered} <code>[y](z:z)</code></li>\n</ul>\n")
    );
    assert_eq!(
        to_html("- <code>`甲\n  乙</code>` **后** <code>[y](z:z)</code>").unwrap(),
        "<ul>\n<li><code>`甲\n乙</code>` <strong>后</strong> <code>[y](z:z)</code></li>\n</ul>\n"
    );
}

#[test]
fn unmatched_code_leaves_the_next_item_or_cell_intact() {
    for (start, boundary, end) in [
        ("- ", "\n- ", ""),
        ("- ", "\n  - ", ""),
        ("|", "|", "|\n|---|---|"),
    ] {
        equivalent(
            &format!("{start}<code>*x*{boundary}<code>[y](z:z)</code>{end}"),
            &format!("{start}&lt;code&gt;*x*{boundary}`[y](z:z)`{end}"),
        );
    }
}

#[test]
fn retry_preserves_adjacent_syntax() {
    for suffix in [
        "`<code>*</code>`",
        "<!--`<code>*</code>-->",
        r#"[x](a "`<code>\"</code>")"#,
        r"[x](/`<code>\)</code>)",
        "![<code>`*x*</code>](/z)",
        "<code>`[x](z:z)</code>",
    ] {
        equivalent(
            &format!("<code>`</code>{suffix}"),
            &format!("<code>&#96;</code>{suffix}"),
        );
    }
    equivalent(
        "<kbd>`</kbd><code>`*x*</code>",
        "<kbd>\\`</kbd><code>`*x*</code>",
    );
}

#[test]
fn reference_keys_use_the_original_spelling() {
    for (label, html) in [
        ("[<code>*</code>]", "<a href=\"/a\"><code>*</code></a>"),
        ("![<code>*</code>][]", "<img src=\"/a\" alt=\"*\" />"),
    ] {
        let definitions = "[<code>*</code>]: /a\n[<code>&#42;</code>]: z:z";
        for source in [
            format!("{label}\n\n{definitions}"),
            format!("{definitions}\n\n{label}"),
        ] {
            assert_eq!(to_html(&source).unwrap(), format!("<p>{html}</p>\n"));
        }
    }
}

#[test]
fn code_preserves_spaces_and_decodes_table_escapes() {
    equivalent(
        "|<code>\\|</code>|\n|-|\n|<code>a\\|b</code>|",
        "|<code>&#124;</code>|\n|-|\n|<code>a&#124;b</code>|",
    );
    assert_eq!(
        to_html("<code>x  \r\ny</code>").unwrap(),
        "<p><code>x  \ny</code></p>\n"
    );
    equivalent("<code>*x*</code\n    >", "&lt;code&gt;*x*</code\n    >");
}

#[test]
fn multiline_code_consumes_only_container_prefixes() {
    for (start, continuation, remaining) in [
        ("", "  ", "  "),
        ("> ", "> ", ""),
        ("> ", "   >   ", "  "),
        ("> ", "", ""),
        ("> ", ">\t", "  "),
        ("> > ", ">>  ", " "),
        ("- ", "  ", ""),
        ("- ", "\t", "  "),
        ("- ", " ", " "),
        ("  3. ", "      ", " "),
        ("10)   ", "      ", ""),
        ("- > ", "  > ", ""),
        ("> - ", ">   ", ""),
        ("> - ", "> ", ""),
        ("- - ", "    ", ""),
        ("- - ", "   ", " "),
        ("- - ", "\t", ""),
        ("- > - ", "  >  ", " "),
        ("- > - ", "  >\t", ""),
        ("> - > ", ">   >    ", "   "),
        ("> - > ", ">   ", ""),
        ("> - > ", " ", " "),
        ("> ", "\t> ", " "),
        ("> ", "    > ", "    > "),
        ("> ", "> \t", "\t"),
        ("> ", ">\t\t", "  \t"),
        ("-\t", "     ", " "),
        ("1.\t", "     ", " "),
        (">\t3. ", ">       ", " "),
        ("-\n\t- ", "       ", " "),
        ("-\n\t 3) ", "         ", " "),
        ("-   \n  ", "   ", " "),
        ("-   \x0b\n  ", "   ", " "),
        ("-   \x0c \t\n  ", "   ", " "),
    ] {
        for newline in ["\n", "\r\n", "\r"] {
            for (first, last) in [
                ("a  ", r"\*b"),
                ("&amp;", "&#96;"),
                ("`a", "b`"),
                ("甲", "乙"),
                ("[x", "](/x)"),
            ] {
                let input = format!("{start}<code>{first}{newline}{continuation}{last}</code>");
                let expected = format!("{start}<code>{first}&#10;{remaining}{last}</code>");
                equivalent(&input, &expected);
            }
        }
    }
    equivalent(
        "> <code>a\r\n> b\n> c\r> d</code>",
        "> <code>a&#10;b&#10;c&#10;d</code>",
    );
}

#[test]
fn multiline_code_keeps_enclosing_labels_and_adjacent_syntax() {
    for (body, tail, control) in [
        ("a\n>   ](", "](/u)", "a&#10;&#93;("),
        ("a\n>   ]", "][x]\n\n[x]: /u", "a&#10;&#93;"),
        ("a\n>   [x](z:z)", "](/u)", "a&#10;&#91;x&#93;(z:z)"),
    ] {
        for opener in ["[", "!["] {
            equivalent(
                &format!("> - {opener}<code>{body}</code>{tail}"),
                &format!("> - {opener}<code>{control}</code>{tail}"),
            );
        }
    }
    equivalent(
        "> - <code>`a\n>    b</code>`**x**",
        "> - <code>&#96;a&#10; b</code>`**x**",
    );
    equivalent(
        "> - <code>[a](z:z\n>     \"</code>\")",
        "> - <code>&#91;a&#93;(z:z&#10;  \"</code>\")",
    );
}

#[test]
fn masked_code_cannot_match_a_different_reference_key() {
    for (opener, tail) in [("[", "]"), ("![", "][]")] {
        let input = format!("{opener}<code>a]</code>{tail}");
        equivalent(&format!("{input}\n\n[<code>ax</code>]: z:z"), &input);
    }
}
