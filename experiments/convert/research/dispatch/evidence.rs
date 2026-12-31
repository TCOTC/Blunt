use blunt_convert::to_html;

const F: &str = "```\n<\n```";
const G: &str = "```\nx\n```";
const P: &str = r"[~](/) ~a\~~b";
const ANGLE: &str = "<pre><code>&lt;\n</code></pre>\n";
const PLAIN: &str = "<pre><code>x\n</code></pre>\n";
const LITERAL: &str = "<p><a href=\"/\">~</a> ~a~~b</p>\n";
const DELETED: &str = "<p><a href=\"/\">~</a> <del>a~</del>b</p>\n";

fn words() -> impl Iterator<Item = Vec<bool>> {
    (1..=6).flat_map(|n| {
        (0..(1usize << n)).map(move |bits| (0..n).map(|i| bits & (1usize << i) != 0).collect())
    })
}

#[test]
fn the_last_fenced_angle_predicts_each_paragraph_after_the_first_fence() {
    assert_eq!(F.len(), G.len());
    assert_eq!(
        to_html(&format!("{P}\n\n{F}")),
        Ok(format!("{DELETED}{ANGLE}"))
    );
    for flags in words() {
        let last = flags.iter().rposition(|&flag| flag);
        let mut md = F.to_owned();
        let mut html = ANGLE.to_owned();
        for (i, &flag) in flags.iter().enumerate() {
            let (fence, code) = if flag { (F, ANGLE) } else { (G, PLAIN) };
            md.push_str(&format!("\n\n{P}\n\n{fence}"));
            html.push_str(if last.is_some_and(|j| i <= j) {
                LITERAL
            } else {
                DELETED
            });
            html.push_str(code);
        }
        assert_eq!(to_html(&md), Ok(html), "angles={flags:?}");
    }
}

fn with_payload(body: &str, last: &str) -> String {
    format!("{F}\n\n{P}\n\n```\n{body}\n```\n\n{last}")
}

fn check_payload(body: &str) {
    for (last, paragraph, code) in [(F, LITERAL, ANGLE), (G, DELETED, PLAIN)] {
        let md = with_payload(body, last);
        let expected = format!("{ANGLE}{paragraph}<pre><code>{body}\n</code></pre>\n{code}");
        let actual = to_html(&md).unwrap();
        assert!(
            actual == expected,
            "bytes={}, last={last:?}, body={body:.16}",
            md.len()
        );
    }
}

#[test]
fn the_final_fence_changes_the_paragraph_before_the_verbatim_payload() {
    for flags in words() {
        let body: String = flags
            .iter()
            .map(|&bit| if bit { 'x' } else { 'y' })
            .collect();
        check_payload(&body);
    }
    let fixed = with_payload("", G).len();
    for boundary in [32_768, 100_000] {
        for bytes in [boundary - 1, boundary, boundary + 1] {
            check_payload(&"x".repeat(bytes - fixed));
        }
    }
}
