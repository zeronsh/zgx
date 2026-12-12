//! The Chrome parity scenes (zgx-gpu's examples/chrome_parity.rs) mounted as
//! DOM: the same zgx views the GPU renderer draws there, laid out and
//! painted by the browser. `scripts/parity/run.py --dom <dir>` loads it
//! (built with `bench/build.sh parity` into `dir`) in each scene's page and
//! compares the picture with Chrome's own HTML and with zgx's: an app is
//! to look the same on the web as natively.
#![cfg(target_arch = "wasm32")]

use wasm_bindgen::prelude::*;

#[allow(dead_code, unused_imports)]
#[path = "../../zgx-gpu/examples/chrome_parity.rs"]
mod parity;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn error(message: &str);
}

/// Mount scene `name` in the page's body; whether there is one. A panic
/// says why on the console (a scene the DOM can't show).
#[wasm_bindgen]
pub fn mount_scene(name: &str) -> bool {
    std::panic::set_hook(Box::new(|info| error(&info.to_string())));
    let Some(view) = parity::view_of(name) else {
        return false;
    };
    let runtime = zgx::reactive::Runtime::new();
    let mounted = zgx_dom::mount_in_body(&runtime, view);
    zgx_dom::flush();
    // The page shows it until it closes.
    std::mem::forget((runtime, mounted));
    true
}
