//! The page's app files, followed as `zgx serve` says they change (the
//! `luau` feature). They are `globalThis.zgxAppFiles` (`{ root, files }`,
//! each file's bytes by its `/`-separated path from `root`), as
//! `bindings/odin/web/build.sh` puts them in a page. Only a page `zgx serve`
//! serves (marked `globalThis.zgxServe`) subscribes (`js/zgx-served.js`),
//! and only once something follows them. Each change's files are read into
//! them first, then told to zgx-script (`page_files_changed`), whose
//! watching hosts of files in memory reload with them as the desktop's do
//! with a save: a Luau app of the page's files (`app_script`), and the
//! scripts zgx-c follows for Odin (`video_script_watch`).
use std::{
    cell::{Cell, OnceCell},
    sync::Arc,
};
use wasm_bindgen::prelude::*;
use zgx::reactive::Runtime;
use zgx_script::{Code, MemoryFiles, PageFile, ScriptFiles, ScriptHost};

#[wasm_bindgen(module = "/js/zgx-served.js")]
extern "C" {
    fn zgx_served_follow(told: &js_sys::Function) -> bool;
}

thread_local! {
    /// Whether the page subscribed: once asked.
    static SUBSCRIBED: OnceCell<bool> = const { OnceCell::new() };
    /// Whether the page's changes are told to zgx-script.
    static FOLLOWED: Cell<bool> = const { Cell::new(false) };
}

/// Follows the page's app files as `zgx serve` says they change, if it
/// serves the page: watching hosts of files in memory reload with them
/// from now on. Whether it does. Not API.
#[doc(hidden)]
pub fn follow_app_files() -> bool {
    let subscribed = SUBSCRIBED.with(|subscribed| {
        *subscribed.get_or_init(|| {
            let told = Closure::<dyn Fn(js_sys::Array)>::new(|paths: js_sys::Array| {
                let paths: Vec<String> = paths.iter().filter_map(|p| p.as_string()).collect();
                __app_files_changed(&paths);
            });
            let on = zgx_served_follow(told.as_ref().unchecked_ref());
            // Heard as long as the page is.
            told.forget();
            on
        })
    });
    if subscribed {
        __follow_unserved();
    }
    subscribed
}

/// Follows the page's app files though `zgx serve` doesn't serve it: for
/// tests, which change them by hand (`__app_files_changed`). Not API.
#[doc(hidden)]
pub fn __follow_unserved() {
    FOLLOWED.set(true);
    zgx_script::follow_page_files();
}

/// The page's app files at `paths` (from their root) changed, and the page
/// has them as they are now (`None` if gone): told to zgx-script, if they're
/// followed. Called by the page's subscription, and by tests. Not API.
#[doc(hidden)]
pub fn __app_files_changed(paths: &[String]) {
    use js_sys::{Reflect, Uint8Array};
    if !FOLLOWED.get() {
        return;
    }
    let Some((root, files)) = app_files() else {
        return;
    };
    let changed: Vec<PageFile> = paths
        .iter()
        .map(|path| {
            let bytes = Reflect::get(&files, &path.as_str().into()).ok();
            let bytes = bytes.and_then(|b| b.dyn_into::<Uint8Array>().ok());
            (path.clone(), bytes.map(|b| b.to_vec()))
        })
        .collect();
    zgx_script::page_files_changed(&root, changed);
}

/// The page's app files: their root, and the object holding each file's
/// bytes by its path from there. `None` if the page has none.
fn app_files() -> Option<(String, js_sys::Object)> {
    use js_sys::Reflect;
    let app = Reflect::get(&js_sys::global(), &"zgxAppFiles".into()).ok()?;
    let root = Reflect::get(&app, &"root".into()).ok()?.as_string()?;
    let files = Reflect::get(&app, &"files".into()).ok()?.dyn_into().ok()?;
    Some((root, files))
}

/// A Luau app of the page's app files (`globalThis.zgxAppFiles`), starting
/// at `entry` (a path from their root), its scripts source text: as
/// `ScriptHost::new` takes an app's folder on the desktop. Its `watch`
/// follows them as `zgx serve` says they change, a reload with its state
/// kept, as the desktop's follows the disk. Why not, if the page has no
/// app files.
#[doc(hidden)]
pub fn app_script(runtime: &Runtime, entry: &str) -> Result<ScriptHost, String> {
    use js_sys::{Array, Object, Uint8Array};
    let (root, files) = app_files().ok_or("the page has no app files (globalThis.zgxAppFiles)")?;
    let files: Vec<(String, Vec<u8>)> = Object::entries(&files)
        .iter()
        .filter_map(|entry| {
            let entry: Array = entry.dyn_into().ok()?;
            let bytes: Uint8Array = entry.get(1).dyn_into().ok()?;
            Some((entry.get(0).as_string()?, bytes.to_vec()))
        })
        .collect();
    let files = ScriptFiles::Memory(Arc::new(MemoryFiles::new_at(root, files)));
    follow_app_files();
    Ok(ScriptHost::from_files(runtime, files, entry, Code::Source))
}
