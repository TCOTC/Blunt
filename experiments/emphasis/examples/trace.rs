use blunt_emphasis::{
    Paragraph, Policy,
    inline::{Event, Inline},
};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let inline = std::env::args().nth(1).as_deref() == Some("--inline");
    let mut output = io::BufWriter::new(io::stdout().lock());
    for input in io::stdin().lock().split(0) {
        let bytes = input?;
        let text = str::from_utf8(&bytes).expect("valid UTF-8");
        if inline {
            trace_inline(text, &mut output)?;
            continue;
        }
        let mut parser = Paragraph::new(Policy::Cjk);
        let mut events = Vec::new();
        for (i, c) in text.char_indices() {
            parser.push(&text[i..i + c.len_utf8()], |mark| events.push(mark));
            write!(output, "{},{} ", parser.stable_end(), events.len())?;
        }
        parser.finish(|mark| events.push(mark));
        write!(output, "|")?;
        for mark in events {
            write!(output, "{},{},{} ", mark.open, mark.close, mark.width)?;
        }
        writeln!(output)?;
    }
    Ok(())
}

fn trace_inline(text: &str, output: &mut impl Write) -> io::Result<()> {
    let mut parser = Inline::new(Policy::Cjk);
    let mut events = Vec::new();
    for (i, c) in text.char_indices() {
        let end = parser.push(&text[i..i + c.len_utf8()], |event| events.push(event));
        write!(output, "{end},{} ", events.len())?;
    }
    parser.finish(|event| events.push(event));
    write!(output, "|")?;
    for event in events {
        match event {
            Event::Emphasis(pair) => {
                write!(output, "0,{},{},{} ", pair.open, pair.close, pair.len)?
            }
            Event::Code { open, close, width } => write!(output, "1,{open},{close},{width} ")?,
            Event::Escape(i) => write!(output, "2,{i},{},1 ", i + 1)?,
        }
    }
    writeln!(output)
}
