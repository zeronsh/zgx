//! Chrome parity on the web: each of `chrome_parity`'s scenes
//! (crates/zgx-gpu/examples/chrome_parity.rs, included here as it is)
//! mounted as DOM by zgx-dom, to compare in the same Chrome with the
//! scene's hand-written HTML: whatever differs is how zgx-dom wrote a prop.
//! `scripts/parity/dom.py` builds it and drives it.
#![cfg(target_arch = "wasm32")]

use wasm_bindgen::prelude::*;

#[allow(dead_code)]
#[path = "../../zgx-gpu/examples/chrome_parity.rs"]
mod chrome_parity;

/// Mounts scene `name` in the page's body; false for a scene it doesn't know.
#[wasm_bindgen]
pub fn mount_scene(name: &str) -> bool {
    let Some(view) = chrome_parity::view(name) else {
        return false;
    };
    // The page lives as long as the scene shows.
    let runtime: &'static zgx::reactive::Runtime =
        Box::leak(Box::new(zgx::reactive::Runtime::new()));
    std::mem::forget(zgx_dom::mount_in_body(runtime, view));
    true
}
