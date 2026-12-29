use blunt_convert::{Error, to_html};
use std::collections::BTreeSet;

fn payload(len: usize, bits: usize) -> String {
    (0..len)
        .map(|i| if bits & (1 << i) == 0 { 'a' } else { 'b' })
        .collect()
}

fn distinct_completions(prefix: impl Fn(&str) -> String, left: &str, right: &str, common: &str) {
    assert_eq!(left.len(), right.len());
    for len in 1..=6 {
        let mut lengths = None;
        let mut unique = BTreeSet::new();
        for bits in 0..(1 << len) {
            let value = payload(len, bits);
            let head = prefix(&value);
            let a = to_html(&format!("{head}{left}")).unwrap();
            let b = to_html(&format!("{head}{right}")).unwrap();
            let shared = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
            assert_eq!(&a[..shared], common);
            let observed = (head.len(), a.len(), b.len());
            assert_eq!(*lengths.get_or_insert(observed), observed);
            assert!(unique.insert(b));
        }
        assert_eq!(unique.len(), 1 << len);
    }
}

#[test]
fn a_single_late_definition_prevents_sequential_commit() {
    distinct_completions(|v| format!("[x]\n\n{v}\n\n"), "[x]: /u", "[y]: /u", "<p>");
}

#[test]
fn list_continuations_prevent_sequential_commit() {
    distinct_completions(|v| format!("- {v}\n"), "- b\n", "\n- b", "<ul>\n<li>");
}

#[test]
fn a_code_span_can_depend_on_the_last_byte() {
    distinct_completions(|v| format!("`{v}"), "`", "a", "<p>");
}

#[test]
fn a_hidden_definition_can_require_its_whole_target_later() {
    for len in 1..=6 {
        for bits in 0..(1 << len) {
            let value = payload(len, bits);
            let head = format!("[x]: /{value}\n\n");
            assert_eq!(to_html(&head).unwrap(), "");
            assert_eq!(to_html(&format!("{head}[y]")).unwrap(), "<p>[y]</p>\n");
            assert_eq!(
                to_html(&format!("{head}[x]")).unwrap(),
                format!("<p><a href=\"/{value}\">x</a></p>\n")
            );
        }
    }
}

#[test]
fn equal_html_can_hide_the_entire_open_list_stack() {
    for depth in 1..=5 {
        let baseline = format!("{}a\n", "- ".repeat(depth));
        let old = to_html(&baseline).unwrap();
        assert_eq!(old.matches("<ul>").count(), depth);
        for bits in 0..1usize << depth {
            let mut prefix = String::new();
            for level in 0..depth {
                prefix.push_str(if bits & (1 << level) == 0 { "- " } else { "+ " });
            }
            prefix.push_str("a\n");
            assert_eq!(to_html(&prefix).unwrap(), old, "{prefix:?}");
            for level in 0..depth {
                let indent = " ".repeat(2 * level);
                let text = "b".repeat(2 * (depth - level) - 1);
                let suffix = format!("{indent}- {text}");
                assert_eq!(suffix.len(), 2 * depth + 1);
                let source = format!("{prefix}{suffix}");
                let html = to_html(&source).unwrap();
                let extra = usize::from(bits & (1 << level) != 0);
                assert_eq!(html.matches("<ul>").count(), depth + extra, "{source:?}");
            }
        }
    }
}

#[test]
fn empty_html_can_hide_an_independent_address_decision_per_name() {
    for bits in 0..1usize << 5 {
        let mut prefix = String::new();
        for index in 0..5 {
            let target = if bits & (1 << index) == 0 {
                "/ok"
            } else {
                "z:z"
            };
            prefix.push_str(&format!("[{index}]: {target}\n"));
        }
        prefix.push('\n');
        assert_eq!(to_html(&prefix).unwrap(), "");
        for index in 0..5 {
            let source = format!("{prefix}[{index}]");
            let expected = if bits & (1 << index) == 0 {
                Ok(format!("<p><a href=\"/ok\">{index}</a></p>\n"))
            } else {
                Err(Error::Destination)
            };
            assert_eq!(to_html(&source), expected, "{source:?}");
        }
    }
}
