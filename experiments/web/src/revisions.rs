use pulldown_cmark::{BrokenLink, Options, Parser, html};
use std::collections::{HashMap, HashSet};
use unicase::UniCase;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

struct Target {
    url: String,
    title: String,
}

struct Paragraph {
    source: String,
    html: String,
    missing: HashSet<String>,
    queued: bool,
}

#[derive(Default)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Revisions {
    definitions: HashMap<String, Target>,
    waiting: HashMap<String, HashSet<u32>>,
    paragraphs: HashMap<u32, Paragraph>,
    next: u32,
    queue: Vec<u32>,
    unsorted: bool,
    visited: usize,
}

fn resolve(source: &str, definitions: &HashMap<String, Target>) -> (String, HashSet<String>) {
    let mut missing = HashSet::new();
    let lookup = |link: BrokenLink<'_>| {
        let key = UniCase::new(link.reference.as_ref()).to_folded_case();
        if let Some(target) = definitions.get(&key) {
            Some((target.url.as_str().into(), target.title.as_str().into()))
        } else {
            missing.insert(key);
            None
        }
    };
    let parser = Parser::new_with_broken_link_callback(source, Options::empty(), Some(lookup));
    let mut output = String::with_capacity(source.len());
    html::push_html(&mut output, parser);
    (output, missing)
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Revisions {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn paragraph(&mut self, source: &str) -> Result<String, String> {
        let id = self.next;
        self.next = id.checked_add(1).ok_or("段落编号超出范围")?;
        let (html, missing) = resolve(source, &self.definitions);
        if !missing.is_empty() {
            for key in &missing {
                self.waiting.entry(key.clone()).or_default().insert(id);
            }
            self.paragraphs.insert(
                id,
                Paragraph {
                    source: source.to_owned(),
                    html: html.clone(),
                    missing,
                    queued: false,
                },
            );
        }
        Ok(html)
    }

    pub fn define(&mut self, source: &str) -> bool {
        let parser = Parser::new(source);
        let mut entries = parser.reference_definitions().iter();
        let Some((label, def)) = entries.next() else {
            return false;
        };
        if entries.next().is_some()
            || !source[..def.span.start].trim().is_empty()
            || !source[def.span.end..].trim().is_empty()
        {
            return false;
        }
        let key = UniCase::new(label).to_folded_case();
        if self.definitions.contains_key(&key) {
            return false;
        }
        if let Some(waiting) = self.waiting.remove(&key) {
            for id in waiting {
                let row = self.paragraphs.get_mut(&id).expect("waiting paragraph");
                if !row.queued {
                    row.queued = true;
                    self.queue.push(id);
                    self.unsorted = true;
                }
            }
        }
        self.definitions.insert(
            key,
            Target {
                url: def.dest.to_string(),
                title: def.title.as_deref().unwrap_or_default().to_owned(),
            },
        );
        true
    }

    pub fn visited(&self) -> usize {
        self.visited
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    pub fn retained(&self) -> usize {
        self.paragraphs.len()
    }

    pub fn flush(&mut self, limit: usize) -> Result<Vec<u8>, String> {
        let mut output = Vec::new();
        self.visited = self.queue.len().min(limit);
        if self.unsorted {
            self.queue.sort_unstable_by(|a, b| b.cmp(a));
            self.unsorted = false;
        }
        for _ in 0..self.visited {
            let id = *self.queue.last().expect("pending revision");
            let row = self.paragraphs.get_mut(&id).expect("queued paragraph");
            let (html, missing) = resolve(&row.source, &self.definitions);
            let len = u32::try_from(html.len()).map_err(|_| "段落输出过长")?;
            self.queue.pop();
            for key in row.missing.difference(&missing) {
                if let Some(ids) = self.waiting.get_mut(key) {
                    ids.remove(&id);
                    if ids.is_empty() {
                        self.waiting.remove(key);
                    }
                }
            }
            for key in missing.difference(&row.missing) {
                self.waiting.entry(key.clone()).or_default().insert(id);
            }
            if html != row.html {
                output.extend(id.to_le_bytes());
                output.extend(len.to_le_bytes());
                output.extend(html.as_bytes());
                row.html = html;
            }
            if missing.is_empty() {
                self.paragraphs.remove(&id);
            } else {
                row.queued = false;
                row.missing = missing;
            }
        }
        Ok(output)
    }
}
