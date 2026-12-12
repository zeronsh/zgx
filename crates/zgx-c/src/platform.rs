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

/// A bitmap later (a `zgx_bitmap_*`'s handle, the receiver's to release
/// with `zgx_bitmap_release`), or null for none.
pub type BitmapFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, bitmap: *const c_void);
/// Whether something asked later went: told once.
pub type DoneFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, ok: bool);

/// The clipboard's HTML, its rich form (a browser's or a word processor's
/// copy), lent to `f` for the call. False, and `f` not called, when it
/// holds none.
///
/// # Safety
/// As [`zgx_clipboard_read`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_read_html(
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    let Some(html) = platform().and_then(|p| p.0.clipboard_html()) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, html.as_ptr(), html.len()) };
    true
}

/// The text of the clipboard's MIME type `mime` (`len` bytes) of the app's
/// own (a `zgx_clipboard_write_content`'s, or a web page's copy), lent to
/// `f` for the call. False, and `f` not called, when it holds none.
///
/// # Safety
/// `mime` is `len` bytes, live for the call; as [`zgx_clipboard_read`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_read_type(
    mime: *const u8,
    len: usize,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(mime) = (unsafe { text(mime, len) }) else {
        return false;
    };
    let Some(typed) = platform().and_then(|p| p.0.clipboard_typed(mime)) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, typed.as_ptr(), typed.len()) };
    true
}

/// What goes on the clipboard in one change: its text; its HTML, if
/// `has_html`; `type_count` types of the app's own, pairs of MIME type and
/// text; and an image, `image_len` bytes of a PNG (0 for none). Each lent
/// for the call.
#[repr(C)]
pub struct RawClipboard {
    pub text: RawStr,
    pub html: RawStr,
    pub has_html: bool,
    pub types: *const RawStr,
    pub type_count: usize,
    pub image: *const u8,
    pub image_len: usize,
}

/// Puts `content` on the clipboard in one change (Luau's
/// `ui.clipboard.write { text, html, types, image }`): whether it took it.
/// With an image, put off the thread as a platform pasting images decoded
/// decodes it: whether it went is told to `done` (with `data` and `user`)
/// once, the return saying whether it was asked (false for bytes that
/// aren't a PNG's, or nothing shown yet). Without one, `done` isn't told.
///
/// # Safety
/// `content`'s texts and bytes are as long as they say, live for the call;
/// `done` may be called with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_write_content(
    content: *const RawClipboard,
    done: Option<DoneFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let c = unsafe { &*content };
    let lossy = |s: &RawStr| {
        // SAFETY: the caller's.
        String::from_utf8_lossy(unsafe { crate::bytes(s.at, s.len) }).into_owned()
    };
    let types = match c.type_count {
        0 => Vec::new(),
        // SAFETY: the caller's.
        n => unsafe { std::slice::from_raw_parts(c.types, n * 2) }
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[mime, value]| (lossy(mime), lossy(value)))
            .collect(),
    };
    let (text, html) = (lossy(&c.text), c.has_html.then(|| lossy(&c.html)));
    let Some(platform) = platform() else {
        return false;
    };
    if c.image_len == 0 {
        return zgx::widgets::ClipboardContent { text, html, types }.write(&*platform.0);
    }
    // SAFETY: the caller's.
    let png: std::sync::Arc<[u8]> = unsafe { crate::bytes(c.image, c.image_len) }.into();
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return false;
    }
    let wrote = platform
        .0
        .set_clipboard_typed_image(text, html, &types, png);
    spawn(async move {
        let ok = wrote.await;
        if let Some(done) = done {
            // SAFETY: the caller's.
            unsafe { done(data, user, ok) };
        }
    });
    true
}

/// Puts `text` on the clipboard with `html`, its rich form, where the
/// platform takes both (Luau's `ui.clipboard.write_html`): whether it took
/// them.
///
/// # Safety
/// The texts are as long as they say, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_write_html(text: RawStr, html: RawStr) -> bool {
    // SAFETY: the caller's.
    let (text, html) = unsafe {
        (
            crate::bytes(text.at, text.len),
            crate::bytes(html.at, html.len),
        )
    };
    let (text, html) = (String::from_utf8_lossy(text), String::from_utf8_lossy(html));
    platform().is_some_and(|p| {
        p.0.set_clipboard_rich_text(text.into_owned(), html.into_owned())
    })
}

/// The clipboard's image (a screenshot, an image editor's copy), decoded
/// off the thread: told to `f` (with `data` and `user`) once, null where it
/// holds none.
///
/// # Safety
/// `f` may be called with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_read_image(
    f: BitmapFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    let Some(platform) = platform() else {
        // SAFETY: the caller's.
        return unsafe { f(data, user, std::ptr::null()) };
    };
    let reading = platform.0.clipboard_image();
    spawn(async move {
        let bitmap = reading.await.map_or(std::ptr::null(), |image| {
            std::sync::Arc::into_raw(std::sync::Arc::new(image))
        });
        // SAFETY: the caller's.
        unsafe { f(data, user, bitmap.cast()) };
    });
}

/// Puts `bitmap` (a `zgx_bitmap_*`'s, still the caller's) on the clipboard
/// as the platform's apps paste images, encoded off the thread: whether it
/// went told to `done` (with `data` and `user`) once.
///
/// # Safety
/// `bitmap` is live for the call; `done` may be called with `data` and
/// `user` until it has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_clipboard_write_image(
    bitmap: *const c_void,
    done: DoneFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's: a handle of the bitmap's, taken for the write.
    let image = unsafe {
        std::sync::Arc::increment_strong_count(bitmap.cast::<zgx::image::ImageData>());
        std::sync::Arc::from_raw(bitmap.cast::<zgx::image::ImageData>())
    };
    let Some(platform) = platform() else {
        // SAFETY: the caller's.
        return unsafe { done(data, user, false) };
    };
    let wrote = platform.0.set_clipboard_image(image);
    spawn(async move {
        let ok = wrote.await;
        // SAFETY: the caller's.
        unsafe { done(data, user, ok) };
    });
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

/// What a read hears: the file's bytes, or why not (`error` not empty,
/// no bytes), each lent for the call.
pub type BytesFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    at: *const u8,
    len: usize,
    error: *const u8,
    error_len: usize,
);

/// Reads the file at `path` (`ui.read_file`), one a dialog gave: `done`
/// hears its bytes, or why not, once, on the interface's thread. On a
/// desktop it reads the disk; in a page, the file the person picked, kept
/// by the page.
///
/// # Safety
/// `path` is as long as it says, live for the call; `done` may be called
/// with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_read_file(
    path: RawStr,
    done: BytesFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let path = std::path::PathBuf::from(unsafe { given(path) }.unwrap_or_default());
    let kept = platform().and_then(|platform| platform.0.read_file(&path));
    spawn(async move {
        let read = match kept {
            Some(read) => read.await,
            None => std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display())),
        };
        let (bytes, error) = match read {
            Ok(bytes) => (bytes, String::new()),
            Err(why) => (Vec::new(), why),
        };
        // SAFETY: the caller's: once.
        unsafe {
            done(
                data,
                user,
                bytes.as_ptr(),
                bytes.len(),
                error.as_ptr(),
                error.len(),
            )
        }
    });
}

/// Writes `len` bytes at `bytes` to the file at `path` (`ui.write_file`),
/// one a dialog gave, onto its end with `append`, else in its place
/// whole: `done`, if any, hears why not ("" once written), once, on the
/// interface's thread. On a desktop it writes the disk; in a page, through
/// the browser's save picker's file, or as a download.
///
/// # Safety
/// `path` and `bytes` are as long as they say, live for the call; `done`
/// may be called with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_write_file(
    path: RawStr,
    bytes: *const u8,
    len: usize,
    append: bool,
    done: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let path = std::path::PathBuf::from(unsafe { given(path) }.unwrap_or_default());
    let bytes = match len {
        0 => Vec::new(),
        // SAFETY: the caller's.
        len => unsafe { std::slice::from_raw_parts(bytes, len) }.to_vec(),
    };
    let kept = platform().filter(|platform| platform.0.file_size(&path).is_some());
    spawn(async move {
        let written = match kept {
            Some(platform) => match platform.0.write_file(&path, bytes, append) {
                Some(write) => write.await,
                None => Err(format!("{}: no longer kept here", path.display())),
            },
            None => write_disk(&path, &bytes, append),
        };
        if let Some(done) = done {
            let why = written.err().unwrap_or_default();
            // SAFETY: the caller's: once.
            unsafe { done(data, user, why.as_ptr(), why.len()) }
        }
    });
}

/// A folder's entry as `zgx_list_folder` tells it: its path within the
/// folder listed, whether it's a folder, and a file's size.
#[repr(C)]
pub struct RawFolderEntry {
    pub path: RawStr,
    pub folder: bool,
    pub size: u64,
}
/// What a list hears: its entries, or why not (`error` not empty), each
/// lent for the call.
pub type EntriesFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    entries: *const RawFolderEntry,
    count: usize,
    error: *const u8,
    error_len: usize,
);

/// Lists what the folder at `path` holds (`ui.list_folder`): `done` hears
/// each entry's path within it, depth first in name order with
/// `recursive` (each folder before what it holds), or why not, once, on
/// the interface's thread. A desktop's folder is read from disk (links
/// not followed into); a page's own (`zgx_open_folder` there) from its
/// origin's private file system.
///
/// # Safety
/// `path` is as long as it says, live for the call; `done` may be called
/// with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_folder(
    path: RawStr,
    recursive: bool,
    done: EntriesFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let path = std::path::PathBuf::from(unsafe { given(path) }.unwrap_or_default());
    let kept = platform().and_then(|platform| platform.0.list_folder(&path, recursive, usize::MAX));
    spawn(async move {
        let listed = match kept {
            Some(listed) => listed.await,
            None => list_disk(&path, recursive),
        };
        let (entries, error) = match listed {
            Ok(entries) => (entries, String::new()),
            Err(why) => (Vec::new(), why),
        };
        let raw: Vec<RawFolderEntry> = entries
            .iter()
            .map(|e| RawFolderEntry {
                path: RawStr {
                    at: e.path.as_ptr(),
                    len: e.path.len(),
                },
                folder: e.folder,
                size: e.size,
            })
            .collect();
        // SAFETY: the caller's: once.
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
    });
}

/// The folder at `root` as `zgx_list_folder` tells it, from disk.
fn list_disk(
    root: &std::path::Path,
    recursive: bool,
) -> Result<Vec<zgx::platform::FolderEntry>, String> {
    let mut out = Vec::new();
    let mut waiting = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = waiting.pop() {
        let read = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut names: Vec<_> = read.filter_map(Result::ok).collect();
        names.sort_by_key(std::fs::DirEntry::file_name);
        let mut inner = Vec::new();
        for entry in names {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = match prefix.is_empty() {
                true => name,
                false => format!("{prefix}/{name}"),
            };
            let size = match kind.is_file() {
                true => entry.metadata().map_or(0, |m| m.len()),
                false => 0,
            };
            if recursive && kind.is_dir() {
                inner.push((entry.path(), path.clone()));
            }
            out.push(zgx::platform::FolderEntry {
                path,
                folder: kind.is_dir(),
                size,
            });
        }
        waiting.extend(inner.into_iter().rev());
    }
    Ok(out)
}

/// Keeps `value` under `key` past this run where the app has no disk (a
/// page's storage), or forgets `key` with `forget`: whether it was kept.
/// A desktop keeps none this way (an app writes its own files there).
///
/// # Safety
/// `key` and `value` are as long as they say, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_keep(key: RawStr, value: RawStr, forget: bool) -> bool {
    // SAFETY: the caller's.
    let (Some(key), value) = (unsafe { text(key.at, key.len) }, unsafe {
        crate::bytes(value.at, value.len)
    }) else {
        return false;
    };
    let Some(platform) = platform() else {
        return false;
    };
    platform.0.keep(key, (!forget).then_some(value))
}

/// What `zgx_keep` kept under `key`, lent to `f` (with `data` and `user`)
/// for the call; false, and `f` not called, when nothing is.
///
/// # Safety
/// `key` is as long as it says, live for the call; `f` may be called with
/// `data` and `user` during it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_kept(
    key: RawStr,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(key) = (unsafe { text(key.at, key.len) }) else {
        return false;
    };
    let Some(value) = platform().and_then(|platform| platform.0.kept(key)) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { f(data, user, value.as_ptr(), value.len()) };
    true
}

/// `bytes` onto the end of `path`, or beside it then over it (never half
/// a file), as Luau's `ui.write_file` writes.
fn write_disk(path: &std::path::Path, bytes: &[u8], append: bool) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    if append {
        use std::io::Write as _;
        return std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut file| file.write_all(bytes))
            .map_err(failed);
    }
    let temp = path.with_extension("zgx-write");
    std::fs::write(&temp, bytes)
        .and_then(|()| std::fs::rename(&temp, path))
        .map_err(failed)
}

// HTTP requests (`ui.fetch`) and WebSockets: in a browser always, through
// the page.
#[cfg(any(feature = "fetch", target_arch = "wasm32"))]
mod fetch;
#[cfg(any(feature = "fetch", target_arch = "wasm32"))]
pub use fetch::*;
#[cfg(any(feature = "socket", target_arch = "wasm32"))]
mod socket;
#[cfg(any(feature = "socket", target_arch = "wasm32"))]
pub use socket::*;

// What the system asks the app to open (`ui.on_open`).
mod opens;
#[cfg(not(target_arch = "wasm32"))]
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
