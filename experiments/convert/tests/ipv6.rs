use blunt_convert::{Error, Fragment, to_html, to_markdown};

#[track_caller]
fn paragraph(md: &str, body: &str) {
    let expected = format!("<p>{body}</p>\n");
    assert_eq!(to_html(md).unwrap(), expected);
    let imported = to_markdown(&expected).unwrap();
    assert_eq!(
        Fragment::parse(&expected).unwrap().to_markdown().unwrap(),
        imported
    );
    assert_eq!(to_html(&imported).unwrap(), expected);
    assert_eq!(to_markdown(&to_html(&imported).unwrap()).unwrap(), imported);
}

#[track_caller]
fn destinations(raw: &str, escaped: &str) {
    let html =
        |url: &str| format!("<p><a href=\"{url}\">x</a> <img src=\"{url}\" alt=\"y\" /></p>\n");
    let inline = |url: &str| format!("[x]({url}) ![y]({url})\n");
    let expected = html(escaped);
    let markdown = inline(&format!("<{escaped}>"));
    assert_eq!(to_markdown(&html(raw)).unwrap(), markdown);
    for input in [inline(raw), inline(&format!("<{raw}>")), markdown] {
        assert_eq!(to_html(&input).unwrap(), expected, "{input:?}");
    }
}

#[test]
fn only_ipv6_host_brackets_are_literal() {
    assert_eq!(
        to_html("<https://[::1]/[x]>").unwrap(),
        "<p><a href=\"https://[::1]/%5Bx%5D\">https://[::1]/[x]</a></p>\n"
    );
    for url in [
        "http://[::1]",
        "HTTPS://user:pass@[2001:DB8::1]:8443/a",
        "//[::ffff:192.0.2.1]/",
        "https://%5B::1%5D/",
        "https://example.org:443/a%20b",
    ] {
        destinations(url, url);
    }
    destinations(
        "https://[::1]/[a]?k[]=1&amp;b=[2]#[f]",
        "https://[::1]/%5Ba%5D?k%5B%5D=1&amp;b=%5B2%5D#%5Bf%5D",
    );
    destinations(
        "https://a%23%5B::1%5D&amp;u:'@[::2]/",
        "https://a%23%5B::1%5D&amp;u:&#x27;@[::2]/",
    );
    destinations("https://u&#35;s@[::1]/", "https://u#s@%5B::1%5D/");
    destinations(r"https://[::1]\dir", "https://%5B::1%5D%5Cdir");
    for url in [
        "https://[bad]/",
        "https://[::1].example/",
        "//[::1]:bad/",
        "//[::1]:65536/",
        "//[::1]:+80/",
        "http://[::1]@example.org/",
        "https://example.org/[::1]",
        "/?q=//[::1]",
        "mailto:x@[::1]",
    ] {
        destinations(url, &url.replace('[', "%5B").replace(']', "%5D"));
    }
}

#[test]
fn linked_images_keep_independent_destinations() {
    let html = "<p><a href=\"https://[::1]\"><img src=\"//[::2]:80/i\" alt=\"x\" /></a></p>\n";
    let inline = "[![x](<//[::2]:80/i>)](<https://[::1]>)\n";
    assert_eq!(to_markdown(html).unwrap(), inline);
    for input in [
        inline,
        "[![x](\n//[::2]:80/i)](\nhttps://[::1])",
        "[![x][i]][a]\n\n[i]: //[::2]:80/i\n[a]:\n  <https://[::1]>",
    ] {
        assert_eq!(to_html(input).unwrap(), html, "{input:?}");
    }
    for input in [
        "<a href='https://[::\n1]'>x</a>",
        "<img src='//[::1]&#13;/i'>",
    ] {
        assert_eq!(to_markdown(input), Err(Error::Destination));
    }
}

#[test]
fn literal_markup_and_hidden_addresses_do_not_shift_ipv6_hosts() {
    for (source, expected) in [
        (
            r#"<a href="https://%5B::1%5D">x</a> [a](https://[::1])"#,
            r#"<p>&lt;a href="https://%5B::1%5D"&gt;x&lt;/a&gt; <a href="https://[::1]">a</a></p>"#,
        ),
        (
            "~~~\n<img src=\"//%5B::1%5D\">\n~~~\n![x](//[::1])",
            "<pre><code>&lt;img src=\"//%5B::1%5D\"&gt;\n</code></pre>\n<p><img src=\"//[::1]\" alt=\"x\" /></p>",
        ),
        (
            "![![x](//[::1])[y](//[::2])](//[::3])[z](//%5B::1%5D)",
            r#"<p><img src="//[::3]" alt="xy" /><a href="//%5B::1%5D">z</a></p>"#,
        ),
        (
            "<x@y.z>[x](//%5B::1%5D)![i](//[::1])[x](//%5B::1%5D)",
            r#"<p><a href="mailto:x@y.z">x@y.z</a><a href="//%5B::1%5D">x</a><img src="//[::1]" alt="i" /><a href="//%5B::1%5D">x</a></p>"#,
        ),
        (
            "[<code>*</code>*]\n\n[<code>*</code>*]: //[::1]\n[<code>x</code>*]: //[::2]",
            r#"<p><a href="//[::1]"><code>*</code>*</a></p>"#,
        ),
    ] {
        assert_eq!(
            to_html(source).unwrap(),
            format!("{expected}\n"),
            "{source:?}"
        );
    }
}

#[test]
fn references_titles_and_prefix_rendering_keep_their_offsets() {
    paragraph(
        "按 <kbd>[文][id]</kbd> ![图][id]\n\n[id]: <//[::1]/x> \"标题 %5B::1%5D\"",
        r#"按 <kbd><a href="//[::1]/x" title="标题 %5B::1%5D">文</a></kbd> <img src="//[::1]/x" alt="图" title="标题 %5B::1%5D" />"#,
    );
    let source = "[前](//[::1])\n\n<kbd>[后](//[::2])</kbd>";
    let expected =
        "<p><a href=\"//[::1]\">前</a></p>\n<p><kbd><a href=\"//[::2]\">后</a></kbd></p>\n";
    assert_eq!(to_html(source).unwrap(), expected);
    assert_eq!(to_html(&to_markdown(expected).unwrap()).unwrap(), expected);
    assert_eq!(
        to_html("[前](//[::1])\n\n[按 <kbd>]</kbd>](//[::2])").unwrap(),
        "<p><a href=\"//[::1]\">前</a></p>\n<p><a href=\"//[::2]\">按 <kbd>]</kbd></a></p>\n"
    );
}

#[test]
fn destination_errors_and_reference_expansion_still_apply() {
    assert_eq!(
        to_html("![内 [x](Stream::map)](//[::1])"),
        Err(Error::Destination)
    );
    assert_eq!(
        to_markdown("<a href=\"Stream::map\">文</a>"),
        Err(Error::Destination)
    );
    let source = format!(
        "{}\n\n[x]: //[::1]/{}",
        "[x] ".repeat(600),
        "a".repeat(2048)
    );
    assert_eq!(to_html(&source), Err(Error::Expansion));
}
