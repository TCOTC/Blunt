use blunt_emphasis::transitions::{Index, State, Summary};

fn reference(bytes: &[u8], mut s: State) -> State {
    for &b in bytes {
        if s.escaped {
            s.escaped = false;
        } else if b == b'\\' {
            s.escaped = true;
        } else if matches!(b, b'*' | b'`') {
            s.markers += 1;
        }
    }
    s
}

#[test]
fn same_exit_does_not_imply_same_markers() {
    let part = Summary::read(br"\*a");
    let clear = part.apply(State::default());
    let escaped = part.apply(State {
        markers: 0,
        escaped: true,
    });
    assert_eq!(clear.escaped, escaped.escaped);
    assert_eq!((clear.markers, escaped.markers), (0, 1));
}

#[test]
fn all_short_transitions_and_associations() {
    for len in 0..=7 {
        for mut n in 0..4usize.pow(len) {
            let bytes: Vec<_> = (0..len)
                .map(|_| {
                    let b = b"a\\*`"[n % 4];
                    n /= 4;
                    b
                })
                .collect();
            let expected = Summary::read(&bytes);
            for escaped in [false, true] {
                let entry = State {
                    markers: 17,
                    escaped,
                };
                assert_eq!(expected.apply(entry), reference(&bytes, entry));
                assert_eq!(entry.scan(&bytes), reference(&bytes, entry));
            }
            for i in 0..=bytes.len() {
                for j in i..=bytes.len() {
                    let a = Summary::read(&bytes[..i]);
                    let b = Summary::read(&bytes[i..j]);
                    let c = Summary::read(&bytes[j..]);
                    assert_eq!(a.then(b).then(c), expected);
                    assert_eq!(a.then(b.then(c)), expected);
                }
            }
        }
    }
}

#[test]
fn changing_leaves_preserves_every_exclusive_prefix() {
    let bytes = "🌏\\**中\\`\\\\\r\n`🌦️a***".as_bytes();
    let replacements: &[&[u8]] = &[b"", b"\\", b"\\\\", b"*", b"\\\\\\`", b"abcdef", bytes];
    assert_eq!(Index::build(&[]).prefix(0), State::default());
    for width in 1..=bytes.len() {
        let mut parts: Vec<_> = bytes.chunks(width).collect();
        let mut tree = Index::build(&parts);
        for i in 0..parts.len() {
            for &next in replacements {
                parts[i] = next;
                tree.replace(i, next);
                let mut state = State::default();
                for (j, part) in parts.iter().enumerate() {
                    assert_eq!(tree.prefix(j), state);
                    state = reference(part, state);
                }
                assert_eq!(tree.prefix(parts.len()), state);
            }
        }
    }
}
