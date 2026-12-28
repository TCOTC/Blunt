use blunt_emphasis::{Paragraph, Policy};
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for input in io::stdin().lock().split(0) {
        let bytes = input?;
        let text = str::from_utf8(&bytes).expect("valid UTF-8");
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
