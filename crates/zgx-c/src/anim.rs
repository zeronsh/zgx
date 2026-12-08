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
/// `done` as it rests. Where nothing draws frames (a headless interface)
/// it lands at once. The run's handle, the caller's until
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
