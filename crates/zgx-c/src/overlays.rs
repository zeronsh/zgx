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

/// Makes the `overlays` area's kinds and properties work: called before an app
/// first builds one (the Odin bindings' overlays.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_overlays() {
    zgx_script::native::areas::overlays::enable();
}
