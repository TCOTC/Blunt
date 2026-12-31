use super::replay;
use crate::simple::{Line, blocks, classify};
use crate::{Error, Output, render_document, to_html};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, Ord, PartialOrd, Eq, PartialEq)]
enum Observation {
    Absorbed,
    Joined(bool),
    Closed(bool),
}

fn observe(old: &str, last: usize, suffix: &str, tables: bool) -> Observation {
    let md = format!("{old}{suffix}");
    let mut options = Options::ENABLE_STRIKETHROUGH;
    options.set(Options::ENABLE_TABLES, tables);
    let mut stream = Parser::new_ext(&md, options).into_offset_iter();
    let (_, span) = stream
        .find(|(event, span)| matches!(event, Event::Start(Tag::Item)) && span.start == last)
        .unwrap();
    if span.end > old.len() {
        return Observation::Absorbed;
    }
    assert_eq!(span.end, old.len(), "{md:?}");
    let loose = matches!(stream.next(), Some((Event::Start(Tag::Paragraph), _)));
    let (_, end) = stream
        .find(|(event, span)| matches!(event, Event::End(TagEnd::Item)) && span.start == last)
        .unwrap();
    assert_eq!(span, end);
    match stream.next().unwrap().0 {
        Event::Start(Tag::Item) => Observation::Joined(loose),
        Event::End(TagEnd::List(false)) => Observation::Closed(loose),
        event => panic!("{md:?} {event:?}"),
    }
}

fn signature(
    marker: char,
    loose: bool,
    gap: bool,
    p: usize,
    crlf: bool,
    tables: bool,
) -> Vec<Observation> {
    let eol = if crlf { "\r\n" } else { "\n" };
    let head = format!("{marker}{}", " ".repeat(p - 1));
    let mut old = String::new();
    if loose {
        old.push_str(&format!("{head}a{eol}{eol}"));
    }
    let last = old.len();
    old.push_str(&format!("{head}b{eol}"));
    if crlf {
        old.push_str(&format!("{}c{eol}", " ".repeat(p)));
    }
    if gap {
        old.push_str(eol);
        if crlf {
            old.push_str(eol);
        }
    }
    let mut answers = Vec::new();
    let mut probe = |suffix: &str, expected| {
        let answer = observe(&old, last, suffix, tables);
        assert_eq!(answer, expected, "{old:?} + {suffix:?}");
        answers.push(answer);
    };
    for other in ['-', '+'] {
        let expected = if marker == other {
            Observation::Joined(loose || gap)
        } else {
            Observation::Closed(loose)
        };
        probe(&format!("{other} x"), expected);
    }
    let outcome = |interrupted: bool| {
        if gap || interrupted {
            Observation::Closed(loose)
        } else {
            Observation::Absorbed
        }
    };
    if tables {
        for d in [2, 4, 7] {
            let suffix = format!("|x\n{}-|", " ".repeat(d));
            probe(&suffix, outcome((p..=p + 3).contains(&d)));
        }
    } else {
        probe("z", outcome(false));
    }
    answers
}

#[test]
fn minimal_distinguishing_suffixes() {
    for tables in [false, true] {
        let mut classes = BTreeSet::new();
        for marker in ['-', '+', '*'] {
            for loose in [false, true] {
                for gap in [false, true] {
                    for p in 2..=5 {
                        let base = signature(marker, loose, gap, p, false, tables);
                        assert_eq!(base, signature(marker, loose, gap, p, true, tables));
                        classes.insert(base);
                    }
                }
            }
        }
        assert_eq!(classes.len(), if tables { 30 } else { 12 });
    }
}

fn row_text(raw: &str) -> &str {
    match raw.strip_suffix('\n') {
        Some(row) => row.strip_suffix('\r').unwrap_or(row),
        None => raw,
    }
}

pub(super) fn reverse_cut(
    md: &str,
    consumed: usize,
    html: &str,
    prefix: &str,
) -> Option<(usize, usize)> {
    let start = md.find('\n')? + 1;
    let mut rows = md[start..consumed].split_inclusive('\n').rev();
    let failed = rows.next()?;
    let mut newer = usize::from(
        row_text(failed)
            .strip_prefix(prefix)
            .is_some_and(|text| matches!(classify(text), Ok(Line::Text))),
    );
    let mut at = consumed - failed.len();
    let mut gap = false;
    for raw in rows {
        at -= raw.len();
        if row_text(raw).is_empty() {
            gap = true;
        } else if raw.starts_with(prefix) {
            if gap {
                let (join, _) = html.rmatch_indices("</p>\n</li>\n<li>\n<p>").nth(newer)?;
                return Some((at, join + "</p>\n</li>\n".len()));
            }
            newer += 1;
        }
    }
    None
}

fn reference(md: &str) -> Result<String, Error> {
    let mut full = Output::new(md.len());
    render_document(&mut full, md, None)?;
    Ok(full.html)
}

#[test]
fn fixed_width_pairs_move_only_the_latest_gap() {
    let mut prior = None;
    let mut positions = BTreeSet::new();
    for bits in 0usize..16 {
        let mut md = "- a\n- h\n\n".to_owned();
        let mut left = 4;
        let mut kept = 25;
        for i in 0..4 {
            if bits & (1 << i) != 0 {
                left = md.len();
                kept = 5 + 20 * (2 + i);
                md.push_str("- a\n\n");
            } else {
                md.push_str("- a\r\n");
            }
        }
        md.push_str("- x\n  _");
        let run = replay(&md, None);
        run.hit(left, kept);
        assert_eq!(run.before.undone, 21);
        assert_eq!(run.partial.len(), 135);
        assert_eq!(
            reverse_cut(&md, md.len(), &run.partial, "- "),
            run.candidate
        );
        assert_eq!(
            prior.get_or_insert_with(|| run.partial.clone()).as_str(),
            run.partial
        );
        positions.insert((left, kept));
    }
    assert_eq!(positions.len(), 5);
}

#[test]
fn the_failed_row_can_end_before_the_end_of_input() {
    for ending in [
        "- _", "- ", "- # h", "- \r", "- _\r", "-  x", "- \r\n", "- _\r\n", "- -",
    ] {
        let mut md = format!("- a\n- h\n\n{ending}");
        let consumed = md.len();
        if ending.ends_with('\n') {
            md.push_str("  x");
        }
        let run = replay(&md, None);
        assert_eq!(run.candidate, Some((4, 25)));
        assert_eq!(
            reverse_cut(&md, consumed, &run.partial, "- "),
            run.candidate
        );
    }
}

#[test]
fn sharp_withdrawal_bounds() {
    for marker in ['-', '*', '+'] {
        for p in 2..=5 {
            let prefix = format!("{marker}{}", " ".repeat(p - 1));
            let old = format!("{prefix}a\n");
            let row = format!("{prefix}`&`\n");
            let indent = " ".repeat(p);
            for n in 0..=3 {
                let body = format!("{old}{row}\n{}", row.repeat(n));
                for continuation in [false, true] {
                    if continuation && n == 0 {
                        continue;
                    }
                    let start = if continuation { &indent } else { &prefix };
                    let md = format!("{body}{start}_");
                    let run = replay(&md, None);
                    run.hit(old.len(), 25);
                    run.result.unwrap();
                    let cut = reverse_cut(&md, md.len(), &run.partial, &prefix);
                    assert_eq!(cut, run.candidate);
                    let a = md.len() - old.len();
                    let v = run.partial.len() - run.kept;
                    assert_eq!(run.before.undone, 38);
                    assert_eq!(v, (if continuation { 27 } else { 45 }) + 37 * n);
                    if p == 2 {
                        assert_eq!(6 * v + if continuation { 208 } else { 100 }, 37 * a);
                    } else if continuation {
                        assert_eq!(v + 18 * p + (n - 1) * (6 * p - 13), 6 * a + 4);
                    } else {
                        assert_eq!(v + 12 * p + n * (6 * p - 13), 6 * a + 9);
                    }
                }
            }
            let md = format!("{old}{row}\n{row}{indent}");
            let run = replay(&md, None);
            run.hit(old.len(), 25);
            let a = md.len() - old.len();
            let v = run.partial.len() - run.kept;
            assert_eq!(v, 63);
            assert!(v + 18 * p > 6 * a + 4);
            if p == 2 {
                assert_eq!(37 * a - 6 * v, 177);
            }
        }
    }
}

#[test]
fn table_header_recovers_every_url_choice() {
    let mut old_values = BTreeSet::new();
    let mut new_values = BTreeSet::new();
    let mut trial_values = BTreeSet::new();
    for bits in 0u32..64 {
        if bits.count_ones() != 3 {
            continue;
        }
        let mut url = String::new();
        for i in 0..6 {
            url.push_str(if bits & (1 << i) == 0 { "{" } else { "%7B" });
        }
        assert_eq!(url.len(), 12);
        let old = format!("- a\n- h\n\n- `a|b`[x]({url})`c`");
        let new = format!("{old}\n  |-|-|");
        let mut old_out = Output::new(old.len());
        blocks(&mut old_out, &old, None).unwrap();
        assert_eq!(old_out.html, reference(&old).unwrap());
        old_values.insert(old_out.html);
        let run = replay(&new, None);
        run.hit(4, 25);
        run.result.unwrap();
        assert_eq!(
            reverse_cut(&new, new.len(), &run.partial, "- "),
            run.candidate
        );
        trial_values.insert(run.partial);
        let html = run.output.html;
        assert!(html.contains(&format!("<code>[x]({url})</code>")));
        assert_eq!(to_html(&new), Ok(html.clone()));
        new_values.insert(html);
    }
    assert_eq!(old_values.len(), 1);
    assert_eq!(trial_values.len(), 1);
    assert_eq!(new_values.len(), 20);
}

#[test]
fn the_parser_and_renderer_have_separate_reference_budgets() {
    let tail = format!(
        "- h\n\n- c\n  [a][x] ![[a][x]][z]\n\n[x]: /{}\n[z]: z:z",
        "u".repeat(49_999)
    );
    assert_eq!(reference(&tail), Err(Error::Expansion));
    for n in [100_000, 100_001] {
        let pad = "p".repeat(n - 3 - tail.len());
        let md = format!("- {pad}\n{tail}");
        let run = replay(&md, None);
        assert_eq!(md.len(), n);
        if n == 100_000 {
            run.hit(pad.len() + 3, pad.len() + 24);
            assert_eq!(run.result, Err(Error::Expansion));
        } else {
            assert_eq!(run.candidate, None);
            assert_eq!(run.result, Err(Error::Destination));
            let mut out = Output::new(n);
            let parser = Parser::new_ext(&tail, crate::markdown_options());
            crate::render(&mut out, n, parser).unwrap();
            assert!(!out.html.contains("z:z"));
        }
    }
}
