use super::{Mode, Session, to_html};
use blunt_convert::Error;

#[test]
fn replay_small() {
    crate::study(2);
}

#[test]
fn grouped_readers_share_the_definition_once() {
    let source = ["[甲][r]", "![乙][R]", "[r]: /b"].map(str::to_owned);
    let expected = "<p><a href=\"/b\">甲</a></p>\n<p><img src=\"/b\" alt=\"乙\" /></p>\n";
    let full = source.join("\n\n");
    for mode in [Mode::Separate, Mode::Adjacent] {
        let (html, work) = Session::new(mode).frame(&source, None);
        assert_eq!(html.unwrap(), expected);
        assert!(!work.fallback);
        let copies = usize::from(mode == Mode::Separate);
        assert_eq!(work.calls, 1 + copies);
        assert_eq!(work.bytes, full.len() + copies * source[2].len());
    }
}

#[test]
fn reference_budget_is_shared_across_unchanged_readers() {
    for mode in [Mode::Separate, Mode::Adjacent] {
        let mut source = [
            "[甲][r]".into(),
            "[s]，[s]".into(),
            format!("[r]: /{}", "x".repeat(99_994)),
            "[s]: /a".into(),
        ];
        let mut session = Session::new(mode);
        let (initial, work) = session.frame(&source, None);
        assert!(initial.is_ok());
        assert_eq!(initial, to_html(&source.join("\n\n")));
        assert!(work.fallback);
        source[2] = format!("[r]: /{}", "x".repeat(49_994));
        let (initial, work) = session.frame(&source, None);
        assert!(initial.is_ok() && !work.fallback);
        source[3] = format!("[s]: /{}", "y".repeat(30_000));
        let (result, work) = session.frame(&source, Some(3));
        assert!(work.fallback);
        assert_eq!(result, Err(Error::Expansion));
    }
}

#[test]
fn unsupported_inputs_use_the_first_full_document_error() {
    let bad = "[坏](javascript:bad)";
    let expanded = format!("[甲][r]\n\n[乙][r]\n\n[r]: /{}", "x".repeat(50_000));
    for (md, error) in [
        (format!("{bad}\n\n{expanded}"), Error::Destination),
        (format!("{expanded}\n\n{bad}"), Error::Expansion),
    ] {
        let parts = md.split("\n\n").map(str::to_owned).collect::<Vec<_>>();
        let (result, work) = Session::new(Mode::Adjacent).frame(&parts, None);
        assert!(work.fallback);
        assert_eq!(result, Err(error));
    }
}

#[test]
fn masked_reference_cannot_use_the_simple_label_index() {
    let mut source =
        ["[`<u>`</u>`]", "[`<u>^</u>`]: /shadow\n[`<u>`</u>`]: /real"].map(str::to_owned);
    let mut session = Session::new(Mode::Adjacent);
    let (real, work) = session.frame(&source, None);
    assert!(work.fallback && real.unwrap().contains("href=\"/real\""));
    source[1] = source[1].replace("`<u>`</u>`", "`<u>^</u>`");
    let (alias, work) = session.frame(&source, Some(1));
    assert!(work.fallback && !alias.unwrap().contains("href="));
}

#[test]
fn separated_readers_do_not_pull_in_the_middle() {
    let mut parts = ["[甲][r]", "无关", "[乙][R]", "[r]: /a"].map(str::to_owned);
    let mut session = Session::new(Mode::Adjacent);
    let (before, init) = session.frame(&parts, None);
    assert!(before.is_ok() && !init.fallback);
    parts[3] = "[r]: /b".into();
    let (html, work) = session.frame(&parts, Some(3));
    assert_eq!(html, to_html(&parts.join("\n\n")));
    assert_eq!(work.changed, [0, 2]);
    assert_eq!(work.cover(), 3);
    assert_eq!(work.calls, 2);
    assert_eq!(
        work.bytes,
        parts[0].len() + parts[2].len() + 2 * (2 + parts[3].len())
    );
}

#[test]
fn unknown_boundaries_invalidate_the_whole_session() {
    let mut parts = ["甲", "乙"].map(str::to_owned);
    let mut session = Session::new(Mode::Adjacent);
    assert!(!session.frame(&parts, None).1.fallback);
    for tail in ["- 项", "乙"] {
        parts[1] = tail.into();
        let (html, work) = session.frame(&parts, Some(1));
        assert!(work.fallback && work.changed.is_empty());
        assert_eq!(html, to_html(&parts.join("\n\n")));
    }
    assert!(!session.frame(&parts, None).1.fallback);
}
