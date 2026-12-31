use blunt_convert::to_html;
use pulldown_cmark::{Event, Parser, Tag, TagEnd, html};
use std::collections::BTreeSet;

fn check(md: &str, expected: &str, depth: usize) {
    let mut level = 0usize;
    let mut peak = 0;
    let events = Parser::new(md).inspect(|event| match event {
        Event::Start(Tag::Emphasis) => {
            level += 1;
            peak = peak.max(level);
        }
        Event::End(TagEnd::Emphasis) => level -= 1,
        Event::Start(Tag::Strong) => panic!("unexpected strong: {md}"),
        _ => {}
    });
    let mut native = String::new();
    html::push_html(&mut native, events);
    assert_eq!(native, expected, "{md}");
    assert_eq!(to_html(md).as_deref(), Ok(expected), "{md}");
    assert_eq!((level, peak), (0, depth), "{md}");
}

struct Case {
    steps: Vec<Option<bool>>,
    matched: Vec<bool>,
    ordered: bool,
}

fn cases(k: usize) -> Vec<Case> {
    let mut all = Vec::new();
    for mut word in 0..3usize.pow(k as u32) {
        let mut steps = Vec::new();
        for _ in 0..k {
            steps.push([None, Some(false), Some(true)][word % 3]);
            word /= 3;
        }
        if steps[k - 1].is_none() {
            continue;
        }
        let mut md = String::new();
        let mut expected = String::from("<p>");
        let mut matched = Vec::new();
        let mut depth = 0;
        for (end, step) in steps.iter().enumerate() {
            let Some(star) = *step else { continue };
            let r = end + 1 - matched.len();
            md.push_str(&"*a ".repeat(r - 1));
            md.push_str("*a");
            md.push_str(&(if star { "*" } else { "x" }).repeat(r));
            md.push(' ');
            if star {
                depth = depth.max(r);
                expected.push_str(&"<em>a ".repeat(r - 1));
                expected.push_str("<em>a");
                expected.push_str(&"</em>".repeat(r));
            } else {
                expected.push_str(&"*a ".repeat(r - 1));
                expected.push_str("*a");
                expected.push_str(&"x".repeat(r));
            }
            expected.push(' ');
            matched.resize(end + 1, star);
        }
        md.push('z');
        expected.push_str("z</p>\n");
        assert_eq!(md.len(), 4 * k + 1);
        check(&md, &expected, depth);
        let ordered = !matched.windows(2).any(|p| !p[0] && p[1]);
        all.push(Case {
            steps,
            matched,
            ordered,
        });
    }
    assert_eq!(all.len(), 2 * 3usize.pow(k as u32 - 1));
    all
}

fn message(steps: &[Option<bool>], d: usize, ordered: bool) -> usize {
    let (mut start, mut long, mut bits) = (0, 0, 0usize);
    for (end, step) in steps.iter().enumerate() {
        let Some(star) = *step else { continue };
        if end + 1 - start > d {
            if star {
                bits += if ordered { 1 } else { 1usize << long };
            }
            long += 1;
        }
        start = end + 1;
    }
    bits
}

fn decide(seen: &[Option<bool>], p: usize, d: usize, ordered: bool, msg: usize) -> bool {
    let (mut start, mut prior) = (0, 0);
    for (end, step) in seen.iter().enumerate() {
        let Some(star) = *step else { continue };
        if end >= p {
            return star;
        }
        prior += usize::from(end + 1 - start > d);
        start = end + 1;
    }
    assert!(start <= p && seen.len() - start >= d);
    if ordered {
        prior < msg
    } else {
        (msg >> prior) & 1 == 1
    }
}

fn witness(steps: &[Option<bool>], s: usize) -> bool {
    steps.iter().enumerate().all(|(p, step)| {
        if (p + 1) % s == 0 {
            step.is_some()
        } else if p + 1 == steps.len() {
            *step == Some(false)
        } else {
            step.is_none()
        }
    })
}

#[test]
fn all_partitions_match_and_the_advice_bounds_meet() {
    for k in 1..=6 {
        let all = cases(k);
        for d in 0..=k {
            let s = d + 1;
            let h = k / s;
            for ordered in [false, true] {
                let mut upper = BTreeSet::new();
                let mut lower: Vec<&Case> = Vec::new();
                for c in all.iter().filter(|c| !ordered || c.ordered) {
                    let msg = message(&c.steps, d, ordered);
                    upper.insert(msg);
                    for p in 0..k {
                        let seen = &c.steps[..k.min(p + d)];
                        assert_eq!(decide(seen, p, d, ordered, msg), c.matched[p]);
                    }
                    if witness(&c.steps, s) {
                        for other in &lower {
                            let p = c
                                .matched
                                .iter()
                                .zip(&other.matched)
                                .position(|(a, b)| a != b)
                                .unwrap();
                            assert_eq!(p % s, 0);
                            assert_eq!(&c.steps[..p + d], &other.steps[..p + d]);
                            assert_ne!(c.steps[p + d], other.steps[p + d]);
                        }
                        lower.push(c);
                    }
                }
                let count = if ordered { h + 1 } else { 1usize << h };
                assert_eq!((lower.len(), upper.len()), (count, count));
                assert_eq!(upper.last().copied(), Some(count - 1));
                if ordered {
                    assert_eq!(count, (k + 1).div_ceil(s));
                }
            }
        }
    }
}

#[test]
fn full_events_reveal_the_choice_that_raw_prefixes_hide() {
    for m in 1..=4 {
        for bits in 0..(1usize << m) {
            let v: String = (0..m)
                .map(|i| if bits & (1usize << i) == 0 { 'x' } else { 'y' })
                .collect();
            for star in [false, true] {
                let md = format!("*{v}{}", if star { '*' } else { 'x' });
                let expected = if star {
                    format!("<p><em>{v}</em></p>\n")
                } else {
                    format!("<p>*{v}x</p>\n")
                };
                assert_eq!(md.len(), m + 2);
                assert_eq!(
                    matches!(Parser::new(&md).nth(1), Some(Event::Start(Tag::Emphasis))),
                    star
                );
                check(&md, &expected, usize::from(star));
            }
            for target in ["/a", "/b"] {
                let md = format!("[r]\n\n{v}\n\n[r]: {target}\n[r]: /z");
                let expected = format!("<p><a href=\"{target}\">r</a></p>\n<p>{v}</p>\n");
                let Some(Event::Start(Tag::Link { dest_url, .. })) = Parser::new(&md).nth(1) else {
                    panic!("unresolved link: {md}");
                };
                assert_eq!(dest_url.as_ref(), target);
                check(&md, &expected, 0);
            }
        }
    }
}
