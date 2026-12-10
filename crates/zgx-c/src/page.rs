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

/// Mounts `view` in the page's body, kept with the page.
pub(crate) fn render(runtime: &Runtime, view: View) {
    let mounted = zgx_dom::mount_in_body(runtime, view);
    PAGE.with(|page| {
        if let Some((_, views)) = page.borrow_mut().as_mut() {
            views.push(mounted);
        }
    });
}
