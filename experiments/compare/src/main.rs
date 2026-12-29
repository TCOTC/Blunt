mod parse;

use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::Instant;
use std::{env, fs};

fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let engine = args.next().ok_or("engine")?;
    let input = fs::read_to_string(args.next().ok_or("path")?).map_err(|_| "input")?;
    if args.next().is_some() {
        return Err("args".to_owned());
    }
    match engine.to_str() {
        Some("blunt") => measure(&input, |s| {
            blunt_convert::to_html(s).map_err(|error| format!("{error:?}"))
        }),
        Some(id @ ("pulldown" | "pulldown-parse")) => {
            use pulldown_cmark::{Options, Parser, html};
            let flags = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
            if id == "pulldown-parse" {
                return parse::pulldown(&input, flags);
            }
            measure(&input, |s| {
                let mut out = String::with_capacity(s.len());
                html::push_html(&mut out, Parser::new_ext(s, flags));
                Ok(out)
            })
        }
        Some(id @ ("comrak" | "comrak-parse")) => {
            let mut options = comrak::Options::default();
            options.extension.table = true;
            options.extension.strikethrough = true;
            options.render.r#unsafe = true;
            if id == "comrak-parse" {
                return parse::comrak(&input, &options);
            }
            measure(&input, |s| Ok(comrak::markdown_to_html(s, &options)))
        }
        _ => Err("engine".to_owned()),
    }
}

fn measure(input: &str, render: impl Fn(&str) -> Result<String, String>) -> Result<(), String> {
    let preview = render(input)?;
    let size = preview.len();
    batches(input, preview, size, |s| Ok(black_box(render(s)?).len()))
}

fn batches(
    input: &str,
    preview: String,
    units: usize,
    consume: impl Fn(&str) -> Result<usize, String>,
) -> Result<(), String> {
    let mut out = io::stdout().lock();
    writeln!(out, "OK {}", preview.len())
        .and_then(|_| out.write_all(preview.as_bytes()))
        .and_then(|_| out.flush())
        .map_err(|_| "output")?;
    drop(preview);
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|_| "input")?;
        if !line.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("count".to_owned());
        }
        let n: usize = line.parse().map_err(|_| "count")?;
        if n == 0 {
            break;
        }
        let expected = n.checked_mul(units).ok_or("count")?;
        let mut total = 0;
        let start = Instant::now();
        for _ in 0..n {
            total += consume(black_box(input))?;
        }
        let elapsed = start.elapsed().as_nanos();
        if total != expected {
            return Err("drift".to_owned());
        }
        writeln!(out, "{elapsed} {total}")
            .and_then(|_| out.flush())
            .map_err(|_| "output")?;
    }
    Ok(())
}

fn main() {
    if let Err(reason) = run() {
        println!("ERR {reason}");
        std::process::exit(1);
    }
}
