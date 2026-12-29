use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn render(source: &str) -> Result<Vec<u8>, String> {
    blunt_convert::to_html(source)
        .map(String::into_bytes)
        .map_err(|error| error.to_string())
}

#[wasm_bindgen(js_name = renderBytes)]
pub fn render_bytes(source: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(source)
        .map_err(|error| format!("invalid UTF-8 at byte {}", error.valid_up_to()))?;
    render(text)
}
