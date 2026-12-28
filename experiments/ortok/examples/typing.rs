use anyhow::{Result, ensure};
use blunt_emphasis::transitions::State;
use ortok_notes::document::{Document, Position, Selection};
use std::{hint::black_box, time::Instant};

const STRIDE: usize = 1024;

#[derive(Default)]
struct Window {
    anchor: (usize, State),
    last: (usize, State),
}

impl Window {
    fn query(&mut self, prefix: &[u8], unchanged: usize) -> State {
        if unchanged < self.anchor.0 {
            self.anchor = (0, State::default());
        }
        let (mut pos, mut state) = if unchanged < self.last.0 {
            self.anchor
        } else {
            self.last
        };
        if prefix.len() - self.anchor.0 >= STRIDE * 2 {
            let next = prefix.len() - STRIDE;
            let (start, initial) = if pos > next {
                self.anchor
            } else {
                (pos, state)
            };
            self.anchor = (next, initial.scan(&prefix[start..next]));
            if pos < next {
                (pos, state) = self.anchor;
            }
        }
        self.last = (prefix.len(), state.scan(&prefix[pos..]));
        self.last.1
    }
}

#[derive(Default)]
struct Prefix {
    checkpoints: Vec<State>,
    cursor: usize,
    state: State,
}

impl Prefix {
    fn query(&mut self, prefix: &[u8], unchanged: usize, segmented: bool) -> State {
        if segmented {
            self.checkpoints.truncate(unchanged / STRIDE);
        }
        if unchanged < self.cursor {
            self.cursor = self.checkpoints.len() * STRIDE;
            self.state = self.checkpoints.last().copied().unwrap_or_default();
        }
        if segmented {
            while self.checkpoints.len() < prefix.len() / STRIDE {
                let end = (self.checkpoints.len() + 1) * STRIDE;
                self.state = self.state.scan(&prefix[self.cursor..end]);
                self.checkpoints.push(self.state);
                self.cursor = end;
            }
        }
        self.state = self.state.scan(&prefix[self.cursor..]);
        self.cursor = prefix.len();
        self.state
    }
}

fn at(byte: usize) -> Position {
    Position { row: 1, byte }
}

#[derive(Clone, Copy, Debug)]
enum Strategy {
    Native,
    Scan,
    Cursor,
    Window,
    Segments,
}

fn trace(name: &str, source: &str, round: usize, strategy: Strategy) -> Result<()> {
    let mut doc = Document::new("V0")?;
    doc.selection = Selection::caret(at(0));
    doc.input(source)?;
    doc.end_input();
    let mut expected = source.to_owned();
    let mut pos = if name == "middle" {
        source.floor_char_boundary(source.len() / 2)
    } else {
        source.len()
    };
    let mut cache = Prefix::default();
    let mut window = Window::default();
    let keys = ["中", "🙂", "\\", "*", "", "*", "`", "新词", "**", "后"];
    let mut seed = 42u32;
    let mut elapsed = 0;
    let mut query = 0;
    let steps = 80;
    let mut times = Vec::with_capacity(steps);
    for i in 0..steps {
        let value = match name {
            "plain" => "字",
            "erase" => "",
            _ => keys[i % keys.len()],
        };
        if name == "jump" && i % keys.len() == 0 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            pos = expected.floor_char_boundary(seed as usize % expected.len());
            doc.end_input();
        }
        let from = match value {
            "" => expected.floor_char_boundary(pos - 1),
            "**" => pos - "新词".len(),
            _ => pos,
        };
        let mut before = Selection {
            anchor: at(pos),
            head: at(if value.is_empty() { pos } else { from }),
        };
        if i / keys.len() % 2 == 1 {
            std::mem::swap(&mut before.anchor, &mut before.head);
        }
        if i + 1 == steps || before.anchor != before.head {
            doc.end_input();
        }
        doc.selection = before;
        let start = Instant::now();
        if value.is_empty() {
            doc.delete(false)?;
        } else {
            doc.input(value)?;
        }
        let edited = Instant::now();
        let end = doc.selection.head.byte;
        let prefix = &doc.rows()[1].text.as_bytes()[..end];
        let unchanged = before.ordered().0.byte.min(end);
        let state = black_box(match strategy {
            Strategy::Native => None,
            Strategy::Scan => Some(State::default().scan(prefix)),
            Strategy::Cursor => Some(cache.query(prefix, unchanged, false)),
            Strategy::Window => Some(window.query(prefix, unchanged)),
            Strategy::Segments => Some(cache.query(prefix, unchanged, true)),
        });
        let done = Instant::now();
        let total_ns = done.duration_since(start).as_nanos();
        let query_ns = done.duration_since(edited).as_nanos();
        elapsed += total_ns;
        query += query_ns;
        times.push((total_ns, query_ns));
        let last = (i + 1 == steps).then(|| expected.clone());
        expected.replace_range(from..pos, value);
        pos = from + value.len();
        ensure!(doc.rows()[1].text == expected && doc.selection == Selection::caret(at(pos)));
        let reference = black_box(State::default().scan(&expected.as_bytes()[..pos]));
        ensure!(state.is_none_or(|s| s == reference));
        if let Some(previous) = last {
            doc.end_input();
            doc.replay(false)?;
            ensure!(doc.rows()[1].text == previous && doc.selection == before);
            doc.replay(true)?;
            ensure!(doc.rows()[1].text == expected && doc.selection == Selection::caret(at(pos)));
        }
    }
    if round >= 2 {
        let storage = cache.checkpoints.capacity() * size_of::<State>();
        let first = times[0].1;
        let worst = times.iter().map(|t| t.0).max().unwrap();
        let warm = times[1..].iter().map(|t| t.1).max().unwrap();
        println!(
            "{name},{},{round},{strategy:?},{steps},{elapsed},{query},{storage},{first},{worst},{warm}",
            source.len()
        );
    }
    Ok(())
}

#[test]
fn edits_crossing_checkpoints_match_full_scan() {
    let mut text = b"\\*`a".repeat(2048);
    let mut cache = Prefix::default();
    let mut window = Window::default();
    for i in 0..512 {
        let start = (i * 433) % text.len();
        let end = (start + i % 5).min(text.len());
        text.splice(start..end, b"\\*`".iter().copied().take(i % 4));
        let pos = (start + i % 4 + i % 23).min(text.len());
        let prefix = &text[..pos];
        assert_eq!(window.query(prefix, start), State::default().scan(prefix));
        assert_eq!(
            cache.query(prefix, start, true),
            State::default().scan(prefix)
        );
    }
}

#[test]
fn model_edits_agree_with_prefix_queries() -> Result<()> {
    let source = "🙂中\\*`文".repeat(256);
    for name in ["tail", "middle", "jump", "erase"] {
        trace(name, &source, 0, Strategy::Segments)?;
        trace(name, &source, 0, Strategy::Window)?;
    }
    Ok(())
}

fn main() -> Result<()> {
    println!(
        "sample,bytes,round,strategy,steps,total_ns,query_ns,storage,first_query_ns,max_total_ns,max_warm_query_ns"
    );
    let long = "前文 **示例** \\* 代码 `x` 🌏 ".repeat(1536);
    let plain = "普通文字🌏".repeat(3552);
    for (name, text) in [
        ("short", "前文"),
        ("plain", &plain),
        ("tail", &long),
        ("erase", &long),
        ("middle", &long),
        ("jump", &long),
    ] {
        let mut variants = [
            Strategy::Native,
            Strategy::Scan,
            Strategy::Cursor,
            Strategy::Window,
            Strategy::Segments,
        ];
        for round in 0..17 {
            for strategy in variants {
                trace(name, text, round, strategy)?;
            }
            variants.rotate_left(1);
        }
    }
    Ok(())
}
