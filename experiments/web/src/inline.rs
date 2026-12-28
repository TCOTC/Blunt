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
    pending: [u8; 4],
    len: usize,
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
            pending: [0; 4],
            len: 0,
        }
    }

    pub fn push(&mut self, chunk: &str) -> Result<usize, JsValue> {
        if self.len != 0 {
            return Err(JsValue::from_str("请先补全 UTF-8 字符"));
        }
        self.append("", chunk)
    }

    pub fn push_bytes(&mut self, mut bytes: &[u8]) -> Result<usize, JsValue> {
        let invalid = || JsValue::from_str("无效的 UTF-8 输入");
        let mut first = self.pending;
        let mut len = self.len;
        let prefix = loop {
            if len == 0 {
                break "";
            }
            let Some((&next, rest)) = bytes.split_first() else {
                let stable = self.append("", "")?;
                self.pending = first;
                self.len = len;
                return Ok(stable);
            };
            first[len] = next;
            len += 1;
            bytes = rest;
            match str::from_utf8(&first[..len]) {
                Ok(text) => break text,
                Err(e) if e.error_len().is_none() => continue,
                Err(_) => return Err(invalid()),
            }
        };
        let (text, tail) = match str::from_utf8(bytes) {
            Ok(text) => (text, &[][..]),
            Err(e) if e.error_len().is_none() => {
                let (valid, tail) = bytes.split_at(e.valid_up_to());
                (str::from_utf8(valid).map_err(|_| invalid())?, tail)
            }
            Err(_) => return Err(invalid()),
        };
        let stable = self.append(prefix, text)?;
        self.pending[..tail.len()].copy_from_slice(tail);
        self.len = tail.len();
        Ok(stable)
    }

    pub fn take_events(&mut self) -> Option<Vec<u32>> {
        (!self.events.is_empty()).then(|| std::mem::take(&mut self.events))
    }

    pub fn finish(mut self) -> Result<Vec<u32>, JsValue> {
        if self.len != 0 {
            return Err(JsValue::from_str("UTF-8 字符不完整"));
        }
        self.parser.finish(|event| record(&mut self.events, event));
        Ok(self.events)
    }
}

impl InlineSession {
    fn append(&mut self, prefix: &str, chunk: &str) -> Result<usize, JsValue> {
        self.received = self
            .received
            .checked_add(prefix.len())
            .and_then(|n| n.checked_add(chunk.len()))
            .filter(|&n| n <= isize::MAX as usize)
            .ok_or_else(|| JsValue::from_str("段落超出字节偏移范围"))?;
        let mut emit = |event| record(&mut self.events, event);
        if !prefix.is_empty() {
            self.parser.push(prefix, &mut emit);
        }
        Ok(self.parser.push(chunk, emit))
    }
}
