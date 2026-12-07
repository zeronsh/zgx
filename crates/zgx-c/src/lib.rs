//! zgx for other languages: views, states and handlers through a C
//! interface (`include/zgx.h`), as the Odin bindings (`bindings/odin/zgx`)
//! use it.
//!
//! A tree is built in one call from a flat description the caller owns
//! (`zgx_script::native`): nodes in order, each followed by its subtree, and
//! their properties, read once, straight into zgx's views. A literal style
//! goes through the same function a script's does, so it means the same.
//! States are typed handles, one pointer each: a whole-number state reads
//! and writes an `i64`, with nothing boxed and nothing looked up. A handler
//! is a C function and its data, called directly.
//!
//! Every function here is `unsafe`: the caller keeps the contracts its
//! documentation states (live handles, whole trees). Text is checked as
//! UTF-8 where it is read.
#![allow(clippy::missing_safety_doc)]
use std::ffi::c_void;
use zgx::{
    compose::View,
    reactive::{Runtime, Signal},
    theme::{Themes, TokenId, TokenInput},
};
pub use zgx_script::native::{
    BASE, COMPOUND, Callback, KeyedRowFn, KeysFn, RawLayer, RawNode, RawProp, RawRecipe, RawTree,
    RowFn, WORDS, extra, flag, kind, lent, prop_names, slot, tag,
};

/// The interface's number: the Odin bindings check it as they start.
pub const ABI: u32 = 5;

/// The interface's number (`ABI`).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_abi() -> u32 {
    ABI
}

unsafe fn bytes<'a>(at: *const u8, len: usize) -> &'a [u8] {
    if at.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(at, len) }
    }
}
/// The UTF-8 text at `at`, `len` long: `None` if it isn't UTF-8.
unsafe fn text<'a>(at: *const u8, len: usize) -> Option<&'a str> {
    // SAFETY: the caller's.
    std::str::from_utf8(unsafe { bytes(at, len) }).ok()
}

// Views.

/// The view a flat tree describes (its last node, with what it holds),
/// boxed for `zgx_app_render` or `zgx_headless_mount`, which take it.
///
/// # Safety
/// `tree`'s arrays are as long as it says, every child an earlier node;
/// every pointer in a property is live for the call, and every state and
/// function as long as the view.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_view_build(tree: *const RawTree) -> *mut View {
    // SAFETY: the caller's.
    Box::into_raw(Box::new(unsafe { zgx_script::native::build(&*tree) }))
}

/// Takes back a view `zgx_view_build` made (an empty one for null).
///
/// # Safety
/// `view` came from `zgx_view_build` and is taken back once.
pub unsafe fn take_view(view: *mut View) -> View {
    if view.is_null() {
        return zgx::compose::div();
    }
    // SAFETY: the caller's.
    *unsafe { Box::from_raw(view) }
}

/// Drops a view `zgx_view_build` made that won't be shown.
///
/// # Safety
/// As [`take_view`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_view_free(view: *mut View) {
    // SAFETY: the caller's.
    drop(unsafe { take_view(view) });
}

// States: one set of functions per type, each a direct call on the
// signal's own handle.

macro_rules! states {
    ($($ty:ty: $new:ident, $get:ident, $set:ident, $release:ident;)*) => {$(
        #[doc = concat!("A state of `", stringify!($ty), "` on `runtime`, holding `value`.")]
        ///
        /// # Safety
        /// `runtime` is live (`zgx_app_runtime`, `zgx_headless_runtime`).
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $new(runtime: *const Runtime, value: $ty) -> *const c_void {
            // SAFETY: the caller's.
            unsafe { &*runtime }.signal(value).into_raw().cast()
        }
        /// The state's value; read in a computed value or an effect, followed.
        ///
        /// # Safety
        #[doc = concat!("`state` is a live `", stringify!($ty), "` state.")]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $get(state: *const c_void) -> $ty {
            // SAFETY: the caller's.
            unsafe { lent::<$ty>(state) }.get()
        }
        /// Sets the state: what reads it updates if it changed.
        ///
        /// # Safety
        #[doc = concat!("`state` is a live `", stringify!($ty), "` state.")]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $set(state: *const c_void, value: $ty) {
            // SAFETY: the caller's.
            unsafe { lent::<$ty>(state) }.set(value);
        }
        /// Lets go of the caller's handle; the state lives on while views show it.
        ///
        /// # Safety
        #[doc = concat!("`state` is a live `", stringify!($ty), "` state, let go once.")]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $release(state: *const c_void) {
            // SAFETY: the caller's.
            drop(unsafe { Signal::<$ty>::from_raw(state.cast()) });
        }
    )*};
}
states! {
    i64: zgx_state_int_new, zgx_state_int_get, zgx_state_int_set, zgx_state_int_release;
    f64: zgx_state_num_new, zgx_state_num_get, zgx_state_num_set, zgx_state_num_release;
    f32: zgx_state_f32_new, zgx_state_f32_get, zgx_state_f32_set, zgx_state_f32_release;
    bool: zgx_state_bool_new, zgx_state_bool_get, zgx_state_bool_set, zgx_state_bool_release;
}

// Computed values: states kept current by a C function, as `ui.computed`'s
// are by a script's.

/// What keeps each computed value current: its effect, and the caller's
/// handle to give back, by the handle's address.
struct Computing {
    runtime: zgx::reactive::WeakRuntime,
    effect: zgx::reactive::Effect,
    release: Box<dyn FnOnce()>,
}
thread_local! {
    static COMPUTING: std::cell::RefCell<Vec<(usize, Computing)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
/// Keeps `computing` under `at`, and lets go of what the runtimes that
/// ended left (their apps are over: nothing reads them).
fn computing(at: usize, computing: Computing) {
    let ended = COMPUTING.with(|all| {
        let mut all = all.borrow_mut();
        let (live, ended): (Vec<_>, Vec<_>) = std::mem::take(&mut *all)
            .into_iter()
            .partition(|(_, c)| c.runtime.upgrade().is_some());
        *all = live;
        all.push((at, computing));
        ended
    });
    // Outside the borrow: a handle let go may drop what reads it.
    drop(ended);
}

macro_rules! computed {
    ($($ty:ty: $fn_ty:ident, $new:ident;)*) => {$(
        #[doc = concat!("A computed `", stringify!($ty), "`: what it returns, called with `data` and `user`.")]
        pub type $fn_ty = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> $ty;

        #[doc = concat!("A `", stringify!($ty), "` state holding what `f` returns, called again")]
        /// as a state it read changes (and only then): a handle like any
        /// state's, read, shown and picked by as they are. Setting it
        /// sets it until `f` runs again. It lives until
        /// [`zgx_computed_release`], or its runtime ends.
        ///
        /// # Safety
        /// `runtime` is live; `f` may be called, with `data` and `user`,
        /// until the value is released or its runtime ends.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $new(
            runtime: *const Runtime,
            f: $fn_ty,
            data: *mut c_void,
            user: *mut c_void,
        ) -> *const c_void {
            // SAFETY: the caller's.
            let runtime = unsafe { &*runtime };
            let out = runtime.signal(<$ty>::default());
            let set = out.clone();
            // Its value is there as soon as it is made, even while views
            // build (inside a flush), as a script's computed is.
            // SAFETY: the caller's.
            let effect = runtime.effect_now(move || {
                set.set(unsafe { f(data, user) });
            });
            let handle = out.into_raw();
            let release = Box::new(move || {
                // SAFETY: the caller's handle, given back once.
                drop(unsafe { Signal::<$ty>::from_raw(handle) });
            });
            computing(
                handle as usize,
                Computing {
                    runtime: runtime.downgrade(),
                    effect,
                    release,
                },
            );
            handle.cast()
        }
    )*};
}
computed! {
    i64: ComputeInt, zgx_computed_int_new;
    f64: ComputeNum, zgx_computed_num_new;
    bool: ComputeBool, zgx_computed_bool_new;
}

/// Stops a computed value and lets go of the caller's handle: what shows it
/// keeps its last value.
///
/// # Safety
/// `state` came from a `zgx_computed_*_new`, released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_computed_release(state: *const c_void) {
    let at = state as usize;
    let found = COMPUTING.with(|all| {
        let mut all = all.borrow_mut();
        let i = all.iter().position(|(a, _)| *a == at)?;
        Some(all.swap_remove(i).1)
    });
    if let Some(Computing {
        effect, release, ..
    }) = found
    {
        drop(effect);
        release();
    }
}

// Recipes: styles by variant, as `ui.variants` makes them.

/// A recipe (`RawRecipe`: a base, options on up to four axes, compound
/// rules, each with interaction styles), read once. Elements use it by
/// `extra::VARIANT`, choosing options by `extra::PICK`.
///
/// # Safety
/// `recipe`'s arrays are as long as it says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_recipe_new(recipe: *const RawRecipe) -> *const c_void {
    // SAFETY: the caller's.
    unsafe { zgx_script::native::recipe_new(&*recipe) }
}

/// Lets go of the caller's handle; elements using the recipe keep it.
///
/// # Safety
/// `recipe` came from `zgx_recipe_new`, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_recipe_release(recipe: *const c_void) {
    // SAFETY: the caller's.
    unsafe { zgx_script::native::recipe_release(recipe) }
}

// Tokens and themes.

/// The number of the token `name` (`"app.card"`), named the first time it
/// is asked for: what a token property holds. An app names its own tokens
/// once, as it starts; the standard ones are their place in the schema.
/// `u32::MAX` if `name` isn't UTF-8.
///
/// # Safety
/// `name` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_token(name: *const u8, len: usize) -> u32 {
    // SAFETY: the caller's.
    match unsafe { text(name, len) } {
        Some(name) => zgx::theme::token(name).raw(),
        None => u32::MAX,
    }
}

/// Declares token `token`'s default, as a theme expression (`"#1a2230"`,
/// `"{surface.raised}"`, `"alpha({text.primary}, 0.6)"`), for every theme
/// that doesn't set it. False if the expression doesn't parse.
///
/// # Safety
/// `runtime` is live; `expr` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_declare(
    runtime: *const Runtime,
    token: u32,
    expr: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let (Some(expr), Some(token)) = (unsafe { text(expr, len) }, TokenId::from_raw(token)) else {
        return false;
    };
    let Ok(input) = TokenInput::parse(expr) else {
        return false;
    };
    // SAFETY: the caller's.
    Themes::of(unsafe { &*runtime }).declare(token, input);
    true
}

/// Loads a theme file (JSON, as `docs/styling.md` describes) and switches to
/// it. False if it can't be read or isn't a theme.
///
/// # Safety
/// `runtime` is live; `path` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_load(
    runtime: *const Runtime,
    path: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let Some(path) = (unsafe { text(path, len) }) else {
        return false;
    };
    // SAFETY: the caller's.
    let themes = Themes::of(unsafe { &*runtime });
    match themes.load(path) {
        Ok(name) => themes.set(&name).is_ok(),
        Err(_) => false,
    }
}

/// Switches to the theme named `name` (`"zgx-light"`, or one loaded).
///
/// # Safety
/// `runtime` is live; `name` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_set(
    runtime: *const Runtime,
    name: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    match unsafe { text(name, len) } {
        // SAFETY: the caller's.
        Some(name) => Themes::of(unsafe { &*runtime }).set(name).is_ok(),
        None => false,
    }
}

// Composition: owners adding at the elements selectors name (an element's
// `extra::ID`, `CLASS`, `HOOK`, `ROLE`, `LABEL`, marked `flag::NAMED`), at
// once wherever they are mounted, trees built before the first owner
// included, and in every script host on the runtime.

/// Done.
pub const COMPOSE_OK: i32 = 0;
/// The owner was taken back (`zgx_retract`), or is no owner.
pub const COMPOSE_STALE_OWNER: i32 = -1;
/// The target is no selector (or not UTF-8).
pub const COMPOSE_BAD_TARGET: i32 = -2;
/// What is filtered is none of the props this function filters (or not
/// UTF-8).
pub const COMPOSE_BAD_PROP: i32 = -3;
/// It panicked inside zgx: nothing changed.
pub const COMPOSE_FAILED: i32 = -4;

/// What a contribution shows: a view `zgx_view_build` made, built each
/// time an element it goes at mounts.
pub type BuildFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> *mut View;
/// Lets go of a contribution's or a filter's data: called once, as what
/// it belongs to is taken back or its runtime ends.
pub type FreeFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void);
/// A text prop passed through: `text` as it is (UTF-8, `len` long, live for
/// the call); `zgx_text_out_set(out, …)` gives what it becomes (else it
/// stays).
pub type FilterTextFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    text: *const u8,
    len: usize,
    out: *mut TextOut,
);
/// A yes-or-no prop passed through: what it becomes.
pub type FilterBoolFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, value: bool) -> bool;

/// Where a text filter puts what the text becomes.
pub struct TextOut(Option<String>);

/// A caller's data, let go of (its `FreeFn`) once, as what holds it drops.
struct Held {
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
}
impl Drop for Held {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: the caller's: its data, let go of once.
            unsafe { free(self.data, self.user) }
        }
    }
}

fn composition(runtime: *const Runtime) -> zgx_script::Composition {
    // SAFETY: the caller's.
    zgx_script::Composition::of(unsafe { &*runtime })
}
fn code(result: Result<(), zgx_script::ComposeError>) -> i32 {
    match result {
        Ok(()) => COMPOSE_OK,
        Err(zgx_script::ComposeError::StaleOwner) => COMPOSE_STALE_OWNER,
        Err(zgx_script::ComposeError::BadTarget(_)) => COMPOSE_BAD_TARGET,
        Err(zgx_script::ComposeError::BadProp(_)) => COMPOSE_BAD_PROP,
    }
}
/// `f`'s code, or `COMPOSE_FAILED` if it panicked (never across the call).
fn guarded(f: impl FnOnce() -> i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(COMPOSE_FAILED)
}

/// A new owner on `runtime`, named `name` (owners of one priority apply in
/// their names' order): its number, never given again. 0 if `name` isn't
/// UTF-8.
///
/// # Safety
/// `runtime` is live; `name` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_owner_new(
    runtime: *const Runtime,
    name: *const u8,
    len: usize,
) -> u64 {
    // SAFETY: the caller's.
    let Some(name) = (unsafe { text(name, len) }) else {
        return 0;
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        composition(runtime).owner(name).raw()
    }))
    .unwrap_or(0)
}

/// What `build` makes, added `place` (0 before, 1 after, 2 in place of)
/// each element `target` names (`#id`, `.class`, `hook:name`, `role:button
/// "Save"`), among other owners' by `priority` (lower first). Applies at
/// once where it is mounted. `free`, if given, is called with `data` and
/// `user` once, as the owner is taken back or the runtime ends. A code:
/// `COMPOSE_OK`, `COMPOSE_STALE_OWNER`, `COMPOSE_BAD_TARGET` (nothing
/// changed; `free` is called at once).
///
/// # Safety
/// `runtime` is live; `target` is `len` bytes, live for the call; `build`
/// may be called with `data` and `user` until `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_contribute(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    place: u32,
    priority: i32,
    build: BuildFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let Some(target) = (unsafe { text(target, len) }) else {
        return COMPOSE_BAD_TARGET;
    };
    let place = match place {
        0 => zgx_script::Placement::Before,
        1 => zgx_script::Placement::After,
        _ => zgx_script::Placement::Replace,
    };
    guarded(|| {
        code(composition(runtime).contribute(
            zgx_script::Owner::from_raw(owner),
            target,
            place,
            priority,
            move || {
                let held = &held;
                // SAFETY: the caller's: live until `free`.
                unsafe { take_view(build(held.data, held.user)) }
            },
        ))
    })
}

/// Text prop `prop` (`text`, `label` or `tooltip`) of each element `target`
/// names passed through `f`, after the filters before it by `priority`.
/// As `zgx_contribute`, with `COMPOSE_BAD_PROP` for another prop. A native
/// tree's text takes `text` filters; the rest apply in script hosts.
///
/// # Safety
/// As `zgx_contribute`'s; `prop` is `prop_len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_filter_text(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    prop: *const u8,
    prop_len: usize,
    priority: i32,
    f: FilterTextFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let (Some(target), prop) = (unsafe { text(target, len) }, unsafe {
        text(prop, prop_len)
    }) else {
        return COMPOSE_BAD_TARGET;
    };
    let Some(prop @ ("text" | "label" | "tooltip")) = prop else {
        return COMPOSE_BAD_PROP;
    };
    guarded(|| {
        code(composition(runtime).filter(
            zgx_script::Owner::from_raw(owner),
            target,
            prop,
            priority,
            move |value| {
                let zgx_script::Value::Str(text) = &value else {
                    return value;
                };
                let held = &held;
                let mut out = TextOut(None);
                // SAFETY: the caller's: live until `free`.
                unsafe { f(held.data, held.user, text.as_ptr(), text.len(), &mut out) };
                match out.0 {
                    Some(text) => zgx_script::Value::Str(text.into()),
                    None => value,
                }
            },
        ))
    })
}

/// Yes-or-no prop `prop` (`hidden` or `disabled`) of each element `target`
/// names passed through `f`. As `zgx_filter_text`. A native tree's element
/// takes `hidden` filters; the rest apply in script hosts.
///
/// # Safety
/// As `zgx_filter_text`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_filter_bool(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    prop: *const u8,
    prop_len: usize,
    priority: i32,
    f: FilterBoolFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let (Some(target), prop) = (unsafe { text(target, len) }, unsafe {
        text(prop, prop_len)
    }) else {
        return COMPOSE_BAD_TARGET;
    };
    let Some(prop @ ("hidden" | "disabled")) = prop else {
        return COMPOSE_BAD_PROP;
    };
    guarded(|| {
        code(composition(runtime).filter(
            zgx_script::Owner::from_raw(owner),
            target,
            prop,
            priority,
            move |value| match value {
                zgx_script::Value::Bool(on) => {
                    let held = &held;
                    // SAFETY: the caller's: live until `free`.
                    zgx_script::Value::Bool(unsafe { f(held.data, held.user, on) })
                }
                other => other,
            },
        ))
    })
}

/// What `zgx_text_out_set`'s filter gives: `text` (UTF-8, `len` long, copied).
/// Text that isn't UTF-8 leaves it as it was.
///
/// # Safety
/// `out` is the one the filter was called with; `text` is `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_text_out_set(out: *mut TextOut, text_at: *const u8, len: usize) {
    // SAFETY: the caller's.
    if let Some(text) = unsafe { text(text_at, len) } {
        // SAFETY: the caller's.
        unsafe { &mut *out }.0 = Some(text.to_owned());
    }
}

/// Owner `owner`'s additions taken back at once, wherever they show, its
/// data let go of (`free`), and the owner ended: later calls with it are
/// `COMPOSE_STALE_OWNER`, as this one is for an owner already ended.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_retract(runtime: *const Runtime, owner: u64) -> i32 {
    guarded(|| code(composition(runtime).retract(zgx_script::Owner::from_raw(owner))))
}

// An app: a window, run until it closes.

/// A window to open.
#[repr(C)]
pub struct WindowSpec {
    pub title: *const u8,
    pub title_len: usize,
    pub width: f64,
    pub height: f64,
}

/// What an app's setup is lent: its window's runtime, and where its view goes.
pub struct App<'a> {
    cx: &'a mut zgx_desktop::WindowContext,
}

/// Builds the window's interface: called once, with the app to render into.
pub type Setup = unsafe extern "C" fn(data: *mut c_void, app: *mut App<'_>);

/// Opens a window and runs until it closes, `setup` building its interface.
/// 0 when it ran; 1 when it couldn't start (printed).
///
/// # Safety
/// `window`'s title is `title_len` bytes; `data` is what `setup` expects,
/// live while the app runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_app_run(
    window: *const WindowSpec,
    setup: Setup,
    data: *mut c_void,
) -> i32 {
    // SAFETY: the caller's.
    let window = unsafe { &*window };
    let options = zgx_desktop::WindowOptions {
        // SAFETY: the caller's.
        title: unsafe { text(window.title, window.title_len) }
            .unwrap_or("")
            .to_owned(),
        width: window.width,
        height: window.height,
        ..Default::default()
    };
    let ran = zgx_desktop::Application::new()
        .window(options)
        .run(move |cx| {
            let mut app = App { cx };
            // SAFETY: the caller's.
            unsafe { setup(data, &mut app) };
        });
    match ran {
        Ok(()) => 0,
        Err(why) => {
            eprintln!("zgx: {why}");
            1
        }
    }
}

/// The app's runtime, for its states and theme.
///
/// # Safety
/// `app` is the one `setup` was lent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_app_runtime(app: *mut App<'_>) -> *const Runtime {
    // SAFETY: the caller's.
    &unsafe { &*app }.cx.ui.runtime
}

/// Shows `view` as the window's interface (taking it).
///
/// # Safety
/// `app` is the one `setup` was lent; `view` came from `zgx_view_build`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_app_render(app: *mut App<'_>, view: *mut View) {
    // SAFETY: the caller's.
    let (app, view) = unsafe { (&mut *app, take_view(view)) };
    app.cx.render(view);
}

// Headless: an interface with no window, for tests.

/// An interface with no window: laid out, clicked and read as a test does.
pub struct Headless {
    ui: zgx::widgets::Ui,
    _text: zgx_gpu::TextServices,
}

/// A headless interface `width` by `height` points.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_headless_new(width: f32, height: f32) -> *mut Headless {
    let ui = zgx::widgets::Ui::new(width, height);
    let text = zgx_gpu::TextServices::new();
    text.install(&mut ui.scene.borrow_mut());
    Box::into_raw(Box::new(Headless { ui, _text: text }))
}

/// Its runtime, for its states and theme.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_runtime(headless: *mut Headless) -> *const Runtime {
    // SAFETY: the caller's.
    &unsafe { &*headless }.ui.runtime
}

/// Mounts `view` (taking it) and lays it out.
///
/// # Safety
/// `headless` is live; `view` came from `zgx_view_build`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_mount(headless: *mut Headless, view: *mut View) {
    // SAFETY: the caller's.
    let (headless, view) = unsafe { (&mut *headless, take_view(view)) };
    headless.ui.mount(view);
    headless.ui.prepare_frame();
}

/// Lays out what changed, as a frame does.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_frame(headless: *mut Headless) {
    // SAFETY: the caller's.
    unsafe { &mut *headless }.ui.prepare_frame();
}

/// The first text node showing exactly `text`, depth first.
fn find_text(
    scene: &zgx::scene::Scene,
    node: zgx::scene::NodeId,
    text: &str,
) -> Option<zgx::scene::NodeId> {
    if let zgx::scene::NodeKind::Text { text: shown, .. } = scene.kind(node)
        && &**shown == text
    {
        return Some(node);
    }
    scene
        .children(node)
        .iter()
        .find_map(|child| find_text(scene, *child, text))
}

/// Whether a text node shows exactly `text`.
///
/// # Safety
/// `headless` is live; `text` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_has_text(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    headless.ui.prepare_frame();
    let scene = headless.ui.scene.borrow();
    find_text(&scene, scene.root(), text).is_some()
}

/// Clicks the middle of the text showing exactly `text` (a button's label
/// clicks its button), then lays out. False if no text shows it.
///
/// # Safety
/// As `zgx_headless_has_text`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_click_text(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
) -> bool {
    use zgx::input::{InputEvent, PointerButton};
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    let Some((x, y)) = middle_of(headless, text) else {
        return false;
    };
    let button = PointerButton::Primary;
    headless
        .ui
        .dispatch(InputEvent::PointerDown { x, y, button });
    headless.ui.dispatch(InputEvent::PointerUp { x, y, button });
    headless.ui.prepare_frame();
    true
}

/// The middle of the text showing exactly `text`, laid out first.
fn middle_of(headless: &mut Headless, text: &str) -> Option<(f32, f32)> {
    headless.ui.prepare_frame();
    let scene = headless.ui.scene.borrow();
    find_text(&scene, scene.root(), text).map(|node| {
        let r = scene.bounds(node);
        (r.x + r.width / 2., r.y + r.height / 2.)
    })
}

/// Moves the pointer over the middle of the text showing exactly `text`
/// (over a button, through its label), then lays out. False if no text
/// shows it.
///
/// # Safety
/// As `zgx_headless_has_text`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_hover_text(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    let Some((x, y)) = middle_of(headless, text) else {
        return false;
    };
    headless
        .ui
        .dispatch(zgx::input::InputEvent::PointerMove { x, y });
    headless.ui.prepare_frame();
    true
}

/// Where the text showing exactly `text` is laid out, or the element `up`
/// levels above it (1, a button holding the label): `x`, `y`, width and
/// height into `out`. False if no text shows it.
///
/// # Safety
/// As `zgx_headless_has_text`; `out` holds four `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_bounds(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
    up: u32,
    out: *mut f32,
) -> bool {
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    headless.ui.prepare_frame();
    let scene = headless.ui.scene.borrow();
    let Some(mut node) = find_text(&scene, scene.root(), text) else {
        return false;
    };
    for _ in 0..up {
        match scene.parent(node) {
            Some(parent) => node = parent,
            None => return false,
        }
    }
    let r = scene.bounds(node);
    // SAFETY: the caller's: four floats.
    unsafe { std::ptr::copy_nonoverlapping([r.x, r.y, r.width, r.height].as_ptr(), out, 4) };
    true
}

/// Drops a headless interface and everything mounted on it.
///
/// # Safety
/// `headless` came from `zgx_headless_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_free(headless: *mut Headless) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(headless) });
}
