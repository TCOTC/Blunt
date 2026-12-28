use blunt_append::{Event, Stream};
use std::{hint::black_box, time::Instant};

fn run(text: &str, step: usize, restart: bool) -> (Vec<Event>, u128, u128) {
    let mut events = Vec::new();
    let mut stream = Stream::default();
    let start = Instant::now();
    for from in (0..text.len()).step_by(step) {
        let end = (from + step).min(text.len());
        let input = if restart {
            stream = Stream::default();
            events.clear();
            &text[..end]
        } else {
            &text[from..end]
        };
        stream.push(black_box(input), |event| events.push(event));
        black_box(&events);
    }
    let append_ns = start.elapsed().as_nanos();
    let finish = Instant::now();
    let output = stream.finish(|event| events.push(event));
    let finish_ns = finish.elapsed().as_nanos();
    assert_eq!(output, text);
    (events, append_ns, finish_ns)
}

fn compare(name: &str, text: &str, step: usize) {
    let (expected, _, _) = run(text, text.len(), false);
    assert!(!expected.is_empty());
    for round in 0..24 {
        for restart in [round % 2 == 0, round % 2 != 0] {
            let (events, append, finish) = run(text, step, restart);
            assert_eq!(events, expected);
            if round >= 4 {
                let mode = if restart { "restart" } else { "resume" };
                println!(
                    "{name},{},{step},{mode},{round},{},{append},{finish}",
                    text.len(),
                    events.len()
                );
            }
        }
    }
}

fn main() {
    println!("sample,bytes,step,mode,round,events,append_ns,finish_ns");
    for n in [4096, 8192, 16384] {
        let paragraph = format!("**{}**", "a".repeat(n - 4));
        let fence = format!("```\n{}```\n", "**abc**\n".repeat((n - 8) / 8));
        let late = format!("{}[x]: url", "[a][x] \n".repeat((n - 8) / 8));
        for step in [63, 256] {
            compare("paragraph", &paragraph, step);
            compare("fence", &fence, step);
            compare("late", &late, step);
        }
    }
}
