use blunt_emphasis::transitions::Index;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct MarkerIndex {
    index: Index,
    bytes: usize,
    width: usize,
}

#[wasm_bindgen]
impl MarkerIndex {
    #[wasm_bindgen(constructor)]
    pub fn new(input: &[u8], width: usize) -> Result<Self, JsValue> {
        if width == 0 {
            return Err(JsValue::from_str("分片长度须为正"));
        }
        let parts: Vec<_> = input.chunks(width).collect();
        Ok(Self {
            index: Index::build(&parts),
            bytes: input.len(),
            width,
        })
    }

    pub fn replace(&mut self, part: usize, input: &[u8]) -> Result<(), JsValue> {
        if part >= self.bytes.div_ceil(self.width)
            || input.len() != self.width.min(self.bytes - part * self.width)
        {
            return Err(JsValue::from_str("替换范围与分片不符"));
        }
        self.index.replace(part, input);
        Ok(())
    }

    pub fn prefix(&self, end: usize) -> Result<u32, JsValue> {
        if end > self.bytes.div_ceil(self.width) {
            return Err(JsValue::from_str("查询范围超出输入"));
        }
        let state = self.index.prefix(end);
        Ok((state.markers as u32) << 1 | u32::from(state.escaped))
    }
}
