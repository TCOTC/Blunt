use std::process::Command;

pub fn cmark(cases: &[String]) -> String {
    render(cases, &mut Command::new("../../.tmp/cmark-build/src/cmark"))
}

pub fn render(cases: &[String], command: &mut Command) -> String {
    use std::{io::Write, process::Stdio};
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = cases
        .iter()
        .map(|s| format!("x {s} y\n\n"))
        .collect::<String>();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()).unwrap());
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .replace("\r\n", "\n")
}
