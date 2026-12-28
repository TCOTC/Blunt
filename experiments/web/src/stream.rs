use blunt_append::{Event, Stream};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Default)]
pub struct Session {
    stream: Stream,
}

fn encode(out: &mut Vec<u32>, event: Event) {
    match event {
        Event::Strong(range) => out.extend([1, range.start as u32, range.end as u32]),
        Event::FenceStart(range) => out.extend([4, range.start as u32, range.end as u32]),
        Event::FenceEnd(range) => out.extend([5, range.start as u32, range.end as u32]),
        Event::Definition(range) => out.extend([6, range.start as u32, range.end as u32]),
        Event::Link { text, end, url } => out.extend([
            3,
            text.start as u32,
            text.end as u32,
            end as u32,
            url.start as u32,
            url.end as u32,
        ]),
    }
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, chunk: &str) -> Vec<u32> {
        let mut output = vec![];
        self.stream.push(chunk, |event| encode(&mut output, event));
        output
    }

    pub fn push_sparse(&mut self, chunk: &str) -> Option<Vec<u32>> {
        let events = self.push(chunk);
        (!events.is_empty()).then_some(events)
    }

    pub fn stable_end(&self) -> usize {
        self.stream.stable_end()
    }

    pub fn display_end(&self) -> usize {
        self.stream.display_end()
    }

    pub fn finish(self) -> Vec<u32> {
        let mut output = vec![];
        self.stream.finish(|event| encode(&mut output, event));
        output
    }
}
