//! Windows in a browser: one, the page zgx-dom mounts the app in. It opens
//! no others, has no menu bar or native prompts, and its size is the
//! page's viewport, followed. What a window does elsewhere does nothing
//! here, as for a headless interface's.
use super::*;
use wasm_bindgen::{JsCast, closure::Closure};

thread_local! {
    /// The page's viewport, followed as the browser resizes it.
    static VIEWPORT: RefCell<Option<Signal<(f32, f32)>>> = const { RefCell::new(None) };
}

/// The page's viewport, in CSS pixels.
fn viewport_now() -> (f32, f32) {
    let Some(window) = web_sys::window() else {
        return (0., 0.);
    };
    let side =
        |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.) as f32;
    (side(window.inner_width()), side(window.inner_height()))
}

/// Keeps the page as the app's window, on `runtime`: its number.
pub(crate) fn keep_page(runtime: &Runtime) -> WindowId {
    let viewport = runtime.signal(viewport_now());
    let id = next_id();
    let record = Win {
        ui: None,
        runtime: runtime.clone(),
        viewport: viewport.clone(),
        maximized: None,
        visible: true,
        states: RefCell::default(),
    };
    WINDOWS.with(|w| w.borrow_mut().insert(id, Rc::new(record)));
    MAIN.with(|m| m.set(id));
    let first = VIEWPORT.with(|v| v.borrow_mut().replace(viewport).is_none());
    if first && let Some(window) = web_sys::window() {
        // The page lives as long as the module: its listener too.
        let resized = Closure::<dyn Fn()>::new(|| {
            if let Some(viewport) = VIEWPORT.with(|v| v.borrow().clone()) {
                viewport.set(viewport_now());
            }
        });
        let _ = window.add_event_listener_with_callback("resize", resized.as_ref().unchecked_ref());
        resized.forget();
    }
    id
}

pub(super) fn full_screen(_: &Win) -> Option<Signal<bool>> {
    None
}
pub(super) fn handle_of(_: &Win) {}
pub(super) fn set_visible(_: &(), _: bool) {}
/// The commands are listed and run; there is no menu bar to show them in.
pub(super) fn publish() -> Result<(), String> {
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_open_now(id: WindowId) -> bool {
    win(id).is_some()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_rect(_: WindowId, _: u32, _: *mut f32) -> bool {
    false
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_transition(_: WindowId, _: *mut f64) -> u32 {
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_info_get(_: WindowId, _: *mut RawWindowInfo) -> bool {
    false
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_last_error(
    _: WindowId,
    _: crate::platform::TextFn,
    _: *mut c_void,
    _: *mut c_void,
) -> bool {
    false
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_displays(
    _: WindowId,
    _: DisplaysFn,
    _: *mut c_void,
    _: *mut c_void,
) -> bool {
    false
}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_flag(_: WindowId, _: u32, _: bool) {}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_size(_: WindowId, _: u32, _: f64, _: f64) {}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_bounds(_: WindowId, _: i32, _: i32, _: u32, _: u32, _: bool) {}

/// The page's title, as a window's.
///
/// # Safety
/// `at` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_set_title(id: WindowId, at: *const u8, len: usize) {
    // SAFETY: the caller's.
    let title = unsafe { text(at, len) };
    if let (Some(title), true) = (title, win(id).is_some_and(|w| w.ui.is_none()))
        && let Some(document) = web_sys::window().and_then(|w| w.document())
    {
        document.set_title(title);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_glass(_: WindowId, _: u32, _: bool) {}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_appearance(_: WindowId, _: u32) {}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_frame_rate(_: WindowId, _: f64) {}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_do(_: WindowId, _: u32) {}

/// Shows no menu: false (a page has no native pop-up menus).
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_context_menu(
    _: WindowId,
    _: *const RawMenu,
    _: f64,
    _: f64,
) -> bool {
    false
}

/// Hooks nothing: false, and `free` called at once (a page is never asked
/// to close).
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_on_close_request(
    f: CloseFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> bool {
    drop(Pack {
        f,
        data,
        user,
        free,
    });
    false
}

/// Hooks nothing: false, and `free` called at once.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_on_closed(
    f: Callback,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> bool {
    drop(Pack {
        f,
        data,
        user,
        free,
    });
    false
}

/// Opens none: 0, and `free` called at once.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_open(
    _: *const RawWindowOptions,
    build: WindowBuildFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> WindowId {
    drop(Pack {
        f: build,
        data,
        user,
        free,
    });
    0
}

/// Declares none: 0, and `free` called at once.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_declare(
    _: *const c_void,
    _: *const RawWindowOptions,
    build: WindowBuildFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> u64 {
    drop(Pack {
        f: build,
        data,
        user,
        free,
    });
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_forget(_: u64) {}

/// Follows none: 0, and the items' `free` called at once.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_windows_follow(items: *const RawItemWindows) -> u64 {
    // SAFETY: the caller's.
    let raw = unsafe { &*items };
    drop(Pack {
        f: (),
        data: raw.data,
        user: raw.user,
        free: raw.free,
    });
    0
}

/// No menu bar in a browser: false, and why lent to `error`.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_set_menus(
    _: *const RawMenu,
    _: usize,
    error: Option<crate::platform::TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let why = "no menu bar in a browser";
    if let Some(error) = error {
        // SAFETY: the caller's.
        unsafe { error(data, user, why.as_ptr(), why.len()) }
    }
    false
}

/// No native prompts in a browser: answered 5, with why.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_prompt(
    _: WindowId,
    _: RawStr,
    _: RawStr,
    _: u32,
    _: u32,
    done: PromptFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    let why = "no native prompt in a browser";
    // SAFETY: the caller's: once.
    unsafe { done(data, user, 5, why.as_ptr(), why.len()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_set_menu_state(_: *const u8, _: usize, _: u32, _: u32) -> bool {
    false
}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_has_native_app_menu() -> bool {
    false
}

/// A page's app runs as long as the page.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_app_quit() {}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_release_thread_heap() {}
