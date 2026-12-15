//! The C functions of zgx's `anim` area (`zgx_script::native::areas::anim`):
//! declared in `include/zgx_anim.h`, called from `bindings/odin/zgx/anim.odin`.
use crate::platform::{RawStr, TextFn};
use std::{ffi::c_void, rc::Rc};
use zgx_script::native::{
    Callback,
    areas::anim::{RawAnim, RawSpringTo, SpringRun, eased_raw, spec, spring_to},
};

/// A binding's curve (`ui.tween`, `ui.spring`, `ui.loop`), for an
/// `ZGX_EXTRA_ANIM` property's `b`: made once for its parameters and kept
/// for the thread (the same parameters give the same one), so nothing lets
/// go of it. Null, and `why` told, for an ease or a duration that isn't one.
///
/// # Safety
/// `raw` is live, its `ease` `ease_len` bytes; `why` may be called with
/// `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anim(
    raw: *const RawAnim,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    match unsafe { spec(&*raw) } {
        Ok(spec) => spec.cast(),
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &e) };
            std::ptr::null()
        }
    }
}

/// A number state following `state` (a state of the type `tag` says) along
/// `spec`'s curve (`zgx_anim`'s: a tween or a spring), eased in Rust a
/// frame at a time as a bound style is, for what follows a number with no
/// view (a sound's gain): the caller's, until `zgx_state_num_release`; it
/// eases while anything holds it. Null, and `why` told, before an interface
/// shows, for a loop, or for ends that aren't numbers.
///
/// # Safety
/// `state` is a live state of the type `tag` says; `spec` came from
/// `zgx_anim`; `why` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_eased(
    tag: u8,
    state: *const c_void,
    spec: *const c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    if state.is_null() || spec.is_null() {
        // SAFETY: the caller's.
        unsafe { crate::media::told(why, data, user, "an eased number follows a state") };
        return std::ptr::null();
    }
    // SAFETY: the caller's.
    match unsafe { eased_raw(tag, state as u64, spec.cast()) } {
        Ok(state) => state,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &e) };
            std::ptr::null()
        }
    }
}

/// Runs a number state (`state`, a `zgx_state_num_new`'s) to `target` on a
/// spring, a frame at a time with no app code (`ui.spring_to`), calling
/// `done` as it rests (a headless interface's frames come as it waits).
/// Where nothing draws frames it lands at once. The run's handle, the caller's until
/// `zgx_spring_stop`.
///
/// # Safety
/// `state` and `params` are live; `done` may be called with `data` and
/// `user` until the run rests or stops.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spring_to(
    state: *const c_void,
    target: f64,
    params: *const RawSpringTo,
    done: Option<Callback>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const SpringRun {
    // SAFETY: the caller's.
    let state = unsafe { zgx_script::native::lent::<f64>(state) };
    // SAFETY: the caller's.
    let done = done.map(|f| Box::new(move || unsafe { f(data, user) }) as Box<dyn FnOnce()>);
    // SAFETY: the caller's.
    Rc::into_raw(spring_to(
        (*state).clone(),
        target,
        unsafe { &*params },
        done,
    ))
}

/// Stops a spring run where it is (calling no `done`) and lets go of its
/// handle: its speed, for the next run to carry.
///
/// # Safety
/// `run` came from `zgx_spring_to`, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_spring_stop(run: *const SpringRun) -> f64 {
    // SAFETY: the caller's.
    let run = unsafe { Rc::from_raw(run) };
    run.stop()
}

// anime: `zgx_animate` and its animations (`areas::anim::anime`).

use zgx_script::native::areas::anim::anime::{
    ClipFn, Got, RawValue, ScopeFn, animatable_get, animatable_raw, animatable_release,
    animatable_stop, animatable_to_raw, animate_raw, animate_states_raw, animation_do,
    animation_release, animation_then, clean_animation, engine_do, label_at, scope_add_raw,
    scope_raw, scope_release, scope_revert_raw, set_raw, set_states_raw, spring_perceived,
    table_free, table_new, table_put, timeline_add_raw, timeline_add_states_raw, timeline_call_raw,
    timeline_label_raw, timeline_raw, timeline_remove_raw, timeline_sync_raw, timer_raw,
};

/// An empty table of animation parameters, for `zgx_anime_put` to fill and
/// `zgx_animate` (or a table it's put in) to take.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_anime_table_new() -> *mut c_void {
    table_new()
}

/// Lets go of a table nothing took.
///
/// # Safety
/// `table` came from `zgx_anime_table_new`, never taken.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_table_free(table: *mut c_void) {
    // SAFETY: the caller's.
    unsafe { table_free(table) }
}

/// Sets `table`'s `key` (`key_len` bytes) to `value`; a null `key` adds
/// `value` to its list. A table `value` holds is taken.
///
/// # Safety
/// `table` came from `zgx_anime_table_new`, not taken; `key` and `value` (its
/// text) are live for the call; a function `value` holds may be called with
/// its `data` and `user` as long as the animation it ends in lives.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_put(
    table: *mut c_void,
    key: *const u8,
    key_len: usize,
    value: *const RawValue,
) {
    // SAFETY: the caller's.
    unsafe { table_put(table, key, key_len, &*value) }
}

/// Makes the showing interface's animation engine now if it has none, so
/// what is built after names elements animations find at once (a list
/// whose rows play an exit, built before its first animation). Whether one
/// is there: none before an interface shows.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_anime_ready() -> bool {
    zgx_script::native::areas::anim::anime::engine_ready()
}

/// Animates what `targets` (`len` bytes: `#id`, `.class`, comma-separated)
/// names by `params` (taken), as `anime.animate` does: the animation's
/// handle, the caller's until `zgx_animation_release` (it plays on without
/// it). Null, and `why` told, where nothing shows yet or a parameter isn't
/// one.
///
/// # Safety
/// `targets` is `len` bytes, live for the call; `params` came from
/// `zgx_anime_table_new`; `why` may be called with `data` and `user` during
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animate(
    targets: *const u8,
    len: usize,
    params: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let targets = unsafe { crate::text(targets, len) }.unwrap_or("");
    // SAFETY: the caller's.
    match unsafe { animate_raw(targets, params) } {
        Ok(animation) => animation,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &format!("ui.animate: {e}")) };
            std::ptr::null()
        }
    }
}

/// Sets what `targets` names to `props` (taken) now, taking each property
/// from any animation holding it (`anime.utils.set`). False, and `why`
/// told, where it can't.
///
/// # Safety
/// As `zgx_animate`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_set(
    targets: *const u8,
    len: usize,
    props: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let targets = unsafe { crate::text(targets, len) }.unwrap_or("");
    // SAFETY: the caller's.
    match unsafe { set_raw(targets, props) } {
        Ok(()) => true,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &format!("ui.set_now: {e}")) };
            false
        }
    }
}

/// A number state anime animates (`zgx_animate_states`): its name, the
/// property it is where the states are one target's.
#[repr(C)]
pub struct RawAnimeState {
    pub name: RawStr,
    pub state: *const c_void,
}

/// `states` (`count`), owned: each named, its state held.
///
/// # Safety
/// `states` is `count` of them, each a live number state, live for the call.
unsafe fn states_of(
    states: *const RawAnimeState,
    count: usize,
) -> Vec<(Rc<str>, zgx::reactive::Signal<f64>)> {
    if states.is_null() {
        return Vec::new();
    }
    // SAFETY: the caller's.
    let states = unsafe { std::slice::from_raw_parts(states, count) };
    states
        .iter()
        .map(|s| {
            // SAFETY: the caller's: a name lent for the call, a live number state.
            let name = unsafe { crate::text(s.name.at, s.name.len) }.unwrap_or("");
            // SAFETY: as above.
            let state = unsafe { zgx_script::native::lent::<f64>(s.state) };
            (Rc::from(name), (*state).clone())
        })
        .collect()
}

/// Animates number states by `params` (taken), as `anime.animate` does a
/// Luau state or table: each state a target of its own, its number
/// animated whatever the property is named (`fields` false), or one target
/// whose properties are the states, each by its name (`fields` true). The
/// animation's handle, as `zgx_animate`'s; null, and `why` told, where
/// nothing shows yet, there are no states or a parameter isn't one.
///
/// # Safety
/// `states` is `count` of them, each a live number state, live for the
/// call; `params` came from `zgx_anime_table_new`; `why` may be called with
/// `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animate_states(
    states: *const RawAnimeState,
    count: usize,
    fields: bool,
    params: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let states = unsafe { states_of(states, count) };
    // SAFETY: the caller's.
    match unsafe { animate_states_raw(states, fields, params) } {
        Ok(animation) => animation,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &format!("ui.animate: {e}")) };
            std::ptr::null()
        }
    }
}

/// Sets number states to `props` (taken) now, as `zgx_anime_set` does
/// elements, the states as `zgx_animate_states`'s.
///
/// # Safety
/// As `zgx_animate_states`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_set_states(
    states: *const RawAnimeState,
    count: usize,
    fields: bool,
    props: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let states = unsafe { states_of(states, count) };
    // SAFETY: the caller's.
    match unsafe { set_states_raw(states, fields, props) } {
        Ok(()) => true,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &format!("ui.set_now: {e}")) };
            false
        }
    }
}

/// Does `op` (`ZGX_ANIME_*`) to `animation` with `arg`, or reads what `op`
/// names: what it read (a boolean 0 or 1), 0 for what it did.
///
/// # Safety
/// `animation` is live: `zgx_animate`'s, or lent to a callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animation_do(animation: *const c_void, op: u32, arg: f64) -> f64 {
    // SAFETY: the caller's.
    unsafe { animation_do(animation, op, arg) }
}

/// Calls `f` with `animation` once it completes, at once if it has.
///
/// # Safety
/// As `zgx_animation_do`'s; `f` may be called with `data` and `user` until
/// it is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animation_then(
    animation: *const c_void,
    f: ClipFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { animation_then(animation, f, data, user) }
}

/// Lets go of `animation`'s handle: it plays on while the interface shows.
///
/// # Safety
/// `animation` came from `zgx_animate`, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animation_release(animation: *const c_void) {
    // SAFETY: the caller's.
    unsafe { animation_release(animation) }
}

/// An animatable (`anime.createAnimatable`) of what `targets` names: each
/// property `params` (taken) names (a table of its own parameters, or a
/// number, its duration) animated to a value by `zgx_animatable_to`;
/// `duration`, `ease`, `modifier` and `composition` are every property's.
/// Its handle, the caller's until `zgx_animatable_release`; null, and
/// `why` told, for a parameter that isn't one.
///
/// # Safety
/// As `zgx_animate`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_animatable(
    targets: *const u8,
    len: usize,
    params: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    let targets = unsafe { crate::text(targets, len) }.unwrap_or("");
    // SAFETY: the caller's.
    let result = unsafe { animatable_raw(targets, params) };
    // SAFETY: the caller's.
    unsafe { made(result, "ui.create_animatable", why, data, user) }
}

/// Animates `animatable`'s property `name` (`len` bytes) to `value`, in
/// `duration` ms and by `ease` (`ease_len` bytes) where given (NaN, null:
/// its own). False, and `why` told, for a property it doesn't animate.
///
/// # Safety
/// `animatable` is live; `name`, `value` and `ease` (null or `ease_len`
/// bytes) are live for the call; `why` may be called with `data` and
/// `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animatable_to(
    animatable: *const c_void,
    name: *const u8,
    len: usize,
    value: *const RawValue,
    duration: f64,
    ease: *const u8,
    ease_len: usize,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let (name, ease) = unsafe {
        (
            crate::text(name, len).unwrap_or(""),
            (!ease.is_null()).then(|| crate::text(ease, ease_len).unwrap_or("")),
        )
    };
    let duration = (!duration.is_nan()).then_some(duration);
    // SAFETY: the caller's.
    let result = unsafe { animatable_to_raw(animatable, name, &*value, duration, ease) };
    // SAFETY: the caller's.
    unsafe { done(result, "ui.animatable_to", why, data, user) }
}

/// `animatable`'s property `name` now, as `zgx_anime_get` reads it.
///
/// # Safety
/// `animatable` is live; otherwise as `zgx_anime_get`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animatable_get(
    animatable: *const c_void,
    name: *const u8,
    len: usize,
    num: *mut f64,
    text: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> u32 {
    // SAFETY: the caller's.
    let name = unsafe { crate::text(name, len) }.unwrap_or("");
    // SAFETY: the caller's.
    unsafe { got(animatable_get(animatable, name), num, text, data, user) }
}

/// Stops what `animatable` plays where it is, or (`revert`) as it was
/// before.
///
/// # Safety
/// `animatable` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animatable_stop(animatable: *const c_void, revert: bool) {
    // SAFETY: the caller's.
    unsafe { animatable_stop(animatable, revert) }
}

/// Lets go of `animatable`'s handle: what it plays plays on.
///
/// # Safety
/// `animatable` came from `zgx_anime_animatable`, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animatable_release(animatable: *const c_void) {
    // SAFETY: the caller's.
    unsafe { animatable_release(animatable) }
}

/// A scope (`anime.createScope`): the animations made in `zgx_scope_add`
/// take `defaults` (taken; null for none) and revert together. Its handle,
/// the caller's until `zgx_scope_release`.
///
/// # Safety
/// `defaults` is null or from `zgx_anime_table_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_scope(defaults: *mut c_void) -> *const c_void {
    // SAFETY: the caller's.
    unsafe { scope_raw(defaults) }
}

/// Calls `f` with `scope`, the animations it makes the scope's. False
/// where nothing shows yet.
///
/// # Safety
/// `scope` is live; `f` may be called with `data` and `user` during the
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scope_add(
    scope: *const c_void,
    f: ScopeFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    unsafe { scope_add_raw(scope, f, data, user) }.is_ok()
}

/// Reverts every animation `scope` holds.
///
/// # Safety
/// `scope` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scope_revert(scope: *const c_void) {
    // SAFETY: the caller's.
    unsafe { scope_revert_raw(scope) }
}

/// Lets go of `scope`'s handle: its animations play on.
///
/// # Safety
/// `scope` came from `zgx_anime_scope`, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scope_release(scope: *const c_void) {
    // SAFETY: the caller's.
    unsafe { scope_release(scope) }
}

/// Writes to `out` the mass, stiffness, damping and velocity of anime's
/// `spring({ bounce, duration })` (`duration` ms): a `spring(…)` ease's.
///
/// # Safety
/// `out` is 4 writable doubles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_spring(bounce: f64, duration: f64, out: *mut f64) {
    // SAFETY: the caller's.
    unsafe { std::ptr::copy_nonoverlapping(spring_perceived(bounce, duration).as_ptr(), out, 4) };
}

/// What fails, told `why` (with `data` and `user`) under `what`: false.
///
/// # Safety
/// `why` may be called with `data` and `user` during the call.
unsafe fn done(
    result: Result<(), String>,
    what: &str,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    match result {
        Ok(()) => true,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &format!("{what}: {e}")) };
            false
        }
    }
}
/// A handle made, or null and `why` told.
///
/// # Safety
/// As [`done`]'s.
unsafe fn made(
    result: Result<*const c_void, String>,
    what: &str,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    match result {
        Ok(handle) => handle,
        Err(e) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(why, data, user, &format!("{what}: {e}")) };
            std::ptr::null()
        }
    }
}

/// A timeline (`anime.createTimeline`), its parameters `params` (taken; null
/// for none, `defaults` a table its children take): its handle, as
/// `zgx_animate`'s. It plays what `zgx_timeline_add` and the rest add.
///
/// # Safety
/// `params` is null or from `zgx_anime_table_new`; `why` may be called with
/// `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_timeline(
    params: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    unsafe { made(timeline_raw(params), "ui.timeline", why, data, user) }
}

/// A timer (`anime.createTimer`): an animation of nothing, its callbacks
/// and time, endless unless `params` (taken, or null) give a duration.
///
/// # Safety
/// As `zgx_anime_timeline`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_timer(
    params: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    // SAFETY: the caller's.
    unsafe { made(timer_raw(params), "ui.timer", why, data, user) }
}

/// Adds to `timeline` at `at` (null: after what it has): what `targets`
/// names animated by `params` (taken), or with null `targets` a timer of
/// `params`; with `set`, `params` set at once there. False, and `why`
/// told, for no timeline.
///
/// # Safety
/// `timeline` is live; `targets` null or `len` bytes; `params` as
/// `zgx_anime_timeline`'s; `at` null or live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timeline_add(
    timeline: *const c_void,
    targets: *const u8,
    len: usize,
    params: *mut c_void,
    at: *const RawValue,
    set: bool,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let targets = (!targets.is_null()).then(|| unsafe { crate::text(targets, len) }.unwrap_or(""));
    // SAFETY: the caller's.
    let result = unsafe { timeline_add_raw(timeline, targets, params, at, set) };
    // SAFETY: the caller's.
    unsafe { done(result, "ui.timeline_add", why, data, user) }
}

/// `zgx_timeline_add` of number states, as `zgx_animate_states` takes them.
///
/// # Safety
/// As `zgx_timeline_add`'s; `states` as `zgx_animate_states`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timeline_add_states(
    timeline: *const c_void,
    states: *const RawAnimeState,
    count: usize,
    fields: bool,
    params: *mut c_void,
    at: *const RawValue,
    set: bool,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let states = unsafe { states_of(states, count) };
    // SAFETY: the caller's.
    let result = unsafe { timeline_add_states_raw(timeline, states, fields, params, at, set) };
    // SAFETY: the caller's.
    unsafe { done(result, "ui.timeline_add", why, data, user) }
}

/// Calls `f` with `timeline` as it passes `at` (its `call`).
///
/// # Safety
/// As `zgx_timeline_add`'s; `f` may be called with `data` and `user` while
/// the timeline lives.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timeline_call(
    timeline: *const c_void,
    f: ClipFn,
    data: *mut c_void,
    user: *mut c_void,
    at: *const RawValue,
) -> bool {
    // SAFETY: the caller's.
    unsafe { timeline_call_raw(timeline, f, data, user, at) }.is_ok()
}

/// Names `at` in `timeline` `name` (`len` bytes), a position later adds
/// take (`"name"`, `"name+=100"`).
///
/// # Safety
/// As `zgx_timeline_add`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timeline_label(
    timeline: *const c_void,
    name: *const u8,
    len: usize,
    at: *const RawValue,
) -> bool {
    // SAFETY: the caller's.
    let name = unsafe { crate::text(name, len) }.unwrap_or("");
    // SAFETY: the caller's.
    unsafe { timeline_label_raw(timeline, name, at) }.is_ok()
}

/// Plays `animation` (another animation, timer or timeline) in `timeline`
/// at `at` (its `sync`).
///
/// # Safety
/// As `zgx_timeline_add`'s; `animation` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timeline_sync(
    timeline: *const c_void,
    animation: *const c_void,
    at: *const RawValue,
) -> bool {
    // SAFETY: the caller's.
    unsafe { timeline_sync_raw(timeline, animation, at) }.is_ok()
}

/// Drops what `targets` names from `timeline` (its `remove`).
///
/// # Safety
/// `timeline` is live; `targets` `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timeline_remove(
    timeline: *const c_void,
    targets: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let targets = unsafe { crate::text(targets, len) }.unwrap_or("");
    // SAFETY: the caller's.
    unsafe { timeline_remove_raw(timeline, targets) }.is_ok()
}

/// Where `animation`'s label `name` is, in the engine's time unit: NaN for
/// none.
///
/// # Safety
/// `animation` is live; `name` `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_animation_label(
    animation: *const c_void,
    name: *const u8,
    len: usize,
) -> f64 {
    // SAFETY: the caller's.
    let name = unsafe { crate::text(name, len) }.unwrap_or("");
    // SAFETY: the caller's.
    unsafe { label_at(animation, name) }.unwrap_or(f64::NAN)
}

/// Does `op` (`ZGX_ANIME_ENGINE_*`) to the shown interface's anime engine
/// (`anime.engine`), or reads what `op` names: NaN where nothing shows.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_anime_engine(op: u32, arg: f64) -> f64 {
    engine_do(op, arg).unwrap_or(f64::NAN)
}

/// `property` (`prop_len` bytes) of the first element `targets` names, as
/// anime reads it (`utils.get`): `ZGX_ANIME_NUM` with `num` set (angles in
/// degrees), `ZGX_ANIME_TEXT` with `text` told it (a colour, a value with
/// a unit), or `ZGX_ANIME_NIL` for none.
///
/// # Safety
/// `targets` and `property` are live for the call; `num` is writable;
/// `text` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_get(
    targets: *const u8,
    len: usize,
    property: *const u8,
    prop_len: usize,
    num: *mut f64,
    text: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> u32 {
    use zgx_script::native::areas::anim::anime::get;
    // SAFETY: the caller's.
    let (targets, property) = unsafe {
        (
            crate::text(targets, len).unwrap_or(""),
            crate::text(property, prop_len).unwrap_or(""),
        )
    };
    // SAFETY: the caller's.
    unsafe { got(get(targets, property), num, text, data, user) }
}
/// What `read` read: a number written to `num`, a text told `text`.
///
/// # Safety
/// As `zgx_anime_get`'s.
unsafe fn got(
    read: Result<Option<Got>, String>,
    num: *mut f64,
    text: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> u32 {
    use zgx_script::native::areas::anim::anime::value;
    match read {
        Ok(Some(Got::Num(n))) => {
            // SAFETY: the caller's.
            unsafe { *num = n };
            value::NUM
        }
        Ok(Some(Got::Text(s))) => {
            // SAFETY: the caller's.
            unsafe { crate::media::told(text, data, user, &s) };
            value::TEXT
        }
        _ => value::NIL,
    }
}

/// Stops every animation of what `targets` names (`utils.remove`).
///
/// # Safety
/// `targets` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_remove(targets: *const u8, len: usize) -> bool {
    use zgx_script::native::areas::anim::anime::remove;
    // SAFETY: the caller's.
    remove(unsafe { crate::text(targets, len) }.unwrap_or("")).is_ok()
}

/// Gives back what animations set on what `targets` names, or (null
/// `targets`) on `animation`'s targets, only the `count` properties
/// `props` names if any (`utils.cleanInlineStyles`).
///
/// # Safety
/// `targets` null or `len` bytes; `animation` live if `targets` is null;
/// `props` `count` texts and their `lens`, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_clean(
    targets: *const u8,
    len: usize,
    animation: *const c_void,
    props: *const *const u8,
    lens: *const usize,
    count: usize,
) -> bool {
    use zgx_script::native::areas::anim::anime::clean_targets;
    let props: Vec<&str> = (0..count)
        // SAFETY: the caller's.
        .filter_map(|i| unsafe { crate::text(*props.add(i), *lens.add(i)) })
        .collect();
    // SAFETY: the caller's.
    let result = match targets.is_null() {
        false => clean_targets(unsafe { crate::text(targets, len) }.unwrap_or(""), &props),
        // SAFETY: the caller's.
        true => unsafe { clean_animation(animation, &props) },
    };
    result.is_ok()
}

// Draggables and motion paths (`anime.createDraggable`, `svg`).

/// Makes the first element `target` (`len` bytes: `#id`, `.class`) names
/// draggable by `params` (taken, or null), as `anime.createDraggable` does:
/// its handle, the caller's until `zgx_draggable_release` (it drags on
/// without it). Null, and `why` told, where nothing shows yet or a
/// parameter isn't one.
///
/// # Safety
/// `target` is `len` bytes, live for the call; `params` null or from
/// `zgx_anime_table_new`; `why` may be called with `data` and `user` during
/// the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_anime_draggable(
    target: *const u8,
    len: usize,
    params: *mut c_void,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    use zgx_script::native::areas::anim::anime::draggable_raw;
    // SAFETY: the caller's.
    let target = unsafe { crate::text(target, len) }.unwrap_or("");
    // SAFETY: the caller's.
    unsafe {
        made(
            draggable_raw(target, params),
            "ui.draggable",
            why,
            data,
            user,
        )
    }
}

/// Does `op` (`ZGX_DRAG_*`) to `draggable` with `arg`, or reads what `op`
/// names: what it read (a boolean 0 or 1), 0 for what it did.
///
/// # Safety
/// `draggable` is live: `zgx_anime_draggable`'s, or lent to a callback.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_draggable_do(draggable: *const c_void, op: u32, arg: f64) -> f64 {
    use zgx_script::native::areas::anim::anime::draggable_do;
    // SAFETY: the caller's.
    unsafe { draggable_do(draggable, op, arg) }
}

/// Lets go of `draggable`'s handle: it drags on while the interface shows.
///
/// # Safety
/// `draggable` came from `zgx_anime_draggable`, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_draggable_release(draggable: *const c_void) {
    use zgx_script::native::areas::anim::anime::draggable_release;
    // SAFETY: the caller's.
    unsafe { draggable_release(draggable) }
}

/// A motion path of SVG path data `d` (`len` bytes), as
/// `svg.createMotionPath` makes: its handle, for `ZGX_ANIME_PATH` values,
/// the caller's until `zgx_motion_path_release`. Null, and `why` told, for
/// data that isn't a path.
///
/// # Safety
/// `d` is `len` bytes, live for the call; `why` may be called with `data`
/// and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_motion_path_new(
    d: *const u8,
    len: usize,
    why: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *const c_void {
    use zgx_script::native::areas::anim::anime::motion_path;
    // SAFETY: the caller's.
    let d = unsafe { crate::text(d, len) }.unwrap_or("");
    // SAFETY: the caller's.
    unsafe { made(motion_path(d), "ui.motion_path", why, data, user) }
}

/// A motion path's length (`svg.getTotalLength`).
///
/// # Safety
/// `path` is live, from `zgx_motion_path_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_motion_path_length(path: *const c_void) -> f64 {
    use zgx_script::native::areas::anim::anime::motion_path_length;
    // SAFETY: the caller's.
    unsafe { motion_path_length(path) }
}

/// Lets go of a motion path's handle: animations along it keep theirs.
///
/// # Safety
/// `path` came from `zgx_motion_path_new`, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_motion_path_release(path: *const c_void) {
    use zgx_script::native::areas::anim::anime::motion_path_release;
    // SAFETY: the caller's.
    unsafe { motion_path_release(path) }
}
