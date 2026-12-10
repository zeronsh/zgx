//! What went wrong that an app goes on through (`zgx::issues`): a window's
//! host shows it in its banner, and every listener hears it once, as it
//! arises.
use std::ffi::c_void;
use zgx::{
    issues::{self, IssueKind, IssueListener},
    reactive::Runtime,
};

/// An issue's listener: its kind (0 an error, 1 degraded) and its message,
/// lent for the call.
pub type IssueFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    kind: u32,
    at: *const u8,
    len: usize,
);

fn kind_of(kind: u32) -> IssueKind {
    if kind == 1 {
        IssueKind::Degraded
    } else {
        IssueKind::Error
    }
}

/// Tells every listener in `runtime` of `len` bytes of message, of `kind`
/// (0 an error, which a window shows in its banner; 1 degraded: the app
/// went on with less than asked, shown in debug builds only).
///
/// # Safety
/// `runtime` is live; `at` is `len` bytes of UTF-8, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_issue_report(
    runtime: *const Runtime,
    kind: u32,
    at: *const u8,
    len: usize,
) {
    let message = if len == 0 {
        String::new()
    } else {
        // SAFETY: the caller's.
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(at, len) }).into_owned()
    };
    // SAFETY: the caller's.
    issues::report_kind(unsafe { &*runtime }, kind_of(kind), &message);
}

/// Calls `f` with each issue reported in `runtime` from now, until the
/// listener it gives is let go (`zgx_issue_listener_release`).
///
/// # Safety
/// `runtime` is live; `f` may be called with `data` and `user` until the
/// listener is let go.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_issue_listen(
    runtime: *const Runtime,
    f: IssueFn,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut c_void {
    let (data, user) = (data as usize, user as usize);
    // SAFETY: the caller's.
    let listener = issues::on_issue_kind(unsafe { &*runtime }, move |kind, message| {
        let kind = match kind {
            IssueKind::Degraded => 1,
            _ => 0,
        };
        // SAFETY: the caller's: live until the listener is let go.
        unsafe {
            f(
                data as *mut c_void,
                user as *mut c_void,
                kind,
                message.as_ptr(),
                message.len(),
            )
        };
    });
    Box::into_raw(Box::new(listener)).cast()
}

/// Lets go of a listener `zgx_issue_listen` gave: it hears no more.
///
/// # Safety
/// `listener` is one it gave, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_issue_listener_release(listener: *mut c_void) {
    if !listener.is_null() {
        // SAFETY: the caller's.
        drop(unsafe { Box::from_raw(listener.cast::<IssueListener>()) });
    }
}
