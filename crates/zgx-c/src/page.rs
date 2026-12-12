//! An app in a browser (wasm32): zgx-dom mounts its views in the page's
//! body, the page is its one window (`windows::keep_page`), and the
//! browser's event loop runs it. `zgx_app_run` returns once `setup` has,
//! the app running on with the page.
use crate::{App, Setup, post, windows};
use std::{cell::RefCell, ffi::c_void};
use wasm_bindgen::{JsCast, closure::Closure};
use zgx::{compose::View, reactive::Runtime};

thread_local! {
    /// The page's app: its runtime and what it mounted, kept as long as
    /// the page.
    static PAGE: RefCell<Option<(Runtime, Vec<zgx_dom::Mounted>)>> =
        const { RefCell::new(None) };
}

/// Runs what was posted at the browser's next microtask (one thread: the
/// post was made on this one).
fn wake() {
    let deliver = Closure::once_into_js(|| post::POSTS.deliver());
    if let Some(window) = web_sys::window() {
        window.queue_microtask(deliver.unchecked_ref());
    }
}

/// Starts the page's app, `setup` building its interface: 0. A second
/// start adds to the page's app, on its runtime.
///
/// # Safety
/// `data` is what `setup` expects, live while the page is.
unsafe fn start(setup: Setup, data: *mut c_void) -> i32 {
    let runtime = PAGE.with(|page| {
        let mut page = page.borrow_mut();
        let (runtime, _) = page.get_or_insert_with(|| {
            let runtime = Runtime::new();
            post::POSTS.start(Box::new(wake));
            windows::keep_page(&runtime);
            (runtime, Vec::new())
        });
        runtime.clone()
    });
    let mut app = App {
        runtime,
        _lent: std::marker::PhantomData,
    };
    // SAFETY: the caller's.
    unsafe { setup(data, &mut app) };
    0
}

/// Starts the app in the page (`window`'s title the page's): 0.
///
/// # Safety
/// As the desktop's: `window`'s title is `title_len` bytes; `data` is what
/// `setup` expects, live while the page is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_app_run(
    window: *const crate::WindowSpec,
    setup: Setup,
    data: *mut c_void,
) -> i32 {
    // SAFETY: the caller's.
    let window = unsafe { &*window };
    // SAFETY: the caller's.
    let title = unsafe { crate::text(window.title, window.title_len) };
    // SAFETY: the caller's.
    let ran = unsafe { start(setup, data) };
    if let Some(title) = title.filter(|t| !t.is_empty()) {
        set_title(title);
    }
    ran
}

/// Starts the app in the page with `options`: its first window's title is
/// the page's; the rest (an application id, other windows' options) has no
/// page to apply to. 0.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_app_run_with(
    options: *const windows::RawAppOptions,
    setup: Setup,
    data: *mut c_void,
) -> i32 {
    // SAFETY: the caller's.
    let title = unsafe { (*options).window.title };
    // SAFETY: the caller's.
    let ran = unsafe { start(setup, data) };
    // SAFETY: the caller's.
    if let Some(title) = unsafe { crate::text(title.at, title.len) }.filter(|t| !t.is_empty()) {
        set_title(title);
    }
    ran
}

fn set_title(title: &str) {
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        document.set_title(title);
    }
}

/// The files in the page's folder `dir`, by name, sorted: the app's folder
/// as `web/build.sh` put it in the page (`zgx.js` hands it over as
/// `zgxAppFiles`: `root` the folder's path as the app was built, `files`
/// each file's bytes by its path in it). `dir` is a path under `root` (an
/// app's `#directory`) or one relative to it; why not, if it's neither.
pub(crate) fn files_in(dir: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    use js_sys::{Object, Reflect, Uint8Array};
    let field = |of: &wasm_bindgen::JsValue, name: &str| Reflect::get(of, &name.into()).ok();
    let app = field(&js_sys::global(), "zgxAppFiles").filter(|a| a.is_object());
    let (Some(root), Some(files)) = (
        app.as_ref().and_then(|a| field(a, "root")?.as_string()),
        app.as_ref()
            .and_then(|a| field(a, "files")?.dyn_into::<Object>().ok()),
    ) else {
        return Err("the page has no app files (web/build.sh puts them in)".into());
    };
    let outside = || format!("not in the app's folder ({root}), as the page has it");
    let under = match dir.strip_prefix(root.trim_end_matches('/')) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => rest,
        Some(_) => return Err(outside()),
        None if dir.starts_with('/') => return Err(outside()),
        None => dir,
    };
    let under = under.trim_start_matches("./").trim_matches('/');
    let prefix = if under.is_empty() {
        String::new()
    } else {
        format!("{under}/")
    };
    let mut found: Vec<(String, Vec<u8>)> = Object::keys(&files)
        .iter()
        .filter_map(|path| {
            let path = path.as_string()?;
            let name = path.strip_prefix(&prefix).filter(|n| !n.contains('/'))?;
            let bytes = field(&files, &path)?.dyn_into::<Uint8Array>().ok()?;
            Some((name.to_owned(), bytes.to_vec()))
        })
        .collect();
    found.sort();
    Ok(found)
}

/// Mounts `view` in the page's body, kept with the page.
pub(crate) fn render(runtime: &Runtime, view: View) {
    let mounted = zgx_dom::mount_in_body(runtime, view);
    PAGE.with(|page| {
        if let Some((_, views)) = page.borrow_mut().as_mut() {
            views.push(mounted);
        }
    });
}
