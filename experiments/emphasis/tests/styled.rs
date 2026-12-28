use blunt_emphasis::{
    Paragraph, Policy,
    styled::{Composer, StyledText},
};
use std::ops::Range;

fn check(text: &str) {
    let mut removed = vec![false; text.len()];
    let mut strong = vec![false; text.len()];
    let mut slant = vec![false; text.len()];
    let mut mark = |m: blunt_emphasis::Mark| {
        removed[m.open..m.open + m.width].fill(true);
        removed[m.close..m.close + m.width].fill(true);
        let style = if m.width == 1 {
            &mut slant
        } else {
            &mut strong
        };
        style[m.open + m.width..m.close].fill(true);
    };
    let mut whole = Paragraph::new(Policy::Cjk);
    whole.push(text, &mut mark);
    whole.finish(mark);

    let mut stream = Composer::new(Policy::Cjk);
    for (i, c) in text.char_indices() {
        stream.push(&text[i..i + c.len_utf8()]);
    }
    let StyledText {
        text: plain,
        bold,
        italic,
    } = stream.finish();
    let expected: Vec<_> = text
        .bytes()
        .enumerate()
        .filter_map(|(i, b)| (!removed[i]).then_some(b))
        .collect();
    assert_eq!(plain.as_bytes(), expected, "{text}");
    let verify = |ranges: &[Range<usize>], style: Vec<bool>| {
        let mut actual = vec![false; plain.len()];
        for r in ranges {
            assert!(!r.is_empty() && plain.get(r.clone()).is_some());
            actual[r.clone()].fill(true);
        }
        assert!(ranges.windows(2).all(|w| w[0].end < w[1].start));
        let reference: Vec<_> = style
            .into_iter()
            .enumerate()
            .filter_map(|(i, b)| (!removed[i]).then_some(b))
            .collect();
        assert_eq!(actual, reference, "{text}");
    };
    verify(&bold, strong);
    verify(&italic, slant);
}

#[test]
fn styles_preserve_visible_bytes_and_collapse_adjacent_ranges() {
    for s in [
        "",
        "普通文字",
        "**",
        "未完**突出",
        "***文🌏***",
        "**文，**后",
        "*a **b** c*",
        "**前 *中* 后**",
        "***a**b*",
        "***a*b**",
    ] {
        check(s);
    }
    let mut n = 42u32;
    let parts = [
        "*",
        "**",
        "***",
        "****",
        "*****",
        "a",
        " ",
        "中",
        "，",
        "🙂",
        "𠮷",
        "”\u{fe01}",
    ];
    for _ in 0..8192 {
        let mut source = String::new();
        for _ in 0..32 {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            source.push_str(parts[(n >> 16) as usize % parts.len()]);
        }
        check(&source);
    }
}
