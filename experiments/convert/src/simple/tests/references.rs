use super::{Error, Output, blocks, compare, resume_at, to_html, trial_writes};

#[test]
fn explicit_links_use_the_first_matching_definition() {
    let md = "A\r\n\n[甲][k] [乙](/p)\n[`a&b`][V_2.0-x]\r\n\n\
              [K]: /首'\n\r\n[v_2.0-X]: /v\r\n[k]: /尾";
    assert!(compare(md));
    for prefix in ["[k](/p)", "`[k]`"] {
        assert!(compare(&format!("{prefix}\n\n[x][k]\n\n[k]: /u")));
    }
    resume_at("[k](a b)\n\n[x][k]\n\n[k]: /u", 0).unwrap();
}

#[test]
fn uncertain_references_replay_after_the_retained_paragraph() {
    for tail in [
        "[x][k]\n[k]: /u",
        "[`]:/`][k]\n\n[k]: /u",
        "[``][k]\n\n[k]: /u",
        "[x][k] [y][s](u)\n\n[k]: /u",
        "[x][k]\n\n[k]: /a&amp;b",
        "[x][k]\n\n[k]: /u\n[K]: z:z",
        "[x][SS]\n\n[ß]: /first\n[ss]: /last",
        "[x][K]\n\n[k]: /u",
        "[x][a b]\n\n[a  b]: /u",
    ] {
        resume_at(&format!("A\n\n{tail}"), 2).unwrap();
    }
    assert_eq!(
        resume_at("A\n\n[x][k]\n\n[k]: z&colon;z\n[K]: /u", 2),
        Err(Error::Destination)
    );
}

#[test]
fn bounded_lookups_keep_the_first_definition_and_the_full_label() {
    for len in [999, 1000] {
        let key = "a".repeat(len);
        assert_eq!(compare(&format!("[x][{key}]\n\n[{key}]: /a")), len == 999);
    }
    let definitions = "[a]: /\n".repeat(584);
    let text = format!("林[][k]\n\n{definitions}[k]: /");
    assert!(compare(&text));
    assert!(!compare(&(text + "\n")));
    for pad in [252, 253] {
        let text = format!("{}[x][k]\n\n[k]: /u", "a".repeat(pad));
        assert_eq!(compare(&text), pad == 252);
    }
}

#[test]
fn a_trial_overflow_replays_but_an_output_overflow_fails() {
    let md = format!("A\n\n{}\n\n[k]: /{}", "[x][k]".repeat(7), "u".repeat(179));
    assert!(compare(&md));
    let mut out = Output::new(md.len());
    out.budget = to_html(&md).unwrap().len() - 1;
    let fallback = blocks(&mut out, &md, None).unwrap_err();
    assert_eq!(fallback.render(&mut out), Err(Error::Expansion));
    resume_at(&(md + "u"), 2).unwrap();
    let target = "'".repeat(704);
    let uses = "[][x]".repeat(142);
    let source = format!("{uses}\n\n[x]: z:z\n\n[x]: {target}");
    let mut out = Output::new(source.len());
    let fallback = blocks(&mut out, &source, None).unwrap_err();
    let (_, retry) = trial_writes(&out, source.len());
    assert_eq!(retry.appended, 6 * source.len());
    assert_eq!(fallback.render(&mut out), Err(Error::Destination));
    assert_eq!(resume_at(&source, 0), Err(Error::Destination));
}

#[test]
fn a_definition_inside_an_unclosed_fence_cannot_exhaust_references() {
    let uses = "[x][h]".repeat(25);
    let heavy = "u".repeat(3_998);
    let padding = "a".repeat(16_000);
    let source = |last: usize, tail: &str| {
        let light = "v".repeat(last - 1);
        format!("{uses}[y][k]{tail}{padding}\n\n[h]: /{heavy}\n[k]: /{light}")
    };
    assert!(compare(&source(24, "")));
    assert_eq!(resume_at(&source(25, ""), 0), Err(Error::Expansion));
    resume_at(&source(25, "\n\n~~~\n"), 0).unwrap();
    assert_eq!(
        resume_at(&source(25, " [b](z:z)\n\n~~~\n"), 0),
        Err(Error::Destination)
    );
}
