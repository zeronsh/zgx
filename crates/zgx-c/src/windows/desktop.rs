//! Windows on the desktop: zgx-desktop's, opened by the app's factory.
use super::*;
use crate::take_view;
use std::rc::Rc;
use zgx_desktop::{
    AppMenu, AppMenuEntry, ApplicationEvent, DisplaySelector, FullScreenTransition, Glass,
    GlassMaterial, MenuAccelerator, StandardItem, Tabbing, Titlebar, WindowBounds, WindowContext,
    WindowFactory, WindowHandle, WindowLevel, WindowOptions,
};
use zgx_script::native::{areas::reactive::hosted, lent};

thread_local! {
    /// The factory opening the app's windows, and their runtime.
    static FACTORY: RefCell<Option<(WindowFactory, Runtime)>> = const { RefCell::new(None) };
    /// The menus set, for `app_menu_bar` (made as menus are first set).
    static MENUS: RefCell<Option<Signal<Vec<AppMenu>>>> = const { RefCell::new(None) };
    /// The menus the app set (`zgx_set_menus`), its commands added to them
    /// as they are published.
    static SET_MENUS: RefCell<Vec<AppMenu>> = const { RefCell::new(Vec::new()) };
}

/// The app has ended: what opened its windows and its menus go.
pub(super) fn app_ended() {
    FACTORY.with(|f| f.borrow_mut().take());
    MENUS.with(|m| m.borrow_mut().take());
    SET_MENUS.with(|m| m.borrow_mut().clear());
}

/// Window `w`'s full screen, followed.
pub(super) fn full_screen(w: &Win) -> Option<Signal<bool>> {
    w.info.as_ref().map(|info| info.fullscreen.clone())
}

/// What shows and hides window `w` (none for a headless interface's).
pub(super) fn handle_of(w: &Win) -> Option<WindowHandle> {
    w.handle.clone()
}
pub(super) fn set_visible(handle: &Option<WindowHandle>, on: bool) {
    if let Some(handle) = handle {
        handle.set_visible(on);
    }
}

/// Keeps `cx`'s window as `id`, until it closes; it hears the menus.
fn keep(id: WindowId, cx: &mut WindowContext, visible: bool) {
    let record = Win {
        ui: Some(cx.ui.downgrade()),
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
/// Whether window `id` is open (its record kept).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_window_open_now(id: WindowId) -> bool {
    win(id).is_some_and(|w| w.handle.as_ref().is_none_or(|h| !h.is_closed()))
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
pub(super) fn publish() -> Result<(), String> {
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
