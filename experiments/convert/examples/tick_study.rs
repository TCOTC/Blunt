use blunt_convert::to_html;
use std::collections::{BTreeMap, btree_map::Entry};
use std::process::ExitCode;

struct Piece {
    md: String,
    body: String,
}

fn text(md: &str, body: &str) -> Piece {
    Piece {
        md: md.to_owned(),
        body: body.to_owned(),
    }
}

fn code(ticks: &str, source: &str) -> Piece {
    let escaped = source
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    Piece {
        md: format!("{ticks}{source}{ticks}"),
        body: format!("<code>{escaped}</code>"),
    }
}

impl Piece {
    fn wrap(&self, tag: &str) -> Self {
        let element = |s: &str| format!("<{tag}>{s}</{tag}>");
        Self {
            md: element(&self.md),
            body: element(&self.body),
        }
    }

    fn join(&self, next: &Self, separator: &str) -> Self {
        Self {
            md: format!("{}{separator}{}", self.md, next.md),
            body: format!("{}{separator}{}", self.body, next.body),
        }
    }

    fn either_side(&self, other: &Self, separator: &str) -> [Self; 2] {
        [self.join(other, separator), other.join(self, separator)]
    }
}

#[derive(Default)]
struct Study {
    samples: BTreeMap<String, (&'static str, String)>,
}

impl Study {
    fn add(&mut self, group: &'static str, piece: Piece) {
        match self.samples.entry(piece.md) {
            Entry::Vacant(e) => {
                e.insert((group, piece.body));
            }
            Entry::Occupied(e) => assert_eq!(
                e.get().1,
                piece.body,
                "conflicting expectations for {:?}",
                e.key()
            ),
        }
    }

    fn with_ancestors(&mut self, group: &'static str, piece: Piece) {
        for tag in ["u", "sup"] {
            self.add(group, piece.wrap(tag));
        }
        self.add(group, piece);
    }

    fn nested(&mut self) {
        let empty = text("", "");
        let escaped = text(r"\`", "`");
        let local = code("`", "x");
        let split = escaped.join(&local, "");
        let complete = [&empty, &escaped, &local, &split];
        let single = text("`", "`");
        let double = text("``", "``");
        let mut surroundings = Vec::new();
        for left in complete {
            for right in complete {
                surroundings.push((left, right));
            }
        }
        for run in [&single, &double] {
            surroundings.extend([(run, &empty), (&empty, run), (&escaped, run)]);
        }
        for child in ["u", "sup"] {
            for inner in [&empty, &single, &double, &escaped, &local, &split] {
                let center = inner.wrap(child);
                for &(left, right) in &surroundings {
                    let nested = left.join(&center, "").join(right, "").wrap("u");
                    for sibling in [&single, &local, &escaped] {
                        for name in ["u", "sup"] {
                            for pair in nested.either_side(&sibling.wrap(name), "") {
                                self.add("nested_adjacent", pair);
                            }
                        }
                    }
                    self.add("nested", nested);
                }
            }
            let siblings = [&empty, &single, &double, &escaped, &local];
            for first in siblings {
                for second in siblings {
                    let start = first.wrap(child).join(&second.wrap("u"), "");
                    for last in siblings {
                        self.add("siblings", start.join(&last.wrap(child), "").wrap("u"));
                    }
                }
            }
        }
    }

    fn quoted(&mut self) {
        let escaped = text(r"\`", "`");
        let local = code("`", "x");
        let letter = text("x", "x");
        let split = escaped.join(&local, "");
        let neighbors = [text("", ""), text("`", "`"), text("``", "``"), split];
        let children = [letter.wrap("u"), letter.wrap("sup"), local.wrap("u")];
        for source in ["<u>", "</u>", "<sup>", "</sup>", "<u>x</u>"] {
            for quote in [
                code("`", source),
                code("``", source),
                code("``", &format!("{source}`x")),
                code("`", &format!("{source}\\")),
                escaped.join(&code("`", source), ""),
            ] {
                let wrapped = quote.wrap("u");
                for other in children.iter().chain([&local, &escaped]) {
                    for body in quote.either_side(other, " ") {
                        self.with_ancestors("local", body.wrap("u"));
                    }
                }
                for sibling in neighbors.iter().chain([&local, &escaped]) {
                    for name in ["u", "sup"] {
                        for pair in wrapped.either_side(&sibling.wrap(name), "") {
                            self.with_ancestors("quoted_adjacent", pair);
                        }
                    }
                }
                self.with_ancestors("quoted", wrapped);
            }
        }
        let siblings = [
            text("`", "`"),
            text("``", "``"),
            local,
            escaped,
            code("`", "<u>"),
            code("`", "</u>"),
            code("``", "<u>`x"),
            code("``", "</u>`x"),
        ]
        .map(|piece| piece.wrap("u"));
        for first in &siblings {
            for second in &siblings {
                let start = first.join(second, "");
                for last in &siblings {
                    self.with_ancestors("quoted_siblings", start.join(last, ""));
                }
            }
        }
    }

    fn composition(&mut self) {
        let mut pieces = Vec::new();
        let escaped = text(r"\`", "`");
        let local = code("`", "x");
        for tag in ["u", "sup"] {
            let child = text("x", "x").wrap(tag);
            let single = text("`", "`");
            let double = text("``", "``");
            for piece in [
                &single,
                &double,
                &escaped,
                &local,
                &escaped.join(&local, ""),
            ] {
                pieces.push(piece.wrap(tag));
            }
            for source in [format!("<{tag}>"), format!("</{tag}>")] {
                let quote = code("`", &source);
                for piece in [
                    quote.join(&local, " "),
                    local.join(&quote, " "),
                    code("``", &format!("{source}`x")),
                    code("`", &format!("\\{source}")),
                    text(r"\\", "\\").join(&quote, ""),
                    code("`", &format!("{source}\\")),
                    quote.wrap(tag),
                    child.join(&quote, ""),
                    quote.join(&child, ""),
                    escaped.join(&quote, ""),
                    quote,
                ] {
                    pieces.push(piece.wrap(tag));
                }
            }
        }
        for first in &pieces {
            for second in &pieces {
                self.add("composition", first.join(second, ""));
            }
        }
        for piece in pieces {
            self.add("isolated", piece);
        }
    }

    fn report(self) -> ExitCode {
        let mut counts = BTreeMap::new();
        for (source, (group, body)) in self.samples {
            let expected = format!("<p>{body}</p>\n");
            let actual = to_html(&source);
            let (cases, differences) = counts.entry(group).or_insert((0usize, 0usize));
            *cases += 1;
            if actual.as_ref() != Ok(&expected) {
                if *differences == 0 {
                    eprintln!("{group} input={source:?} expected={expected:?} actual={actual:?}");
                }
                *differences += 1;
            }
        }
        println!("group,cases,differences");
        let mut failed = false;
        for (group, &(cases, differences)) in &counts {
            println!("{group},{cases},{differences}");
            failed |= differences > 0;
        }
        let verify = std::env::args().any(|arg| arg == "--verify");
        if verify && !matches_record(counts) {
            eprintln!("分组、样本数或差异数与 ticks.csv 的 scoped 记录不符");
            failed = true;
        }
        if verify && failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }
}

fn matches_record(mut counts: BTreeMap<&str, (usize, usize)>) -> bool {
    let mut rows = include_str!("../ticks.csv").lines();
    if counts.is_empty() || rows.next() != Some("group,cases,initial,scoped") {
        return false;
    }
    for row in rows {
        let [group, cases, _, scoped] = row.split(',').collect::<Vec<_>>()[..] else {
            return false;
        };
        let Some((total, differences)) = counts.remove(group) else {
            return false;
        };
        if cases.parse::<usize>() != Ok(total) || scoped.parse::<usize>() != Ok(differences) {
            return false;
        }
    }
    counts.is_empty()
}

fn main() -> ExitCode {
    let mut study = Study::default();
    study.nested();
    study.quoted();
    study.composition();
    study.report()
}
