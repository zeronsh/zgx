//! The C functions of zgx's `anim` area (`zgx_script::native::areas::anim`):
//! declared in `include/zgx_anim.h`, called from `bindings/odin/zgx/anim.odin`.
use crate::platform::TextFn;
use std::{ffi::c_void, rc::Rc};
use zgx_script::native::{
    Callback,
    areas::anim::{RawAnim, RawSpringTo, SpringRun, spec, spring_to},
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
    ClipFn, RawValue, animate_raw, animation_do, animation_release, animation_then, set_raw,
    table_free, table_new, table_put,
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
