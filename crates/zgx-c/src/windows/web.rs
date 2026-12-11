//! Windows in a browser: the page zgx-dom mounts the app in, its size the
//! page's viewport, followed; and the others the app opens, each a panel
//! over the page (`zgx_dom::show_panel`) with a title bar and a close
//! button. There is no menu bar. What a window does elsewhere (glass, full
//! screen, its place on a display) does nothing here, as for a headless
//! interface's.
use super::*;
use crate::take_view;
use wasm_bindgen::{JsCast, closure::Closure};
use zgx_dom::Panel;
use zgx_script::native::lent;

thread_local! {
    /// The page's viewport, followed as the browser resizes it.
    static VIEWPORT: RefCell<Option<Signal<(f32, f32)>>> = const { RefCell::new(None) };
    /// The windows open as panels, by number.
    static PANELS: RefCell<HashMap<WindowId, Panel>> = RefCell::default();
    /// The panel whose content a build function is making, while it does:
    /// what `zgx_window_on_close_request` and `zgx_window_on_closed` add to.
    static BUILDING: RefCell<Option<Panel>> = const { RefCell::new(None) };
}

/// Window `id`'s panel, while it is open.
fn panel(id: WindowId) -> Option<Panel> {
    PANELS.with(|p| p.borrow().get(&id).cloned())
}

/// The runtime the page's window shares with every other: none before the
/// app's interface is mounted.
fn page_runtime() -> Option<Runtime> {
    win(MAIN.with(Cell::get)).map(|w| w.runtime.clone())
}

/// Opens a window with `options` as a panel over the page, its content
/// made by `build` with its number (as `zgx_on_close_request` and
/// `zgx_on_closed` reach it while it builds); `closed` runs as it closes,
/// however it does. Its number, or none before the app's interface is
/// mounted.
///
/// # Safety
/// `options`' texts are as long as they say, live for the call.
unsafe fn open_panel(
    options: &RawWindowOptions,
    build: impl FnOnce(WindowId) -> View,
    closed: impl FnOnce() + 'static,
) -> Option<WindowId> {
    // SAFETY: the caller's.
    let title = unsafe { owned(options.title) };
    let side = |v: f64, or: f32| if v > 0. { v as f32 } else { or };
    let (width, height) = (side(options.width, 480.), side(options.height, 320.));
    let id = next_id();
    let panel = zgx_dom::show_panel(title, width, height, |panel| {
        let was = BUILDING.with(|b| b.borrow_mut().replace(panel.clone()));
        let view = build(id);
        BUILDING.with(|b| *b.borrow_mut() = was);
        view
    })?;
    PANELS.with(|p| p.borrow_mut().insert(id, panel.clone()));
    panel.on_closed(move || {
        PANELS.with(|p| p.borrow_mut().remove(&id));
        closed();
    });
    Some(id)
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
    win(id).is_some() || panel(id).is_some()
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

/// A panel's content takes the size asked (`which` 0); the page's follows
/// the browser's, and a panel's isn't resized by the person, so limits
/// (1, 2) ask nothing.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_size(id: WindowId, which: u32, width: f64, height: f64) {
    if which == 0
        && let Some(panel) = panel(id)
    {
        panel.set_size(width.max(0.) as f32, height.max(0.) as f32);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_set_bounds(_: WindowId, _: i32, _: i32, _: u32, _: u32, _: bool) {}

/// The page's title, as a window's; a panel's in its title bar.
///
/// # Safety
/// `at` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_set_title(id: WindowId, at: *const u8, len: usize) {
    // SAFETY: the caller's.
    let title = unsafe { text(at, len) };
    if let (Some(title), Some(panel)) = (title, panel(id)) {
        panel.set_title(title);
    } else if let (Some(title), true) = (title, win(id).is_some_and(|w| w.ui.is_none()))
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

/// A panel closes as its close button closes it (2: what
/// `zgx_window_on_close_request` gave may refuse) or at once (3); the rest
/// does nothing here.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_do(id: WindowId, what: u32) {
    let Some(panel) = panel(id) else {
        return;
    };
    match what {
        2 => {
            panel.ask_close();
        }
        3 => panel.close(),
        _ => {}
    }
}

/// `menu`'s entries as a menu in the page at `x`, `y` (CSS pixels from the
/// page's top left, as the window's content is there): zgx-dom's, as a
/// secondary click opens a view's, a desktop's pop-up menu in a page. A
/// chosen item's action goes where the desktop's goes (a command it names,
/// else the menu action handler, `zgx_on_menu_action`). Standard items
/// (undo, copy, ...) are left out: the browser's own menu has them. False
/// with no entries to show or before the page's view is mounted.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_context_menu(
    id: WindowId,
    menu: *const RawMenu,
    x: f64,
    y: f64,
) -> bool {
    let id = if id == 0 { MAIN.with(Cell::get) } else { id };
    let Some(runtime) = WINDOWS.with(|w| w.borrow().get(&id).map(|r| r.runtime.clone())) else {
        return false;
    };
    // SAFETY: the caller's.
    let entries = unsafe { menu_views(&*menu, &runtime) };
    zgx_dom::show_menu(entries, x as f32, y as f32)
}

/// `raw`'s entries as menu items, submenus and separators.
///
/// # Safety
/// `raw`'s texts and entries are as long as they say.
unsafe fn menu_views(raw: &RawMenu, runtime: &Runtime) -> Vec<zgx::compose::View> {
    use zgx::{compose, style::Styled};
    let entries = match raw.entries_len {
        0 => &[][..],
        // SAFETY: the caller's.
        n => unsafe { std::slice::from_raw_parts(raw.entries, n) },
    };
    // SAFETY: the caller's, each below.
    entries
        .iter()
        .filter_map(|e| {
            Some(match e.kind {
                0 => {
                    let action = unsafe { owned(e.action) };
                    let keys = unsafe { owned(e.keys) };
                    let mut item = compose::menu_item(unsafe { owned(e.label) })
                        .disabled(e.flags & 1 != 0)
                        .on_click(move || chosen(&action));
                    if e.flags & 2 != 0 {
                        item = item.menu_checked(e.flags & 4 != 0);
                    }
                    if !keys.is_empty() {
                        item = item.shortcut(shown_keys(&keys));
                    }
                    item
                }
                1 => compose::submenu(unsafe { owned(e.submenu.label) }, runtime.signal(false))
                    .children(unsafe { menu_views(&e.submenu, runtime) }),
                // A rule between groups, as the editor's menu draws one.
                2 => compose::div()
                    .h(1.)
                    .my(4.)
                    .mx(8.)
                    .bg(zgx::theme::tok::BORDER_STRONG),
                _ => return None,
            })
        })
        .collect()
}

/// An item chosen: the command its action names, else the menu action
/// handler, as a desktop's menu runs it.
fn chosen(action: &str) {
    if commands::run(action) {
        return;
    }
    if let Some((f, data, user)) = MENU_ACTION.with(Cell::get) {
        // SAFETY: the function given with its words, live until another is.
        unsafe { f(data, user, action.as_ptr(), action.len()) }
    }
}

/// "cmd+shift+n" as a menu shows it: "Cmd+Shift+N".
fn shown_keys(keys: &str) -> String {
    let word = |part: &str| {
        let mut chars = part.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    };
    keys.split('+').map(word).collect::<Vec<_>>().join("+")
}

/// Called while a panel's content is built: `f` is asked as its close
/// button is pressed (or `zgx_window_do`'s 2), false keeping it open, in
/// place of one given before; `free`, if given, is called once it has
/// closed. False, and `free` called at once, outside a panel's build (the
/// page itself is never asked to close).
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
    let pack = Rc::new(Pack {
        f,
        data,
        user,
        free,
    });
    let Some(panel) = BUILDING.with(|b| b.borrow().clone()) else {
        return false;
    };
    let ask = pack.clone();
    // SAFETY: the caller's.
    panel.on_close_request(move || unsafe { (ask.f)(ask.data, ask.user) });
    panel.on_closed(move || drop(pack));
    true
}

/// Called while a panel's content is built: `f` runs once as it closes,
/// before its state goes (each given runs, in order), then `free`, if
/// given. False, and `free` called at once, outside a panel's build.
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
    let pack = Pack {
        f,
        data,
        user,
        free,
    };
    let Some(panel) = BUILDING.with(|b| b.borrow().clone()) else {
        return false;
    };
    panel.on_closed(move || {
        // SAFETY: the caller's.
        unsafe { (pack.f)(pack.data, pack.user) };
        drop(pack);
    });
    true
}

/// Opens a window with `options` as a panel over the page: its title, and
/// its content's width and height (else 480 by 320 CSS pixels); the rest
/// of `options` asks nothing here. Its number, at once; 0 before the app's
/// interface is mounted (`free` then called at once). `build` makes its
/// content, given that number; `free`, if given, is called once it has
/// closed.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_window_open(
    options: *const RawWindowOptions,
    build: WindowBuildFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<Callback>,
) -> WindowId {
    let pack = Rc::new(Pack {
        f: build,
        data,
        user,
        free,
    });
    let made = pack.clone();
    // SAFETY: the caller's: its options for the call, a view of
    // `zgx_view_build`'s (or null) from `build`.
    let id = unsafe {
        open_panel(
            &*options,
            |id| take_view((made.f)(made.data, made.user, id)),
            move || drop(pack),
        )
    };
    id.unwrap_or(0)
}

/// A declared window (`ui.window`): its panel open while its state is.
struct Declared {
    _follow: Effect,
    open: Rc<Cell<WindowId>>,
}
impl Drop for Declared {
    fn drop(&mut self) {
        if let Some(panel) = panel(self.open.get()) {
            panel.close();
        }
    }
}
/// Item windows (`zgx_windows_follow`): each item's panel, by its key.
struct Items {
    _follow: Effect,
    open: Rc<RefCell<HashMap<u64, WindowId>>>,
}
impl Drop for Items {
    fn drop(&mut self) {
        let open: Vec<WindowId> = self.open.borrow_mut().drain().map(|(_, id)| id).collect();
        for id in open {
            if let Some(panel) = panel(id) {
                panel.close();
            }
        }
    }
}
thread_local! {
    static DECLARED: RefCell<HashMap<u64, Declared>> = RefCell::default();
    static ITEMS: RefCell<HashMap<u64, Items>> = RefCell::default();
}

/// Declares a window (Luau's `ui.window`) as a panel over the page: open
/// while the boolean state `open` is true, closed as it turns false, and
/// `open` set false as the person closes it. `build` makes its content each
/// time it opens, given its number. Its number as a declaration, for
/// [`zgx_window_forget`]; 0 before the app's interface is mounted (`free`
/// then called at once).
///
/// # Safety
/// As the desktop's.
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
    let Some(runtime) = page_runtime() else {
        return 0;
    };
    // SAFETY: the caller's: read here, its texts kept.
    let options = Rc::new(unsafe { owned_options(&*options) });
    // SAFETY: the caller's.
    let open = Signal::clone(&*unsafe { lent::<bool>(open) });
    let shown: Rc<Cell<WindowId>> = Rc::default();
    let held = shown.clone();
    let quiet = runtime.clone();
    let follow = runtime.effect(move || {
        let wanted = open.get();
        let showing = panel(held.get()).is_some();
        if wanted && !showing {
            let (pack, open) = (pack.clone(), open.clone());
            // SAFETY: the options kept, their texts live; `build` the
            // caller's.
            let id = quiet.untracked(|| unsafe {
                open_panel(
                    &options.raw(),
                    |id| take_view((pack.f)(pack.data, pack.user, id)),
                    move || {
                        if open.with_untracked(|o| *o) {
                            open.set(false);
                        }
                    },
                )
            });
            held.set(id.unwrap_or(0));
        } else if !wanted && let Some(panel) = panel(held.get()) {
            quiet.untracked(|| panel.close());
        }
    });
    let id = next_id();
    let declared = Declared {
        _follow: follow,
        open: shown,
    };
    DECLARED.with(|d| d.borrow_mut().insert(id, declared));
    id
}

/// Forgets a declared window (or item windows): it no longer follows its
/// state, its panels close, and its `free` is called once the last has.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_forget(declared: u64) {
    let gone = DECLARED.with(|d| d.borrow_mut().remove(&declared));
    drop(gone);
    let gone = ITEMS.with(|d| d.borrow_mut().remove(&declared));
    drop(gone);
}

/// A panel over the page for each item of a list, as the desktop opens a
/// window for each: opened as its key appears, closed as it goes; one the
/// person closes calls `closed` with its key, and opens again only once its
/// key has gone and come back. Its number as a declaration, for
/// [`zgx_window_forget`]; 0 before the app's interface is mounted.
///
/// # Safety
/// As the desktop's.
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
    let Some(runtime) = page_runtime() else {
        return 0;
    };
    // SAFETY: the caller's.
    let count = Signal::clone(&*unsafe { lent::<i64>(raw.count) });
    let open: Rc<RefCell<HashMap<u64, WindowId>>> = Rc::default();
    // Closed by the person: not opened again while the key stays.
    let refused: Rc<RefCell<std::collections::HashSet<u64>>> = Rc::default();
    let held = open.clone();
    let quiet = runtime.clone();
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
            let id = held.borrow_mut().remove(&key);
            if let Some(panel) = id.and_then(panel) {
                quiet.untracked(|| panel.close());
            }
        }
        refused.borrow_mut().retain(|k| keys.contains(k));
        for &key in &keys {
            let showing = held
                .borrow()
                .get(&key)
                .is_some_and(|&id| panel(id).is_some());
            if showing || refused.borrow().contains(&key) {
                continue;
            }
            let (pack, refused, held_now) = (pack.clone(), refused.clone(), held.clone());
            // SAFETY: the options as the caller writes them, read in the
            // call; `build` and `closed` the caller's.
            let id = quiet.untracked(|| unsafe {
                let mut out: RawWindowOptions = std::mem::zeroed();
                out.display = -1;
                options_fn(pack.data, pack.user, key, &mut out);
                let made = pack.clone();
                open_panel(
                    &out,
                    |id| take_view(build_fn(made.data, made.user, key, id)),
                    move || {
                        // Closed by the person, not as its item went.
                        if held_now.borrow_mut().remove(&key).is_some() {
                            refused.borrow_mut().insert(key);
                            if let Some(closed) = closed_fn {
                                closed(pack.data, pack.user, key);
                            }
                        }
                    },
                )
            });
            if let Some(id) = id {
                held.borrow_mut().insert(key, id);
            }
        }
    });
    let id = next_id();
    let items = Items {
        _follow: follow,
        open,
    };
    ITEMS.with(|d| d.borrow_mut().insert(id, items));
    id
}

/// A window's options kept past the call that gave them: its title, and the
/// size a panel takes.
struct KeptOptions {
    title: String,
    width: f64,
    height: f64,
}
impl KeptOptions {
    /// As options again, its title lent while `self` lives.
    fn raw(&self) -> RawWindowOptions {
        // SAFETY: all zeros is no text, no state and no flag throughout.
        let mut raw: RawWindowOptions = unsafe { std::mem::zeroed() };
        raw.title = RawStr {
            at: self.title.as_ptr(),
            len: self.title.len(),
        };
        raw.width = self.width;
        raw.height = self.height;
        raw.display = -1;
        raw
    }
}

/// What a panel takes of `raw`, kept.
///
/// # Safety
/// `raw`'s texts are as long as they say.
unsafe fn owned_options(raw: &RawWindowOptions) -> KeptOptions {
    KeptOptions {
        // SAFETY: the caller's.
        title: unsafe { owned(raw.title) },
        width: raw.width,
        height: raw.height,
    }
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

/// A prompt in the page, as `alert` and `confirm` ask but in the app's
/// look (`zgx_dom::show_prompt`): a modal `<dialog>` of its heading,
/// message and buttons, the default last. Closed with Escape it answers
/// Cancel where it offers one, else No, else OK; before a view is mounted,
/// 5. Its level is not shown.
///
/// # Safety
/// As the desktop's.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_prompt(
    _: WindowId,
    title: RawStr,
    description: RawStr,
    _: u32,
    buttons: u32,
    done: PromptFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let (title, description) = unsafe { (owned(title), owned(description)) };
    // Each button's label and answer (0 OK, 1 Cancel, 2 Yes, 3 No), and
    // the answer closing gives.
    let (shown, dismissed): (&[(&str, u32)], u32) = match buttons {
        1 => (&[("Cancel", 1), ("OK", 0)], 1),
        2 => (&[("No", 3), ("Yes", 2)], 3),
        3 => (&[("Cancel", 1), ("No", 3), ("Yes", 2)], 1),
        _ => (&[("OK", 0)], 0),
    };
    let labels = shown.iter().map(|(label, _)| label.to_string()).collect();
    let at = shown.iter().position(|(_, answer)| *answer == dismissed);
    let answers: Vec<u32> = shown.iter().map(|(_, answer)| *answer).collect();
    let tell = move |chosen: usize| {
        let answer = answers.get(chosen).copied().unwrap_or(dismissed);
        // SAFETY: the caller's: once.
        unsafe { done(data, user, answer, "".as_ptr(), 0) }
    };
    if !zgx_dom::show_prompt(title, description, labels, at.unwrap_or(0), tell) {
        let why = "no view in the page to show it over yet";
        // SAFETY: the caller's: once.
        unsafe { done(data, user, 5, why.as_ptr(), why.len()) }
    }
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
