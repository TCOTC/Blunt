use std::collections::BTreeMap;
use unicase::UniCase;

pub(super) enum Role {
    Paragraph(BTreeMap<String, usize>),
    Definitions(BTreeMap<String, String>),
    Fence { owner: usize, open: bool },
}

impl Role {
    pub(super) fn outgoing(&self) -> Option<usize> {
        match self {
            Self::Fence { owner, open: true } => Some(*owner),
            _ => None,
        }
    }
}

fn key(s: &str) -> Option<String> {
    (!s.is_empty() && s.len() <= 64 && s.chars().all(char::is_alphanumeric))
        .then(|| UniCase::new(s).to_folded_case())
}

fn definition_fields(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix('[')?.split_once("]: /")
}

pub(super) fn same_winner(before: Option<&str>, after: Option<&str>) -> bool {
    if before == after {
        return true;
    }
    let (Some(a), Some(b)) = (before, after) else {
        return false;
    };
    a.len() == b.len()
        && matches!(
            (definition_fields(a), definition_fields(b)),
            (Some((_, left)), Some((_, right))) if left == right
        )
}

fn definition(line: &str) -> Option<(String, String)> {
    let (label, target) = definition_fields(line)?;
    let path = match target.split_once(' ') {
        Some((path, title)) => {
            let title = title.strip_prefix('"')?.strip_suffix('"')?;
            if title
                .chars()
                .any(|c| c.is_ascii() && !(c.is_alphanumeric() || c == ' '))
            {
                return None;
            }
            path
        }
        None => target,
    };
    if path.is_empty() || !path.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some((key(label)?, line.to_owned()))
}

pub(super) fn classify(i: usize, source: &str, incoming: Option<usize>) -> Option<Role> {
    let text = source.strip_suffix('\n').unwrap_or(source);
    if text.is_empty() || text.contains(['\r', '\0']) || text.contains("\n\n") {
        return None;
    }
    if incoming.is_some() || text.starts_with("```\n") || text == "```" {
        let mut lines = text.split('\n').peekable();
        if incoming.is_none() {
            lines.next();
        }
        let mut open = true;
        while let Some(line) = lines.next() {
            if line.trim_start().starts_with("```") {
                if line != "```" || lines.peek().is_some() {
                    return None;
                }
                open = false;
            }
        }
        return Some(Role::Fence {
            owner: incoming.unwrap_or(i),
            open,
        });
    }
    if text.contains("]:") {
        let mut definitions = BTreeMap::new();
        for line in text.lines() {
            let (key, raw) = definition(line)?;
            definitions.entry(key).or_insert(raw);
        }
        return Some(Role::Definitions(definitions));
    }
    let first = text.chars().next()?;
    if !(first.is_alphabetic() || matches!(first, '[' | '!'))
        || text
            .chars()
            .any(|c| c.is_ascii() && !(c.is_alphanumeric() || " []!*".contains(c)))
    {
        return None;
    }
    let mut keys = BTreeMap::new();
    let mut rest = text;
    while let Some((_, suffix)) = rest.split_once('[') {
        let (label, after) = suffix.split_once(']')?;
        *keys.entry(key(label)?).or_default() += 1;
        rest = after;
    }
    Some(Role::Paragraph(keys))
}
