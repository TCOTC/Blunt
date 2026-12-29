use allocation_counter::{AllocationInfo, measure};
use pulldown_cmark::{Event, Options, Parser, html};
use std::fmt;
use std::hint::black_box;

#[derive(Default)]
struct Sink {
    html: String,
    writes: usize,
}

impl fmt::Write for Sink {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.writes += 1;
        self.html.push_str(text);
        Ok(())
    }
}

fn memory<T>(operation: impl Fn() -> T) -> AllocationInfo {
    drop(black_box(operation()));
    let info = measure(|| drop(black_box(operation())));
    assert_eq!((info.count_current, info.bytes_current), (0, 0));
    info
}

fn contiguous(source: &str, flags: Options) -> Sink {
    let mut events = Parser::new_ext(source, flags).into_offset_iter().peekable();
    let merged = std::iter::from_fn(|| {
        let (event, mut span) = events.next()?;
        let Event::Text(text) = event else {
            return Some(event);
        };
        assert_eq!(text.as_ref(), &source[span.clone()]);
        while let Some((Event::Text(text), next)) = events.peek() {
            if next.start != span.end {
                break;
            }
            assert_eq!(text.as_ref(), &source[next.clone()]);
            span.end = next.end;
            drop(events.next());
        }
        Some(Event::Text(source[span].into()))
    });
    let mut sink = Sink::default();
    html::write_html_fmt(&mut sink, merged).unwrap();
    sink
}

fn sample(name: &str, n: usize, source: String, expected: String, counts: [usize; 3]) {
    let flags = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    let parser = || Parser::new_ext(black_box(source.as_str()), flags);
    let direct = || {
        let mut out = String::with_capacity(source.len());
        html::push_html(&mut out, parser());
        out
    };
    let blunt = || blunt_convert::to_html(black_box(&source)).unwrap();
    assert_eq!(direct(), expected, "{name} {n} pulldown");
    assert_eq!(blunt(), expected, "{name} {n} blunt");

    let mut seen = [0; 3];
    let events = parser().inspect(|event| match event {
        Event::Text(_) => seen[0] += 1,
        Event::InlineHtml(_) => seen[1] += 1,
        Event::Code(_) => seen[2] += 1,
        _ => {}
    });
    let mut sink = Sink::default();
    html::write_html_fmt(&mut sink, events).unwrap();
    assert_eq!(sink.html, expected, "{name} {n} writer");
    assert_eq!(seen, counts, "{name} {n} events");
    let merged = contiguous(&source, flags);
    assert_eq!(merged.html, expected, "{name} {n} contiguous");
    let [text, tags, code] = seen;
    let consume = || {
        for event in parser() {
            drop(black_box(event));
        }
    };
    for (stage, info) in [
        ("tree", memory(parser)),
        ("events", memory(consume)),
        ("direct", memory(direct)),
        ("blunt", memory(blunt)),
    ] {
        println!(
            "{name},{n},{},{},{text},{tags},{code},{},{},{stage},{},{},{}",
            source.len(),
            expected.len(),
            sink.writes,
            merged.writes,
            info.count_total,
            info.bytes_total,
            info.bytes_max
        );
    }
}

fn mismatch(n: usize) {
    for (name, unit, runs) in [
        ("mismatch", "*wait_ [stop ", 6),
        ("markers", "*wait_ xstop ", 4),
        ("brackets", "xwaity [stop ", 2),
        ("plain", "xwaity xstop ", 0),
    ] {
        let body = unit.repeat(n);
        sample(
            name,
            n,
            format!("**Plan** {body}`end`\n"),
            format!("<p><strong>Plan</strong> {body}<code>end</code></p>\n"),
            [runs * n + 2, 0, 1],
        );
    }
}

fn pseudo(n: usize) {
    for (name, invalid, valid) in [
        ("pseudo", true, true),
        ("invalid", true, false),
        ("valid", false, true),
        ("angles", false, false),
    ] {
        let (left, escaped) = if invalid {
            ("<kbd=Esc> <code?> ", "&lt;kbd=Esc&gt; &lt;code?&gt; ")
        } else {
            ("xkbd=Esc> xcode?> ", "xkbd=Esc&gt; xcode?&gt; ")
        };
        let (right, rendered) = if valid {
            ("<kbd>Enter</kbd> ", "<kbd>Enter</kbd> ")
        } else {
            ("xkbd>Enterx/kbd> ", "xkbd&gt;Enterx/kbd&gt; ")
        };
        let tags = 2 * n * usize::from(valid);
        sample(
            name,
            n,
            format!("按 {}完成\n", format!("{left}{right}").repeat(n)),
            format!(
                "<p>按 {}完成</p>\n",
                format!("{escaped}{rendered}").repeat(n)
            ),
            [1 + tags + 4 * n * usize::from(invalid), tags, 0],
        );
    }
}

fn ticks(n: usize) {
    let fence = "`".repeat(24);
    let half = "`".repeat(11);
    for (name, inner) in [
        ("ticks", "`".repeat(23)),
        ("no_inner", "z".repeat(23)),
        ("two_inner", format!("{half}z{half}")),
    ] {
        let body = format!("x{inner}y");
        let unit = format!("{fence}{body}{fence} ");
        let span = format!("<code>{body}</code> ");
        sample(
            name,
            n,
            format!("例 {}end\n", unit.repeat(n)),
            format!("<p>例 {}end</p>\n", span.repeat(n)),
            [1 + n, 0, n],
        );
    }
}

fn main() {
    println!(
        "case,n,input,output,text,tags,code,fmt_writes,merged_writes,stage,allocations,allocated,peak"
    );
    for n in [16, 64, 256, 1024] {
        mismatch(n);
        pseudo(n);
        ticks(n);
    }
    for n in [20, 21] {
        ticks(n);
    }
}
