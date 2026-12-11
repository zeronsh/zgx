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
    // Its click heard, if clicks are (a listener the interface's tasks
    // dropped as it went started again).
    listen();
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

thread_local! {
    /// What hears notification clicks (`zgx_notification_clicks`).
    static CLICKS: std::cell::Cell<Option<(TextFn, *mut c_void, *mut c_void)>> =
        const { std::cell::Cell::new(None) };
    /// Whether a task waits on the platform's clicks.
    static LISTENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `f` hears the tag of each notification the person clicks (lent for the
/// call: the tag it was shown with), the app brought forward first, with
/// `data` and `user`; null hears none. Clicks are heard while the
/// interface shown when it was set, or a notification since was shown,
/// lives (Luau's `ui.notify`'s `on_click`).
///
/// # Safety
/// `f` may be called with `data` and `user` until another is set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_notification_clicks(
    f: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    CLICKS.set(f.map(|f| (f, data, user)));
    listen();
}

/// A task waiting on the platform's clicks, unless one does or none is
/// heard: it runs on the interface's tasks, going with them.
fn listen() {
    if LISTENING.get() || CLICKS.get().is_none() {
        return;
    }
    let Some(platform) = platform() else {
        return;
    };
    struct Listening;
    impl Drop for Listening {
        fn drop(&mut self) {
            LISTENING.set(false);
        }
    }
    LISTENING.set(true);
    let listening = Listening;
    spawn(async move {
        let _listening = listening;
        while let Some(tag) = platform.0.next_notification_click().await {
            if let Some((f, data, user)) = CLICKS.get() {
                // SAFETY: the caller's (`zgx_notification_clicks`).
                unsafe { f(data, user, tag.as_ptr(), tag.len()) };
            }
        }
    });
}

pub use zgx_script::native::RawStr;

/// A file dialog's filter: its name, and its extensions (without the dot)
/// split by commas.
#[repr(C)]
pub struct RawFilter {
    pub name: RawStr,
    pub extensions: RawStr,
}

/// What a file dialog shows (`zgx::platform::FilePicker`): its title,
/// where it opens and the name a save suggests (each empty for none), its
/// filters, and whether an open picks several.
#[repr(C)]
pub struct RawPicker {
    pub title: RawStr,
    pub directory: RawStr,
    pub file_name: RawStr,
    pub filters: *const RawFilter,
    pub filters_len: usize,
    pub multiple: bool,
}

/// What a dialog picked: `count` paths (none if the person cancelled), or
/// why it couldn't ask (`error`, else empty); all lent for the call.
pub type PathsFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    paths: *const RawStr,
    count: usize,
    error: *const u8,
    error_len: usize,
);

/// Text, or none where empty or not UTF-8.
///
/// # Safety
/// `s` is as long as it says.
unsafe fn given(s: RawStr) -> Option<String> {
    // SAFETY: the caller's.
    (s.len > 0)
        .then(|| unsafe { text(s.at, s.len) })
        .flatten()
        .map(str::to_owned)
}

/// The picker `raw` describes.
///
/// # Safety
/// As [`zgx_open_files`]'.
unsafe fn picker(raw: &RawPicker) -> zgx::platform::FilePicker {
    let filters = match raw.filters_len {
        0 => &[][..],
        // SAFETY: the caller's.
        n => unsafe { std::slice::from_raw_parts(raw.filters, n) },
    };
    zgx::platform::FilePicker {
        // SAFETY: the caller's, as each below.
        title: unsafe { given(raw.title) }.unwrap_or_default(),
        directory: unsafe { given(raw.directory) }.map(Into::into),
        file_name: unsafe { given(raw.file_name) },
        filters: filters
            .iter()
            .map(|f| {
                let name = unsafe { given(f.name) }.unwrap_or_default();
                let extensions = unsafe { given(f.extensions) }.unwrap_or_default();
                let extensions = extensions
                    .split(',')
                    .map(|e| e.trim().trim_start_matches('.').to_owned())
                    .filter(|e| !e.is_empty())
                    .collect();
                (name, extensions)
            })
            .collect(),
        multiple: raw.multiple,
    }
}

/// Tells `done` what a dialog picked, or why it couldn't ask.
fn picked(
    (done, data, user): (PathsFn, *mut c_void, *mut c_void),
    paths: Result<Vec<std::path::PathBuf>, String>,
) {
    let (paths, error) = match paths {
        Ok(paths) => (paths, String::new()),
        Err(why) => (Vec::new(), why),
    };
    let paths: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let raw: Vec<RawStr> = paths
        .iter()
        .map(|p| RawStr {
            at: p.as_ptr(),
            len: p.len(),
        })
        .collect();
    // SAFETY: the caller's.
    unsafe {
        done(
            data,
            user,
            raw.as_ptr(),
            raw.len(),
            error.as_ptr(),
            error.len(),
        )
    }
}

/// Which dialog asks.
#[derive(Clone, Copy)]
enum Dialog {
    Open,
    Save,
    Folder,
}

/// Asks with `dialog`, `done` told once the person answers.
///
/// # Safety
/// As [`zgx_open_files`]'.
unsafe fn ask(
    dialog: Dialog,
    raw: *const RawPicker,
    done: PathsFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let picker = unsafe { picker(&*raw) };
    let done = (done, data, user);
    let Some(platform) = platform() else {
        return picked(done, Err("no system here (nothing shown yet)".into()));
    };
    spawn(async move {
        let paths = match dialog {
            Dialog::Open => platform.0.open_files(picker).await,
            Dialog::Save => platform.0.save_file(picker).await.map(Vec::from_iter),
            Dialog::Folder => platform.0.open_folder(picker).await.map(Vec::from_iter),
        };
        picked(done, paths);
    });
}

/// Asks the person for files to open (`ui.open_files`); `done` hears the
/// paths they picked (none if they cancelled), or why it couldn't ask.
///
/// # Safety
/// `picker`'s texts and filters are as long as they say, live for the
/// call; `done` may be called with `data` and `user` until it has been,
/// once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_open_files(
    picker: *const RawPicker,
    done: PathsFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { ask(Dialog::Open, picker, done, data, user) }
}

/// Asks the person where to save (`ui.save_file`): `done` hears one path,
/// none if they cancelled.
///
/// # Safety
/// As [`zgx_open_files`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_save_file(
    picker: *const RawPicker,
    done: PathsFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { ask(Dialog::Save, picker, done, data, user) }
}

/// Asks the person for a folder (`ui.open_folder`): `done` hears one
/// path, none if they cancelled.
///
/// # Safety
/// As [`zgx_open_files`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_open_folder(
    picker: *const RawPicker,
    done: PathsFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { ask(Dialog::Folder, picker, done, data, user) }
}

// HTTP requests (`ui.fetch`).
#[cfg(feature = "fetch")]
mod fetch;
#[cfg(feature = "fetch")]
pub use fetch::*;
#[cfg(feature = "socket")]
mod socket;
#[cfg(feature = "socket")]
pub use socket::*;

// What the system asks the app to open (`ui.on_open`).
mod opens;
pub(crate) use opens::opened;
pub use opens::{OpenFn, zgx_on_open, zgx_on_open_release, zgx_open_urls};

// The system's display settings and the modifier keys held: each read
// in a computed value or an effect is followed.

/// The system's display settings as bits: `1` reduced motion, `2` more
/// contrast, `4` reduced transparency (CSS's `prefers-*`). Followed.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_prefers(runtime: *const crate::Runtime) -> u32 {
    // SAFETY: the caller's.
    let p = zgx::theme::Themes::of(unsafe { &*runtime }).system_preferences();
    u32::from(p.reduced_motion)
        | u32::from(p.increased_contrast) << 1
        | u32::from(p.reduced_transparency) << 2
}

/// The modifier keys held now, a modifier alone included (Command held to
/// show shortcut hints), as bits: shift `1`, control `2`, alt `4`, meta `8`.
/// All up as the window loses focus. Followed.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_modifiers(runtime: *const crate::Runtime) -> u32 {
    // SAFETY: the caller's.
    let m = zgx::input::held_modifiers(unsafe { &*runtime }).get();
    u32::from(m.shift) | u32::from(m.control) << 1 | u32::from(m.alt) << 2 | u32::from(m.meta) << 3
}

// Folders kept past a run (Luau's `ui.open_folder { remember }`,
// `ui.remembered_folder` and `folder:forget()`): the platform's grant to a
// folder the person picked (a bookmark on macOS, which follows it moved or
// renamed; its path elsewhere), for the app to keep where it keeps its own
// data, and the folder it names on a later run.

/// The folder a kept grant names: its path, and the grant to keep instead
/// when the old one went stale (`has_renewed`), each lent for the call.
pub type ResolvedFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    path: RawStr,
    renewed: RawStr,
    has_renewed: bool,
);

/// The platform's grant to `path`, a folder the person picked, lent to `f`
/// (with `data` and `user`) for the call. False, and `f` not called, when
/// the platform makes none (no interface shown, or it refused).
///
/// # Safety
/// `path` is live for the call; `f` may be called with `data` and `user`
/// during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_folder_grant(
    path: RawStr,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(path) = (unsafe { text(path.at, path.len) }) else {
        return false;
    };
    let Some(grant) = platform().and_then(|p| p.0.bookmark_folder(std::path::Path::new(path)))
    else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, grant.as_ptr(), grant.len()) };
    true
}

/// The folder `len` bytes of a kept grant name, if it still resolves, told
/// to `f` (with `data` and `user`) for the call, its access begun (a
/// sandboxed macOS app's scope) until `zgx_folder_release`. False, and `f`
/// not called, when it no longer resolves (gone, refused) or no interface
/// is shown.
///
/// # Safety
/// `grant` is `len` bytes, live for the call; `f` may be called with
/// `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_folder_resolve(
    grant: *const u8,
    len: usize,
    f: ResolvedFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let grant = unsafe { crate::bytes(grant, len) };
    let Some(platform) = platform() else {
        return false;
    };
    let Some(found) = platform.0.resolve_folder(grant) else {
        return false;
    };
    let path = found.path.to_string_lossy();
    let renewed = found.renewed.as_deref().unwrap_or(&[]);
    let raw = |b: &[u8]| RawStr {
        at: b.as_ptr(),
        len: b.len(),
    };
    // SAFETY: the caller's.
    unsafe {
        f(
            data,
            user,
            raw(path.as_bytes()),
            raw(renewed),
            found.renewed.is_some(),
        );
    }
    true
}

/// Ends the access `zgx_folder_resolve` began to `path`.
///
/// # Safety
/// `path` is live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_folder_release(path: RawStr) {
    // SAFETY: the caller's.
    if let (Some(path), Some(platform)) = (unsafe { text(path.at, path.len) }, platform()) {
        platform.0.release_folder(std::path::Path::new(path));
    }
}
