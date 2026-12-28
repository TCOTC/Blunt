use blunt_emphasis::{
    Paragraph, Policy,
    styled::{Composer, StyledText},
};
use std::ops::Range;

fn check(text: &str, policy: Policy) {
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
    let mut whole = Paragraph::new(policy);
    whole.push(text, &mut mark);
    whole.finish(mark);

    let mut stream = Composer::new(policy);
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
        check(s, Policy::Cjk);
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
        check(&source, Policy::Cjk);
    }
}

#[test]
fn all_short_runs_agree_with_expanded_marks() {
    for len in 0..=7 {
        for mut n in 0..4usize.pow(len) {
            let text: String = (0..len)
                .map(|_| {
                    let c = ['*', 'a', ' ', '!'][n % 4];
                    n /= 4;
                    c
                })
                .collect();
            check(&text, Policy::Flanking);
        }
    }
}

#[test]
fn long_prefix_with_nested_tail_keeps_original_text_storage() {
    let prefix = "普通文字🌏".repeat(4096);
    let source = format!("{prefix} **粗体 *斜体* 粗体** 末尾");
    let mut stream = Composer::new(Policy::Cjk);
    stream.push(&source);
    let mut output = None;
    let info = allocation_counter::measure(|| output = Some(stream.finish()));
    let result = output.unwrap();
    assert_eq!(result.text, format!("{prefix} 粗体 斜体 粗体 末尾"));
    assert_eq!(result.bold.len(), 1);
    assert_eq!(result.italic.len(), 1);
    assert_eq!(&result.text[result.bold[0].clone()], "粗体 斜体 粗体");
    assert_eq!(&result.text[result.italic[0].clone()], "斜体");
    assert!(info.bytes_total < prefix.len() as u64);
}

#[test]
fn unmatched_runs_skip_reordering_and_finish_without_allocation() {
    let source = "**a ".repeat(65536);
    let mut stream = Composer::new(Policy::Cjk);
    stream.push(&source);
    let mut output = None;
    let info = allocation_counter::measure(|| output = Some(stream.finish()));
    assert_eq!(info.count_total, 0);
    assert_eq!(output.unwrap().text, source);
}

#[test]
fn many_nested_siblings_keep_one_outer_range_per_group() {
    let n = 16384;
    let group = format!("{}🙂{}", "**a ".repeat(n), " b**".repeat(n));
    let mut stream = Composer::new(Policy::Flanking);
    for part in [&group[..], " 分隔 ", &group[..]] {
        stream.push(part);
    }
    let result = stream.finish();
    let plain = format!("{}🙂{}", "a ".repeat(n), " b".repeat(n));
    let next = plain.len() + " 分隔 ".len();
    assert_eq!(result.bold, [0..plain.len(), next..next + plain.len()]);
    assert!(result.italic.is_empty());
    assert_eq!(result.text, format!("{plain} 分隔 {plain}"));
}
