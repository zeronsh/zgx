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
#[doc(hidden)]
pub use zgx_script::native::StyleFn;
#[doc(hidden)]
pub use zgx_script::native::SubmitFn;
pub use zgx_script::native::{
    BASE, COMPOUND, Callback, KeyedRowFn, KeysFn, RawLayer, RawNode, RawProp, RawRecipe, RawTree,
    RowFn, WORDS, areas, extra, flag, kind, lent, prop_names, slot, tag,
};

// zgx's interface by area (`zgx_script::native::areas`): each its own
// module, header and Odin file.
pub mod anim;
pub mod components;
pub mod containers;
pub mod controls;
pub mod editing;
pub mod embed;
pub mod events;
pub mod media;
pub mod overlays;
pub mod platform;
pub mod reactive;
pub mod text;
pub mod windows;

/// The interface's number: the Odin bindings check it as they start. 6
/// adds inputs (`kind::INPUT`), text states and posting from any thread
/// (`zgx_post`).
pub const ABI: u32 = 6;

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

/// Sets what gives a property's function by kind as zgx calls it, for a
/// `FN` property whose `a` is `ZGX_FN_RESOLVED`: false for null, or if one
/// was set before (which stays).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_fn_resolver(resolve: Option<zgx_script::native::Resolve>) -> bool {
    resolve.is_some_and(zgx_script::native::resolve_with)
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

// Text states: UTF-8 in and out, copied (text that isn't UTF-8 is read
// with U+FFFD in its place).

/// A text state on `runtime`, holding the `len` bytes at `text`.
///
/// # Safety
/// `runtime` is live; `text` is `len` bytes, live for the call.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_new(
    runtime: *const Runtime,
    text: *const u8,
    len: usize,
) -> *const c_void {
    // SAFETY: the caller's.
    let value = String::from_utf8_lossy(unsafe { bytes(text, len) }).into_owned();
    // SAFETY: the caller's.
    unsafe { &*runtime }.signal(value).into_raw().cast()
}
/// The state's text: as much as fits copied into `out` (`cap` bytes), and
/// its whole length returned (more than `cap`: call again with room).
/// Read in a computed value or an effect, followed.
///
/// # Safety
/// `state` is a live text state; `out` has room for `cap` bytes (null for 0).
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_get(
    state: *const c_void,
    out: *mut u8,
    cap: usize,
) -> usize {
    // SAFETY: the caller's.
    unsafe { lent::<String>(state) }.with(|text| {
        let n = text.len().min(cap);
        if n > 0 {
            // SAFETY: the caller's: room for `cap` bytes.
            unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, n) };
        }
        text.len()
    })
}
/// Sets the state to the `len` bytes at `text`: what reads it updates if it
/// changed.
///
/// # Safety
/// `state` is a live text state; `text` is `len` bytes, live for the call.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_set(state: *const c_void, text: *const u8, len: usize) {
    // SAFETY: the caller's.
    let value = String::from_utf8_lossy(unsafe { bytes(text, len) });
    // SAFETY: the caller's.
    let state = unsafe { lent::<String>(state) };
    if state.with_untracked(|now| *now != value) {
        state.set(value.into_owned());
    }
}
/// Lets go of the caller's handle; the state lives on while views show it.
///
/// # Safety
/// `state` is a live text state, let go once.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_release(state: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Signal::<String>::from_raw(state.cast()) });
}

// Computed values: states kept current by a C function, as `ui.computed`'s
// are by a script's.

/// What keeps each computed value current: its effect, and the caller's
/// handle to give back, by the handle's address; a message's key, for a
/// message's text (`zgx_t`).
pub(crate) struct Computing {
    pub runtime: zgx::reactive::WeakRuntime,
    pub effect: zgx::reactive::Effect,
    pub release: Box<dyn FnOnce()>,
    pub key: Option<Box<str>>,
}
thread_local! {
    pub(crate) static COMPUTING: std::cell::RefCell<Vec<(usize, Computing)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
/// Keeps `computing` under `at`, and lets go of what the runtimes that
/// ended left (their apps are over: nothing reads them).
pub(crate) fn computing(at: usize, computing: Computing) {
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
                    key: None,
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

/// A text state holding what `f` writes, called again as a state it read
/// changes (and only then): `f` writes a literal text to its `out` as a
/// followed style's does (`tag::STR`, its text lent until `f` is called
/// again), and anything else leaves the text as it was. Otherwise as the
/// other computed values (`zgx_computed_int_new`): a handle like any text
/// state's, living until [`zgx_computed_release`] or its runtime ends.
///
/// # Safety
/// `runtime` is live; `f` may be called, with `data` and `user`, until the
/// value is released or its runtime ends.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_computed_str_new(
    runtime: *const Runtime,
    f: StyleFn,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let runtime = unsafe { &*runtime };
    let out = runtime.signal(String::new());
    let set = out.clone();
    let effect = runtime.effect_now(move || {
        let mut raw = RawProp {
            prop: extra::TEXT,
            tag: 0,
            slot: 0,
            word: 0,
            a: 0,
            b: 0,
            c: 0,
        };
        // SAFETY: the caller's.
        unsafe { f(data, user, &mut raw) };
        if raw.tag != tag::STR {
            return;
        }
        let text = match raw.b {
            0 => "",
            // SAFETY: `f`'s: UTF-8 at `a`, `b` long, lent until it is
            // called again.
            len => std::str::from_utf8(unsafe {
                std::slice::from_raw_parts(raw.a as usize as *const u8, len as usize)
            })
            .unwrap_or(""),
        };
        // Copied only when it changed: what reads it is told only then.
        set.mutate(|held| {
            let changed = held != text;
            if changed {
                held.clear();
                held.push_str(text);
            }
            changed
        });
    });
    let handle = out.into_raw();
    let release = Box::new(move || {
        // SAFETY: the caller's handle, given back once.
        drop(unsafe { Signal::<String>::from_raw(handle) });
    });
    computing(
        handle as usize,
        Computing {
            runtime: runtime.downgrade(),
            effect,
            release,
            key: None,
        },
    );
    handle.cast()
}

macro_rules! debounced {
    ($($ty:ty: $new:ident;)*) => {$(
        #[doc = concat!("A `", stringify!($ty), "` state following `source` once it has stayed")]
        /// unchanged for `ms` milliseconds (Luau's `ui.debounced(state, ms,
        /// { every })`): a search's query, so a load keyed by it waits for
        /// the typing to stop. Each change begins one timer again (no frames
        /// meanwhile). With `every`, what reads it is told at each rest, even
        /// at the value it already held. It lives until
        /// [`zgx_computed_release`] (a wait still out then writes nothing),
        /// or its runtime ends.
        ///
        /// # Safety
        #[doc = concat!("`runtime` is live; `source` a live `", stringify!($ty), "` state.")]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $new(
            runtime: *const Runtime,
            source: *const c_void,
            ms: f64,
            every: bool,
        ) -> *const c_void {
            // SAFETY: the caller's.
            let runtime = unsafe { &*runtime };
            // SAFETY: the caller's.
            let source = unsafe { lent::<$ty>(source) }.clone();
            let period = std::time::Duration::from_secs_f64(
                if ms.is_finite() { ms.max(0.) / 1000. } else { 0. },
            );
            let out = runtime.signal(source.with_untracked(Clone::clone));
            // Each change begins the wait again; the timer that outlives the
            // rest writes what the source then holds.
            let generation = std::rc::Rc::new(std::cell::Cell::new(0u64));
            let (write, read, mine) = (out.clone(), source.clone(), generation.clone());
            let mut first = true;
            let effect = runtime.effect(move || {
                source.with(|_| ());
                if std::mem::take(&mut first) {
                    return;
                }
                let now = mine.get().wrapping_add(1);
                mine.set(now);
                let (mine, write, read) = (mine.clone(), write.clone(), read.clone());
                zgx_script::native::areas::reactive::spawn(async move {
                    zgx::timer::sleep(period).await;
                    if mine.get() == now {
                        let held = read.with_untracked(Clone::clone);
                        if every {
                            write.mutate(|was| {
                                *was = held;
                                true
                            });
                        } else {
                            write.set(held);
                        }
                    }
                });
            });
            let handle = out.into_raw();
            let release = Box::new(move || {
                generation.set(u64::MAX);
                // SAFETY: the caller's handle, given back once.
                drop(unsafe { Signal::<$ty>::from_raw(handle) });
            });
            computing(
                handle as usize,
                Computing {
                    runtime: runtime.downgrade(),
                    effect,
                    release,
                    key: None,
                },
            );
            handle.cast()
        }
    )*};
}
debounced! {
    i64: zgx_debounced_int;
    f64: zgx_debounced_num;
    bool: zgx_debounced_bool;
    String: zgx_debounced_str;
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

/// Applies `name` unless the app chose a theme, a default reloads keep
/// (`ui.theme.default`). False if no theme has that name.
///
/// # Safety
/// `runtime` is live; `name` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_default(
    runtime: *const Runtime,
    name: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    match unsafe { text(name, len) } {
        // SAFETY: the caller's.
        Some(name) => Themes::of(unsafe { &*runtime }).set_default(name).is_ok(),
        None => false,
    }
}

/// Registers the theme `json` holds (a theme file's JSON, or a VS Code
/// colour theme's), lending its name to `f`; false, and `f` lent why, if it
/// isn't one (`ui.theme.register`).
///
/// # Safety
/// `runtime` is live; `json` is `len` bytes, live for the call; `f` is
/// called with `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_register(
    runtime: *const Runtime,
    json: *const u8,
    len: usize,
    f: platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let made = match unsafe { text(json, len) } {
        Some(json) => zgx::theme::Theme::from_json(json)
            .or_else(|e| zgx::theme::Theme::from_vscode(json).map_err(|_| e))
            .map_err(|e| e.to_string()),
        None => Err("not UTF-8".to_owned()),
    };
    let (ok, said) = match made {
        Ok(theme) => {
            let name = theme.name.clone();
            // SAFETY: the caller's.
            Themes::of(unsafe { &*runtime }).register(theme);
            (true, name)
        }
        Err(why) => (false, why),
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, said.as_ptr(), said.len()) };
    ok
}

/// Each theme's name, lent to `f` in turn (`ui.theme.names`).
///
/// # Safety
/// `runtime` is live; `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_names(
    runtime: *const Runtime,
    f: platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    for name in Themes::of(unsafe { &*runtime }).names() {
        // SAFETY: the caller's.
        unsafe { f(data, user, name.as_ptr(), name.len()) };
    }
}

/// The applied theme's name, lent to `f`, and its kind (0 dark, 1 light, 2
/// high contrast, 3 high contrast light): both followed, an effect or
/// computed reading them running again as the theme changes.
///
/// # Safety
/// `runtime` is live; `f` is null or called with `data` and `user` during
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_current(
    runtime: *const Runtime,
    f: Option<platform::TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> u32 {
    // SAFETY: the caller's.
    let themes = Themes::of(unsafe { &*runtime });
    let name = themes.current();
    if let Some(f) = f {
        // SAFETY: the caller's.
        unsafe { f(data, user, name.as_ptr(), name.len()) };
    }
    themes.kind() as u32
}

/// Applies `dark` or `light` as the system's appearance changes; a null
/// `dark` stops following it (`ui.theme.follow_system`).
///
/// # Safety
/// `runtime` is live; `dark` and `light` are their lengths' bytes, live for
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_follow_system(
    runtime: *const Runtime,
    dark: *const u8,
    dark_len: usize,
    light: *const u8,
    light_len: usize,
) {
    // SAFETY: the caller's.
    let pair = (!dark.is_null())
        .then(|| unsafe { (text(dark, dark_len), text(light, light_len)) })
        .and_then(|(d, l)| Some((d?, l?)));
    // SAFETY: the caller's.
    Themes::of(unsafe { &*runtime }).follow_system(pair);
}

/// A shadow a token holds, as `Shadow` is in a style.
#[repr(C)]
pub struct RawTokenShadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    /// `0xRRGGBBAA`.
    pub color: u32,
}
/// Token `token`'s value in the applied theme, followed (`ui.theme.get`):
/// its kind (0 unset, 1 a colour, `0xRRGGBBAA`, returned; 2 a number, into
/// `number`; 3 a font family's name, 5 text, both lent to `text`; 4
/// shadows, lent to `shadows`).
///
/// # Safety
/// `runtime` is live; `number` holds an `f64`; `text` and `shadows` are
/// called with `data` and `user` during the call; `color` holds a `u32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_theme_get(
    runtime: *const Runtime,
    token: u32,
    color: *mut u32,
    number: *mut f64,
    text: platform::TextFn,
    shadows: unsafe extern "C" fn(
        data: *mut c_void,
        user: *mut c_void,
        at: *const RawTokenShadow,
        len: usize,
    ),
    data: *mut c_void,
    user: *mut c_void,
) -> u32 {
    use zgx::theme::TokenValue;
    let Some(token) = TokenId::from_raw(token) else {
        return 0;
    };
    let rgba = |zgx::scene::Color(r, g, b, a): zgx::scene::Color| u32::from_be_bytes([r, g, b, a]);
    // SAFETY: the caller's.
    let lend = |said: &str| unsafe { text(data, user, said.as_ptr(), said.len()) };
    // SAFETY: the caller's.
    match Themes::of(unsafe { &*runtime }).get(token) {
        TokenValue::Unset => 0,
        TokenValue::Color(c) => {
            // SAFETY: the caller's.
            unsafe { *color = rgba(c) };
            1
        }
        TokenValue::Number(n) => {
            // SAFETY: the caller's.
            unsafe { *number = f64::from(n) };
            2
        }
        TokenValue::Font(family) => {
            lend(&zgx::theme::family_name(&family));
            3
        }
        TokenValue::Shadow(list) => {
            let raw: Vec<RawTokenShadow> = list
                .iter()
                .map(|s| RawTokenShadow {
                    x: s.offset.x,
                    y: s.offset.y,
                    blur: s.blur_radius * 2.,
                    spread: s.spread,
                    color: rgba(s.color),
                })
                .collect();
            // SAFETY: the caller's.
            unsafe { shadows(data, user, raw.as_ptr(), raw.len()) };
            4
        }
        TokenValue::Text(said) => {
            lend(&said);
            5
        }
    }
}

// Composition: owners adding at the elements selectors name.
mod compose;
pub use compose::*;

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
    // SAFETY: the caller's.
    unsafe {
        run(
            zgx_desktop::Application::new().window(options),
            true,
            setup,
            data,
        )
    }
}

/// Runs `app`, its first window shown as it opens if `shown`.
///
/// # Safety
/// As [`zgx_app_run`]'s.
unsafe fn run(app: zgx_desktop::Application, shown: bool, setup: Setup, data: *mut c_void) -> i32 {
    let ran = app.run(move |cx| {
        // What was posted, and what is from now on, runs here.
        let wake = cx.windows.remote_wake(|| post::POSTS.deliver());
        post::POSTS.start(Box::new(move || wake.wake()));
        windows::keep_main(cx, shown);
        windows::follow_first(cx);
        let was = windows::set_building(cx);
        let mut app = App { cx };
        // SAFETY: the caller's.
        unsafe { setup(data, &mut app) };
        windows::set_building(was);
    });
    // Persisted states changed in its last 250 ms are saved.
    zgx_script::native::areas::reactive::end_persisted();
    // Ended: what waits is freed unrun, and a post from now on only frees.
    post::POSTS.end();
    windows::end_app();
    // Its runtime ends with it, not with the thread's catalog.
    text::forget_i18n(None);
    match ran {
        Ok(()) => 0,
        Err(why) => {
            eprintln!("zgx: {why}");
            1
        }
    }
}

/// Runs an app with `options` (its first window's, its id, what the system
/// tells it), `setup` building its first window's interface, until it
/// quits: as its last window closes, or at `zgx_app_quit`. 0 when it ran;
/// 1 when it couldn't start (printed); 2 when its application id isn't a
/// reverse-DNS one.
///
/// # Safety
/// `options`' texts are as long as they say, live for the call; its
/// `on_event` may be called with its words while the app runs; `data` is
/// what `setup` expects, live while the app runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_app_run_with(
    options: *const windows::RawAppOptions,
    setup: Setup,
    data: *mut c_void,
) -> i32 {
    // SAFETY: the caller's.
    match unsafe { windows::application(&*options) } {
        // SAFETY: the caller's.
        Ok((app, shown)) => unsafe { run(app, shown, setup, data) },
        Err(()) => 2,
    }
}

// Posting: a function to run on the app's UI thread, from any thread.
mod post;
pub use post::zgx_post;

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
    let handle = app.cx.render(areas::reactive::hosted(view));
    areas::text::mounted(handle);
}

// Headless: an interface with no window, for tests.

/// An interface with no window: laid out, clicked and read as a test does.
/// Its time is a virtual clock's, moved by [`zgx_headless_wait`] (timers,
/// tooltips and animations wait on it, the last frame by frame at 60 Hz);
/// its platform a stand-in with a clipboard of its own, that opens no link
/// and shows nothing.
pub struct Headless {
    ui: zgx::widgets::Ui,
    _text: zgx_gpu::TextServices,
    tasks: std::rc::Rc<std::cell::RefCell<zgx::task::LocalExecutor>>,
    frames: zgx::frame::FrameClock,
    /// Frames delivered.
    frame: u64,
    /// None when the thread has one already (another headless interface's).
    clock: Option<zgx::clock::VirtualClock>,
    /// Its window's number (`windows`): the thread's main one while it lives.
    window: windows::WindowId,
    /// A refresh's length (`zgx_headless_frames`; 60 a second unless set).
    interval: std::time::Duration,
}
impl Drop for Headless {
    fn drop(&mut self) {
        windows::forget_headless(self.window);
        // Its runtime ends with it, not with the thread's catalog.
        text::forget_i18n(Some(&self.ui.runtime));
    }
}

thread_local! {
    /// Where a headless save dialog answers (`zgx_headless_save_into`).
    static SAVE_INTO: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
    /// The notifications clicked (`zgx_headless_click_notification`), by
    /// tag, not yet told; and who waits to be.
    static NOTIFICATION_CLICKS: std::cell::RefCell<(
        std::collections::VecDeque<String>,
        Option<std::task::Waker>,
    )> = std::cell::RefCell::default();
}

/// A headless interface's platform: a clipboard (text, HTML, types of the
/// app's own and an image, each copy replacing the last), and links and
/// badges taken (and dropped).
#[derive(Default)]
struct StandIn {
    clipboard: std::cell::RefCell<Copied>,
}
#[derive(Default)]
struct Copied {
    text: Option<String>,
    html: Option<String>,
    types: Vec<(String, String)>,
    image: Option<std::sync::Arc<zgx::image::ImageData>>,
}
impl zgx::platform::Platform for StandIn {
    fn clipboard_text(&self) -> Option<String> {
        self.clipboard.borrow().text.clone()
    }
    fn set_clipboard_text(&self, text: String) -> bool {
        *self.clipboard.borrow_mut() = Copied {
            text: Some(text),
            ..Copied::default()
        };
        true
    }
    fn clipboard_html(&self) -> Option<String> {
        self.clipboard.borrow().html.clone()
    }
    fn set_clipboard_rich_text(&self, text: String, html: String) -> bool {
        self.set_clipboard_typed(text, Some(html), &[])
    }
    fn set_clipboard_typed(
        &self,
        text: String,
        html: Option<String>,
        types: &[(String, String)],
    ) -> bool {
        *self.clipboard.borrow_mut() = Copied {
            text: Some(text),
            html,
            types: types.to_vec(),
            image: None,
        };
        true
    }
    fn clipboard_types(&self) -> Vec<String> {
        let copied = self.clipboard.borrow();
        copied.types.iter().map(|(mime, _)| mime.clone()).collect()
    }
    fn clipboard_typed(&self, mime: &str) -> Option<String> {
        let copied = self.clipboard.borrow();
        copied
            .types
            .iter()
            .find_map(|(kind, text)| (kind == mime).then(|| text.clone()))
    }
    fn clipboard_image(&self) -> zgx::platform::Pending<Option<zgx::image::ImageData>> {
        // A copy sharing the pixels.
        let image = (self.clipboard.borrow().image.as_ref())
            .map(|image| image.transformed(zgx::affine::Affine::IDENTITY));
        Box::pin(async move { image })
    }
    fn set_clipboard_image(
        &self,
        image: std::sync::Arc<zgx::image::ImageData>,
    ) -> zgx::platform::Pending<bool> {
        *self.clipboard.borrow_mut() = Copied {
            image: Some(image),
            ..Copied::default()
        };
        Box::pin(async { true })
    }
    fn set_clipboard_typed_image(
        &self,
        text: String,
        html: Option<String>,
        types: &[(String, String)],
        png: std::sync::Arc<[u8]>,
    ) -> zgx::platform::Pending<bool> {
        let Ok(image) = zgx_gpu::assets::decode_image(&png) else {
            return Box::pin(async { false });
        };
        *self.clipboard.borrow_mut() = Copied {
            text: Some(text),
            html,
            types: types.to_vec(),
            image: Some(image),
        };
        Box::pin(async { true })
    }
    fn open_url(&self, _: &str) -> bool {
        true
    }
    fn set_badge(&self, _: Option<&str>) -> bool {
        true
    }
    fn open_files(
        &self,
        _: zgx::platform::FilePicker,
    ) -> zgx::platform::Pending<Result<Vec<std::path::PathBuf>, String>> {
        Box::pin(async { Err("no file dialogs here (headless)".into()) })
    }
    fn save_file(
        &self,
        picker: zgx::platform::FilePicker,
    ) -> zgx::platform::Pending<Result<Option<std::path::PathBuf>, String>> {
        // As if the person took the suggested name in the folder a test
        // named (`zgx_headless_save_into`).
        let answer = SAVE_INTO
            .with_borrow(Clone::clone)
            .map(|dir| dir.join(picker.file_name.unwrap_or_else(|| "untitled".into())));
        Box::pin(async move {
            match answer {
                Some(path) => Ok(Some(path)),
                None => Err("no file dialogs here (headless)".into()),
            }
        })
    }
    fn next_notification_click(&self) -> zgx::platform::Pending<Option<String>> {
        // What a test clicked (`zgx_headless_click_notification`).
        Box::pin(std::future::poll_fn(|cx| {
            NOTIFICATION_CLICKS.with_borrow_mut(|(clicked, waiting)| match clicked.pop_front() {
                Some(tag) => std::task::Poll::Ready(Some(tag)),
                None => {
                    *waiting = Some(cx.waker().clone());
                    std::task::Poll::Pending
                }
            })
        }))
    }
}

/// A headless interface `width` by `height` points.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_headless_new(width: f32, height: f32) -> *mut Headless {
    let clock = (!zgx::clock::is_virtual()).then(zgx::clock::VirtualClock::new);
    let ui = zgx::widgets::Ui::new(width, height);
    let text = zgx_gpu::TextServices::new();
    text.install(&mut ui.scene.borrow_mut());
    let window = windows::keep_headless(&ui, width, height);
    Box::into_raw(Box::new(Headless {
        ui,
        _text: text,
        tasks: std::rc::Rc::default(),
        frames: zgx::frame::FrameClock::new(),
        frame: 0,
        clock,
        window,
        interval: std::time::Duration::from_secs_f64(1. / 60.),
    }))
}

impl Headless {
    /// Runs what is ready to, then lays out, until nothing more is.
    fn settle(&mut self) {
        // The presses and keys dispatched since, at this turn's time.
        self.ui.input.settle_gestures(std::time::Instant::now());
        while self.tasks.borrow_mut().tick() > 0 {}
        self.ui.prepare_frame();
        while self.tasks.borrow_mut().tick() > 0 {
            self.ui.prepare_frame();
        }
    }
}

/// Moves the headless interface's time on by `ms` milliseconds, each timer
/// due by then firing at its own time, in order, and each timed interaction
/// (a scroll easing into view, a scroll view springing back, a key
/// sequence) stepping when it asks to, as a window's host steps them; lays
/// out.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_wait(headless: *mut Headless, ms: f64) {
    // SAFETY: the caller's.
    let headless = unsafe { &mut *headless };
    headless.settle();
    let Some(clock) = headless.clock.take() else {
        return;
    };
    let by = std::time::Duration::from_secs_f64(ms.max(0.) / 1000.);
    let end = clock.elapsed() + by;
    // A display's: what waits for frames steps through the wait on them.
    let interval = headless.interval;
    while clock.elapsed() < end {
        let to = match headless.frames.wants_frame() {
            true => (clock.elapsed() + interval).min(end),
            // Nothing does: on to the next timer or timed interaction, which
            // may start something.
            false => [
                clock.next_deadline(),
                headless.ui.next_interaction_deadline(),
            ]
            .into_iter()
            .flatten()
            .min()
            .map_or(end, |due| (due - clock.start()).max(clock.elapsed()))
            .min(end),
        };
        clock.advance(to, || headless.settle());
        headless.settle();
        if headless
            .ui
            .advance_interactions(clock.now())
            .unwrap_or(false)
        {
            headless.settle();
        }
        if headless.frames.wants_frame() {
            headless.frame += 1;
            headless.frames.deliver(zgx::frame::Frame {
                index: headless.frame,
                time: clock.now(),
                interval,
            });
            headless.settle();
        }
    }
    headless.clock = Some(clock);
    headless.settle();
}

/// Its display's refreshes a second, `hz` (0: 60, as by default): what
/// waits for frames (an animation, a frame measure) is given one each
/// refresh as `zgx_headless_wait` moves time on.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_frames(headless: *mut Headless, hz: f64) {
    // SAFETY: the caller's.
    let headless = unsafe { &mut *headless };
    let hz = if hz.is_finite() && hz > 0. { hz } else { 60. };
    headless.interval = std::time::Duration::from_secs_f64(1. / hz);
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
    let platform = zgx::platform::PlatformService(std::rc::Rc::new(StandIn::default()));
    let tasks = zgx::compose::TaskRunner::from_executor(headless.tasks.clone());
    let handle = headless.ui.mount(zgx::compose::provide(
        tasks,
        zgx::compose::provide(
            headless.frames.clone(),
            zgx::compose::provide(platform, areas::reactive::hosted(view)),
        ),
    ));
    areas::text::mounted(handle);
    headless.settle();
}

/// Lays out what changed, as a frame does.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_frame(headless: *mut Headless) {
    // SAFETY: the caller's.
    unsafe { &mut *headless }.settle();
}

/// The first text node showing exactly `text` (a paragraph, all its runs'),
/// depth first.
fn find_text(
    scene: &zgx::scene::Scene,
    node: zgx::scene::NodeId,
    text: &str,
) -> Option<zgx::scene::NodeId> {
    let shows = match scene.kind(node) {
        zgx::scene::NodeKind::Text { text: shown, .. } => **shown == *text,
        zgx::scene::NodeKind::RichText { text: shown } => shown.text() == text,
        _ => false,
    };
    if shows {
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
    headless.settle();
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
    // SAFETY: the caller's.
    unsafe { zgx_headless_click_button(headless, text_at, len, 0) }
}

/// Clicks the middle of the text showing exactly `text` with mouse button
/// `button` (0 the primary, 1 the middle, 2 the secondary, 4 back, 5
/// forward: an aux click's numbers), then lays out. False if no text shows
/// it.
///
/// # Safety
/// As `zgx_headless_has_text`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_click_button(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
    button: u32,
) -> bool {
    use zgx::input::{InputEvent, PointerButton};
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    let Some((x, y)) = middle_of(headless, text) else {
        return false;
    };
    let button = match button {
        0 => PointerButton::Primary,
        1 => PointerButton::Middle,
        2 => PointerButton::Secondary,
        n => PointerButton::Other(u16::try_from(n).unwrap_or(u16::MAX)),
    };
    // A person's press and release, as a host notes them: a pointer lock
    // may come just after.
    headless.ui.input.note_gesture();
    headless
        .ui
        .dispatch(InputEvent::PointerDown { x, y, button });
    headless.ui.input.note_gesture();
    headless.ui.dispatch(InputEvent::PointerUp { x, y, button });
    headless.settle();
    true
}

/// From now on a save dialog (`zgx_save_file`) answers as if the person
/// took its suggested name in folder `dir` ("": they find no dialog again).
///
/// # Safety
/// `headless` is live; `dir` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_save_into(_headless: *mut Headless, dir: platform::RawStr) {
    // SAFETY: the caller's.
    let dir = unsafe { text(dir.at, dir.len) }.filter(|d| !d.is_empty());
    SAVE_INTO.set(dir.map(std::path::PathBuf::from));
}

/// As if the person clicked the notification tagged `tag`: its click
/// handler (`zgx_notification_clicked`) is called as the interface next
/// runs its tasks.
///
/// # Safety
/// `headless` is live; `tag` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_click_notification(
    _headless: *mut Headless,
    tag: platform::RawStr,
) {
    // SAFETY: the caller's.
    let Some(tag) = (unsafe { text(tag.at, tag.len) }) else {
        return;
    };
    let waiting = NOTIFICATION_CLICKS.with_borrow_mut(|(clicked, waiting)| {
        clicked.push_back(tag.to_owned());
        waiting.take()
    });
    if let Some(waiting) = waiting {
        waiting.wake();
    }
}

/// A download as a page starts one (for `zgx_web_download_save` or
/// `zgx_web_download_cancel`): once answered, `f` (with `data` and `user`)
/// hears where it was saved, or "" if cancelled.
///
/// # Safety
/// `f` may be called with `data` and `user` until the download is answered.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_download(
    f: platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut c_void {
    let deliver = move |to: Option<(std::path::PathBuf, zgx::web_view::DownloadStatusFn)>| {
        let path = to.map_or(String::new(), |(path, mut status)| {
            status(zgx::web_view::DownloadStatus::Finished);
            path.to_string_lossy().into_owned()
        });
        // SAFETY: the caller's.
        unsafe { f(data, user, path.as_ptr(), path.len()) };
    };
    Box::into_raw(Box::new(zgx::web_view::DownloadResponder::new(deliver))).cast()
}

/// Reports the system's display settings (`zgx_prefers`' bits) and the
/// modifier keys held (`zgx_modifiers`' bits), as a desktop host does.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_system(headless: *mut Headless, prefers: u32, held: u32) {
    // SAFETY: the caller's.
    let headless = unsafe { &mut *headless };
    let runtime = &headless.ui.runtime;
    zgx::theme::Themes::of(runtime).set_system_preferences(zgx::theme::SystemPreferences {
        reduced_motion: prefers & 1 != 0,
        increased_contrast: prefers & 2 != 0,
        reduced_transparency: prefers & 4 != 0,
    });
    zgx::input::set_held_modifiers(
        runtime,
        zgx::input::Modifiers {
            shift: held & 1 != 0,
            control: held & 2 != 0,
            alt: held & 4 != 0,
            meta: held & 8 != 0,
        },
    );
    headless.settle();
}

/// Pastes the clipboard (its platform stand-in's, `zgx_clipboard_write`)
/// into the focused input (else the first, clicked), as a person's ⌘V
/// does: its `on_paste` hears it first. False if there is no input.
///
/// # Safety
/// `headless` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_paste(headless: *mut Headless) -> bool {
    // SAFETY: the caller's.
    let headless = unsafe { &mut *headless };
    // An empty typing focuses the first input when none is.
    // SAFETY: a live headless interface, and no text.
    if !unsafe { zgx_headless_type(headless, std::ptr::null(), 0) } {
        return false;
    }
    let Some(editor) = headless.ui.focused_editor() else {
        return false;
    };
    let text = areas::reactive::platform().and_then(|p| p.0.clipboard_text());
    headless.ui.paste_into(&editor, text.as_deref());
    headless.settle();
    true
}

/// Selects all the text of the selectable region holding the text showing
/// exactly `text` and copies it, as a person's Select All and ⌘C do: its
/// region's copy handlers hear it. What went on the clipboard, its text and
/// HTML, lent to `f` for the call (`f` called twice: text, then HTML).
/// False, `f` not called, if no text shows `text` or it isn't selectable.
///
/// # Safety
/// `headless` is live; `text` is `len` bytes, live for the call; `f` is
/// called with `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_copy(
    headless: *mut Headless,
    shows: *const u8,
    len: usize,
    f: platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let (headless, shows) = unsafe { (&mut *headless, text(shows, len).unwrap_or("")) };
    headless.settle();
    let node = {
        let scene = headless.ui.scene.borrow();
        find_text(&scene, scene.root(), shows)
    };
    if !node.is_some_and(|node| headless.ui.select_all_text(node)) {
        return false;
    }
    let mut copied = None;
    headless.ui.copy_selection_from(|content| {
        copied = Some(content);
        true
    });
    let Some(copied) = copied else {
        return false;
    };
    // On the clipboard too, as a person's copy puts it.
    if let Some(platform) = zgx_script::native::areas::reactive::platform() {
        copied.clone().write(&*platform.0);
    }
    let html = copied.html.unwrap_or_default();
    // SAFETY: the caller's.
    unsafe {
        f(data, user, copied.text.as_ptr(), copied.text.len());
        f(data, user, html.as_ptr(), html.len());
    }
    true
}

/// The middle of the text showing exactly `text`, laid out first.
fn middle_of(headless: &mut Headless, text: &str) -> Option<(f32, f32)> {
    headless.settle();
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
    headless.settle();
    true
}

/// Turns the wheel over the middle of the text showing exactly `text` by
/// `dx`, `dy` points (positive `dy` scrolls content up, as a trackpad
/// moving down does), then lays out. False if no text shows it.
///
/// # Safety
/// As `zgx_headless_has_text`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_wheel_text(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
    dx: f32,
    dy: f32,
) -> bool {
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    let Some((x, y)) = middle_of(headless, text) else {
        return false;
    };
    headless.ui.dispatch(zgx::input::InputEvent::Scroll {
        x,
        y,
        delta_x: dx,
        delta_y: dy,
    });
    headless.settle();
    true
}

/// Presses and lets go the key named `name` ("Tab", "ArrowDown", "Escape",
/// "Home", "PageUp", "F5", or a character), `held` its modifiers (shift 1,
/// ctrl 2, alt 4, meta 8, and 16 the platform's shortcut key: meta on
/// macOS, ctrl elsewhere), where the focus is; lays out. False if the name
/// is no key's.
///
/// # Safety
/// As `zgx_headless_has_text`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_key(
    headless: *mut Headless,
    name_at: *const u8,
    len: usize,
    held: u32,
) -> bool {
    use zgx::input::{InputEvent, Key, Modifiers};
    // SAFETY: the caller's.
    let (headless, Some(name)) = (unsafe { &mut *headless }, unsafe { text(name_at, len) }) else {
        return false;
    };
    let key = match name {
        "Tab" => Key::Tab,
        "Enter" => Key::Enter,
        "Space" | " " => Key::Space,
        "Escape" => Key::Escape,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "ArrowLeft" => Key::ArrowLeft,
        "ArrowRight" => Key::ArrowRight,
        "ArrowUp" => Key::ArrowUp,
        "ArrowDown" => Key::ArrowDown,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Insert" => Key::Insert,
        "ContextMenu" => Key::ContextMenu,
        _ if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) => {
            Key::Function(n)
        }
        _ if name.chars().count() == 1 => Key::Character(name.to_owned()),
        _ => return false,
    };
    let cmd = held & 16 != 0;
    let mac = cfg!(target_os = "macos");
    let modifiers = Modifiers {
        shift: held & 1 != 0,
        control: held & 2 != 0 || (cmd && !mac),
        alt: held & 4 != 0,
        meta: held & 8 != 0 || (cmd && mac),
    };
    let ui = &mut headless.ui;
    ui.prepare_frame();
    ui.input.note_gesture();
    ui.dispatch(InputEvent::KeyDown {
        key: key.clone(),
        modifiers,
        repeat: false,
    });
    ui.input.note_gesture();
    ui.dispatch(InputEvent::KeyUp { key, modifiers });
    headless.settle();
    true
}

/// Steps back (or forward) over the middle of the text showing exactly
/// `text`, as a trackpad's swipe between pages there does; lays out.
/// Whether something took it.
///
/// # Safety
/// As `zgx_headless_has_text`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_swipe_text(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
    forward: bool,
) -> bool {
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    let Some((x, y)) = middle_of(headless, text) else {
        return false;
    };
    let navigation = if forward {
        zgx::input::Navigation::Forward
    } else {
        zgx::input::Navigation::Back
    };
    let taken = headless
        .ui
        .input
        .navigate(&headless.ui.scene, x, y, navigation);
    headless.settle();
    taken
}

/// Drags from the middle of the text showing exactly `from` to the middle
/// of the text showing exactly `to`, in steps past the drag threshold,
/// and lets go there; lays out. False if either shows nowhere.
///
/// # Safety
/// `headless` is live; each text is its length in bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_drag_text(
    headless: *mut Headless,
    from: *const u8,
    from_len: usize,
    to: *const u8,
    to_len: usize,
) -> bool {
    use zgx::input::{InputEvent, PointerButton};
    // SAFETY: the caller's.
    let (headless, Some(from), Some(to)) = (
        unsafe { &mut *headless },
        unsafe { text(from, from_len) },
        unsafe { text(to, to_len) },
    ) else {
        return false;
    };
    let (Some(start), Some(end)) = (middle_of(headless, from), middle_of(headless, to)) else {
        return false;
    };
    let button = PointerButton::Primary;
    headless.ui.input.note_gesture();
    headless.ui.dispatch(InputEvent::PointerDown {
        x: start.0,
        y: start.1,
        button,
    });
    headless.settle();
    for step in 1..=8 {
        let t = step as f32 / 8.;
        let (x, y) = (
            start.0 + (end.0 - start.0) * t,
            start.1 + (end.1 - start.1) * t,
        );
        headless.ui.dispatch(InputEvent::PointerMove { x, y });
        headless.settle();
    }
    headless.ui.input.note_gesture();
    headless.ui.dispatch(InputEvent::PointerUp {
        x: end.0,
        y: end.1,
        button,
    });
    headless.settle();
    true
}

/// Drags from the middle of the text showing exactly `from` to (`x`, `y`)
/// in steps past the drag threshold, and lets go there. Let go outside the
/// interface, a drag is released over none of the app's windows, as a
/// desktop host ends one (a tab torn off: `on_drag_outside`). Lays out.
/// False if `from` shows nowhere.
///
/// # Safety
/// `headless` is live; `from` is `from_len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_drag_out(
    headless: *mut Headless,
    from: *const u8,
    from_len: usize,
    x: f32,
    y: f32,
) -> bool {
    use zgx::input::{InputEvent, PointerButton};
    // SAFETY: the caller's.
    let (headless, Some(from)) = (unsafe { &mut *headless }, unsafe { text(from, from_len) })
    else {
        return false;
    };
    let Some(start) = middle_of(headless, from) else {
        return false;
    };
    let button = PointerButton::Primary;
    headless.ui.input.note_gesture();
    headless.ui.dispatch(InputEvent::PointerDown {
        x: start.0,
        y: start.1,
        button,
    });
    headless.settle();
    for step in 1..=8 {
        let t = step as f32 / 8.;
        let at = (start.0 + (x - start.0) * t, start.1 + (y - start.1) * t);
        headless
            .ui
            .dispatch(InputEvent::PointerMove { x: at.0, y: at.1 });
        headless.settle();
    }
    let inside = {
        let scene = headless.ui.scene.borrow();
        let r = scene.bounds(scene.root());
        (r.x..=r.x + r.width).contains(&x) && (r.y..=r.y + r.height).contains(&y)
    };
    if !inside && headless.ui.input.drag_state().is_some() {
        headless.ui.dispatch(InputEvent::PointerLeave);
        let ui = &headless.ui;
        ui.input.end_drag_elsewhere(&ui.scene, false, true);
    }
    headless.ui.input.note_gesture();
    headless.ui.dispatch(InputEvent::PointerUp { x, y, button });
    headless.settle();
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
    headless.settle();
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

/// The first scrollbar shown, its track's box and then its thumb's as
/// drawn (`x`, `y`, width, height each) into `out`: a thumb not shown is 0
/// tall. False if no scrollbar is shown.
///
/// # Safety
/// `headless` is live; `out` holds eight `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_scrollbar(headless: *mut Headless, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let headless = unsafe { &mut *headless };
    headless.settle();
    let Some(bar) = headless
        .ui
        .semantics
        .borrow()
        .iter()
        .find(|(_, n)| n.role == zgx::semantics::Role::ScrollBar)
        .map(|(id, _)| id)
    else {
        return false;
    };
    let scene = headless.ui.scene.borrow();
    let Some(&thumb) = scene.children(bar).last() else {
        return false;
    };
    let (a, b) = (scene.bounds(bar), scene.bounds(thumb));
    let rects = [a.x, a.y, a.width, a.height, b.x, b.y, b.width, b.height];
    // SAFETY: the caller's: eight floats.
    unsafe { std::ptr::copy_nonoverlapping(rects.as_ptr(), out, 8) };
    true
}

/// What assistive technology hears of a node ([`zgx_headless_semantics`]):
/// its role (zgx's name for it: "Tab", "Heading"), name, value,
/// description and error, lent until the next call; `states` its bits
/// (`1` checked, `2` checked known, `4` selected, `8` selected known, `16`
/// expanded, `32` expanded known, `64` pressed, `128` pressed known, `256`
/// hidden, `512` modal, `1024` one of a group, `2048` a numeric value), its
/// level (0 for none), how changes are announced (0 not, 1 politely, 2 at
/// once) and its numeric value.
#[repr(C)]
pub struct RawSemantics {
    pub role: platform::RawStr,
    pub name: platform::RawStr,
    pub value: platform::RawStr,
    pub description: platform::RawStr,
    pub error: platform::RawStr,
    pub states: u32,
    pub level: u32,
    pub live: u32,
    pub numeric: f64,
}

thread_local! {
    /// The texts the last [`zgx_headless_semantics`] lent.
    static SEMANTIC_TEXTS: std::cell::RefCell<[String; 5]> = Default::default();
}

/// What assistive technology hears of the node holding the text showing
/// exactly `text`, `up` levels above it (1: the button a label is in),
/// written to `out`. False if no text shows it, or it has none.
///
/// # Safety
/// As `zgx_headless_has_text`; `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_semantics(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
    up: u32,
    out: *mut RawSemantics,
) -> bool {
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    headless.settle();
    let node = {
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
        node
    };
    // SAFETY: the caller's.
    unsafe { semantics_of(headless, node, out) }
}

/// What assistive technology hears of the first node holding `r` (an
/// input, whose text no text node shows), as [`zgx_headless_semantics`]
/// says; false while none is mounted.
///
/// # Safety
/// `headless` is live; `r` is a live ref; `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_semantics_ref(
    headless: *mut Headless,
    r: *const c_void,
    out: *mut RawSemantics,
) -> bool {
    // SAFETY: the caller's.
    let headless = unsafe { &mut *headless };
    headless.settle();
    // SAFETY: the caller's.
    let Some(node) = (unsafe { reactive::first(r) }) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { semantics_of(headless, node.node(), out) }
}

/// `node`'s semantics written to `out`: false if it has none.
///
/// # Safety
/// `out` is writable.
unsafe fn semantics_of(
    headless: &Headless,
    node: zgx::scene::NodeId,
    out: *mut RawSemantics,
) -> bool {
    let semantics = headless.ui.semantics.borrow();
    let Some(n) = semantics.get(node) else {
        return false;
    };
    let known = |v: Option<bool>, on: u32, set: u32| match v {
        Some(true) => on | set,
        Some(false) => set,
        None => 0,
    };
    let mut states = known(n.checked, 1, 2)
        | known(n.selected, 4, 8)
        | known(n.expanded, 16, 32)
        | known(n.pressed, 64, 128);
    for (on, bit) in [(n.hidden, 256), (n.modal, 512), (n.radio, 1024)] {
        if on {
            states |= bit;
        }
    }
    if n.numeric_value.is_some() {
        states |= 2048;
    }
    let texts = [
        format!("{:?}", n.role),
        n.label.as_str().to_owned(),
        n.value.clone().unwrap_or_default(),
        n.description.clone().unwrap_or_default(),
        semantics.error(node).unwrap_or_default().to_owned(),
    ];
    let raw = SEMANTIC_TEXTS.with(|kept| {
        *kept.borrow_mut() = texts;
        kept.borrow().each_ref().map(|t| platform::RawStr {
            at: t.as_ptr(),
            len: t.len(),
        })
    });
    let [role, name, value, description, error] = raw;
    // SAFETY: the caller's.
    unsafe {
        *out = RawSemantics {
            role,
            name,
            value,
            description,
            error,
            states,
            level: n.level.unwrap_or(0) as u32,
            live: match n.live {
                Some(zgx::semantics::Live::Polite) => 1,
                Some(zgx::semantics::Live::Assertive) => 2,
                None => 0,
            },
            numeric: n.numeric_value.unwrap_or(0.),
        }
    };
    true
}

/// How the text showing exactly `text` reads and shows a selection: the
/// language its text is in (as the nearest of it and its ancestors says;
/// lent until the next call) and the highlight a selection draws on it.
#[repr(C)]
pub struct RawTextLook {
    pub lang: platform::RawStr,
    /// 1 if a selection is drawn on it.
    pub highlighted: u32,
    /// The highlight's colour, 0xRRGGBBAA.
    pub color: u32,
    /// The colour its selected glyphs paint in, 0xRRGGBBAA; 0 keeps theirs.
    pub text_color: u32,
    pub radius: f32,
}

thread_local! {
    /// The language the last [`zgx_headless_text_look`] lent.
    static LOOK_LANG: std::cell::RefCell<String> = Default::default();
}

/// How the text showing exactly `text` reads and shows a selection,
/// written to `out`; false if no text shows it.
///
/// # Safety
/// As `zgx_headless_has_text`; `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_text_look(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
    out: *mut RawTextLook,
) -> bool {
    // SAFETY: the caller's.
    let (headless, Some(text)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    headless.settle();
    let scene = headless.ui.scene.borrow();
    let Some(node) = find_text(&scene, scene.root(), text) else {
        return false;
    };
    let rgba = |c: zgx::scene::Color| u32::from_be_bytes([c.0, c.1, c.2, c.3]);
    let highlight = scene.text_highlight(node);
    let lang = LOOK_LANG.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.clear();
        kept.push_str(scene.language(node).map_or("", |l| l));
        platform::RawStr {
            at: kept.as_ptr(),
            len: kept.len(),
        }
    });
    // SAFETY: the caller's.
    unsafe {
        *out = RawTextLook {
            lang,
            highlighted: highlight.is_some() as u32,
            color: highlight.map_or(0, |h| rgba(h.color)),
            text_color: highlight.and_then(|h| h.text_color).map_or(0, rgba),
            radius: highlight.map_or(0., |h| h.radius),
        }
    };
    true
}

/// Types `text` into the focused input, or the first input (depth first)
/// as it is clicked: each line as typed, each line break (`\n`) as Enter;
/// then lays out. False if there is no input.
///
/// # Safety
/// `headless` is live; `text` is `len` bytes, live for the call.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_type(
    headless: *mut Headless,
    text_at: *const u8,
    len: usize,
) -> bool {
    use zgx::input::{InputEvent, Key, Modifiers, PointerButton};
    // SAFETY: the caller's.
    let (headless, Some(typed)) = (unsafe { &mut *headless }, unsafe { text(text_at, len) }) else {
        return false;
    };
    let ui = &mut headless.ui;
    ui.prepare_frame();
    if ui.focused_editor().is_none() {
        let found = {
            let scene = ui.scene.borrow();
            let mut stack = vec![scene.root()];
            let mut found = None;
            while let Some(node) = stack.pop() {
                if ui.is_editor(node) {
                    found = Some(scene.bounds(node));
                    break;
                }
                stack.extend(scene.children(node).iter().rev().copied());
            }
            found
        };
        let Some(r) = found else {
            return false;
        };
        let (x, y, button) = (
            r.x + r.width / 2.,
            r.y + r.height / 2.,
            PointerButton::Primary,
        );
        ui.input.note_gesture();
        ui.dispatch(InputEvent::PointerDown { x, y, button });
        ui.input.note_gesture();
        ui.dispatch(InputEvent::PointerUp { x, y, button });
        ui.prepare_frame();
    }
    for (i, line) in typed.split('\n').enumerate() {
        if i > 0 {
            let (key, modifiers) = (Key::Enter, Modifiers::default());
            ui.input.note_gesture();
            ui.dispatch(InputEvent::KeyDown {
                key: key.clone(),
                modifiers,
                repeat: false,
            });
            ui.input.note_gesture();
            ui.dispatch(InputEvent::KeyUp { key, modifiers });
        }
        if !line.is_empty() {
            ui.dispatch(InputEvent::Text(line.into()));
        }
        ui.prepare_frame();
    }
    true
}

/// Drops a headless interface and everything mounted on it.
///
/// # Safety
/// `headless` came from `zgx_headless_new`, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_headless_free(headless: *mut Headless) {
    zgx_script::native::areas::reactive::end_persisted();
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(headless) });
}
