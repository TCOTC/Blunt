use blunt_convert::{Fragment, to_html, to_markdown};

fn roundtrip(html: &str) {
    let md = to_markdown(html).unwrap();
    assert_eq!(md, Fragment::parse(html).unwrap().to_markdown().unwrap());
    let actual = to_html(&md).unwrap();
    assert_eq!(actual, html, "{md:?}");
    assert_eq!(to_markdown(&actual).unwrap(), md);
}

#[test]
fn empty_descendant_is_not_a_thematic_break() {
    assert_eq!(to_html("- - - \n").unwrap(), "<hr />\n");
    let mut html = "<ul>\n<li></li>\n</ul>\n".to_string();
    for _ in 1..=8 {
        roundtrip(&html);
        html = format!("<ul>\n<li>\n{html}</li>\n</ul>\n");
    }
}

#[test]
fn preserve_sibling_groups() {
    let leaf = "<ul>\n<li></li>\n<li>末</li>\n</ul>\n";
    let branch = format!("<ul>\n<li>\n{leaf}</li>\n<li>乙</li>\n</ul>\n");
    let outer = format!("<ul>\n<li>前</li>\n<li>\n{branch}</li>\n<li>后</li>\n</ul>\n");
    roundtrip(&outer);
    roundtrip(&format!("{outer}{outer}"));
    roundtrip(&format!("<ul>\n<li>\n{outer}</li>\n</ul>\n"));
    roundtrip(&format!(
        "<ol start=\"9\">\n<li>甲</li>\n<li>\n{branch}</li>\n</ol>\n"
    ));
    roundtrip(&format!("<blockquote>\n{outer}</blockquote>\n"));
}

#[test]
fn ordinary_parent_does_not_gain_a_line_break() {
    let content = "<ul><li><ul><li><ul><li>x</li></ul></li></ul></li></ul>";
    assert_eq!(to_markdown(content).unwrap(), "- - - x\n");
    let pair = "<ul><li><ul><li></li></ul></li></ul>";
    assert_eq!(to_markdown(pair).unwrap(), "- - \n");
}

#[test]
fn the_first_nested_marker_must_interrupt_the_previous_paragraph() {
    let mut html = "<ul>\n<li></li>\n</ul>\n".to_string();
    for _ in 2..=8 {
        html = format!("<ul>\n<li>\n{html}</li>\n</ul>\n");
        roundtrip(&format!("<ul>\n<li>X\n{html}</li>\n<li>Y</li>\n</ul>\n"));
        roundtrip(&format!(
            "<ol start=\"99\">\n<li>X\n{html}</li>\n<li>Y</li>\n</ol>\n"
        ));
    }
}
