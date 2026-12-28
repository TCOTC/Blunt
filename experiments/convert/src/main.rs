use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let convert = match (args.next().as_deref(), args.next()) {
        (Some("to-html"), None) => blunt_convert::to_html,
        (Some("to-markdown"), None) => blunt_convert::to_markdown,
        _ => return Err("用法：blunt-convert to-html | to-markdown".into()),
    };
    let mut source = String::new();
    io::stdin().read_to_string(&mut source)?;
    io::stdout().write_all(convert(&source)?.as_bytes())?;
    Ok(())
}
