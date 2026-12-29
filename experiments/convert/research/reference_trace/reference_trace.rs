#![forbid(unsafe_code)]

use allocation_counter::{AllocationInfo, measure};
use pulldown_cmark::observe;
use std::hint::black_box;

const SOURCE: &str = include_str!("../fixture.md");
const HTML: &str = include_str!("../fixture.html");

fn render(source: &str) -> AllocationInfo {
    measure(|| {
        let html = black_box(blunt_convert::to_html(black_box(source)).unwrap());
        assert_eq!(html, HTML);
    })
}

fn check(source: &str) {
    let control = render(source);
    observe::begin();
    let traced = render(source);
    let records = observe::finish();
    let rows: Vec<_> = records.into_iter().flatten().collect();
    for row in &rows {
        let i = row.info;
        println!(
            "{},{},{},{},{},{},{},{},{},{},{},{}",
            source.len(),
            row.stage,
            row.len,
            row.capacity,
            row.node_bytes,
            row.spine_bytes,
            i.count_total,
            i.bytes_total,
            i.bytes_current,
            i.bytes_max,
            traced.bytes_total,
            traced.bytes_max
        );
    }
    assert_eq!(
        control, traced,
        "observations changed allocation accounting"
    );
    assert_eq!((traced.count_current, traced.bytes_current), (0, 0));
    assert_eq!(rows.first().unwrap().stage, "init");
    let last = rows.last().unwrap();
    assert_eq!(last.stage, "first_pass");
    assert_eq!(rows[0].len, 1);
    assert_eq!(last.len, 4_865);
    let initial = &rows[0];
    assert_eq!(initial.capacity, source.len() / 32);
    assert_eq!(initial.info.count_total, 2);
    assert_eq!(
        initial.info.bytes_total,
        (initial.capacity * initial.node_bytes + source.len() + 8) as u64
    );
    if initial.capacity >= last.len {
        assert_eq!(initial.capacity, last.len);
        assert_eq!(rows.len(), 2);
        assert_eq!(last.capacity, initial.capacity);
        return;
    }
    let mut capacity = initial.capacity;
    let mut steps = rows[1..rows.len() - 1].chunks_exact(2);
    for pair in &mut steps {
        let (a, b) = (pair[0], pair[1]);
        assert_eq!((a.stage, b.stage), ("before", "after"));
        assert_eq!((a.len, b.len), (a.capacity, a.len + 1));
        assert_eq!(a.capacity, capacity);
        assert_eq!(b.capacity, a.capacity * 2);
        assert!(b.len <= last.len);
        capacity = b.capacity;
        assert_eq!(a.node_bytes, b.node_bytes);
        assert_eq!(b.info.count_total - a.info.count_total, 1);
        let old = (a.capacity * a.node_bytes) as u64;
        let new = (b.capacity * b.node_bytes) as u64;
        assert_eq!(b.info.bytes_total - a.info.bytes_total, new);
        assert_eq!(
            b.info.bytes_current - a.info.bytes_current,
            (new - old) as i64
        );
        assert_eq!(
            b.info.bytes_max,
            a.info.bytes_max.max(a.info.bytes_current as u64 + new)
        );
        if capacity == last.capacity {
            assert!(a.info.bytes_max < b.info.bytes_max);
            assert_eq!(b.info.bytes_max, traced.bytes_max);
        }
    }
    assert!(steps.remainder().is_empty());
    assert!(capacity > initial.capacity);
    assert_eq!(last.capacity, capacity);
}

fn main() {
    println!(
        "input,stage,len,capacity,node_bytes,spine_bytes,allocations,total,live,peak,final_total,final_peak"
    );
    assert_eq!(blunt_convert::to_html(SOURCE).unwrap(), HTML);
    for size in [
        SOURCE.len(),
        19_486,
        19_487,
        19_488,
        19_489,
        26_359,
        26_360,
        155_680,
    ] {
        let source = format!("{SOURCE}{}", "\n".repeat(size - SOURCE.len()));
        check(&source);
    }
}
