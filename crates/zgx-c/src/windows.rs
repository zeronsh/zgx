//! The C functions of zgx's `windows` area (`zgx_script::native::areas::windows`):
//! declared in `include/zgx_windows.h`, called from `bindings/odin/zgx/windows.odin`.
//!
//! Windows by number (`zgx_window_id`): the app's own (`zgx_window_main`), each
//! one opened (`zgx_window_open`, a declared window as its state opens it,
//! an item's), or a headless interface's stand-in. A window's record lives
//! while it is open: its states (what Luau's `ui.window` and `win` give),
//! made as first asked, are lent that long; a number whose window has
//! closed does nothing. Every window shares the app's runtime, so state one
//! shows, the others follow.
//!
//! Nothing here runs for an app that asks nothing of its windows but the
//! record of its first (a few handles), and a menu handler that calls
//! nothing until one is given.
use crate::{platform::RawStr, text};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    rc::Rc,
};
use zgx::{
    compose::View,
    reactive::{Effect, Runtime, Signal},
    widgets::WeakUi,
};
use zgx_script::native::{Callback, areas::components::commands};

// What a window is on the desktop (zgx-desktop's), and in a browser: the
// page, one window that opens no others.
#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
use desktop as host;
#[cfg(not(target_arch = "wasm32"))]
pub use desktop::*;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web as host;
#[cfg(target_arch = "wasm32")]
pub use web::*;

/// A window's number: 0 is none.
pub type WindowId = u64;

/// What a window asks as it's asked to close: true lets it.
pub type CloseFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> bool;

/// A window as this keeps it.
struct Win {
    /// None for a page's (a browser's: zgx-dom lays it out).
    ui: Option<WeakUi>,
    runtime: Runtime,
    /// None for a headless interface's.
    #[cfg(not(target_arch = "wasm32"))]
    handle: Option<zgx_desktop::WindowHandle>,
    viewport: Signal<(f32, f32)>,
    #[cfg(not(target_arch = "wasm32"))]
    info: Option<zgx_desktop::WindowInfo>,
    maximized: Option<Signal<bool>>,
    #[cfg(not(target_arch = "wasm32"))]
    transition: Option<Signal<Option<zgx_desktop::FullScreenTransition>>>,
    /// Whether it showed as it opened (`WindowOptions::visible`).
    visible: bool,
    /// Its states, as first asked: each a handle lent to the caller, and
    /// what keeps it.
    states: RefCell<HashMap<u32, LentState>>,
    /// Its native prompts; None for a headless interface's.
    #[cfg(not(target_arch = "wasm32"))]
    dialogs: Option<zgx_desktop::FileDialogs>,
}
impl Win {
    fn ui(&self) -> Option<zgx::widgets::Ui> {
        self.ui.as_ref().and_then(WeakUi::upgrade)
    }
}
/// How a lent state's handle is let go.
type Release = unsafe fn(*const c_void);
/// A state lent: its handle, how it is let go, and what keeps it.
type LentState = (*const c_void, Release, Option<Effect>);
unsafe fn release_bool(raw: *const c_void) {
    // SAFETY: a handle this made, let go once.
    drop(unsafe { Signal::<bool>::from_raw(raw.cast()) });
}
unsafe fn release_num(raw: *const c_void) {
    // SAFETY: as `release_bool`.
    drop(unsafe { Signal::<f64>::from_raw(raw.cast()) });
}
impl Drop for Win {
    fn drop(&mut self) {
        for (_, (raw, release, effect)) in self.states.get_mut().drain() {
            drop(effect);
            // SAFETY: each handle this made, let go once.
            unsafe { release(raw) };
        }
    }
}

thread_local! {
    static WINDOWS: RefCell<HashMap<WindowId, Rc<Win>>> = RefCell::default();
    static NEXT: Cell<WindowId> = const { Cell::new(1) };
    /// The app's window (or the newest headless interface's).
    static MAIN: Cell<WindowId> = const { Cell::new(0) };
    /// What hears the menus' actions (`zgx_on_menu_action`).
    static MENU_ACTION: Cell<Option<(MenuActionFn, *mut c_void, *mut c_void)>> =
        const { Cell::new(None) };
}

fn next_id() -> WindowId {
    NEXT.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}
fn win(id: WindowId) -> Option<Rc<Win>> {
    WINDOWS.with(|w| w.borrow().get(&id).cloned())
}
fn forget(id: WindowId) {
    let gone = WINDOWS.with(|w| w.borrow_mut().remove(&id));
    drop(gone);
}

/// Keeps a headless interface's window, the main one while it lives: its
/// number, to forget it by.
pub(crate) fn keep_headless(ui: &zgx::widgets::Ui, width: f32, height: f32) -> WindowId {
    let id = next_id();
    let record = Win {
        ui: Some(ui.downgrade()),
        runtime: ui.runtime.clone(),
        #[cfg(not(target_arch = "wasm32"))]
        handle: None,
        viewport: ui.runtime.signal((width, height)),
        #[cfg(not(target_arch = "wasm32"))]
        info: None,
        maximized: None,
        #[cfg(not(target_arch = "wasm32"))]
        transition: None,
        visible: true,
        states: RefCell::default(),
        #[cfg(not(target_arch = "wasm32"))]
        dialogs: None,
    };
    WINDOWS.with(|w| w.borrow_mut().insert(id, Rc::new(record)));
    MAIN.with(|m| m.set(id));
    id
}
/// Forgets a headless interface's window.
pub(crate) fn forget_headless(id: WindowId) {
    forget(id);
    MAIN.with(|m| {
        if m.get() == id {
            m.set(0);
            // Its commands were made on its runtime.
            commands::clear();
        }
    });
}
/// The app has ended: its windows are gone. (A page's app never ends.)
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn end_app() {
    let all: Vec<_> = WINDOWS.with(|w| w.borrow_mut().drain().collect());
    drop(all);
    MAIN.with(|m| m.set(0));
    host::app_ended();
    crate::embed::audio::app_ended();
    MENU_ACTION.with(|m| m.set(None));
    commands::clear();
}

/// The app's window (or the newest headless interface's): 0 before one.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_main() -> WindowId {
    MAIN.with(Cell::get)
}

// What went wrong that an app goes on through (`zgx::issues`).
mod issues;
pub use issues::{IssueFn, zgx_issue_listen, zgx_issue_listener_release, zgx_issue_report};

// States.

/// Which boolean state: its source, and whether setting it acts.
mod which {
    pub const ACTIVE: u32 = 0;
    pub const SHOWN: u32 = 1;
    pub const FULL_SCREEN: u32 = 2;
    pub const MAXIMIZED: u32 = 3;
    pub const VISIBLE: u32 = 4;
    pub const ZOOMABLE: u32 = 5;
    /// The numbers', past the booleans'.
    pub const ZOOM: u32 = 64;
    pub const WIDTH: u32 = 65;
    pub const HEIGHT: u32 = 66;
}

/// A state of `w`'s that follows `source` (read-only: set, it is set back
/// as the source next changes).
fn mirror<T: Clone + PartialEq + 'static>(
    w: &Win,
    source: Signal<T>,
) -> (Signal<T>, Option<Effect>) {
    let state = w.runtime.signal(source.with_untracked(Clone::clone));
    let into = state.clone();
    let effect = w.runtime.effect(move || {
        let now = source.get();
        if into.with_untracked(|was| *was != now) {
            into.set(now);
        }
    });
    (state, Some(effect))
}

/// `w`'s interface, `Some(None)` for a page's (zgx-dom lays it out); None
/// once it has gone (its window closing).
fn live_ui(w: &Win) -> Option<Option<zgx::widgets::Ui>> {
    match &w.ui {
        Some(weak) => weak.upgrade().map(Some),
        None => Some(None),
    }
}

/// Window `id`'s boolean state `which` (0 active, 1 shown, 2 in full screen,
/// 3 maximized: each followed, read-only; 4 visible, 5 zoomable: setting
/// it shows or hides the window, turns its zoom keys on or off): lent while
/// it is open. Null for a window that isn't.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_bool(id: WindowId, which: u32) -> *const c_void {
    let Some(w) = win(id) else {
        return std::ptr::null();
    };
    if let Some((raw, ..)) = w.states.borrow().get(&which) {
        return *raw;
    }
    let Some(ui) = live_ui(&w) else {
        return std::ptr::null();
    };
    let constant = |w: &Win, v: bool| (w.runtime.signal(v), None);
    let (state, effect) = match (which, ui) {
        // A page is shown, and active as far as the app is told.
        (which::ACTIVE | which::SHOWN | which::ZOOMABLE, None) => {
            constant(&w, which != which::ZOOMABLE)
        }
        (which::ACTIVE, Some(ui)) => mirror(&w, ui.observe_window_active()),
        (which::SHOWN, Some(ui)) => mirror(&w, ui.observe_shown()),
        (which::FULL_SCREEN, _) => match host::full_screen(&w) {
            Some(full) => mirror(&w, full),
            None => constant(&w, false),
        },
        (which::MAXIMIZED, _) => match &w.maximized {
            Some(maximized) => mirror(&w, maximized.clone()),
            None => constant(&w, false),
        },
        (which::VISIBLE, _) => {
            let state = w.runtime.signal(w.visible);
            let (wanted, handle, shown) =
                (state.clone(), host::handle_of(&w), Cell::new(w.visible));
            let effect = w.runtime.effect(move || {
                let now = wanted.get();
                if shown.replace(now) != now {
                    host::set_visible(&handle, now);
                }
            });
            (state, Some(effect))
        }
        (which::ZOOMABLE, Some(ui)) => {
            let state = w.runtime.signal(ui.zoomable());
            let (wanted, weak) = (state.clone(), ui.downgrade());
            let effect = w.runtime.effect(move || {
                let now = wanted.get();
                if let Some(ui) = weak.upgrade() {
                    ui.set_zoomable(now);
                }
            });
            (state, Some(effect))
        }
        _ => return std::ptr::null(),
    };
    let raw: *const c_void = state.into_raw().cast();
    (w.states.borrow_mut()).insert(which, (raw, release_bool, effect));
    raw
}

/// Window `id`'s number state `which` (0 its zoom, 1 at 100%: set, it
/// zooms the window, within 0.25 to 5; 1 its width and 2 its height in
/// points, followed, read-only): lent while it is open. Null for a window
/// that isn't.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_num(id: WindowId, which: u32) -> *const c_void {
    let which = which::ZOOM + which;
    let Some(w) = win(id) else {
        return std::ptr::null();
    };
    if let Some((raw, ..)) = w.states.borrow().get(&which) {
        return *raw;
    }
    let Some(ui) = live_ui(&w) else {
        return std::ptr::null();
    };
    let (state, effect) = match (which, ui) {
        // A page's zoom is the browser's.
        (which::ZOOM, None) => (w.runtime.signal(1.), None),
        (which::ZOOM, Some(ui)) => {
            let state = w.runtime.signal(ui.zoom());
            // As its keys zoom it.
            let (told, weak) = (state.downgrade(), ui.downgrade());
            ui.on_zoom(move || {
                if let (Some(state), Some(ui)) = (told.upgrade(), weak.upgrade()) {
                    let now = ui.zoom();
                    if state.with_untracked(|was| *was != now) {
                        state.set(now);
                    }
                }
            });
            // As the app sets it.
            let (wanted, weak) = (state.clone(), ui.downgrade());
            let effect = w.runtime.effect(move || {
                let now = wanted.get();
                if let Some(ui) = weak.upgrade()
                    && now != ui.zoom()
                {
                    ui.set_zoom(now);
                }
            });
            (state, Some(effect))
        }
        (which::WIDTH | which::HEIGHT, _) => {
            let height = which == which::HEIGHT;
            let pick = move |(w, h): (f32, f32)| f64::from(if height { h } else { w });
            let viewport = w.viewport.clone();
            let state = w.runtime.signal(viewport.with_untracked(|v| pick(*v)));
            let into = state.clone();
            let effect = w.runtime.effect(move || {
                let now = pick(viewport.get());
                if into.with_untracked(|was| *was != now) {
                    into.set(now);
                }
            });
            (state, Some(effect))
        }
        _ => return std::ptr::null(),
    };
    let raw: *const c_void = state.into_raw().cast();
    (w.states.borrow_mut()).insert(which, (raw, release_num, effect));
    raw
}

/// An open menu, popover or tooltip: where, in window points, and which
/// (`kind` 0 menu, 1 popover, 2 tooltip, 3 unsaid).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawPopup {
    pub rect: [f32; 4],
    pub kind: u32,
}

/// Window `id`'s open menus, popovers and tooltips, as of its last layout:
/// up to `cap` into `out`; how many there are. Followed, as
/// [`zgx_window_rect`].
///
/// # Safety
/// `out` holds `cap` popups (or is null, `cap` 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_popups(id: WindowId, out: *mut RawPopup, cap: usize) -> usize {
    let Some(ui) = win(id).and_then(|w| w.ui()) else {
        return 0;
    };
    let popups = ui.observe_popups().get();
    for (i, p) in popups.iter().take(cap).enumerate() {
        use zgx::scene::PopupRole;
        let kind = match p.role {
            Some(PopupRole::Menu) => 0,
            Some(PopupRole::Popover) => 1,
            Some(PopupRole::Tooltip) => 2,
            None => 3,
        };
        let r = p.rect;
        // SAFETY: the caller's: room for `cap`.
        unsafe {
            *out.add(i) = RawPopup {
                rect: [r.x, r.y, r.width, r.height],
                kind,
            }
        };
    }
    popups.len()
}

/// Keeps window `id`'s frame showing while what it changes to comes, for
/// up to `ms` milliseconds (at most 250), until asked with `ms` 0
/// (`Ui::hold_frames`, `release_frames`).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_hold_frames(id: WindowId, ms: f64) {
    let Some(ui) = win(id).and_then(|w| w.ui()) else {
        return;
    };
    match ms > 0. && ms.is_finite() {
        true => ui.hold_frames(std::time::Duration::from_secs_f64(ms / 1e3)),
        false => ui.release_frames(),
    }
}

/// Window `id`'s find bar (Command-F, Control-F elsewhere), as an app's own
/// menu drives it: `op` 0 opens it (false while find is off), 1 closes it,
/// 2 finds the `len` bytes at `query`, 3 finds what is selected (false with
/// nothing selected), 4 the next match and 5 the one before (wrapping), 6
/// turns find on and 7 off (Command-F left to the app). False for a window
/// that isn't open.
///
/// # Safety
/// `query` is `len` bytes, live for the call (unread unless `op` is 2).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_find(
    id: WindowId,
    op: u32,
    query: *const u8,
    len: usize,
) -> bool {
    let Some(mut ui) = win(id).and_then(|w| w.ui()) else {
        return false;
    };
    match op {
        0 => return ui.open_find(),
        1 => ui.close_find(),
        // SAFETY: the caller's.
        2 => ui.find_text(unsafe { text(query, len) }.unwrap_or_default()),
        3 => return ui.find_selection(),
        4 => ui.find_next(),
        5 => ui.find_previous(),
        6 | 7 => ui.set_find_in_page(op == 6),
        _ => return false,
    }
    true
}

/// What window `id`'s find bar shows (`Ui::find_status`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawFindStatus {
    /// The bar is open.
    pub open: bool,
    /// Every row of every list is counted.
    pub done: bool,
    /// The matches found so far.
    pub count: u64,
    /// The current match, from 0; -1 for none.
    pub current: i64,
}

/// Window `id`'s find bar written to `out`, what it looks for lent to `f`
/// (with `data` and `user`) for the call. False for a window that isn't open.
///
/// # Safety
/// `out` is writable; `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_find_status(
    id: WindowId,
    out: *mut RawFindStatus,
    f: crate::platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(ui) = win(id).and_then(|w| w.ui()) else {
        return false;
    };
    let status = ui.find_status();
    // SAFETY: the caller's.
    unsafe {
        *out = RawFindStatus {
            open: status.open,
            done: status.done,
            count: status.count as u64,
            current: status.current.map_or(-1, |at| at as i64),
        };
        f(data, user, status.query.as_ptr(), status.query.len());
    }
    true
}

/// Window `id`'s selected text (its selectable text's, not a field's), as
/// a copy puts it on the clipboard: plain, or HTML with `html`, lent to `f`
/// (with `data` and `user`) for the call. False, `f` not called, with
/// nothing selected.
///
/// # Safety
/// `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_selected_text(
    id: WindowId,
    html: bool,
    f: crate::platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(ui) = win(id).and_then(|w| w.ui()) else {
        return false;
    };
    if !ui.has_text_selection() {
        return false;
    }
    let text = if html {
        ui.selected_html()
    } else {
        ui.selected_text()
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) };
    true
}

/// Clears window `id`'s text selection (`clear` false), or shows the
/// platform's definition of its selected word over it (Look Up on macOS;
/// false where the platform has none).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_selection(id: WindowId, look_up: bool) -> bool {
    let Some(ui) = win(id).and_then(|w| w.ui()) else {
        return false;
    };
    if !look_up {
        ui.clear_text_selection();
        return true;
    }
    zgx_script::native::areas::reactive::platform().is_some_and(|p| ui.look_up_selection(&p))
}

/// What a window is and does past its states: its bounds' place known, the
/// display it is on (-1 unknown), its corner radius in points, and what
/// the platform lets it do (`zgx_desktop::WindowCapabilities`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawWindowInfo {
    pub display: i32,
    pub corner_radius: f64,
    pub global_position: bool,
    pub placement: bool,
    pub interactive_drag: bool,
    pub native_fullscreen: bool,
    pub blur_behind: bool,
    pub popup_blur_behind: bool,
    pub blur_pass: u16,
    pub blur_lift: u8,
}

/// A display: its place among them, its name (lent), its top left and size
/// in physical pixels, its scale, its refresh rate (0 unknown) and whether
/// it is the primary one.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawDisplay {
    pub index: u32,
    pub name: RawStr,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub refresh_hz: f64,
    pub primary: bool,
}
/// What hears the displays: `count` of them, lent for the call.
pub type DisplaysFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, at: *const RawDisplay, count: usize);

/// `RawWindowOptions::flags`.
pub mod window_flag {
    pub const TRANSPARENT: u32 = 1;
    /// The person can't resize it.
    pub const FIXED: u32 = 2;
    /// No frame or title bar of the platform's.
    pub const UNDECORATED: u32 = 4;
    pub const FULLSCREEN: u32 = 8;
    pub const NO_SHADOW: u32 = 16;
    /// Over the whole display, menu bar and dock included.
    pub const COVERS_DISPLAY: u32 = 32;
    /// Made hidden (laid out and drawn), for the app to show.
    pub const HIDDEN: u32 = 64;
    /// Its glass is the blur alone.
    pub const GLASS_PLAIN: u32 = 128;
    /// At `x`, `y`.
    pub const PLACED: u32 = 256;
    /// Its top left `under_x`, `under_y` up and left of the pointer.
    pub const UNDER_POINTER: u32 = 512;
    pub const ALWAYS_ON_TOP: u32 = 1024;
}

/// A window's options (`zgx_desktop::WindowOptions`): what is 0 or empty is
/// the default.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawWindowOptions {
    pub title: RawStr,
    /// Points; 0 for the default (960 by 720).
    pub width: f64,
    pub height: f64,
    /// Points; 0 by 0, none.
    pub min_width: f64,
    pub min_height: f64,
    pub max_width: f64,
    pub max_height: f64,
    /// Its top left in physical desktop pixels, with `PLACED`.
    pub x: i32,
    pub y: i32,
    /// With `UNDER_POINTER`.
    pub under_x: f64,
    pub under_y: f64,
    /// Frames a second at most (0: the display's).
    pub max_frame_rate: f64,
    /// A Windows caption's height in points (0: the system's).
    pub caption_height: f64,
    /// The name its frame is saved under (macOS).
    pub frame_autosave: RawStr,
    /// The tab group it joins (macOS).
    pub tabbing_id: RawStr,
    /// Which display it opens on: -1 the platform's choice, -2 the primary,
    /// -3 the one named `display_name`, else its place.
    pub display: i32,
    pub display_name: RawStr,
    /// [`window_flag`]s.
    pub flags: u32,
    /// 0 standard, 1 inset (content under a see-through title bar), 2 hidden.
    pub titlebar: u32,
    /// 0 none, else [`GLASS_MATERIALS`]' place + 1.
    pub glass: u32,
    /// 0 automatic, 1 preferred, 2 disallowed (macOS's window tabs).
    pub tabbing: u32,
    /// A boolean state it shows while true (null: none), followed.
    pub visible: *const c_void,
}

/// Text, owned; empty for none or not UTF-8.
///
/// # Safety
/// `s` is as long as it says.
unsafe fn owned(s: RawStr) -> String {
    // SAFETY: the caller's.
    unsafe { text(s.at, s.len) }.unwrap_or("").to_owned()
}

/// What a window's content is: its view (from `zgx_view_build`, taken),
/// made with its number.
pub type WindowBuildFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, window: WindowId) -> *mut View;

/// A function, its words, and what lets them go (once).
struct Pack<F: Copy> {
    f: F,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
}
impl<F: Copy> Drop for Pack<F> {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: the caller's: called once, as it is let go.
            unsafe { free(self.data, self.user) }
        }
    }
}

// Item windows: one for each item of a list.

/// An item's window's options, for its key: written into `out` (its texts
/// live until the call returns).
pub type ItemOptionsFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    key: u64,
    out: *mut RawWindowOptions,
);
/// An item's window's content, for its key and window.
pub type ItemBuildFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    key: u64,
    window: WindowId,
) -> *mut View;
/// The person closed an item's window: the app lets the item go.
pub type ItemClosedFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, key: u64);

/// Item windows (Luau's `ui.windows`): `count` items, keyed by `keys`.
#[repr(C)]
pub struct RawItemWindows {
    /// How many items: a whole-number state, followed.
    pub count: *const c_void,
    pub keys: zgx_script::native::KeysFn,
    pub options: ItemOptionsFn,
    pub build: ItemBuildFn,
    /// Null: none.
    pub closed: Option<ItemClosedFn>,
    pub data: *mut c_void,
    pub user: *mut c_void,
    pub free: Option<Callback>,
}

// Menus.

/// What hears a menu's action: its id, lent for the call.
pub type MenuActionFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, action: *const u8, len: usize);

/// `f` hears every menu item chosen (in any window: the app's menus, a
/// rendered menu bar, a standard item nothing took), with `data` and
/// `user`; null hears none.
///
/// # Safety
/// `f` may be called with `data` and `user` until another is given.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_on_menu_action(
    f: Option<MenuActionFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    MENU_ACTION.with(|m| m.set(f.map(|f| (f, data, user))));
}

/// A menu: its title and entries.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawMenu {
    pub label: RawStr,
    pub entries: *const RawMenuEntry,
    pub entries_len: usize,
}
/// One entry of a menu: `kind` 0 an item (`label`, `action`, `keys` as
/// "cmd+shift+n", `flags`), 1 a submenu (`submenu`), 2 a separator, 3 a
/// standard item (`standard`: undo, redo, cut, copy, paste, select all,
/// toggle full screen: 0 to 6).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawMenuEntry {
    pub kind: u32,
    /// 1 disabled, 2 a toggle, 4 checked.
    pub flags: u32,
    pub standard: u32,
    pub label: RawStr,
    pub action: RawStr,
    pub keys: RawStr,
    pub submenu: RawMenu,
}

// The sizes `bindings/odin/zgx/windows.odin` asserts of its copies.
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(size_of::<RawWindowOptions>() == 184);
    assert!(size_of::<RawMenuEntry>() == 96);
    assert!(size_of::<RawDisplay>() == 64);
    assert!(size_of::<RawWindowInfo>() == 32);
};
// And on wasm32 (a page's), pointers and `usize`s half as wide.
#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(size_of::<RawWindowOptions>() == 144);
    assert!(size_of::<RawMenuEntry>() == 52);
    assert!(size_of::<RawDisplay>() == 56);
    assert!(size_of::<RawWindowInfo>() == 32);
};

/// A command as the app declares it (`ui.command`): its id (unique), title
/// (empty: its id), menu (empty: "File") and shortcut ("cmd+shift+n"), and
/// flags: 1 a separator line in its menu instead, 2 its key the app's
/// before a focused page or terminal.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawCommand {
    pub id: RawStr,
    pub title: RawStr,
    pub menu: RawStr,
    pub key: RawStr,
    pub flags: u32,
}

/// Adds a command to the app's menus (in place of one with its id), run by
/// `run` (with `data` and `user`) from its menu item, its key or a command
/// palette; `free` lets them go as it is removed or replaced, or the app
/// ends. False without an app or a headless interface.
///
/// # Safety
/// `command`'s texts are as long as they say, live for the call; `run`
/// may be called with `data` and `user` until `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_command_add(
    command: *const RawCommand,
    run: Option<Callback>,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> bool {
    let pack = Pack {
        f: run,
        data,
        user,
        free,
    };
    let Some(main) = win(zgx_window_main()) else {
        return false;
    };
    // SAFETY: the caller's.
    let raw = unsafe { &*command };
    // SAFETY (each): the caller's.
    let (id, title, menu, key) = unsafe {
        (
            owned(raw.id),
            owned(raw.title),
            owned(raw.menu),
            owned(raw.key),
        )
    };
    let command = commands::AppCommand {
        title: if title.is_empty() { id.clone() } else { title },
        id,
        menu: if menu.is_empty() { "File".into() } else { menu },
        key: (!key.is_empty()).then_some(key),
        separator: raw.flags & 1 != 0,
        reserved: raw.flags & 2 != 0,
    };
    let runs: Option<Rc<dyn Fn()>> = pack.f.map(|f| {
        let pack = Rc::new(pack);
        Rc::new(move || {
            // SAFETY: the caller's: live until `free`, as the pack goes.
            unsafe { f(pack.data, pack.user) }
        }) as Rc<dyn Fn()>
    });
    commands::add(&main.runtime, command, runs);
    // Without an app (a headless interface): listed, run, not shown.
    let _ = host::publish();
    true
}

/// Removes the command `id`; whether there was one.
///
/// # Safety
/// `id` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_command_remove(id: *const u8, len: usize) -> bool {
    // SAFETY: the caller's.
    let Some(id) = (unsafe { text(id, len) }) else {
        return false;
    };
    let had = commands::remove(id);
    if had {
        let _ = host::publish();
    }
    had
}

/// Runs the command `id` as its menu item would; whether there is one.
///
/// # Safety
/// `id` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_command_run(id: *const u8, len: usize) -> bool {
    // SAFETY: the caller's.
    unsafe { text(id, len) }.is_some_and(commands::run)
}

/// The id of the command holding the shortcut `keys` ("cmd+shift+n", its
/// parts in any order) now, lent to `f` for the call: a rebinding's
/// conflict. False (and `f` not called) when none holds it.
///
/// # Safety
/// `keys` is `len` bytes, live for the call; `f` is called with `data`
/// and `user`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_shortcut_owner(
    keys: *const u8,
    len: usize,
    f: crate::platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(id) = unsafe { text(keys, len) }.and_then(commands::owner) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, id.as_ptr(), id.len()) };
    true
}

/// How a prompt was answered: 0 OK, 1 Cancel, 2 Yes, 3 No, 4 a button the
/// platform labelled otherwise (its label), 5 it couldn't show (why); the
/// text lent for the call.
pub type PromptFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    answer: u32,
    at: *const u8,
    len: usize,
);

/// The host view's name `app_menu_bar` shows (`ui.host_view`).
pub const MENU_BAR: &str = "zgx.app_menu_bar";

// The app.

/// What the system tells the app (`ApplicationEvent`): `kind` 0 open these
/// URLs (`count` of them, lent for the call), 1 show a window again (the
/// dock icon was clicked, the app relaunched).
pub type AppEventFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    kind: u32,
    urls: *const RawStr,
    count: usize,
);

/// An app's options: its first window's, and the app's own.
#[repr(C)]
pub struct RawAppOptions {
    pub window: RawWindowOptions,
    /// A reverse-DNS id (`"dev.zgx.notes"`): the system then hands the app
    /// what it opens with it (`on_event`). Empty: none.
    pub application_id: RawStr,
    /// Linux's desktop file id. Empty: none.
    pub desktop_id: RawStr,
    /// It runs on as its last window closes, until `zgx_app_quit`.
    pub keep_running: bool,
    pub on_event: Option<AppEventFn>,
    pub data: *mut c_void,
    pub user: *mut c_void,
}
