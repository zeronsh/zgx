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
use crate::{platform::RawStr, take_view, text};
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
use zgx_desktop::{
    AppMenu, AppMenuEntry, ApplicationEvent, DisplaySelector, FullScreenTransition, Glass,
    GlassMaterial, MenuAccelerator, StandardItem, Tabbing, Titlebar, WindowBounds, WindowContext,
    WindowFactory, WindowHandle, WindowInfo, WindowLevel, WindowOptions,
};
use zgx_script::native::{Callback, areas::components::commands, areas::reactive::hosted, lent};

/// A window's number: 0 is none.
pub type WindowId = u64;

/// A window as this keeps it.
struct Win {
    ui: WeakUi,
    runtime: Runtime,
    /// None for a headless interface's.
    handle: Option<WindowHandle>,
    viewport: Signal<(f32, f32)>,
    info: Option<WindowInfo>,
    maximized: Option<Signal<bool>>,
    transition: Option<Signal<Option<FullScreenTransition>>>,
    /// Whether it showed as it opened (`WindowOptions::visible`).
    visible: bool,
    /// Its states, as first asked: each a handle lent to the caller, and
    /// what keeps it.
    states: RefCell<HashMap<u32, LentState>>,
    /// Its native prompts; None for a headless interface's.
    dialogs: Option<zgx_desktop::FileDialogs>,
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
    /// The app's window (or the newest headless interface's), and the
    /// factory opening others.
    static MAIN: Cell<WindowId> = const { Cell::new(0) };
    static FACTORY: RefCell<Option<(WindowFactory, Runtime)>> = const { RefCell::new(None) };
    /// What hears the menus' actions (`zgx_on_menu_action`).
    static MENU_ACTION: Cell<Option<(MenuActionFn, *mut c_void, *mut c_void)>> =
        const { Cell::new(None) };
    /// The menus set, for `app_menu_bar` (made as menus are first set).
    static MENUS: RefCell<Option<Signal<Vec<AppMenu>>>> = const { RefCell::new(None) };
    /// The menus the app set (`zgx_set_menus`), its commands added to them
    /// as they are published.
    static SET_MENUS: RefCell<Vec<AppMenu>> = const { RefCell::new(Vec::new()) };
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

/// Keeps `cx`'s window as `id`, until it closes; it hears the menus.
fn keep(id: WindowId, cx: &mut WindowContext, visible: bool) {
    let record = Win {
        ui: cx.ui.downgrade(),
        runtime: cx.ui.runtime.clone(),
        handle: Some(cx.window.clone()),
        viewport: cx.viewport.clone(),
        info: Some(cx.window_info.clone()),
        maximized: Some(cx.maximized.clone()),
        transition: Some(cx.full_screen_transition.clone()),
        visible,
        states: RefCell::default(),
        dialogs: Some(cx.dialogs.clone()),
    };
    WINDOWS.with(|w| w.borrow_mut().insert(id, Rc::new(record)));
    cx.on_menu_action(|action| {
        if commands::run(&action.0) {
            return;
        }
        if let Some((f, data, user)) = MENU_ACTION.with(Cell::get) {
            // SAFETY: the function given with its words, live until another is.
            unsafe { f(data, user, action.0.as_ptr(), action.0.len()) }
        }
    });
    cx.on_closed(move || forget(id));
}

/// Keeps the app's first window as the main one (`zgx_app_run`).
pub(crate) fn keep_main(cx: &mut WindowContext, visible: bool) {
    let id = next_id();
    keep(id, cx, visible);
    MAIN.with(|m| m.set(id));
    let runtime = cx.ui.runtime.clone();
    FACTORY.with(|f| *f.borrow_mut() = Some((cx.windows.clone(), runtime)));
}
/// Keeps a headless interface's window, the main one while it lives: its
/// number, to forget it by.
pub(crate) fn keep_headless(ui: &zgx::widgets::Ui, width: f32, height: f32) -> WindowId {
    let id = next_id();
    let record = Win {
        ui: ui.downgrade(),
        runtime: ui.runtime.clone(),
        handle: None,
        viewport: ui.runtime.signal((width, height)),
        info: None,
        maximized: None,
        transition: None,
        visible: true,
        states: RefCell::default(),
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
            forget_commands();
        }
    });
}
/// The app has ended: its windows are gone.
pub(crate) fn end_app() {
    let all: Vec<_> = WINDOWS.with(|w| w.borrow_mut().drain().collect());
    drop(all);
    MAIN.with(|m| m.set(0));
    FACTORY.with(|f| f.borrow_mut().take());
    crate::embed::audio::app_ended();
    MENUS.with(|m| m.borrow_mut().take());
    MENU_ACTION.with(|m| m.set(None));
    SET_MENUS.with(|m| m.borrow_mut().clear());
    forget_commands();
}
/// Every command gone, and what followed their keys.
fn forget_commands() {
    KEYS_FOLLOWED.with(|k| k.borrow_mut().clear());
    commands::clear();
}

/// The app's window (or the newest headless interface's): 0 before one.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_main() -> WindowId {
    MAIN.with(Cell::get)
}

/// Whether window `id` is open (its record kept).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_open_now(id: WindowId) -> bool {
    win(id).is_some_and(|w| w.handle.as_ref().is_none_or(|h| !h.is_closed()))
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
    let Some(ui) = w.ui.upgrade() else {
        return std::ptr::null();
    };
    let constant = |w: &Win, v: bool| (w.runtime.signal(v), None);
    let (state, effect) = match which {
        which::ACTIVE => mirror(&w, ui.observe_window_active()),
        which::SHOWN => mirror(&w, ui.observe_shown()),
        which::FULL_SCREEN => match &w.info {
            Some(info) => mirror(&w, info.fullscreen.clone()),
            None => constant(&w, false),
        },
        which::MAXIMIZED => match &w.maximized {
            Some(maximized) => mirror(&w, maximized.clone()),
            None => constant(&w, false),
        },
        which::VISIBLE => {
            let state = w.runtime.signal(w.visible);
            let (wanted, handle, shown) = (state.clone(), w.handle.clone(), Cell::new(w.visible));
            let effect = w.runtime.effect(move || {
                let now = wanted.get();
                if shown.replace(now) != now
                    && let Some(handle) = &handle
                {
                    handle.set_visible(now);
                }
            });
            (state, Some(effect))
        }
        which::ZOOMABLE => {
            let state = w.runtime.signal(ui.zoomable());
            let (wanted, weak) = (state.clone(), w.ui.clone());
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
    let Some(ui) = w.ui.upgrade() else {
        return std::ptr::null();
    };
    let (state, effect) = match which {
        which::ZOOM => {
            let state = w.runtime.signal(ui.zoom());
            // As its keys zoom it.
            let (told, weak) = (state.downgrade(), w.ui.clone());
            ui.on_zoom(move || {
                if let (Some(state), Some(ui)) = (told.upgrade(), weak.upgrade()) {
                    let now = ui.zoom();
                    if state.with_untracked(|was| *was != now) {
                        state.set(now);
                    }
                }
            });
            // As the app sets it.
            let (wanted, weak) = (state.clone(), w.ui.clone());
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
        which::WIDTH | which::HEIGHT => {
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

/// Window `id`'s rect `which`, in points from its top left: 0 where the app
/// may draw in its title bar (none for a standard title bar, in full screen,
/// and where the platform doesn't say), 1 its own buttons there (none where
/// it has none); in physical desktop pixels, 2 its client area (its top
/// left none where the platform doesn't say: `x` and `y` NaN). Into `out`
/// (x, y, width, height), followed when read in a computed value or an
/// effect; false, `out` untouched, when it has none.
///
/// # Safety
/// `out` holds four `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_rect(id: WindowId, which: u32, out: *mut f32) -> bool {
    let Some(info) = win(id).and_then(|w| w.info.clone()) else {
        return false;
    };
    let rect = match which {
        0 => info
            .titlebar_area
            .get()
            .map(|r| [r.x, r.y, r.width, r.height]),
        1 => info.controls.get().map(|r| [r.x, r.y, r.width, r.height]),
        2 => {
            let b = info.bounds.get();
            let (x, y) = b
                .position
                .map_or((f32::NAN, f32::NAN), |(x, y)| (x as f32, y as f32));
            Some([x, y, b.size.0 as f32, b.size.1 as f32])
        }
        _ => None,
    };
    let Some(rect) = rect else {
        return false;
    };
    // SAFETY: the caller's: four floats.
    unsafe { std::ptr::copy_nonoverlapping(rect.as_ptr(), out, 4) };
    true
}

/// While window `id` goes into full screen (1) or out (2), as macOS
/// animates it, and about how many seconds it takes into `duration`; 0
/// otherwise (always on Linux and Windows). Followed, as
/// [`zgx_window_rect`].
///
/// # Safety
/// `duration` is null or holds an `f64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_transition(id: WindowId, duration: *mut f64) -> u32 {
    let Some(transition) = win(id).and_then(|w| w.transition.clone()) else {
        return 0;
    };
    let (phase, took) = match transition.get() {
        Some(FullScreenTransition::Entering(d)) => (1, d),
        Some(FullScreenTransition::Leaving(d)) => (2, d),
        None => return 0,
    };
    if !duration.is_null() {
        // SAFETY: the caller's.
        unsafe { *duration = took.as_secs_f64() };
    }
    phase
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
    let Some(ui) = win(id).and_then(|w| w.ui.upgrade()) else {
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
    let Some(ui) = win(id).and_then(|w| w.ui.upgrade()) else {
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
    let Some(mut ui) = win(id).and_then(|w| w.ui.upgrade()) else {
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
    let Some(ui) = win(id).and_then(|w| w.ui.upgrade()) else {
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
    let Some(ui) = win(id).and_then(|w| w.ui.upgrade()) else {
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
    let Some(ui) = win(id).and_then(|w| w.ui.upgrade()) else {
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

/// Window `id`'s info into `out`, followed as [`zgx_window_rect`]; false
/// for a window that isn't open or has none (headless).
///
/// # Safety
/// `out` holds a [`RawWindowInfo`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_info_get(id: WindowId, out: *mut RawWindowInfo) -> bool {
    let Some(info) = win(id).and_then(|w| w.info.clone()) else {
        return false;
    };
    let c = info.capabilities.get();
    // SAFETY: the caller's.
    unsafe {
        *out = RawWindowInfo {
            display: info.current_display.get().map_or(-1, |d| d as i32),
            corner_radius: info.corner_radius.get(),
            global_position: c.global_position,
            placement: c.placement,
            interactive_drag: c.interactive_drag,
            native_fullscreen: c.native_fullscreen,
            blur_behind: c.blur_behind,
            popup_blur_behind: c.popup_blur_behind,
            blur_pass: c.blur_pass,
            blur_lift: c.blur_lift,
        }
    };
    true
}

/// Why window `id`'s last placement or drag was refused, lent to `f` for
/// the call; false (`f` not called) when none was.
///
/// # Safety
/// `f` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_last_error(
    id: WindowId,
    f: crate::platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(why) = win(id).and_then(|w| w.info.as_ref().and_then(|i| i.last_request_error.get()))
    else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, why.as_ptr(), why.len()) };
    true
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

/// The displays connected, as window `id` last read them, lent to `f`;
/// followed as [`zgx_window_rect`]. False (`f` not called) for a window
/// with none to read (headless, not open).
///
/// # Safety
/// `f` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_displays(
    id: WindowId,
    f: DisplaysFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(info) = win(id).and_then(|w| w.info.clone()) else {
        return false;
    };
    let displays = info.displays.get();
    let raw: Vec<RawDisplay> = displays
        .iter()
        .map(|d| {
            let name = d.name.as_deref().unwrap_or("");
            RawDisplay {
                index: d.index as u32,
                name: RawStr {
                    at: name.as_ptr(),
                    len: name.len(),
                },
                x: d.position.0,
                y: d.position.1,
                width: d.size.0,
                height: d.size.1,
                scale: d.scale_factor,
                refresh_hz: d.refresh_rate_hz.unwrap_or(0.),
                primary: d.primary,
            }
        })
        .collect();
    // SAFETY: the caller's.
    unsafe { f(data, user, raw.as_ptr(), raw.len()) };
    true
}

// What a window does.

fn handle(id: WindowId) -> Option<WindowHandle> {
    win(id).and_then(|w| w.handle.clone())
}

/// Turns window `id`'s `which` on or off: 0 full screen, 1 minimized, 2
/// maximized, 3 shown, 4 the platform's frame and title bar, 5 its shadow,
/// 6 the pointer passing through it, 7 over other apps' windows.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_flag(id: WindowId, which: u32, on: bool) {
    let Some(h) = handle(id) else {
        return;
    };
    match which {
        0 => h.set_fullscreen(on),
        1 => h.set_minimized(on),
        2 => h.set_maximized(on),
        3 => h.set_visible(on),
        4 => h.set_decorations(on),
        5 => h.set_shadow(on),
        6 => h.set_pointer_passthrough(on),
        7 => h.set_level(match on {
            true => WindowLevel::AlwaysOnTop,
            false => WindowLevel::Normal,
        }),
        _ => {}
    }
}

/// Asks for window `id`'s size `which` in points: 0 its content's, 1 the
/// smallest and 2 the largest the person can resize it to (0 by 0: no
/// limit).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_size(id: WindowId, which: u32, width: f64, height: f64) {
    let Some(h) = handle(id) else {
        return;
    };
    let limit = (width > 0. || height > 0.).then_some((width, height));
    match which {
        0 => h.set_inner_size(width, height),
        1 => h.set_min_inner_size(limit),
        2 => h.set_max_inner_size(limit),
        _ => {}
    }
}

/// Moves and resizes window `id`: its top left at `x`, `y` (where `placed`)
/// and its content `width` by `height`, in physical desktop pixels.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_bounds(
    id: WindowId,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    placed: bool,
) {
    if let Some(h) = handle(id) {
        let bounds = WindowBounds::new(width, height);
        h.set_bounds(if placed { bounds.at(x, y) } else { bounds });
    }
}

/// Window `id`'s title (`len` bytes).
///
/// # Safety
/// `at` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_set_title(id: WindowId, at: *const u8, len: usize) {
    // SAFETY: the caller's.
    if let (Some(h), Some(title)) = (handle(id), unsafe { text(at, len) }) {
        h.set_title(title);
    }
}

/// The glass behind window `id` (`glass` 0 none, else one of
/// [`GLASS_MATERIALS`]' places + 1; `plain`, the blur alone).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_glass(id: WindowId, glass: u32, plain: bool) {
    if let Some(h) = handle(id) {
        h.set_glass(glass_of(glass, plain));
    }
}

/// Window `id` shown light (1) or dark (2) whatever the system shows, or as
/// the system does (0).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_appearance(id: WindowId, appearance: u32) {
    use zgx::theme::Appearance;
    if let Some(h) = handle(id) {
        h.set_theme(match appearance {
            1 => Some(Appearance::Light),
            2 => Some(Appearance::Dark),
            _ => None,
        });
    }
}

/// Caps window `id`'s frames at `hz` a second (0: the display's).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_frame_rate(id: WindowId, hz: f64) {
    if let Some(h) = handle(id) {
        h.set_max_frame_rate((hz > 0.).then_some(hz));
    }
}

/// Window `id` does `what`: 0 asks to be the active window, 1 starts a
/// native move (from a press on a custom title bar), 2 closes as if its
/// close button were pressed (the app may refuse), 3 closes at once, 4
/// reads its bounds and displays again, 5 repaints all of it on its next
/// frame.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_do(id: WindowId, what: u32) {
    let Some(h) = handle(id) else {
        return;
    };
    match what {
        0 => h.request_focus(),
        1 => h.drag_window(),
        2 => h.request_close(),
        3 => h.close(),
        4 => h.refresh_window_info(),
        5 => h.request_redraw(),
        _ => {}
    }
}

/// Shows `menu`'s entries as a native pop-up menu at `x`, `y` (points from
/// the top left of window `id`'s content; macOS, elsewhere nothing): a
/// chosen item's action goes to the menu action handler
/// (`zgx_on_menu_action`), and the press that opened it ends as it closes.
/// False without the window.
///
/// # Safety
/// `menu` is as [`zgx_set_menus`]' are, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_context_menu(
    id: WindowId,
    menu: *const RawMenu,
    x: f64,
    y: f64,
) -> bool {
    let Some(h) = handle(id) else {
        return false;
    };
    // SAFETY: the caller's.
    let entries = unsafe { self::menu(&*menu) }.entries;
    h.show_context_menu(entries, x, y);
    true
}

thread_local! {
    /// The window whose content a build function is making (its context),
    /// while it does: what `zgx_window_on_close_request` and
    /// `zgx_window_on_closed` add to.
    static BUILDING: Cell<*mut WindowContext> = const { Cell::new(std::ptr::null_mut()) };
}

/// Makes `cx` the window being built (null: none) until the next call: the
/// one before, to put back.
pub(crate) fn set_building(cx: *mut WindowContext) -> *mut WindowContext {
    BUILDING.replace(cx)
}

/// What a window asks as it's asked to close: true lets it.
pub type CloseFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> bool;

/// Called while a window's content is built (its build function, or the
/// app's first window's): `f` is asked as the window is asked to close
/// (its close button, `zgx_window_do`'s 2, the app menu's Quit), false
/// keeping it open, in place of one given before. `free`, if given, is
/// called with `data` and `user` once the window has closed. False, and
/// `free` called at once, outside a window's build.
///
/// # Safety
/// `f` and `free` may be called with `data` and `user` until `free` has
/// been.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_on_close_request(
    f: CloseFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> bool {
    let pack = Pack {
        f,
        data,
        user,
        free,
    };
    let cx = BUILDING.get();
    if cx.is_null() {
        return false;
    }
    // SAFETY: a window being built: its context lives through the build.
    let cx = unsafe { &mut *cx };
    // SAFETY: the caller's.
    cx.on_close_requested(move || unsafe { (pack.f)(pack.data, pack.user) });
    true
}

/// Called while a window's content is built: `f` runs once as the window
/// closes, before its state goes (each given runs, in order), then `free`,
/// if given. A session's end on macOS closes windows without asking: save
/// here. False, and `free` called at once, outside a window's build.
///
/// # Safety
/// `f` and `free` may be called with `data` and `user` until `free` has
/// been.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_on_closed(
    f: Callback,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> bool {
    let pack = Pack {
        f,
        data,
        user,
        free,
    };
    let cx = BUILDING.get();
    if cx.is_null() {
        return false;
    }
    // SAFETY: a window being built: its context lives through the build.
    let cx = unsafe { &mut *cx };
    cx.on_closed(move || {
        // SAFETY: the caller's.
        unsafe { (pack.f)(pack.data, pack.user) };
        drop(pack);
    });
    true
}

// Opening windows.

/// The glass materials, in the order the bindings number them (Luau's).
pub const GLASS_MATERIALS: [GlassMaterial; 15] = [
    GlassMaterial::Hud,
    GlassMaterial::Liquid,
    GlassMaterial::UnderWindowBackground,
    GlassMaterial::UnderPageBackground,
    GlassMaterial::WindowBackground,
    GlassMaterial::ContentBackground,
    GlassMaterial::Titlebar,
    GlassMaterial::HeaderView,
    GlassMaterial::Sidebar,
    GlassMaterial::Menu,
    GlassMaterial::Popover,
    GlassMaterial::Sheet,
    GlassMaterial::ToolTip,
    GlassMaterial::FullScreenUi,
    GlassMaterial::Selection,
];
fn glass_of(glass: u32, plain: bool) -> Option<Glass> {
    let material = *GLASS_MATERIALS.get((glass as usize).checked_sub(1)?)?;
    let made = Glass::new(material);
    Some(if plain { made.plain() } else { made })
}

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

/// The options `raw` describes, and the state its visibility follows.
///
/// # Safety
/// `raw`'s texts are as long as they say; its `visible` is null or a live
/// boolean state.
pub(crate) unsafe fn window_options(
    raw: &RawWindowOptions,
) -> (WindowOptions, Option<Signal<bool>>) {
    use window_flag as f;
    let on = |flag: u32| raw.flags & flag != 0;
    let size = |w: f64, h: f64| (w > 0. || h > 0.).then_some((w, h));
    let defaults = WindowOptions::default();
    // SAFETY: the caller's, each below.
    let visible =
        (!raw.visible.is_null()).then(|| Signal::clone(&*unsafe { lent::<bool>(raw.visible) }));
    let title = unsafe { owned(raw.title) };
    let autosave = unsafe { owned(raw.frame_autosave) };
    let tabbing_id = unsafe { owned(raw.tabbing_id) };
    let options = WindowOptions {
        title: if title.is_empty() {
            defaults.title
        } else {
            title
        },
        width: if raw.width > 0. {
            raw.width
        } else {
            defaults.width
        },
        height: if raw.height > 0. {
            raw.height
        } else {
            defaults.height
        },
        transparent: on(f::TRANSPARENT),
        resizable: !on(f::FIXED),
        decorations: !on(f::UNDECORATED),
        fullscreen: on(f::FULLSCREEN),
        min_size: size(raw.min_width, raw.min_height),
        max_size: size(raw.max_width, raw.max_height),
        bounds: on(f::PLACED).then(|| {
            WindowBounds::new(
                (if raw.width > 0. {
                    raw.width
                } else {
                    defaults.width
                }) as u32,
                (if raw.height > 0. {
                    raw.height
                } else {
                    defaults.height
                }) as u32,
            )
            .at(raw.x, raw.y)
        }),
        display: match raw.display {
            -2 => Some(DisplaySelector::Primary),
            // SAFETY: the caller's.
            -3 => Some(DisplaySelector::Name(unsafe { owned(raw.display_name) })),
            i if i >= 0 => Some(DisplaySelector::Index(i as usize)),
            _ => None,
        },
        max_frame_rate: (raw.max_frame_rate > 0.).then_some(raw.max_frame_rate),
        titlebar: match raw.titlebar {
            1 => Titlebar::Inset,
            2 => Titlebar::Hidden,
            _ => Titlebar::Standard,
        },
        glass: glass_of(raw.glass, on(f::GLASS_PLAIN)),
        under_pointer: on(f::UNDER_POINTER).then_some((raw.under_x, raw.under_y)),
        tabbing: match raw.tabbing {
            1 => Tabbing::Preferred,
            2 => Tabbing::Disallowed,
            _ => Tabbing::Automatic,
        },
        tabbing_identifier: (!tabbing_id.is_empty()).then_some(tabbing_id),
        frame_autosave: (!autosave.is_empty()).then_some(autosave),
        level: match on(f::ALWAYS_ON_TOP) {
            true => WindowLevel::AlwaysOnTop,
            false => WindowLevel::Normal,
        },
        shadow: !on(f::NO_SHADOW),
        covers_display: on(f::COVERS_DISPLAY),
        visible: !on(f::HIDDEN) && visible.as_ref().is_none_or(|v| v.with_untracked(|v| *v)),
        caption_height: (raw.caption_height > 0.).then_some(raw.caption_height),
        ..defaults
    };
    (options, visible)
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

/// Builds window `id`'s content in `cx` with `build`, keeping its record
/// while it is open; `visible`, if given, shows and hides it.
fn setup(
    id: WindowId,
    cx: &mut WindowContext,
    shown: bool,
    visible: Option<Signal<bool>>,
    build: impl FnOnce(WindowId) -> View,
) {
    keep(id, cx, shown);
    if let Some(visible) = visible {
        let window = cx.window.clone();
        let follow = cx
            .ui
            .runtime
            .effect(move || window.set_visible(visible.get()));
        cx.on_closed(move || drop(follow));
    }
    let was = set_building(cx);
    let view = build(id);
    set_building(was);
    let handle = cx.render(hosted(view));
    zgx_script::native::areas::text::mounted(handle);
}

/// Opens a window with `options`, made as the event loop next turns: its
/// number, at once (0 with no app running). `build` makes its content,
/// given that number; `free`, if given, is called with `data` and `user`
/// once the window has closed (at once if none opens).
///
/// # Safety
/// `options`' texts are as long as they say, live for the call; `build`
/// and `free` may be called with `data` and `user` until `free` has been.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_open(
    options: *const RawWindowOptions,
    build: WindowBuildFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> WindowId {
    let pack = Pack {
        f: build,
        data,
        user,
        free,
    };
    let Some((factory, _)) = factory() else {
        return 0;
    };
    // SAFETY: the caller's.
    let (options, visible) = unsafe { window_options(&*options) };
    let id = next_id();
    let shown = options.visible;
    factory.open(options, move |cx| {
        setup(id, cx, shown, visible, |id| {
            // SAFETY: the caller's: a view of `zgx_view_build`'s, or null.
            unsafe { take_view((pack.f)(pack.data, pack.user, id)) }
        });
        cx.on_closed(move || drop(pack));
    });
    id
}

/// A declared window (`ui.window`): open while its state is.
struct Declared {
    _follow: Effect,
    handle: Rc<RefCell<Option<WindowHandle>>>,
}
impl Drop for Declared {
    fn drop(&mut self) {
        if let Some(h) = self.handle.borrow_mut().take() {
            h.close();
        }
    }
}
thread_local! {
    static DECLARED: RefCell<HashMap<u64, Declared>> = RefCell::default();
}

/// Declares a window (Luau's `ui.window`): open while the boolean state
/// `open` is true, closed as it turns false, and `open` set false as the
/// person closes it. `build` makes its content each time it opens, given
/// its number. Its number as a declaration, for [`zgx_window_forget`]; 0
/// with no app running (`free` then called at once).
///
/// # Safety
/// As [`zgx_window_open`]'s; `open` is a live boolean state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_declare(
    open: *const c_void,
    options: *const RawWindowOptions,
    build: WindowBuildFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> u64 {
    let pack = Rc::new(Pack {
        f: build,
        data,
        user,
        free,
    });
    let Some((factory, runtime)) = factory() else {
        return 0;
    };
    // SAFETY: the caller's.
    let (options, visible) = unsafe { window_options(&*options) };
    // SAFETY: the caller's.
    let open = Signal::clone(&*unsafe { lent::<bool>(open) });
    let handle: Rc<RefCell<Option<WindowHandle>>> = Rc::default();
    let held = handle.clone();
    let follow = runtime.effect(move || {
        let wanted = open.get();
        let shown = held.borrow().as_ref().is_some_and(|h| !h.is_closed());
        if wanted && !shown {
            let (pack, visible, open) = (pack.clone(), visible.clone(), open.clone());
            let shown = options.visible;
            let opened = factory.open(options.clone(), move |cx| {
                let id = next_id();
                setup(id, cx, shown, visible, |id| {
                    // SAFETY: the caller's.
                    unsafe { take_view((pack.f)(pack.data, pack.user, id)) }
                });
                cx.on_closed(move || {
                    if open.with_untracked(|o| *o) {
                        open.set(false);
                    }
                });
            });
            *held.borrow_mut() = Some(opened);
        } else if !wanted && let Some(h) = held.borrow_mut().take() {
            h.close();
        }
    });
    let id = next_id();
    let declared = Declared {
        _follow: follow,
        handle,
    };
    DECLARED.with(|d| d.borrow_mut().insert(id, declared));
    id
}

/// Forgets a declared window (or item windows): it no longer follows its
/// state, its windows close, and its `free` is called once the last has.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_forget(declared: u64) {
    let gone = DECLARED.with(|d| d.borrow_mut().remove(&declared));
    drop(gone);
    let gone = ITEMS.with(|d| d.borrow_mut().remove(&declared));
    drop(gone);
}

/// What opens the app's windows, and the runtime they share: none
/// without an app running.
pub(crate) fn factory() -> Option<(WindowFactory, Runtime)> {
    FACTORY.with(|f| f.borrow().clone())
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

struct Items {
    _follow: Effect,
    open: Rc<RefCell<HashMap<u64, WindowHandle>>>,
}
impl Drop for Items {
    fn drop(&mut self) {
        for (_, h) in self.open.borrow_mut().drain() {
            h.close();
        }
    }
}
thread_local! {
    static ITEMS: RefCell<HashMap<u64, Items>> = RefCell::default();
}

/// A window for each item of a list: opened as its key appears, closed as
/// it goes; one the person closes calls `closed` with its key, and opens
/// again only once its key has gone and come back. Its number as a
/// declaration, for [`zgx_window_forget`]; 0 with no app running.
///
/// # Safety
/// `items`' functions may be called with its words until its `free` has
/// been; `count` is a live whole-number state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_windows_follow(items: *const RawItemWindows) -> u64 {
    // SAFETY: the caller's.
    let raw = unsafe { &*items };
    let pack = Rc::new(Pack {
        f: (raw.keys, raw.options, raw.build, raw.closed),
        data: raw.data,
        user: raw.user,
        free: raw.free,
    });
    let Some((factory, runtime)) = factory() else {
        return 0;
    };
    // SAFETY: the caller's.
    let count = Signal::clone(&*unsafe { lent::<i64>(raw.count) });
    let open: Rc<RefCell<HashMap<u64, WindowHandle>>> = Rc::default();
    // Closed by the person: not opened again while the key stays.
    let refused: Rc<RefCell<std::collections::HashSet<u64>>> = Rc::default();
    let held = open.clone();
    let follow = runtime.effect(move || {
        let n = count.get().max(0) as usize;
        let mut keys = vec![0u64; n];
        let (keys_fn, options_fn, build_fn, closed_fn) = pack.f;
        // SAFETY: the caller's; `n` keys' room.
        unsafe { keys_fn(pack.data, pack.user, n as u64, keys.as_mut_ptr()) };
        let gone: Vec<u64> = (held.borrow().keys())
            .filter(|k| !keys.contains(k))
            .copied()
            .collect();
        for key in gone {
            if let Some(h) = held.borrow_mut().remove(&key) {
                h.close();
            }
        }
        refused.borrow_mut().retain(|k| keys.contains(k));
        for &key in &keys {
            let shown = held.borrow().get(&key).is_some_and(|h| !h.is_closed());
            if shown || refused.borrow().contains(&key) {
                continue;
            }
            // SAFETY: the options as the caller writes them, read in the call.
            let (options, visible) = unsafe {
                let mut out: RawWindowOptions = std::mem::zeroed();
                out.display = -1;
                options_fn(pack.data, pack.user, key, &mut out);
                window_options(&out)
            };
            let (pack, refused, held_now) = (pack.clone(), refused.clone(), held.clone());
            let shown = options.visible;
            let h = factory.open(options, move |cx| {
                let id = next_id();
                setup(id, cx, shown, visible, |id| {
                    // SAFETY: the caller's.
                    unsafe { take_view(build_fn(pack.data, pack.user, key, id)) }
                });
                cx.on_closed(move || {
                    // Closed by the person, not as its item went.
                    if held_now.borrow_mut().remove(&key).is_some() {
                        refused.borrow_mut().insert(key);
                        if let Some(closed) = closed_fn {
                            // SAFETY: the caller's.
                            unsafe { closed(pack.data, pack.user, key) };
                        }
                    }
                });
            });
            held.borrow_mut().insert(key, h);
        }
    });
    let id = next_id();
    ITEMS.with(|d| {
        d.borrow_mut().insert(
            id,
            Items {
                _follow: follow,
                open,
            },
        )
    });
    id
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

/// # Safety
/// `raw`'s texts and entries are as long as they say.
unsafe fn menu(raw: &RawMenu) -> AppMenu {
    let entries = match raw.entries_len {
        0 => &[][..],
        // SAFETY: the caller's.
        n => unsafe { std::slice::from_raw_parts(raw.entries, n) },
    };
    // SAFETY: the caller's, each below.
    AppMenu::new(
        unsafe { owned(raw.label) },
        entries.iter().filter_map(|e| {
            Some(match e.kind {
                0 => {
                    let keys = unsafe { owned(e.keys) };
                    let mut item =
                        AppMenuEntry::item(unsafe { owned(e.label) }, unsafe { owned(e.action) })
                            .enabled(e.flags & 1 == 0);
                    if e.flags & 2 != 0 {
                        item = item.checked(e.flags & 4 != 0);
                    }
                    if let Ok((key, modifiers)) = zgx_script::driver::parse_keys(&keys) {
                        item = item.accelerator(MenuAccelerator::new(key, modifiers));
                    }
                    item
                }
                1 => AppMenuEntry::Submenu(unsafe { menu(&e.submenu) }),
                2 => AppMenuEntry::Separator,
                3 => AppMenuEntry::Standard(*STANDARD_ITEMS.get(e.standard as usize)?),
                _ => return None,
            })
        }),
    )
}
const STANDARD_ITEMS: [StandardItem; 7] = [
    StandardItem::Undo,
    StandardItem::Redo,
    StandardItem::Cut,
    StandardItem::Copy,
    StandardItem::Paste,
    StandardItem::SelectAll,
    StandardItem::ToggleFullScreen,
];

/// The app's menus, for every window (macOS's menu bar; `app_menu_bar`
/// elsewhere): `len` of them. What can't be shown is left out; why the
/// first was, lent to `error` (if given). Whether all could be.
///
/// # Safety
/// `menus`' texts and entries are as long as they say, live for the call;
/// `error` may be called with `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_set_menus(
    menus: *const RawMenu,
    len: usize,
    error: Option<crate::platform::TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let menus: Vec<AppMenu> = match len {
        0 => Vec::new(),
        // SAFETY: the caller's.
        n => unsafe { std::slice::from_raw_parts(menus, n) }
            .iter()
            .map(|m| unsafe { menu(m) })
            .collect(),
    };
    SET_MENUS.with(|m| *m.borrow_mut() = menus);
    match publish() {
        Ok(()) => true,
        Err(why) => {
            if let Some(error) = error {
                // SAFETY: the caller's.
                unsafe { error(data, user, why.as_ptr(), why.len()) }
            }
            false
        }
    }
}

/// The app's menus and its commands in them, shown: for every window, and
/// for `app_menu_bar`. Why not, if they can't all be.
fn publish() -> Result<(), String> {
    let Some((factory, _)) = factory() else {
        return Err("no app runs".into());
    };
    let mut menus = SET_MENUS.with(|m| m.borrow().clone());
    let mut reserved = Vec::new();
    if let Some(list) = commands::made() {
        list.with_untracked(|all| {
            for command in all {
                let at = match menus.iter().position(|m| m.label == command.menu) {
                    Some(at) => at,
                    None => {
                        menus.push(AppMenu::new(command.menu.clone(), []));
                        menus.len() - 1
                    }
                };
                let accelerator = command
                    .key
                    .as_deref()
                    .and_then(|k| zgx_script::driver::parse_keys(k).ok())
                    .map(|(key, modifiers)| MenuAccelerator::new(key, modifiers));
                let entry = if command.separator {
                    AppMenuEntry::Separator
                } else {
                    let item = AppMenuEntry::item(command.title.clone(), command.id.as_str());
                    match accelerator.clone() {
                        Some(key) => item.accelerator(key),
                        None => item,
                    }
                };
                if command.reserved {
                    reserved.extend(accelerator);
                }
                menus[at].entries.push(entry);
            }
        });
    }
    let shown = menus.clone();
    let set = factory.set_menus(menus);
    let reserve = factory.set_reserved_shortcuts(reserved);
    // The rendered bar's model, made as menus are first set.
    let model = MENUS.with(|m| m.borrow().clone());
    match model {
        Some(model) => {
            model.set(shown);
        }
        None => {
            if let Some(main) = win(zgx_window_main()) {
                let model = main.runtime.signal(shown);
                MENUS.with(|m| *m.borrow_mut() = Some(model.clone()));
                let handle = main.handle.clone();
                zgx_script::host_view(MENU_BAR, move || {
                    let (model, handle) = (model.clone(), handle.clone());
                    zgx::compose::switch(
                        move || model.get(),
                        move |menus, _| {
                            let handle = handle.clone();
                            zgx_desktop::app_menu_bar(menus, move |action| {
                                if let Some(h) = &handle {
                                    h.dispatch_menu_action(action);
                                }
                            })
                            .unwrap_or_else(|_| zgx::compose::div())
                        },
                    )
                });
            }
        }
    }
    set.and(reserve).map_err(|why| why.0)
}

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
    /// A text state holding its key, followed (the menus rebound as it
    /// changes), in place of `key`; null: `key`.
    pub key_state: *const c_void,
}

thread_local! {
    /// What follows each command's key state, by its id.
    static KEYS_FOLLOWED: RefCell<HashMap<String, Effect>> = RefCell::default();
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
    // SAFETY: the caller's: a live text state, or null.
    let key_state = (!raw.key_state.is_null())
        .then(|| Signal::clone(&*unsafe { lent::<String>(raw.key_state) }));
    let key = match &key_state {
        Some(state) => state.with_untracked(Clone::clone),
        None => key,
    };
    // Its key followed: the list's command rebound, the menus again.
    let followed = key_state.map(|state| {
        let id = id.clone();
        main.runtime.effect(move || {
            let key = state.get();
            let key = (!key.is_empty()).then_some(key);
            let Some(list) = commands::made() else {
                return;
            };
            let changed = list.with_untracked(|all| all.iter().any(|c| c.id == id && c.key != key));
            if changed {
                list.update(|all| {
                    if let Some(c) = all.iter_mut().find(|c| c.id == id) {
                        c.key = key;
                    }
                });
                let _ = publish();
            }
        })
    });
    KEYS_FOLLOWED.with(|k| {
        let mut k = k.borrow_mut();
        match followed {
            Some(effect) => k.insert(id.clone(), effect),
            None => k.remove(&id),
        }
    });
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
    let _ = publish();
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
    KEYS_FOLLOWED.with(|k| k.borrow_mut().remove(id));
    let had = commands::remove(id);
    if had {
        let _ = publish();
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

/// Shows a native prompt over `window` (0: the main one): its heading and
/// message, its level (0 information, 1 a warning, 2 an error: its icon)
/// and buttons (0 OK, 1 OK and Cancel, 2 Yes and No, 3 Yes, No and
/// Cancel). `done` hears the answer once, on the interface's thread; a
/// window off screen answers Cancel, a headless one 5.
///
/// # Safety
/// The texts are as long as they say, live for the call; `done` may be
/// called with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_prompt(
    window: WindowId,
    title: RawStr,
    description: RawStr,
    level: u32,
    buttons: u32,
    done: PromptFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    use zgx_desktop::{PromptButtons, PromptLevel, PromptOptions, PromptResponse};
    // SAFETY: the caller's.
    let (title, description) = unsafe { (owned(title), owned(description)) };
    let tell = move |answer: u32, text: &str| {
        // SAFETY: the caller's: once.
        unsafe { done(data, user, answer, text.as_ptr(), text.len()) }
    };
    let window = if window == 0 {
        zgx_window_main()
    } else {
        window
    };
    let Some(dialogs) = win(window).and_then(|w| w.dialogs.clone()) else {
        return tell(5, "no native window to show it over");
    };
    let options = PromptOptions::new(title, description)
        .level(match level {
            1 => PromptLevel::Warning,
            2 => PromptLevel::Error,
            _ => PromptLevel::Info,
        })
        .buttons(match buttons {
            1 => PromptButtons::OkCancel,
            2 => PromptButtons::YesNo,
            3 => PromptButtons::YesNoCancel,
            _ => PromptButtons::Ok,
        });
    zgx_script::native::areas::reactive::spawn(async move {
        match dialogs.prompt(options).await {
            Ok(PromptResponse::Ok) => tell(0, ""),
            Ok(PromptResponse::Cancel) => tell(1, ""),
            Ok(PromptResponse::Yes) => tell(2, ""),
            Ok(PromptResponse::No) => tell(3, ""),
            Ok(PromptResponse::Custom(label)) => tell(4, &label),
            Err(why) => tell(5, &why.to_string()),
        }
    });
}

/// The host view's name `app_menu_bar` shows (`ui.host_view`).
pub const MENU_BAR: &str = "zgx.app_menu_bar";

/// Changes a menu item's state (its action `action`): `enabled` and
/// `checked` each 0 off, 1 on, else unchanged. Whether there is such an
/// item.
///
/// # Safety
/// `action` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_set_menu_state(
    action: *const u8,
    len: usize,
    enabled: u32,
    checked: u32,
) -> bool {
    // SAFETY: the caller's.
    let (Some(action), Some((factory, _))) = (unsafe { text(action, len) }, factory()) else {
        return false;
    };
    let tri = |v: u32| (v <= 1).then_some(v == 1);
    let done = factory.set_menu_state(action, tri(enabled), tri(checked));
    if done.is_ok()
        && let Some(model) = MENUS.with(|m| m.borrow().clone())
    {
        model.set(factory.menus());
    }
    done.is_ok()
}

/// Whether the platform shows the app's menus itself (macOS); elsewhere a
/// window shows them with `app_menu_bar`.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_has_native_app_menu() -> bool {
    zgx_desktop::has_native_app_menu()
}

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

/// The application `raw` describes, its first window and what it ran with.
///
/// # Safety
/// As [`crate::zgx_app_run_with`]'s.
pub(crate) unsafe fn application(
    raw: &RawAppOptions,
) -> Result<(zgx_desktop::Application, bool), ()> {
    // SAFETY: the caller's.
    let (window, visible) = unsafe { window_options(&raw.window) };
    let shown = window.visible;
    let mut app = zgx_desktop::Application::new().window(window);
    // SAFETY: the caller's.
    let id = unsafe { owned(raw.application_id) };
    if !id.is_empty() {
        app = app.application_id(id).map_err(|_| ())?;
    }
    // SAFETY: the caller's.
    let desktop = unsafe { owned(raw.desktop_id) };
    if !desktop.is_empty() {
        app = app.desktop_id(desktop);
    }
    if raw.keep_running {
        app = app.quit_on_last_window_close(false);
    }
    // What it is asked to open goes to `zgx_on_open`'s handlers, then to
    // the app's own `on_event`.
    let (on_event, data, user) = (raw.on_event, raw.data, raw.user);
    app = app.on_application_event(move |event, _| match event {
        ApplicationEvent::OpenUrls(urls) => {
            crate::platform::opened(&urls);
            if let Some(f) = on_event {
                let raw: Vec<RawStr> = urls
                    .iter()
                    .map(|u| RawStr {
                        at: u.as_ptr(),
                        len: u.len(),
                    })
                    .collect();
                // SAFETY: the caller's.
                unsafe { f(data, user, 0, raw.as_ptr(), raw.len()) }
            }
        }
        ApplicationEvent::Reopen => {
            if let Some(f) = on_event {
                // SAFETY: the caller's.
                unsafe { f(data, user, 1, std::ptr::null(), 0) }
            }
        }
    });
    // The first window follows its visibility state, as `window` does.
    if let Some(visible) = visible {
        VISIBLE_FIRST.with(|v| *v.borrow_mut() = Some(visible));
    }
    Ok((app, shown))
}
thread_local! {
    /// The first window's visibility state, followed once it opens.
    static VISIBLE_FIRST: RefCell<Option<Signal<bool>>> = const { RefCell::new(None) };
}
/// The first window, `cx`, follows its visibility state, if it was given one.
pub(crate) fn follow_first(cx: &mut WindowContext) {
    if let Some(visible) = VISIBLE_FIRST.with(|v| v.borrow_mut().take()) {
        let window = cx.window.clone();
        let follow = cx
            .ui
            .runtime
            .effect(move || window.set_visible(visible.get()));
        cx.on_closed(move || drop(follow));
    }
}

/// Ends the app, its windows closed (one kept running included).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_app_quit() {
    if let Some((factory, _)) = factory() {
        factory.quit();
    }
}

/// What the calling thread's heap holds that has been freed goes back to
/// the system: a thread that makes what another frees (a socket's reader)
/// calls it as it goes quiet.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_release_thread_heap() {
    zgx_desktop::release_thread_heap();
}
