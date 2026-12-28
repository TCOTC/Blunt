use blunt_emphasis::transitions::{Index, State, Summary};
use std::{hint::black_box, time::Instant};

fn tail(input: &[u8]) -> bool {
    input.iter().rev().take_while(|&&b| b == b'\\').count() % 2 == 1
}

struct Flat {
    parts: Vec<Summary>,
    ends: Vec<State>,
}

impl Flat {
    fn build(parts: &[&[u8]]) -> Self {
        let mut summaries = Vec::with_capacity(parts.len());
        let mut ends = Vec::with_capacity(parts.len() + 1);
        ends.push(State::default());
        for &part in parts {
            let sum = Summary::read(part);
            ends.push(sum.apply(*ends.last().unwrap()));
            summaries.push(sum);
        }
        Self {
            parts: summaries,
            ends,
        }
    }

    fn replace(&mut self, at: usize, bytes: &[u8]) {
        self.parts[at] = Summary::read(bytes);
        for i in at..self.parts.len() {
            let next = self.parts[i].apply(self.ends[i]);
            if next == self.ends[i + 1] {
                break;
            }
            self.ends[i + 1] = next;
        }
    }
}

fn compare(name: &str, pattern: &str, n: usize, width: usize) {
    let mut unit = pattern.as_bytes().to_vec();
    unit.resize(64, *unit.last().unwrap());
    let input = unit.repeat(n / unit.len());
    let parts: Vec<_> = input.chunks(width).collect();
    let expected = State::default().scan(&input);
    let steps = 64;
    let edits: Vec<_> = (0..steps)
        .map(|i| {
            let at = i * 101 % parts.len();
            let pos = (at + 1 + (i * 37) % (parts.len() - at)) * width;
            let mut piece = parts[at].to_vec();
            piece[width - 1] = b"\\*x"[i % 3];
            (at, pos, piece)
        })
        .collect();
    let mut initial = input.clone();
    let check: Vec<_> = edits
        .iter()
        .map(|(at, pos, piece)| {
            initial[*at * width..(*at + 1) * width].copy_from_slice(piece);
            State::default().scan(&initial[..*pos])
        })
        .collect();
    let storage = Index::build(&parts).storage_bytes();
    for round in 0..18 {
        let mut times = [0; 7];
        for shift in 0..times.len() {
            let mode = (shift + round) % times.len();
            let mut bytes = input.clone();
            let mut tree = Index::build(&parts);
            let mut flat = Flat::build(&parts);
            let mut outputs = Vec::with_capacity(steps);
            let start = Instant::now();
            match mode {
                0 => {
                    black_box(State::default().scan(black_box(&input)));
                }
                1 => {
                    black_box(Index::build(black_box(&parts)));
                }
                2 => {
                    black_box(
                        parts
                            .iter()
                            .fold(State::default(), |state, p| state.scan(black_box(p))),
                    );
                }
                3 => {
                    black_box(parts.iter().fold(Summary::EMPTY, |sum, p| {
                        sum.then(Summary::read(black_box(p)))
                    }));
                }
                _ => {
                    for (at, pos, piece) in &edits {
                        bytes[*at * width..(*at + 1) * width].copy_from_slice(piece);
                        if mode == 4 {
                            tree.replace(*at, black_box(piece));
                            outputs.push(tree.prefix(*pos / width));
                        } else if mode == 6 {
                            flat.replace(*at, black_box(piece));
                            outputs.push(flat.ends[*pos / width]);
                        } else {
                            outputs.push(State::default().scan(black_box(&bytes[..*pos])));
                        }
                    }
                }
            }
            times[mode] = start.elapsed().as_nanos();
            if mode >= 4 {
                assert_eq!(outputs, check);
            }
            if mode == 0 {
                assert_eq!(tree.prefix(parts.len()), expected);
                assert_eq!(
                    parts
                        .iter()
                        .fold(State::default(), |state, p| state.scan(p)),
                    expected
                );
                assert_eq!(
                    parts
                        .iter()
                        .fold(Summary::EMPTY, |sum, p| sum.then(Summary::read(p)))
                        .apply(State::default()),
                    expected
                );
            }
        }
        let mut tree = Index::build(&parts);
        let mut bytes = input.clone();
        for (at, _, piece) in &edits {
            tree.replace(*at, piece);
            bytes[*at * width..(*at + 1) * width].copy_from_slice(piece);
        }
        let mut lookup = [0; 2];
        for j in 0..2 {
            let mode = (j + round) % 2;
            let start = Instant::now();
            for (_, pos, _) in &edits {
                black_box(if mode == 0 {
                    tree.prefix(black_box(*pos) / width).escaped
                } else {
                    tail(black_box(&bytes[..*pos]))
                });
            }
            lookup[mode] = start.elapsed().as_nanos();
        }
        for (_, pos, _) in &edits {
            assert_eq!(tree.prefix(*pos / width).escaped, tail(&bytes[..*pos]));
        }
        if round >= 4 {
            let [scan, build, stream, fold, update, restart, flat] = times;
            let [indexed, backward] = lookup;
            println!(
                "{name},{n},{width},{storage},{steps},{round},{scan},{build},{stream},{fold},{update},{restart},{indexed},{backward},{flat}"
            );
        }
    }
}

fn main() {
    println!(
        "sample,bytes,width,storage,steps,round,scan_ns,build_ns,stream_ns,fold_ns,update_ns,restart_ns,index_ns,backward_ns,flat_ns"
    );
    for size in [4096, 262144] {
        for width in [64, 1024] {
            compare("plain", "普通文本和表情🌏 abcdefghijklmnop ", size, width);
            compare("mixed", "前 **重点** `行内` \\* 中文🌏 ", size, width);
        }
    }
    compare("slashes", "\\", 16384, 64);
}
