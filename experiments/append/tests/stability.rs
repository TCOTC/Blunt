use blunt_append::{Event, Stream};

fn start(event: &Event) -> usize {
    match event {
        Event::Strong(range) => range.start - 2,
        Event::FenceStart(range) | Event::FenceEnd(range) | Event::Definition(range) => range.start,
        Event::Link { text, .. } => text.start - 1,
    }
}

fn boundaries<'a>(parts: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let mut stream = Stream::default();
    let mut results = Vec::new();
    let mut stable = 0;
    let mut display = 0;
    for part in parts {
        stream.push(part, |event| {
            assert!(start(&event) >= stable, "{event:?} before {stable}")
        });
        let next = stream.stable_end();
        assert!(display <= stream.display_end());
        display = stream.display_end();
        assert!(next <= stream.display_end());
        assert!(stream.source().is_char_boundary(stream.display_end()));
        assert!(next >= stable, "retreated at {:?}", stream.source());
        assert!(stream.source().is_char_boundary(next));
        results.push(next);
        stable = next;
    }
    stream.finish(|event| assert!(start(&event) >= stable, "{event:?} before {stable}"));
    results
}

#[test]
fn holds_partial_markers_and_releases_resolved_text() {
    assert_eq!(boundaries(["前", "*", "*内", "*", "*后"]), [3, 3, 3, 3, 13]);
    assert_eq!(boundaries(["\\", "*", "*", "a"]), [1, 2, 2, 4]);
    assert_eq!(boundaries(["**未完", "\n", "ok"]), [0, 9, 11]);
    assert_eq!(
        boundaries(["`", "`", "`", "\r", "\n", "a\n", "```\n"]),
        [0, 0, 0, 0, 5, 7, 11]
    );
    assert_eq!(boundaries(["`", "中", "🙂"]), [0, 4, 8]);
}

#[test]
fn releases_code_except_a_possible_closing_line() {
    assert_eq!(
        boundaries(["```\n", "**x[", "\n`", "``", "a", "\n```", "\r", "\n", "*"]),
        [4, 8, 9, 9, 13, 14, 14, 19, 19]
    );
    assert_eq!(boundaries(["[a][x]\n", "```\n", "code\n", "```\n"]), [0; 4]);
}

#[test]
fn definitions_unblock_only_the_oldest_resolved_prefix() {
    let a = "p[a][x]\n";
    let b = "q[b][y]\n";
    let c = "[c][x]\n";
    let x = "[x]: url\n";
    let y = "[y]: url\n";
    let len = a.len() + b.len() + c.len() + x.len() + y.len();
    assert_eq!(boundaries([a, b, c, y, x]), [1, 1, 1, 1, len]);
    assert_eq!(boundaries([a, b, c, x, y]), [1, 1, 1, a.len() + 1, len]);
}

#[test]
fn boundary_is_independent_of_chunking() {
    for sample in [
        "中文🌏**a**后**b*\n尾",
        "**a[b][x]c**\n[x]: target\n",
        "[a][x]\n```\r\n[x]: a\r\n```\r\n[x]: b\n",
        "a\\*b*****c*\n[broken [b][c]\n",
    ] {
        let positions: Vec<_> = sample
            .char_indices()
            .map(|(i, _)| i)
            .chain([sample.len()])
            .collect();
        let expected = boundaries(positions.windows(2).map(|w| &sample[w[0]..w[1]]));
        for (n, &end) in positions.iter().enumerate().skip(1) {
            for &split in &positions[..=n] {
                let values =
                    boundaries([&sample[..split], "", &sample[split..end], &sample[end..]]);
                assert_eq!(values[2], expected[n - 1]);
            }
        }
    }
}

#[test]
fn future_suffixes_do_not_change_released_content() {
    for prefix in [
        "",
        "开头",
        "*",
        "**x",
        "a[b][x]",
        "a[b][x]\n",
        "```\n",
        "a\\",
    ] {
        for middle in ["*", "**", "[", "]", "[x]", "a", "🌏", "\n", "```", "\r\n"] {
            for suffix in [
                "",
                "*",
                "**",
                "\n[x]: url\n",
                "\n```\n",
                "[b][x]\n",
                "**a**",
            ] {
                boundaries([prefix, middle, suffix]);
            }
        }
    }
}
