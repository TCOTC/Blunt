use blunt_convert::to_html;
use std::ops::Range;

const LIST: &str = "<ul>\n";
const END_LIST: &str = "</ul>\n";
const ITEM: &str = "<li>";
const END_ITEM: &str = "</li>\n";
const PARAGRAPH: &str = "<p>";
const END_PARAGRAPH: &str = "</p>\n";
const LOOSE_OPEN: &str = "\n<p>";
const LOOSE_EXTRA: usize = LOOSE_OPEN.len() + END_PARAGRAPH.len();
const LIST_SHELL: usize = LIST.len() + END_LIST.len();
const SOFT_DISCOUNT: usize = PARAGRAPH.len() + END_PARAGRAPH.len() - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Marker {
    Minus,
    Plus,
    Star,
}

const MARKERS: [Marker; 3] = [Marker::Minus, Marker::Plus, Marker::Star];
const STATES: usize = 2 + 4 * MARKERS.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Context {
    Root,
    Paragraph,
    List {
        marker: Marker,
        loose: bool,
        gap: bool,
    },
}

impl Context {
    fn at(index: usize) -> Self {
        match index {
            0 => Self::Root,
            1 => Self::Paragraph,
            _ => Self::List {
                marker: MARKERS[(index - 2) / 4],
                loose: (index - 2) & 2 != 0,
                gap: (index - 2) & 1 != 0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Forget,
    Keep,
    Apply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Effect {
    end: Context,
    inherited: Action,
    bytes: usize,
    pending: usize,
}

impl Effect {
    fn identity(end: Context) -> Self {
        Self {
            end,
            inherited: Action::Keep,
            bytes: 0,
            pending: 0,
        }
    }

    fn then(self, next: Self) -> Self {
        Self {
            end: next.end,
            inherited: match self.inherited {
                Action::Keep => next.inherited,
                other => other,
            },
            bytes: self.bytes + next.bytes + self.applied_by(next),
            pending: next.pending
                + if next.inherited == Action::Keep {
                    self.pending
                } else {
                    0
                },
        }
    }

    fn applied_by(self, next: Self) -> usize {
        if next.inherited == Action::Apply {
            self.pending
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Gap,
    Heading,
    Plain,
    Item(Marker),
}

#[derive(Clone, Copy, Debug)]
struct Row {
    kind: Kind,
    source: &'static str,
    html: &'static str,
}

impl Row {
    fn step(self, previous: Context) -> Effect {
        use Action::{Apply, Forget, Keep};
        use Context::{List, Paragraph, Root};
        let body = self.html.len();
        let (end, inherited, bytes, pending) = match (self.kind, previous) {
            (Kind::Gap, List { marker, loose, .. }) => (
                List {
                    marker,
                    loose,
                    gap: true,
                },
                Keep,
                0,
                0,
            ),
            (Kind::Gap, _) => (Root, Forget, 0, 0),
            (Kind::Heading, _) => (Root, Forget, body, 0),
            (Kind::Plain, Paragraph | List { gap: false, .. }) => (previous, Keep, 1 + body, 0),
            (Kind::Plain, _) => (
                Paragraph,
                Forget,
                PARAGRAPH.len() + body + END_PARAGRAPH.len(),
                0,
            ),
            (Kind::Item(marker), _) => {
                let same = matches!(previous, List { marker: m, .. } if m == marker);
                let loose =
                    same && matches!(previous, List { loose: true, .. } | List { gap: true, .. });
                let inherited = if !same || matches!(previous, List { loose: true, .. }) {
                    Forget
                } else if loose {
                    Apply
                } else {
                    Keep
                };
                let shell = if same { 0 } else { LIST_SHELL };
                let bytes = shell + ITEM.len() + body + END_ITEM.len();
                (
                    List {
                        marker,
                        loose,
                        gap: false,
                    },
                    inherited,
                    bytes + if loose { LOOSE_EXTRA } else { 0 },
                    if loose { 0 } else { LOOSE_EXTRA },
                )
            }
        };
        Effect {
            end,
            inherited,
            bytes,
            pending,
        }
    }

    fn write(self, previous: Context, suffix: &Summary, out: &mut String) {
        if self.kind == Kind::Gap {
            return;
        }
        let end = self.step(previous).end;
        let continues = suffix.first == Some(Kind::Plain);
        match end {
            Context::Root => out.push_str(self.html),
            Context::Paragraph => {
                out.push_str(if previous == Context::Paragraph {
                    "\n"
                } else {
                    PARAGRAPH
                });
                out.push_str(self.html);
                if !continues {
                    out.push_str(END_PARAGRAPH);
                }
            }
            Context::List { marker, loose, .. } => {
                let final_loose = loose || suffix.effect(end).inherited == Action::Apply;
                if self.kind == Kind::Plain {
                    out.push('\n');
                } else {
                    if !matches!(previous, Context::List { marker: m, .. } if m == marker) {
                        out.push_str(LIST);
                    }
                    out.push_str(ITEM);
                    if final_loose {
                        out.push_str(LOOSE_OPEN);
                    }
                }
                out.push_str(self.html);
                if !continues {
                    if final_loose {
                        out.push_str(END_PARAGRAPH);
                    }
                    out.push_str(END_ITEM);
                    if suffix.visible != Some(Kind::Item(marker)) {
                        out.push_str(END_LIST);
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Open,
    Reset,
    Item(Marker),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Summary {
    first: Option<Kind>,
    visible: Option<Kind>,
    gate: Gate,
    root: Effect,
    extra: usize,
    fresh: Action,
    survives: bool,
}

impl Summary {
    fn build(
        first: Option<Kind>,
        visible: Option<Kind>,
        gate: Gate,
        lookup: impl Fn(Context) -> Effect,
    ) -> Self {
        let root = lookup(Context::Root);
        let mut summary = Self {
            first,
            visible,
            gate,
            root,
            extra: 0,
            fresh: Action::Forget,
            survives: false,
        };
        if let Gate::Item(marker) = gate {
            let tight = lookup(Context::List {
                marker,
                loose: false,
                gap: false,
            });
            let loose = lookup(Context::List {
                marker,
                loose: true,
                gap: false,
            });
            let ordinary = root.bytes - summary.discount() - LIST_SHELL;
            summary.fresh = tight.inherited;
            summary.survives = loose.end != root.end;
            summary.extra = loose.bytes - ordinary;
        }
        summary
    }

    fn discount(&self) -> usize {
        if self.first == Some(Kind::Plain) {
            SOFT_DISCOUNT
        } else {
            0
        }
    }

    fn leaf(row: Option<Row>) -> Self {
        let first = row.map(|r| r.kind);
        let visible = first.filter(|kind| *kind != Kind::Gap);
        let gate = match first {
            Some(Kind::Item(marker)) => Gate::Item(marker),
            Some(Kind::Heading) => Gate::Reset,
            _ => Gate::Open,
        };
        Self::build(first, visible, gate, |q| match row {
            Some(row) => row.step(q),
            None => Effect::identity(q),
        })
    }

    fn effect(&self, start: Context) -> Effect {
        use Action::{Apply, Forget, Keep};
        use Context::{List, Paragraph, Root};
        if self.first.is_none() {
            return Effect::identity(start);
        }
        let plain = self.first == Some(Kind::Plain);
        if start == Root || (plain && matches!(start, List { gap: true, .. })) {
            return self.root;
        }
        let ordinary = Effect {
            bytes: self.root.bytes - self.discount(),
            ..self.root
        };
        match (self.gate, start) {
            (Gate::Open, List { marker, loose, .. }) => Effect {
                end: List {
                    marker,
                    loose,
                    gap: self.root.end == Root,
                },
                inherited: Keep,
                ..ordinary
            },
            (Gate::Open, Paragraph) if self.root.end == Paragraph => Effect {
                inherited: Keep,
                ..ordinary
            },
            (Gate::Item(m), List { marker, loose, gap }) if m == marker => {
                let inherited = if loose {
                    Forget
                } else if gap {
                    Apply
                } else {
                    self.fresh
                };
                let force = loose || inherited == Apply;
                let mut result = Effect {
                    bytes: ordinary.bytes - LIST_SHELL + if force { self.extra } else { 0 },
                    inherited,
                    ..ordinary
                };
                if force && self.survives {
                    let List { gap, .. } = self.root.end else {
                        unreachable!()
                    };
                    result.end = List {
                        marker,
                        loose: true,
                        gap,
                    };
                    result.pending = 0;
                }
                result
            }
            _ => ordinary,
        }
    }

    fn then(&self, after: &Self) -> Self {
        let gate = match self.gate {
            Gate::Open
                if self.first.is_some()
                    && self.root.end == Context::Root
                    && after.first == Some(Kind::Plain) =>
            {
                Gate::Reset
            }
            Gate::Open => after.gate,
            other => other,
        };
        Self::build(
            self.first.or(after.first),
            self.visible.or(after.visible),
            gate,
            |start| {
                let current = self.effect(start);
                current.then(after.effect(current.end))
            },
        )
    }

    fn offset(&self, suffix: &Self) -> usize {
        let prefix = self.effect(Context::Root);
        let next = suffix.effect(prefix.end);
        let bytes = prefix.bytes + prefix.applied_by(next);
        let plain = suffix.first == Some(Kind::Plain);
        let deferred = match prefix.end {
            Context::Paragraph if plain => END_PARAGRAPH.len(),
            Context::List {
                loose, gap: false, ..
            } if plain => {
                let final_loose = loose || next.inherited == Action::Apply;
                END_LIST.len() + END_ITEM.len() + if final_loose { END_PARAGRAPH.len() } else { 0 }
            }
            Context::List { marker, .. } if suffix.visible == Some(Kind::Item(marker)) => {
                END_LIST.len()
            }
            _ => 0,
        };
        bytes - deferred
    }
}

struct Index {
    rows: Vec<Option<Row>>,
    nodes: Vec<Summary>,
    base: usize,
}

impl Index {
    fn new(rows: &[Row]) -> Self {
        let base = rows.len().next_power_of_two();
        let mut nodes = vec![Summary::leaf(None); 2 * base];
        for (i, row) in rows.iter().enumerate() {
            nodes[base + i] = Summary::leaf(Some(*row));
        }
        for i in (1..base).rev() {
            nodes[i] = nodes[2 * i].then(&nodes[2 * i + 1]);
        }
        Self {
            rows: rows.iter().copied().map(Some).collect(),
            nodes,
            base,
        }
    }

    fn replace(&mut self, pos: usize, row: Option<Row>) {
        self.rows[pos] = row;
        let mut i = self.base + pos;
        self.nodes[i] = Summary::leaf(row);
        while i > 1 {
            i /= 2;
            self.nodes[i] = self.nodes[2 * i].then(&self.nodes[2 * i + 1]);
        }
    }

    fn range(&self, span: Range<usize>) -> Summary {
        assert!(span.start <= span.end && span.end <= self.rows.len());
        let mut a = span.start + self.base;
        let mut b = span.end + self.base;
        let mut left = Summary::leaf(None);
        let mut right = Summary::leaf(None);
        while a < b {
            if a & 1 == 1 {
                left = left.then(&self.nodes[a]);
                a += 1;
            }
            if b & 1 == 1 {
                b -= 1;
                right = self.nodes[b].then(&right);
            }
            a /= 2;
            b /= 2;
        }
        left.then(&right)
    }

    fn offset(&self, row: usize) -> usize {
        self.range(0..row).offset(&self.range(row..self.rows.len()))
    }

    fn html(&self, span: Range<usize>) -> String {
        let mut output = String::new();
        self.visit(
            1,
            0..self.base,
            span,
            Context::Root,
            &Summary::leaf(None),
            &mut output,
        );
        output
    }

    fn visit(
        &self,
        node: usize,
        part: Range<usize>,
        target: Range<usize>,
        before: Context,
        after: &Summary,
        output: &mut String,
    ) {
        if target.is_empty() || part.end <= target.start || target.end <= part.start {
            return;
        }
        if node >= self.base {
            if let Some(row) = self.rows[part.start] {
                row.write(before, after, output);
            }
            return;
        }
        let mid = (part.start + part.end) / 2;
        self.visit(
            2 * node,
            part.start..mid,
            target.clone(),
            before,
            &self.nodes[2 * node + 1].then(after),
            output,
        );
        self.visit(
            2 * node + 1,
            mid..part.end,
            target,
            self.nodes[2 * node].effect(before).end,
            after,
            output,
        );
    }
}

const GAP: Row = Row {
    kind: Kind::Gap,
    source: "",
    html: "",
};
const PLAIN: Row = Row {
    kind: Kind::Plain,
    source: "a",
    html: "a",
};
const HEADING: Row = Row {
    kind: Kind::Heading,
    source: "# h",
    html: "<h1>h</h1>\n",
};
const MINUS: Row = Row {
    kind: Kind::Item(Marker::Minus),
    source: "- b",
    html: "b",
};
const PLUS: Row = Row {
    kind: Kind::Item(Marker::Plus),
    source: "+ c",
    html: "c",
};
const STAR: Row = Row {
    kind: Kind::Item(Marker::Star),
    source: "* d",
    html: "d",
};
const TAGGED_HEADING: Row = Row {
    kind: Kind::Heading,
    source: "## <kbd>F</kbd> 查找",
    html: "<h2><kbd>F</kbd> 查找</h2>\n",
};
const RICH: Row = Row {
    kind: Kind::Plain,
    source: "请查看 **站名** 和 [换乘](/map)。",
    html: "请查看 <strong>站名</strong> 和 <a href=\"/map\">换乘</a>。",
};
const STYLED: Row = Row {
    kind: Kind::Item(Marker::Minus),
    source: "- `a` *b* <kbd>x</kbd>",
    html: "<code>a</code> <em>b</em> <kbd>x</kbd>",
};

fn source(rows: &[Option<Row>], eol: &str) -> String {
    let mut text = String::new();
    for row in rows.iter().flatten() {
        text.push_str(row.source);
        text.push_str(eol);
    }
    text
}

fn verify(index: &Index, eol: &str) {
    let n = index.rows.len();
    let markdown = source(&index.rows, eol);
    let full = to_html(&markdown).unwrap();
    assert_eq!(
        index.nodes[1].effect(Context::Root).bytes,
        full.len(),
        "{markdown:?}"
    );
    assert_eq!(index.html(0..n), full, "{markdown:?}");
    let cuts: Vec<_> = (0..=n).map(|i| index.offset(i)).collect();
    assert_eq!(cuts[0], 0);
    assert_eq!(cuts[n], full.len());
    for i in 0..=n {
        for j in i..=n {
            let left = index.range(0..i);
            let middle = index.range(i..j);
            let right = index.range(j..n);
            for state in 0..STATES {
                let start = Context::at(state);
                let mut expected = Effect::identity(start);
                for row in index.rows[i..j].iter().flatten() {
                    expected = expected.then(row.step(expected.end));
                }
                assert_eq!(
                    middle.effect(start),
                    expected,
                    "{markdown:?} {i}..{j} {start:?}"
                );
            }
            assert_eq!(left.then(&middle).then(&right), index.nodes[1]);
            assert_eq!(left.then(&middle.then(&right)), index.nodes[1]);
            assert_eq!(
                index.html(i..j),
                full[cuts[i]..cuts[j]],
                "{markdown:?} {i}..{j}"
            );
            let standalone = to_html(&source(&index.rows[i..j], eol)).unwrap();
            assert_eq!(
                middle.effect(Context::Root).bytes,
                standalone.len(),
                "{markdown:?} {i}..{j}"
            );
        }
    }
}

#[test]
fn every_cut_has_the_same_summary_and_the_correct_contextual_bytes() {
    let choices = [GAP, HEADING, PLAIN, MINUS, PLUS, STAR];
    for width in 0..=4 {
        for mut digits in 0..choices.len().pow(width) {
            let rows = (0..width)
                .map(|_| {
                    let row = choices[digits % choices.len()];
                    digits /= choices.len();
                    row
                })
                .collect::<Vec<_>>();
            verify(&Index::new(&rows), "\n");
        }
    }
}

#[test]
fn a_late_blank_reprices_earlier_items_but_only_once() {
    let mut index = Index::new(&[MINUS, GAP, MINUS, GAP, MINUS]);
    let all = index.html(0..5);
    verify(&index, "\n");
    index.replace(1, None);
    verify(&index, "\n");
    assert_eq!(index.html(0..5), all);
    index.replace(3, None);
    verify(&index, "\n");
    assert_eq!(index.html(0..5).len() + 3 * LOOSE_EXTRA, all.len());
    index.replace(1, Some(GAP));
    verify(&index, "\n");
    assert_eq!(index.html(0..5), all);
}

#[test]
fn a_line_break_element_consumes_the_following_separator() {
    assert_eq!(to_html("a<br>\nb\n").unwrap(), "<p>a<br />\nb</p>\n");
}

#[test]
fn headings_lazy_continuations_and_marker_changes() {
    for eol in ["\n", "\r\n"] {
        let mut index = Index::new(&[
            TAGGED_HEADING,
            RICH,
            GAP,
            STYLED,
            RICH,
            GAP,
            MINUS,
            PLAIN,
            STAR,
            GAP,
            PLUS,
            RICH,
        ]);
        verify(&index, eol);
        for next in [
            Some(PLUS),
            Some(PLAIN),
            None,
            Some(GAP),
            Some(TAGGED_HEADING),
            Some(STYLED),
        ] {
            index.replace(6, next);
            verify(&index, eol);
        }
    }
}

#[test]
fn three_lengths_vary_independently_at_fixed_source_size() {
    const FIRST: Row = Row {
        kind: Kind::Item(Marker::Minus),
        source: "- a",
        html: "a",
    };
    const A: Row = Row {
        kind: Kind::Item(Marker::Plus),
        source: "+ a",
        html: "a",
    };
    const B: Row = Row {
        kind: Kind::Item(Marker::Star),
        source: "* a",
        html: "a",
    };
    let k = 4;
    let n = 3 * k + 1;
    let left = "- x\n\n- y\n";
    let right = "\n- z\n";
    let mut probes = std::collections::BTreeSet::new();
    for j in 1..=k {
        for r in 1..=k {
            for t in 1..=k {
                let mut rows = vec![FIRST; n];
                let last_a = n - r - t;
                rows[j..=last_a].fill(A);
                for step in 1..t {
                    rows[last_a + step] = if step % 2 == 1 { B } else { A };
                }
                let index = Index::new(&rows);
                let text = source(&index.rows, "\n");
                let summary = &index.nodes[1];
                assert_eq!(text.len(), 4 * n);
                let full = to_html(&text).unwrap().len();
                let prepend =
                    to_html(&format!("{left}{text}")).unwrap().len() - to_html(left).unwrap().len();
                let append = to_html(&format!("{text}{right}")).unwrap().len() - full;
                assert_eq!(full, 11 * n + (t + 2) * LIST_SHELL);
                assert_eq!(prepend, full - LIST_SHELL + LOOSE_EXTRA * j);
                assert_eq!(
                    append,
                    ITEM.len() + 1 + END_ITEM.len() + LOOSE_EXTRA * (r + 1)
                );
                assert_eq!(summary.root.bytes, full);
                assert_eq!(summary.extra, LOOSE_EXTRA * j);
                assert_eq!(summary.root.pending, LOOSE_EXTRA * r);
                assert!(probes.insert((full, prepend, append)));
            }
        }
    }
    assert_eq!(probes.len(), k.pow(3));
}

#[test]
fn tagged_heading_fixture_keeps_the_whole_prefix_when_the_list_changes() {
    const ITEM_ROW: Row = Row {
        kind: Kind::Item(Marker::Minus),
        source: "- item",
        html: "item",
    };
    const NEXT_ROW: Row = Row {
        kind: Kind::Item(Marker::Minus),
        source: "- next",
        html: "next",
    };
    for count in [1, 512] {
        let mut rows = [TAGGED_HEADING, RICH, GAP].repeat(count);
        let cut = rows.len();
        rows.extend([ITEM_ROW, GAP, NEXT_ROW, GAP]);
        let mut index = Index::new(&rows);
        let before = index.html(0..cut);
        for gap in [Some(GAP), None, Some(GAP)] {
            index.replace(cut + 1, gap);
            let markdown = source(&index.rows, "\n");
            let full = to_html(&markdown).unwrap();
            assert_eq!(index.nodes[1].root.bytes, full.len());
            assert_eq!(index.offset(cut), before.len());
            assert_eq!(index.html(cut..rows.len()), full[before.len()..]);
            assert!(full.starts_with(&before));
        }
    }
}

fn open_tight_bytes(html: &str) -> usize {
    html.strip_suffix(END_LIST)
        .unwrap()
        .strip_suffix(END_ITEM)
        .unwrap()
        .len()
}

#[test]
fn a_tight_payload_can_change_at_every_old_byte_offset() {
    let body = "aaaabbbb".repeat(4);
    let separate = to_html(&format!("- {body}\n\n+ z")).unwrap();
    let loose = to_html(&format!("- {body}\n\n- z")).unwrap();
    let common = separate
        .bytes()
        .zip(loose.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    assert_eq!(common, LIST.len() + ITEM.len());
    let old = common..common + body.len();
    assert_eq!(&separate[old.clone()], body.as_str());
    assert!(body.bytes().zip(loose[old].bytes()).all(|(a, b)| a != b));
}

#[test]
fn every_interior_blank_can_change_the_first_item() {
    for blanks in [4, 5, 8, 64] {
        let original = format!("- a\n{}- b", "\n".repeat(blanks));
        let loose = to_html(&original).unwrap();
        let prefix = LIST.len() + ITEM.len();
        assert_eq!(loose.as_bytes()[prefix], b'\n');
        let candidates = 1..blanks - 2;
        assert_eq!(candidates.len(), original.len() - 10);
        for index in candidates {
            let mut changed = original.clone();
            let at = "- a\n".len() + index;
            changed.replace_range(at..at + 1, "x");
            let separate = to_html(&changed).unwrap();
            assert_eq!(&separate[..prefix], &loose[..prefix]);
            assert_eq!(separate.as_bytes()[prefix], b'a');
            assert_eq!(separate.matches(LIST).count(), 2);
            assert!(separate.contains("<p>x</p>"));
        }
    }
}

#[test]
fn loose_fixture_counts_equal_bytes_at_fixed_offsets() {
    for marker in ["- ", "*   ", "+    "] {
        let indent = " ".repeat(marker.len());
        let items = format!("{marker}站点 *东门*\n{indent}行车时间\n").repeat(512);
        let tight = to_html(&items).unwrap();
        let loose = to_html(&format!("{items}\n{marker}末班车\n")).unwrap();
        let equal = tight
            .bytes()
            .zip(loose.bytes())
            .filter(|(a, b)| a == b)
            .count();
        let both = tight.len() + loose.len();
        assert_eq!((tight.len(), loose.len(), equal), (23_051, 27_687, 1_369));
        assert_eq!(both - equal, 49_369);
        assert_eq!((10_000 * equal + both / 2) / both, 270);
        assert_eq!(open_tight_bytes(&tight), 23_039);
    }
}

#[test]
fn open_list_replay_model_attains_the_write_bounds() {
    let old = Row {
        source: "- `&`",
        html: "<code>&amp;</code>",
        ..MINUS
    };
    let before = to_html(old.source).unwrap();
    let discarded = open_tight_bytes(&before);
    let index = Index::new(&[old, GAP, MINUS]);
    let complete = format!("{}\n\n{}", old.source, MINUS.source);
    let loose = to_html(&complete).unwrap();
    assert_eq!(index.html(0..3), loose);
    let first = index.html(0..1);
    let open = first
        .strip_suffix(END_ITEM)
        .unwrap()
        .strip_suffix(END_PARAGRAPH)
        .unwrap();
    let bare = format!("{}\n\n- ", old.source);
    let rejected = format!("{bare}_");
    let until_marker = to_html(&rejected).unwrap().find('_').unwrap();
    assert_eq!(until_marker, first.len() + ITEM.len() + LOOSE_OPEN.len());
    assert_eq!(discarded, 6 * bare.len() - 27);
    assert_eq!(discarded + open.len(), 12 * bare.len() - 50);
    assert_eq!(discarded + until_marker, 12 * rejected.len() - 43);
    assert_eq!((complete.len(), loose.len(), discarded), (10, 68, 27));
    let total = loose.len() + discarded;
    assert_eq!(total, 12 * complete.len() - 25);
    assert!(7 * total > 53 * (complete.len() + 2));
}

#[test]
fn later_gap_attains_the_tighter_replay_bounds() {
    let rows = "- `&`\n- `&`";
    let discarded = open_tight_bytes(&to_html(rows).unwrap());
    let marker = format!("{rows}\n\n- ");
    assert_eq!(discarded, 6 * marker.len() - 35);
    let source = marker + "b";
    let loose = to_html(&source).unwrap();
    assert_eq!((source.len(), discarded, loose.len()), (16, 55, 105));
    assert_eq!(discarded + loose.len(), 12 * source.len() - 32);
}

#[test]
fn the_first_gap_changes_trial_cost_even_for_identical_html() {
    let early = "- a\n\n- b\n- c";
    let late = "- a\n- b\n\n- c";
    assert_eq!(early.len(), late.len());
    assert_eq!(to_html(early).unwrap(), to_html(late).unwrap());
    for (text, expected) in [(early, 10), (late, 21)] {
        let (prefix, _) = text.split_once("\n\n").unwrap();
        assert_eq!(open_tight_bytes(&to_html(prefix).unwrap()), expected);
    }
}

#[test]
fn a_literal_gap_and_matching_marker_are_only_a_prediction() {
    let loose = to_html("- a\n\n- b").unwrap();
    for input in ["-  a\n\n- b", "- a\n \n- b", "- a\r\n\n\r\n- b"] {
        assert_eq!(to_html(input).unwrap(), loose);
    }
    assert_eq!(
        to_html("- a\n\n  b").unwrap(),
        "<ul>\n<li>\n<p>a</p>\n<p>b</p>\n</li>\n</ul>\n"
    );
    assert_eq!(
        to_html("- a\n\n- - -").unwrap(),
        "<ul>\n<li>a</li>\n</ul>\n<hr />\n"
    );
}
