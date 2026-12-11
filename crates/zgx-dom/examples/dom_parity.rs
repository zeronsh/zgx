//! Chrome parity on the web: each of `chrome_parity`'s scenes
//! (crates/zgx-gpu/examples/chrome_parity/scenes.rs) mounted as DOM by
//! zgx-dom, to compare in the same Chrome with the scene's hand-written
//! HTML: whatever differs is how zgx-dom wrote a prop. `scripts/parity/dom.py`
//! builds it and drives it.
#![cfg(target_arch = "wasm32")]

use wasm_bindgen::prelude::*;

#[path = "../../zgx-gpu/examples/chrome_parity/scenes.rs"]
mod scenes;

/// Mounts scene `name` in the page's body; false for a scene it doesn't know.
#[wasm_bindgen]
pub fn mount_scene(name: &str) -> bool {
    let Some(scene) = scenes::scenes()
        .into_iter()
        .find(|scene| scene.name == name)
    else {
        return false;
    };
    // The page lives as long as the scene shows.
    let runtime: &'static zgx::reactive::Runtime =
        Box::leak(Box::new(zgx::reactive::Runtime::new()));
    std::mem::forget(zgx_dom::mount_in_body(runtime, scene.view));
    true
}

/// Every scene's name, category, width and height, a line each, tab
/// separated (as `chrome_parity render`'s scenes.tsv).
#[wasm_bindgen]
pub fn scene_list() -> String {
    scenes::scenes()
        .iter()
        .map(|scene| {
            format!(
                "{}\t{}\t{}\t{}\n",
                scene.name, scene.category, scene.width, scene.height
            )
        })
        .collect()
}
