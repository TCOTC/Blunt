use super::edits::Frame;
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

#[test]
fn folded_winners_keep_only_identical_targets_titles_and_charges() {
    for mode in [Mode::Separate, Mode::Adjacent] {
        let mut rows = ["[a][ks]", "![b][KS]", "[Kſ]: /a", "[ks]: /a \"\""].map(str::to_owned);
        let mut session = Session::new(mode);
        let (initial, work) = session.frame(&rows, None);
        assert!(!work.fallback);
        assert_eq!(initial, to_html(&rows.join("\n\n")));
        for (next, render, change) in [
            ("[Kſ]: /a", false, false),
            ("[ks]: /a \"\"", true, false),
            ("[KS]: /a \"\"", false, false),
            ("[off]: /b", false, false),
            ("[ks]: /a \"A\"", true, true),
            ("[KS]: /a \"B\"", true, true),
            ("[ks]: /b \"B\"", true, true),
            ("[KS]: /b \"B\"", false, false),
        ] {
            rows[2] = next.into();
            let (html, work) = session.frame(&rows, Some(2));
            assert!(!work.fallback, "{next}");
            assert_eq!(html, to_html(&rows.join("\n\n")), "{next}");
            let both = &[0usize, 1][..];
            assert_eq!(work.rendered, if render { both } else { &[] }, "{next}");
            assert_eq!(work.changed, if change { both } else { &[] }, "{next}");
            if !render {
                assert_eq!((work.calls, work.bytes), (0, 0), "{next}");
            }
        }
    }
}

#[test]
fn spelling_width_preserves_the_existing_budget_fallback() {
    let tail = "a".repeat(49_992);
    for mode in [Mode::Separate, Mode::Adjacent] {
        let mut rows = ["[k] [k]".into(), format!("[k]: /{tail}")];
        let mut session = Session::new(mode);
        let (first, initial) = session.frame(&rows, None);
        assert!(first.is_ok() && !initial.fallback);
        rows[1] = format!("[K]: /{tail}");
        assert_eq!(rows[1].len(), 50_000);
        let (second, work) = session.frame(&rows, Some(1));
        assert!(work.fallback && work.changed.is_empty());
        assert_eq!(second, first);
        assert_eq!(second, to_html(&rows.join("\n\n")));
    }
}

#[test]
fn folded_width_and_promoted_definitions_survive_undo() {
    for mode in [Mode::Separate, Mode::Adjacent] {
        let mut rows = ["[ß]: /a", "[SS]: /a", "[x][ss]", "![乙][ß]"].map(str::to_owned);
        let mut session = Session::new(mode);
        let (first, init) = session.frame(&rows, None);
        assert!(!init.fallback);
        assert_eq!(first, to_html(&rows.join("\n\n")));
        let readers = &[2usize, 3][..];
        let none = &[][..];
        for (slot, line, rendered, changed) in [
            (0, "[SS]: /a", none, none),
            (0, "[ẞ]: /a", readers, none),
            (0, "[ß]: /a", readers, none),
            (0, "[q]: /a", none, none),
            (1, "[SS]: /b", readers, readers),
            (1, "[SS]: /a", readers, readers),
            (0, "[ß]: /a", none, none),
        ] {
            rows[slot] = line.into();
            let (html, work) = session.frame(&rows, Some(slot));
            assert!(!work.fallback, "{line}");
            assert_eq!(html, to_html(&rows.join("\n\n")), "{line}");
            assert_eq!(work.rendered, rendered, "{line}");
            assert_eq!(work.changed, changed, "{line}");
            if rendered.is_empty() {
                assert_eq!((work.calls, work.bytes), (0, 0), "{line}");
            }
        }
    }
}

#[test]
fn an_unresolved_second_label_remains_a_dependency() {
    for mode in [Mode::Separate, Mode::Adjacent] {
        let mut rows = ["[a]: /x", "[x]: /x", "[a][r]", "![b][r]"].map(str::to_owned);
        let mut session = Session::new(mode);
        let (first, init) = session.frame(&rows, None);
        assert!(!init.fallback);
        assert_eq!(first, to_html(&rows.join("\n\n")));
        for line in ["[r]: /x", "[x]: /x"] {
            rows[1] = line.into();
            let (html, work) = session.frame(&rows, Some(1));
            assert!(!work.fallback);
            assert_eq!(html, to_html(&rows.join("\n\n")));
            assert_eq!(work.rendered, [2, 3]);
            assert_eq!(work.changed, [2, 3]);
        }
    }
}

#[test]
fn an_empty_slot_can_be_a_real_change_without_conversion() {
    let mut session = Session::new(Mode::Adjacent);
    let (old, _) = session.frame(&["a".into()], None);
    let (frame, work) = session.update(&["[k]: /v".into()], Some(0));
    let Ok(Frame::Local(parts)) = frame else {
        panic!("expected local removal")
    };
    assert_eq!(work.changed, [0]);
    assert_eq!(work.calls, 0);
    assert_eq!(parts.bytes, 0);
    assert!(parts.iter().eq([""]));
    assert_eq!(old.unwrap(), "<p>a</p>\n");
}

#[test]
fn a_fence_keeps_member_slots_and_publishes_its_owner() {
    let mut rows = ["```", "x", "```", "end"].map(str::to_owned);
    let mut session = Session::new(Mode::Adjacent);
    assert!(session.frame(&rows, None).0.is_ok());
    rows[1] = "y".into();
    let (frame, work) = session.update(&rows, Some(1));
    let Ok(Frame::Local(parts)) = frame else {
        panic!("expected local fence")
    };
    assert_eq!(work.changed, [0]);
    let code = to_html(&rows[..3].join("\n\n")).unwrap();
    assert!(parts.iter().eq([code.as_str(), "", "", "<p>end</p>\n"]));
}

#[test]
fn a_partial_publish_is_unavailable_after_fallback() {
    let cap = 1usize << 20;
    for mode in [Mode::Separate, Mode::Adjacent] {
        let mut rows = [
            "[a][r]".into(),
            "[b][r]".into(),
            "x".repeat(cap - 60),
            "[r]: /a".into(),
        ];
        let mut session = Session::new(mode);
        assert_eq!(session.frame(&rows, None).0.unwrap().len(), cap);
        rows[3] = "[r]: /aa".into();
        let (result, work) = session.update(&rows, Some(3));
        let Ok(Frame::Full(html)) = result else {
            panic!("expected full conversion")
        };
        assert!(work.fallback && work.changed.is_empty());
        assert_eq!(work.rendered, [0, 1]);
        assert_eq!(html.len(), cap + 2);
        assert_eq!(html, to_html(&rows.join("\n\n")).unwrap());
        assert!(session.fragments().is_none());

        rows[3] = "[r]: /a".into();
        assert!(matches!(
            session.update(&rows, Some(3)).0,
            Ok(Frame::Full(_))
        ));
        assert!(session.fragments().is_none());
        assert!(matches!(session.update(&rows, None).0, Ok(Frame::Local(_))));
        assert_eq!(session.fragments().unwrap().bytes, cap);
        rows[3] = "[bad](z:z)".into();
        assert!(matches!(
            session.update(&rows, Some(3)).0,
            Err(Error::Destination)
        ));
        assert!(session.fragments().is_none());
    }
}
