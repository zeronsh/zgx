//! The C functions of zgx's `platform` area (`zgx_script::native::areas::platform`):
//! declared in `include/zgx_platform.h`, called from `bindings/odin/zgx/platform.odin`.
//!
//! The system's services as the interface shown has them (a window's, or
//! a headless interface's stand-in): the clipboard (`ui.clipboard`), links
//! (`open_url`), notifications (`ui.notify`) and the icon's badge
//! (`ui.badge`). Without one (nothing shown yet) each does nothing and
//! says so.
use crate::text;
use std::ffi::c_void;
use zgx::platform::{Notification, NotifyError};
use zgx_script::native::areas::reactive::{platform, spawn};

/// Text lent to the caller for the call: `len` bytes at `at`.
pub type TextFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, at: *const u8, len: usize);

/// The clipboard's text, lent to `f` (with `data` and `user`) for the
/// call. False, and `f` not called, when it holds none.
///
/// # Safety
/// `f` may be called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_read(
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(text) = platform().and_then(|p| p.0.clipboard_text()) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) };
    true
}

/// Puts `len` bytes of text on the clipboard; whether it took them.
///
/// # Safety
/// `at` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_write(at: *const u8, len: usize) -> bool {
    // SAFETY: the caller's.
    let Some(text) = (unsafe { text(at, len) }) else {
        return false;
    };
    platform().is_some_and(|p| p.0.set_clipboard_text(text.to_owned()))
}

/// Opens a link (`len` bytes) in the system's browser, or what opens it;
/// whether the system took it.
///
/// # Safety
/// `at` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_open_url(at: *const u8, len: usize) -> bool {
    // SAFETY: the caller's.
    let Some(url) = (unsafe { text(at, len) }) else {
        return false;
    };
    platform().is_some_and(|p| p.0.open_url(url))
}

/// Puts a badge (`len` bytes: a count) on the app's icon; none (`len` 0)
/// takes it off. Whether the system shows one.
///
/// # Safety
/// `at` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_badge(at: *const u8, len: usize) -> bool {
    // SAFETY: the caller's.
    let badge = (len > 0).then(|| unsafe { text(at, len) }).flatten();
    platform().is_some_and(|p| p.0.set_badge(badge))
}

/// How a notification went: 0 shown; 1 unsupported (this host or system
/// shows none), 2 denied (the person said no), 3 failed; why lent for the
/// call.
pub type NotifiedFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    outcome: u32,
    why: *const u8,
    why_len: usize,
);

/// Shows a system notification (`ui.notify`): its title, the text under
/// it and its tag (one with the same tag replaces it; none, `tag_len` 0).
/// `done` (if any) hears how it went once the system has it.
///
/// # Safety
/// Each text is its length in bytes, live for the call; `done` may be
/// called with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn zgx_notify(
    title: *const u8,
    title_len: usize,
    body: *const u8,
    body_len: usize,
    tag: *const u8,
    tag_len: usize,
    done: Option<NotifiedFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    let tell = move |outcome: u32, why: &str| {
        if let Some(done) = done {
            // SAFETY: the caller's.
            unsafe { done(data, user, outcome, why.as_ptr(), why.len()) }
        }
    };
    // SAFETY: the caller's.
    let (title, body) = unsafe { (text(title, title_len), text(body, body_len)) };
    let (Some(title), Some(body)) = (title, body) else {
        return tell(3, "a notification's text is UTF-8");
    };
    let mut notification = Notification::new(title.to_owned(), body.to_owned());
    // SAFETY: the caller's.
    if let Some(tag) = (tag_len > 0)
        .then(|| unsafe { text(tag, tag_len) })
        .flatten()
    {
        notification = notification.tag(tag.to_owned());
    }
    let Some(platform) = platform() else {
        return tell(1, "no system here (headless)");
    };
    let shown = platform.0.notify(notification);
    spawn(async move {
        match shown.await {
            Ok(()) => tell(0, ""),
            Err(NotifyError::Unsupported(why)) => tell(1, &why),
            Err(NotifyError::Denied(why)) => tell(2, &why),
            Err(NotifyError::Failed(why)) => tell(3, &why),
        }
    });
}
