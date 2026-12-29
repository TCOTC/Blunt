use blunt_convert::{Error, to_html};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const LABELS: [char; 3] = ['x', 'y', 'z'];
const MIN_BUDGET: usize = 100_000;
type Counts = [usize; LABELS.len()];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Missing,
    Allowed(usize),
    Forbidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Answer {
    Bytes(usize),
    Destination,
    Expansion,
}

fn answer(source: &str) -> Answer {
    match to_html(source) {
        Ok(html) => Answer::Bytes(html.len()),
        Err(Error::Destination) => Answer::Destination,
        Err(Error::Expansion) => Answer::Expansion,
        Err(error) => panic!("unexpected result: {error:?}"),
    }
}

fn body(keys: &[usize]) -> String {
    let mut source = String::new();
    for &key in keys {
        write!(source, "[a][{}]\n\n", LABELS[key]).unwrap();
    }
    source
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Summary {
    counts: Counts,
    before: [Option<Counts>; LABELS.len()],
}

impl Summary {
    fn read(keys: &[usize]) -> Self {
        let mut result = Self::default();
        for &key in keys {
            result.before[key].get_or_insert(result.counts);
            result.counts[key] += 1;
        }
        result
    }

    fn then(self, right: Self) -> Self {
        let add_left = |v: Counts| std::array::from_fn(|i| self.counts[i] + v[i]);
        Self {
            counts: add_left(right.counts),
            before: std::array::from_fn(|i| {
                self.before[i].or_else(|| right.before[i].map(add_left))
            }),
        }
    }

    fn resolve(self, targets: [Target; LABELS.len()], budget: usize) -> Answer {
        let first = self
            .before
            .into_iter()
            .zip(targets)
            .filter_map(|(prefix, target)| match target {
                Target::Forbidden => prefix,
                _ => None,
            })
            .min_by_key(|prefix| prefix.iter().sum::<usize>());
        let mut charge = 0;
        let mut bytes = 14 * self.counts.iter().sum::<usize>();
        for (count, target) in first.unwrap_or(self.counts).into_iter().zip(targets) {
            if let Target::Allowed(width) = target {
                charge += count * width;
                bytes += count * (10 + width);
            }
        }
        if charge >= budget {
            Answer::Expansion
        } else if first.is_some() {
            Answer::Destination
        } else {
            Answer::Bytes(bytes)
        }
    }
}

fn sequential_error(keys: &[usize], paid: usize, forbidden: usize, mut units: usize) -> Answer {
    for key in std::iter::once(paid).chain(keys.iter().copied()) {
        if key == forbidden {
            return Answer::Destination;
        }
        if key == paid {
            units -= 1;
            if units == 0 {
                return Answer::Expansion;
            }
        }
    }
    unreachable!()
}

fn probes(keys: &[usize], distinct: usize, summary: Summary) -> Vec<Answer> {
    let source = body(keys);
    let mut results = Vec::new();
    for (paid, label) in LABELS.iter().take(distinct).enumerate() {
        let mut targets = [Target::Missing; LABELS.len()];
        targets[paid] = Target::Allowed(2);
        let length = answer(&format!("{source}[{label}]: /u\n"));
        assert_eq!(length, summary.resolve(targets, MIN_BUDGET));
        results.push(length);

        let joined = Summary::read(&[paid]).then(summary);
        targets[paid] = Target::Allowed(MIN_BUDGET);
        for forbidden in 0..distinct {
            if forbidden == paid {
                continue;
            }
            let mut bindings = targets;
            bindings[forbidden] = Target::Forbidden;
            for units in 2..=keys.len() + 1 {
                let ordered = sequential_error(keys, paid, forbidden, units);
                assert_eq!(ordered, joined.resolve(bindings, units * MIN_BUDGET));
                results.push(ordered);
            }
        }
    }
    results
}

fn class_count(rows: usize, distinct: usize) -> usize {
    let cells = distinct * (distinct + 1) / 2;
    let extra = rows - distinct;
    let matrices = (1..=extra).fold(1, |n, i| n * (cells + i - 1) / i);
    (1..=distinct).product::<usize>() * matrices
}

#[test]
fn every_small_summary_combines_and_has_a_distinct_observation() {
    for distinct in 1..=LABELS.len() {
        for rows in distinct..=5 {
            let mut classes = BTreeMap::new();
            for mut digits in 0..distinct.pow(rows as u32) {
                let keys: Vec<_> = (0..rows)
                    .map(|_| {
                        let key = digits % distinct;
                        digits /= distinct;
                        key
                    })
                    .collect();
                let summary = Summary::read(&keys);
                if summary.counts[..distinct].contains(&0) {
                    continue;
                }
                for i in 0..=rows {
                    for j in i..=rows {
                        let left = Summary::read(&keys[..i]);
                        let middle = Summary::read(&keys[i..j]);
                        let right = Summary::read(&keys[j..]);
                        assert_eq!(left.then(middle).then(right), summary);
                        assert_eq!(left.then(middle.then(right)), summary);
                    }
                }
                let observed = probes(&keys, distinct, summary);
                let prior = classes.entry(summary).or_insert_with(|| observed.clone());
                assert_eq!(*prior, observed);
            }
            let answers: BTreeSet<_> = classes.values().collect();
            assert_eq!(classes.len(), class_count(rows, distinct));
            assert_eq!(answers.len(), classes.len());
        }
    }
}

fn large_definition() -> String {
    format!("[x]: /{}\n", "u".repeat(MIN_BUDGET / 2 - 1))
}

fn padded_document(keys: &[usize], size: usize) -> String {
    let mut source = format!("{}{}[y]: z:z\n[x]: /", body(keys), large_definition());
    let padding = size.checked_sub(source.len() + 1).unwrap();
    assert!(padding > 0);
    source.push_str(&"v".repeat(padding));
    source.push('\n');
    assert_eq!(source.len(), size);
    source
}

#[test]
fn the_same_left_context_distinguishes_equal_counts() {
    let targets = [
        Target::Allowed(MIN_BUDGET / 2),
        Target::Forbidden,
        Target::Missing,
    ];
    for (keys, expected) in [
        (&[0, 1][..], Answer::Destination),
        (&[1, 0], Answer::Destination),
        (&[0, 0, 1], Answer::Expansion),
        (&[0, 1, 0], Answer::Destination),
    ] {
        let source = padded_document(keys, MIN_BUDGET);
        assert_eq!(answer(&source), expected);
        assert_eq!(Summary::read(keys).resolve(targets, source.len()), expected);
    }
    let longer = padded_document(&[0, 0, 1], MIN_BUDGET + 1);
    assert_eq!(answer(&longer), Answer::Destination);
}

#[test]
fn first_positions_and_totals_do_not_determine_the_first_error() {
    let definitions = format!("{}[y]: /v\n[z]: z:z\n", large_definition());
    let targets = [
        Target::Allowed(MIN_BUDGET / 2),
        Target::Allowed(2),
        Target::Forbidden,
    ];
    for (keys, expected) in [
        ([0, 1, 0, 2, 1], Answer::Expansion),
        ([0, 1, 1, 2, 0], Answer::Destination),
    ] {
        let source = body(&keys) + &definitions;
        assert!(source.len() < MIN_BUDGET);
        assert_eq!(answer(&source), expected);
        assert_eq!(Summary::read(&keys).resolve(targets, MIN_BUDGET), expected);
    }
}

#[test]
fn the_address_is_checked_before_deducting_the_last_three_bytes() {
    let uses = body(&[0, 0, 2, 1]);
    let target = "u".repeat(MIN_BUDGET / 2 - 4);
    let source = format!("{uses}[x]: /{target}\n[z]: /uu\n[y]: ");
    let denied = format!("{source}z:z\n");
    let allowed = format!("{source}/zz\n");
    assert_eq!(2 * (1 + target.len()) + 3 + 3, MIN_BUDGET);
    assert_eq!(denied.len(), allowed.len());
    assert!(allowed.len() < MIN_BUDGET);
    assert_eq!(answer(&denied), Answer::Destination);
    assert_eq!(answer(&allowed), Answer::Expansion);
}

#[test]
fn the_short_budget_only_changes_public_results_in_the_middle_interval() {
    let prefix = "a".repeat(60_000) + "\n";
    let prefix_bytes = to_html(&prefix).unwrap().len();
    let definitions = large_definition() + "[y]: z:z\n";
    let targets = [
        Target::Allowed(MIN_BUDGET / 2),
        Target::Forbidden,
        Target::Missing,
    ];
    for keys in [&[0][..], &[0, 0], &[0, 0, 0], &[0, 1], &[0, 0, 1]] {
        let tail = format!("\n{}{definitions}", body(keys));
        let full = format!("{prefix}{tail}");
        assert!(tail.len() < MIN_BUDGET && full.len() > MIN_BUDGET);
        let short = answer(&tail);
        let whole = match answer(&full) {
            Answer::Bytes(n) => Answer::Bytes(n - prefix_bytes),
            error => error,
        };
        let summary = Summary::read(keys);
        assert_eq!(short, summary.resolve(targets, MIN_BUDGET));
        assert_eq!(whole, summary.resolve(targets, full.len()));
        let paid = keys.iter().take_while(|&&key| key == 0).count() * (MIN_BUDGET / 2);
        assert_eq!(short != whole, (MIN_BUDGET..full.len()).contains(&paid));
    }
}

#[test]
fn equal_previous_html_can_hide_every_reference_choice() {
    let labels = [r"\.?", r".\?"];
    let literal = "<p>[a][.?]</p>\n";
    let linked = "<p><a href=\"/u\">a</a></p>\n";
    let mut lengths = BTreeSet::new();
    let mut outputs = BTreeSet::new();
    for choices in 0..8usize {
        let mut source = String::new();
        let mut expected = String::new();
        for shift in 0..3 {
            let bit = (choices >> shift) & 1;
            write!(source, "[a][{}]\n\n", labels[bit]).unwrap();
            expected.push_str(if bit == 0 { linked } else { literal });
        }
        assert_eq!(to_html(&source).unwrap(), literal.repeat(3));
        let single = to_html(&format!("{source}[{}]: /u\n", labels[0])).unwrap();
        assert_eq!(single, expected);
        lengths.insert(single.len());
        let finish = |letter| {
            let [x, y] = labels;
            to_html(&format!("{source}[{x}]: /{letter}a\n[{y}]: /{letter}b\n")).unwrap()
        };
        let a = finish('a');
        let b = finish('b');
        let common = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
        assert_eq!(common, "<p><a href=\"/".len());
        assert_eq!((a.len(), b.len()), (27 * 3, 27 * 3));
        outputs.insert(a);
    }
    assert_eq!((lengths.len(), outputs.len()), (4, 8));
}

#[test]
fn definitions_depend_on_the_paragraph_and_the_following_line() {
    assert_eq!(to_html("[a][x]\n\n[a]: /u\n").unwrap(), "<p>[a][x]</p>\n");
    assert_eq!(
        to_html("[a][x][y]\n\n[y]: /u\n").unwrap(),
        "<p>[a]<a href=\"/u\">x</a></p>\n"
    );
    assert_eq!(answer("[[a][x]](z:z)"), Answer::Destination);
    assert_eq!(
        to_html("[[a][x]](z:z)\n\n[x]: /u\n").unwrap(),
        "<p>[<a href=\"/u\">a</a>](z:z)</p>\n"
    );
    assert_eq!(
        to_html("[a][y]\n\n[x]: /u\n[y]: /v\n").unwrap(),
        "<p><a href=\"/v\">a</a></p>\n"
    );
    assert_eq!(
        to_html("[a][y]\n\n[x]; /u\n[y]: /v\n").unwrap(),
        "<p>[a][y]</p>\n<p>[x]; /u\n[y]: /v</p>\n"
    );
    assert_eq!(
        to_html("[a][x]\n\n[x]: /u\n\"t\"\n[X]: /v\n").unwrap(),
        "<p><a href=\"/u\" title=\"t\">a</a></p>\n"
    );
}

#[test]
fn padding_the_reference_fixture_preserves_html_at_the_modelled_capacity() {
    let row = "[站名][stop] 或 [时刻表][schedule]，请按 `Enter`。\n\n";
    let definitions = "[stop]: /stop\n[schedule]: /schedule\n";
    let mut source = row.repeat(256) + definitions;
    let expected = to_html(&source).unwrap();
    assert_eq!((source.len(), expected.len()), (15_908, 26_368));
    let coarse = (source.len() + 1 - definitions.len()) / 6 * definitions.len();
    assert_eq!(coarse, 95_220);
    assert!(coarse < MIN_BUDGET);
    let prefix = "a".repeat(MIN_BUDGET) + "\n";
    let whole = to_html(&format!("{prefix}\n{source}")).unwrap();
    assert_eq!(whole, to_html(&prefix).unwrap() + &expected);
    let nodes = 4_865;
    let padded = 32 * nodes;
    assert!(expected.len() <= padded + 8);
    source.push_str(&"\n".repeat(padded - source.len()));
    assert_eq!(to_html(&source).unwrap(), expected);
}

#[test]
fn the_first_probe_can_have_zero_length_change() {
    let key = "a".repeat(13);
    let source = format!("[a][{key}]\n\n");
    let old = to_html(&source).unwrap();
    let first = to_html(&format!("{source}[{key}]: /u\n")).unwrap();
    let second = to_html(&format!("{source}[{key}]: /uu\n")).unwrap();
    assert_ne!(old, first);
    assert_eq!(old.len(), first.len());
    assert_eq!(second.len(), first.len() + 1);
}
