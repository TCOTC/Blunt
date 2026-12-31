use blunt_convert::{Error, to_html};

fn expected(title: &str, angle: bool) -> String {
    let (style, code) = if angle {
        ("~a~~b", "&lt;")
    } else {
        ("<del>a~</del>b", "x")
    };
    format!(
        "<pre><code>&lt;\n</code></pre>\n\
         <table><thead><tr><th>a</th><th>b</th></tr></thead><tbody>\n\
         <tr><td>*<img src=\"//[::]\" alt=\"x\" title=\"{title}\" /></td><td></td></tr>\n\
         </tbody></table>\n\
         <p><a href=\"//[::]\" title=\"{title}\">~</a> {style}</p>\n\
         <pre><code>{code}\n</code></pre>\n"
    )
}

#[test]
fn one_byte_choices_across_a_complete_table() {
    for n in [0, 49_992] {
        let pad = "t".repeat(n);
        let mut width = None;
        for (url, valid) in [("//[::]", true), (":/[::]", false)] {
            for (raw, decoded) in [(r"\!", "!"), ("x!", "x!")] {
                for last in ['<', 'x'] {
                    let md = format!(
                        "    <\na|b\n-|-\n*![**x**][d]\n\n[d]: {url} \"{pad}{raw}\"\n\n\
                         [~][d] ~a\\~~b\n\n    {last}"
                    );
                    assert_eq!(*width.get_or_insert(md.len()), md.len());
                    assert!(md.len() < 100_000);
                    let want = if !valid {
                        Err(Error::Destination)
                    } else if n == 49_992 && raw == "x!" {
                        Err(Error::Expansion)
                    } else {
                        Ok(expected(&format!("{pad}{decoded}"), last == '<'))
                    };
                    let got = to_html(&md);
                    assert!(
                        got == want,
                        "n={n} url={url} raw={raw:?} last={last} got={:?} want={:?}",
                        got.as_ref().map(String::len),
                        want.as_ref().map(String::len)
                    );
                }
            }
        }
    }
}
