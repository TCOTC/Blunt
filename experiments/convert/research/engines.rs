use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mode = std::env::args().nth(1).unwrap();
    let out = match mode.as_str() {
        "pulldown" => {
            let mut html = String::new();
            pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(&input));
            html
        }
        "markdown-rs" => markdown::to_html(&input),
        "markdown-rs-html" => markdown::to_html_with_options(
            &input,
            &markdown::Options {
                compile: markdown::CompileOptions {
                    allow_dangerous_html: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .unwrap(),
        _ => panic!("{mode}"),
    };
    print!("{out}");
}
