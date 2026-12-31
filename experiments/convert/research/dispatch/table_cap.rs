use blunt_convert::{Error, to_html};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::ops::Range;

#[test]
#[ignore = "pulldown-cmark 0.13.6 returns an inverted row span in release"]
fn table_cell_limit_keeps_the_root_open_and_revisits_the_last_line() {
    assert!(!cfg!(debug_assertions), "run with --release");
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for (width, rows, overflow) in [(2, 1, false), (513, 512, true)] {
        let mut source = format!("[h]: /{}\n\n", "u".repeat(49_999));
        let table = source.len();
        source.push_str(&"h|".repeat(width - 1));
        source.push_str("h\n");
        source.push_str(&"-|".repeat(width - 1));
        source.push_str("-\n");
        source.push_str(&format!("{}\n", "p".repeat(80)).repeat(rows));
        let last = source.len();
        source.push_str(" x <code>[x](z:z)</code> [h]");
        let end = source.len();
        assert!(end < 100_000);
        let mut stack = Vec::<(TagEnd, Range<usize>)>::new();
        let mut filled = 0;
        let mut roots = 0;
        let mut last_rows = 0;
        let mut outside_row = 0;
        let mut revisits = 0;
        let mut hidden = 0;
        let mut charged = 0;
        for (event, span) in Parser::new_ext(&source, options).into_offset_iter() {
            assert!(
                table <= span.start && span.start <= end && table <= span.end && span.end <= end
            );
            if stack.is_empty() {
                roots += 1;
                assert!(matches!(&event, Event::Start(Tag::Table(_))));
                assert_eq!(span, table..end);
            }
            match event {
                Event::Start(tag) => {
                    match &tag {
                        Tag::TableRow if span.start == last + 1 => {
                            last_rows += 1;
                            assert_eq!(span.end, if overflow { last } else { end });
                        }
                        Tag::TableCell => {
                            let (parent, row) = stack.last().unwrap();
                            filled += usize::from(span.is_empty());
                            if span.end > row.end {
                                assert_eq!(*parent, TagEnd::TableRow);
                                assert_eq!(span, last + 1..end);
                                outside_row += 1;
                            }
                        }
                        Tag::Paragraph => {
                            assert_eq!(stack.len(), 1);
                            assert_eq!(span, last + 1..end);
                            revisits += 1;
                        }
                        Tag::Link { dest_url, .. } if dest_url.as_ref() == "z:z" => hidden += 1,
                        Tag::Link { dest_url, .. } => {
                            assert_eq!(span, end - 3..end);
                            assert_eq!(dest_url.len(), 50_000);
                            charged += 1;
                        }
                        _ => {}
                    }
                    stack.push((tag.to_end(), span));
                }
                Event::End(tag) => assert_eq!(stack.pop(), Some((tag, span))),
                _ => {}
            }
        }
        let extra = usize::from(overflow);
        assert!(stack.is_empty());
        assert_eq!((roots, last_rows), (1, 1));
        assert_eq!(filled, if overflow { 1 << 18 } else { 2 });
        assert_eq!((outside_row, revisits), (extra, extra));
        assert_eq!((hidden, charged), (1 + extra, 1 + extra));

        let result = to_html(&source);
        if overflow {
            assert_eq!(result.err(), Some(Error::Expansion));
        } else {
            assert!(result.unwrap().contains("<code>[x](z:z)</code> <a href="));
        }
    }
}
