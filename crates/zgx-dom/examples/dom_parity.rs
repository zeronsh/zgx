//! Chrome parity of the DOM target: zgx-gpu's `chrome_parity` scenes, the
//! same views, mounted by zgx-dom as a page's elements, which Chrome then
//! draws. `scripts/parity/dom.py` builds the pages from the reference ones
//! (`chrome_parity render`), with this module in each, and compares Chrome's
//! pictures of the two.
#![cfg(target_arch = "wasm32")]

#[allow(dead_code)]
#[path = "../../zgx-gpu/examples/chrome_parity.rs"]
mod parity;

use wasm_bindgen::prelude::*;

/// Mounts scene `name` in the page's body, as the reference page has its
/// elements there, for the page's life; false if there's no such scene.
#[wasm_bindgen]
pub fn mount_scene(name: &str) -> bool {
    let Some(scene) = parity::every_scene()
        .into_iter()
        .find(|scene| scene.name == name)
    else {
        return false;
    };
    let runtime = zgx::reactive::Runtime::new();
    let body = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
        .expect("a page's body");
    let mounted = zgx_dom::mount(&runtime, &body, scene.view);
    zgx_dom::flush();
    std::mem::forget((runtime, mounted));
    true
}
