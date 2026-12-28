use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut source = String::new();
    io::stdin().read_to_string(&mut source)?;
    let html = blunt_web_check::render(&source)?;
    io::stdout().write_all(html.as_bytes())?;
    Ok(())
}
