pub mod revisions;

#[cfg(target_arch = "wasm32")]
mod stream;

#[cfg(target_arch = "wasm32")]
mod emphasis;

#[cfg(target_arch = "wasm32")]
mod inline;

#[cfg(target_arch = "wasm32")]
mod markers;

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn render(source: &str) -> Result<String, String> {
    markdown::to_html_with_options(source, &markdown::Options::gfm())
        .map_err(|error| error.to_string())
}
