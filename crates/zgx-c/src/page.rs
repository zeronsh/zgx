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

/// The app's files the page has (`zgx.js` hands them over as
/// `zgxAppFiles`, as `web/build.sh` put them in): `root` the app's folder's
/// path as it was built, and each file's bytes by its path in it.
fn app_files() -> Result<(String, js_sys::Object), String> {
    use js_sys::{Object, Reflect};
    let field = |of: &wasm_bindgen::JsValue, name: &str| Reflect::get(of, &name.into()).ok();
    let app = field(&js_sys::global(), "zgxAppFiles").filter(|a| a.is_object());
    match (
        app.as_ref().and_then(|a| field(a, "root")?.as_string()),
        app.as_ref()
            .and_then(|a| field(a, "files")?.dyn_into::<Object>().ok()),
    ) {
        (Some(root), Some(files)) => Ok((root, files)),
        _ => Err("the page has no app files (web/build.sh puts them in)".into()),
    }
}
/// `path` in the app's folder `root`: one under it, or relative to it,
/// `/`-separated with no `./` or `/` at its ends; why not, if neither.
fn in_app(root: &str, path: &str) -> Result<String, String> {
    let outside = || format!("not in the app's folder ({root}), as the page has it");
    let under = match path.strip_prefix(root.trim_end_matches('/')) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => rest,
        Some(_) => return Err(outside()),
        None if path.starts_with('/') => return Err(outside()),
        None => path,
    };
    Ok(under.trim_start_matches("./").trim_matches('/').to_owned())
}
/// Files by name, and their bytes.
type Files = Vec<(String, Vec<u8>)>;
/// Each app file whose path in the app's folder `keep` takes, by the name
/// it gives, and its bytes; sorted.
fn app_files_where(files: &js_sys::Object, keep: impl Fn(&str) -> Option<String>) -> Files {
    let mut found: Files = js_sys::Object::keys(files)
        .iter()
        .filter_map(|path| {
            let path = path.as_string()?;
            let name = keep(&path)?;
            let bytes = js_sys::Reflect::get(files, &path.as_str().into()).ok()?;
            Some((name, bytes.dyn_into::<js_sys::Uint8Array>().ok()?.to_vec()))
        })
        .collect();
    found.sort();
    found
}
/// `/`-joined `dir` and a name, `dir` empty the folder itself.
fn below(dir: &str) -> String {
    if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    }
}

/// The files in the page's folder `dir`, by name, sorted: the app's folder
/// as the page has it (`app_files`). `dir` is a path under its `root` (an
/// app's `#directory`) or one relative to it; why not, if it's neither.
pub(crate) fn files_in(dir: &str) -> Result<Files, String> {
    let (root, files) = app_files()?;
    let prefix = below(&in_app(&root, dir)?);
    Ok(app_files_where(&files, |path| {
        let name = path.strip_prefix(&prefix).filter(|n| !n.contains('/'))?;
        Some(name.to_owned())
    }))
}

/// The app's file at `path` (as `files_in` takes a folder): its bytes, or
/// why not.
#[cfg(feature = "video")]
pub(crate) fn file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let (root, files) = app_files()?;
    let name = in_app(&root, &path.to_string_lossy())
        .map_err(|why| format!("{}: {why}", path.display()))?;
    js_sys::Reflect::get(&files, &name.as_str().into())
        .ok()
        .and_then(|bytes| bytes.dyn_into::<js_sys::Uint8Array>().ok())
        .map(|bytes| bytes.to_vec())
        .ok_or_else(|| format!("{}: not among the page's app files", path.display()))
}

/// Whether the app's files have one at `path` (as `files_in` takes a
/// folder); why not say, if `path` isn't in the app's folder.
#[cfg(feature = "video")]
pub(crate) fn has_file(path: &str) -> Result<bool, String> {
    let (root, files) = app_files()?;
    let name = in_app(&root, path).map_err(|why| format!("{path}: {why}"))?;
    Ok(js_sys::Reflect::has(&files, &name.as_str().into()).unwrap_or(false))
}

/// A script among the app's files (`path` a file, or a folder it starts in,
/// as `files_in` takes one): where its folder is (under the app's `root`),
/// every file below it by its path from there, and the one it starts at
/// (empty: the folder's own, by its name).
#[cfg(feature = "video")]
pub(crate) fn script_files(path: &str) -> Result<(String, Files, String), String> {
    let (root, files) = app_files()?;
    let at = in_app(&root, path).map_err(|why| format!("{path}: {why}"))?;
    let is_file = js_sys::Reflect::has(&files, &at.as_str().into()).unwrap_or(false);
    let (dir, entry) = match at.rsplit_once('/') {
        _ if !is_file => (at.as_str(), ""),
        Some((dir, name)) => (dir, name),
        None => ("", at.as_str()),
    };
    let prefix = below(dir);
    let found = app_files_where(&files, |path| Some(path.strip_prefix(&prefix)?.to_owned()));
    let root = root.trim_end_matches('/');
    let folder = if dir.is_empty() {
        root.to_owned()
    } else {
        format!("{root}/{dir}")
    };
    Ok((folder, found, entry.to_owned()))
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
