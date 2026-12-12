//! The C functions of zgx's `overlays` area (`zgx_script::native::areas::overlays`):
//! declared in `include/zgx_overlays.h`, called from `bindings/odin/zgx/overlays.odin`.
//!
//! Toasts (`ui.toast`, `ui.dismiss_toast`): shown over the interface,
//! from anywhere.
use crate::{Callback, Runtime, platform::RawStr, text};
use std::ffi::c_void;
use zgx_script::native::areas::overlays::{ToastSpec, dismiss_toast, toast};

/// A toast: its title, body and action's label (each empty for none),
/// kind (0 info, 1 success, 2 warning, 3 error), how long it stays in
/// milliseconds (below 0: its kind's default; an error's stays until
/// dismissed), and what its action runs (with `data` and `user`).
#[repr(C)]
pub struct RawToast {
    pub title: RawStr,
    pub body: RawStr,
    pub kind: u32,
    pub duration_ms: f64,
    pub action_label: RawStr,
    pub action: Option<Callback>,
    pub data: *mut c_void,
    pub user: *mut c_void,
}

/// Text, or "" where not UTF-8.
///
/// # Safety
/// `s` is as long as it says, live for the call.
unsafe fn str_or_empty<'a>(s: RawStr) -> &'a str {
    match s.len {
        0 => "",
        // SAFETY: the caller's.
        len => unsafe { text(s.at, len) }.unwrap_or(""),
    }
}

/// Shows a toast over the interface shown; its id, for
/// [`zgx_dismiss_toast`].
///
/// # Safety
/// `runtime` is live; `t`'s texts are as long as they say, live for the
/// call; its action may be called with its words while the toast shows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_toast(runtime: *const Runtime, t: *const RawToast) -> u64 {
    // SAFETY: the caller's.
    let (runtime, t) = unsafe { (&*runtime, &*t) };
    // SAFETY: the caller's, as each below.
    let spec = unsafe {
        ToastSpec {
            title: str_or_empty(t.title),
            body: str_or_empty(t.body),
            kind: t.kind,
            duration_ms: t.duration_ms,
            action_label: str_or_empty(t.action_label),
            action: t.action.map(|f| (f, t.data, t.user)),
        }
    };
    // SAFETY: the caller's.
    unsafe { toast(runtime, spec) }
}

/// Takes the toast `id` away, if it still shows.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_dismiss_toast(runtime: *const Runtime, id: u64) {
    // SAFETY: the caller's.
    dismiss_toast(unsafe { &*runtime }, id);
}

/// Takes every toast away.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clear_toasts(runtime: *const Runtime) {
    // SAFETY: the caller's.
    zgx_components::Toaster::of(unsafe { &*runtime }).clear();
}

/// A toast showing, lent to the caller for the call: its id and title.
pub type ToastFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    id: u64,
    title: *const u8,
    len: usize,
);

/// Each toast showing, oldest first, to `f` (with `data` and `user`): its
/// id and title. How many there are. Read in an effect, it follows them.
///
/// # Safety
/// `runtime` is live; `f` may be called with `data` and `user` during the
/// call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_toasts_showing(
    runtime: *const Runtime,
    f: ToastFn,
    data: *mut c_void,
    user: *mut c_void,
) -> usize {
    // SAFETY: the caller's.
    let showing = zgx_components::Toaster::of(unsafe { &*runtime }).showing();
    for (id, title) in &showing {
        // SAFETY: the caller's.
        unsafe { f(data, user, *id, title.as_ptr(), title.len()) };
    }
    showing.len()
}

/// Makes the `overlays` area's kinds and properties work: called before an app
/// first builds one (the Odin bindings' overlays.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_overlays() {
    zgx_script::native::areas::overlays::enable();
}

/// From now on an element's id is what a menu's `open_over` finds its item
/// by: called before the first tree holding an `open_over` builds (the Odin
/// bindings' `open_over` does). Until then named elements pay nothing for it.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_ids_on() {
    zgx_script::native::ids_on();
}

/// How tooltips wait (zgx's `TooltipTiming`), in ms: the rest on a view
/// before one shows; how soon after another the next is a reshow, and how
/// long that waits; whether the soon counts from when the last opened.
#[repr(C)]
pub struct RawTooltipTiming {
    pub delay_ms: f64,
    pub reshow_within_ms: f64,
    pub reshow_delay_ms: f64,
    pub reshow_from_open: bool,
}

/// Tooltips wait as `timing` says on this thread from now on (null: the
/// system's again). A tooltip's own delay still waits its own.
///
/// # Safety
/// `timing` is null or live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_set_tooltip_timing(timing: *const RawTooltipTiming) {
    use std::time::Duration;
    let ms = |n: f64| Duration::from_secs_f64(if n.is_finite() { n.max(0.) / 1000. } else { 0. });
    // SAFETY: the caller's.
    let timing = match unsafe { timing.as_ref() } {
        Some(t) => zgx::compose::TooltipTiming {
            delay: ms(t.delay_ms),
            reshow_within: ms(t.reshow_within_ms),
            reshow_delay: ms(t.reshow_delay_ms),
            reshow_from_open: t.reshow_from_open,
        },
        None => zgx::compose::TooltipTiming::default(),
    };
    zgx::compose::set_tooltip_timing(timing);
}
