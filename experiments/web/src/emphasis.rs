use blunt_emphasis::{Paragraph, Policy};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Emphasis {
    parser: Paragraph,
    received: usize,
    grouped: bool,
}

#[wasm_bindgen]
impl Emphasis {
    #[wasm_bindgen(constructor)]
    pub fn new(grouped: bool) -> Self {
        Self {
            parser: Paragraph::new(Policy::Cjk),
            received: 0,
            grouped,
        }
    }

    pub fn stable_end(&self) -> usize {
        self.parser.stable_end()
    }

    pub fn stack_bytes(&self) -> usize {
        self.parser.stack_bytes()
    }

    pub fn push(&mut self, chunk: &str) -> Result<Option<Vec<u32>>, JsValue> {
        self.received = self
            .received
            .checked_add(chunk.len())
            .ok_or_else(|| JsValue::from_str("段落超出字节偏移范围"))?;
        let mut events = vec![];
        if self.grouped {
            self.parser.push_runs(chunk, |pair| {
                events.extend([pair.open as u32, pair.close as u32, pair.len as u32]);
            });
        } else {
            self.parser.push(chunk, |mark| {
                events.extend([mark.open as u32, mark.close as u32, mark.width as u32]);
            });
        }
        Ok((!events.is_empty()).then_some(events))
    }

    pub fn finish(self) -> Vec<u32> {
        let mut events = vec![];
        if self.grouped {
            self.parser.finish_runs(|pair| {
                events.extend([pair.open as u32, pair.close as u32, pair.len as u32]);
            });
        } else {
            self.parser.finish(|mark| {
                events.extend([mark.open as u32, mark.close as u32, mark.width as u32]);
            });
        }
        events
    }
}
