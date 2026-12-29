use super::{Conflicts, Located, boundary, labels, resolve};
use crate::{Error, Output};
use pulldown_cmark::{Event, Options, Parser};
use std::borrow::Cow;
use std::ops::Range;

const FENCE: &str = "&#32;";
const MAX_PASSES: usize = 12;
type Edit = (Range<usize>, &'static str);

fn suspect(raw: &str, text: &str, changed: &[usize]) -> bool {
    if !text.contains("]:") {
        return false;
    }
    let mut edits = changed.iter().copied().peekable();
    let mut from = 0;
    for segment in text.split_inclusive("\n\n") {
        let end = from + segment.len();
        let mut rewritten = &raw[from..end] != segment;
        while edits.next_if(|&at| at < end).is_some() {
            rewritten = true;
        }
        if rewritten && segment.contains("]:") {
            return true;
        }
        from = end;
    }
    false
}

fn starts(
    before: &str,
    text: &str,
    edits: impl Iterator<Item = Edit>,
    options: Options,
) -> Vec<usize> {
    let mut first = true;
    let mut out = Vec::new();
    let mut shifts = edits.peekable();
    let mut delta = 0;
    for (event, range) in Parser::new_ext(before, options).into_offset_iter() {
        if boundary(&event) {
            first = true;
            continue;
        }
        if !std::mem::take(&mut first)
            || !matches!(
                before.as_bytes().get(range.start),
                Some(b'[' | b'"' | b'\'' | b'(')
            )
            || super::labels::escaped(before.as_bytes(), range.start)
        {
            continue;
        }
        while let Some((span, entity)) = shifts.next_if(|(span, _)| span.end <= range.start) {
            delta += entity.len() - span.len();
        }
        let at = range.start + delta;
        if text.as_bytes().get(at) == before.as_bytes().get(range.start) {
            out.push(at);
        }
    }
    out
}

fn protect(
    edits: impl Iterator<Item = Edit>,
    before: &str,
    raw: &str,
    masked: &mut Option<String>,
    changed: &mut Vec<usize>,
    options: Options,
) -> Option<String> {
    let text = masked.as_deref().unwrap_or(raw);
    if !suspect(raw, text, changed) {
        return None;
    }
    let mut hidden = starts(before, text, edits, options);
    hidden.first()?;
    let parser = Parser::new_ext(text, options);
    parser.reference_definitions().iter().next()?;
    let mut visible = parser
        .into_offset_iter()
        .filter(|(event, _)| !boundary(event) && !matches!(event, Event::End(_)))
        .map(|(_, range)| range)
        .peekable();
    hidden.retain(|at| {
        while visible.next_if(|r| r.end <= *at).is_some() {}
        visible.peek().is_none_or(|r| r.start > *at)
    });
    hidden.first()?;
    drop(visible);
    let guards = hidden.into_iter().map(|at| (at..at, FENCE));
    Some(rewrite(raw, masked, changed, guards))
}

pub(super) fn visible(
    raw: &str,
    changed: &[usize],
    event: &Event<'_>,
    range: &Range<usize>,
) -> bool {
    changed.is_empty()
        || range.len() != FENCE.len()
        || !matches!(event, Event::Text(text) if text.as_ref() == " ")
        || &raw[range.clone()] != FENCE
        || changed.binary_search(&range.start).is_err()
}

fn brackets<'s>(
    source: &'s str,
    labels: &'s [usize],
) -> impl ExactSizeIterator<Item = Edit> + Clone + 's {
    let mut from = 0;
    let bytes = source.as_bytes();
    labels.iter().map(move |&at| {
        let slash = bytes[at] == b'[' && bytes[from..at].ends_with(b"]\\");
        from = at + 1;
        let value = match bytes[at] {
            b'[' => "&#91;",
            b']' => "&#93;",
            _ => unreachable!(),
        };
        (at - usize::from(slash)..from, value)
    })
}

fn rewrite(
    source: &str,
    projected: &mut Option<String>,
    changed: &mut Vec<usize>,
    edits: impl ExactSizeIterator<Item = Edit>,
) -> String {
    let capacity = source.len() + edits.len() * 5;
    let mut out = String::with_capacity(capacity);
    let mut masked = projected.as_ref().map(|_| String::with_capacity(capacity));
    let mut previous = std::mem::take(changed).into_iter().peekable();
    changed.reserve(previous.len() + edits.len());
    let mut from = 0;
    for (span, entity) in edits {
        while let Some(pos) = previous.next_if(|&pos| pos < span.start) {
            changed.push(pos + (out.len() - from));
        }
        out.push_str(&source[from..span.start]);
        changed.push(out.len());
        out.push_str(entity);
        if let (Some(before), Some(after)) = (projected.as_deref(), &mut masked) {
            after.push_str(&before[from..span.start]);
            after.push_str(entity);
        }
        from = span.end;
    }
    changed.extend(previous.map(|pos| pos + (out.len() - from)));
    out.push_str(&source[from..]);
    if let (Some(before), Some(after)) = (projected.as_deref(), &mut masked) {
        after.push_str(&before[from..]);
    }
    *projected = masked;
    out
}

impl Conflicts {
    fn pending(&self) -> bool {
        self.code.pending()
            || !self.shield.is_empty()
            || !self.markers.is_empty()
            || !self.labels.is_empty()
    }

    fn advance(
        mut self,
        source: &mut Cow<'_, str>,
        projected: &mut Option<String>,
        changed: &mut Vec<usize>,
        options: Options,
    ) -> bool {
        let mask = self.code.mask(
            source,
            projected.as_deref(),
            &self.shield,
            !self.labels.is_empty(),
        );
        if mask.is_some() {
            self.labels.clear();
        } else {
            if !self.markers.is_empty() {
                self.labels = self.markers;
            }
            if self.labels.is_empty() {
                return false;
            }
            self.labels.sort_unstable();
            self.labels.dedup();
        }
        *projected = mask;
        let edits = brackets(source, &self.labels);
        let replacement = projected
            .is_none()
            .then(|| rewrite(source, projected, changed, edits.clone()));
        let raw = replacement.as_deref().unwrap_or(source);
        let protected = protect(edits, source, raw, projected, changed, options);
        if let Some(next) = protected.or(replacement) {
            *source = Cow::Owned(next);
        }
        true
    }
}

pub(crate) fn render<'a>(
    output: &mut Output,
    original_len: usize,
    source: &'a str,
    events: impl Iterator<Item = Located<'a>>,
    options: Options,
    references: bool,
) -> Result<(), Error> {
    let checkpoint = output.checkpoint();
    let mut current = Cow::Borrowed(source);
    let mut original = Some(events);
    let mut masked = None::<String>;
    let mut changed = Vec::new();
    for remaining in (0..MAX_PASSES).rev() {
        let mut conflicts = Conflicts::default();
        let result = if let Some(events) = original.take() {
            render_inline(
                output,
                original_len,
                resolve(source, events, &mut conflicts, None, &changed),
            )
        } else {
            let raw = references.then(labels::Recovery::default);
            let text = masked.as_deref().unwrap_or(&current);
            let mut placeholders = None;
            loop {
                let input = labels::retry(
                    &current,
                    text,
                    options,
                    raw.as_ref(),
                    &changed,
                    placeholders.as_deref(),
                );
                let result = render_inline(
                    output,
                    original_len,
                    resolve(&current, input, &mut conflicts, masked.as_deref(), &changed),
                );
                let Some(state) = raw.as_ref().filter(|state| state.exhausted.get()) else {
                    break result;
                };
                if placeholders.is_some() {
                    break result.and(Err(Error::Expansion));
                }
                placeholders = Some(state.placeholders(text).ok_or(Error::Expansion)?);
                state.exhausted.set(false);
                output.rewind(checkpoint);
                conflicts = Conflicts::default();
            }
        };
        if remaining == 0 && conflicts.pending() {
            break;
        }
        if !conflicts.advance(&mut current, &mut masked, &mut changed, options) {
            return result;
        }
        output.rewind(checkpoint);
    }
    Err(Error::AmbiguousInline)
}

fn render_inline<'a>(
    output: &mut Output,
    source_len: usize,
    mut input: impl Iterator<Item = Event<'a>>,
) -> Result<(), Error> {
    let result = crate::render(output, source_len, &mut input);
    if matches!(result, Err(Error::Destination)) {
        input.for_each(drop);
    }
    result
}
