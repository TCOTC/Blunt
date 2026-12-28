use blunt_emphasis::{
    Policy,
    inline::{Event, Inline},
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct InlineSession {
    parser: Inline,
    events: Vec<u32>,
    received: usize,
}

fn record(events: &mut Vec<u32>, event: Event) {
    let (kind, open, close, width) = match event {
        Event::Emphasis(pair) => (0, pair.open, pair.close, pair.len),
        Event::Code { open, close, width } => (1, open, close, width),
        Event::Escape(i) => (2, i, i + 1, 1),
    };
    events.extend([kind, open as u32, close as u32, width as u32]);
}

#[wasm_bindgen]
impl InlineSession {
    #[wasm_bindgen(constructor)]
    pub fn new(cjk: bool) -> Self {
        Self {
            parser: Inline::new(if cjk { Policy::Cjk } else { Policy::Flanking }),
            events: Vec::new(),
            received: 0,
        }
    }

    pub fn push(&mut self, chunk: &str) -> Result<usize, JsValue> {
        self.received = self
            .received
            .checked_add(chunk.len())
            .filter(|&n| n <= isize::MAX as usize)
            .ok_or_else(|| JsValue::from_str("段落超出字节偏移范围"))?;
        Ok(self
            .parser
            .push(chunk, |event| record(&mut self.events, event)))
    }

    pub fn take_events(&mut self) -> Option<Vec<u32>> {
        (!self.events.is_empty()).then(|| std::mem::take(&mut self.events))
    }

    pub fn finish(mut self) -> Vec<u32> {
        self.parser.finish(|event| record(&mut self.events, event));
        self.events
    }
}
