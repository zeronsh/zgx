//! The C functions of zgx's `events` area (`zgx_script::native::areas::events`):
//! declared in `include/zgx_events.h`, called from `bindings/odin/zgx/events.odin`.

use crate::platform::RawStr;
use zgx_script::native::areas::events::DragExport;

/// Adds to what a drag carries to other apps (during a `zgx_export_fn`'s
/// call): `kind` 0 text, 1 a URL, 2 a file's path, 3 an encoded image (PNG,
/// JPEG, TIFF), its bytes `bytes`.
///
/// # Safety
/// `out` is the export the call was given; `bytes` is as long as it says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_drag_export_item(out: *mut DragExport, kind: u32, bytes: RawStr) {
    let bytes = if bytes.len == 0 {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(bytes.at, bytes.len) }
    };
    // SAFETY: the caller's.
    unsafe { &mut *out }.push(kind, bytes);
}

/// Makes the `events` area's kinds and properties work: called before an app
/// first builds one (the Odin bindings' events.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_events() {
    zgx_script::native::areas::events::enable();
}

/// What a copy out of a selectable region puts on the clipboard, written
/// by its `ON_COPY` handler into the `out` it was given: `text`, and
/// `html` beside it if `has_html`.
///
/// # Safety
/// `out` is the one an `ON_COPY` handler was given, during its call; the
/// texts are live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_copy_answer(
    out: *mut std::ffi::c_void,
    text: crate::platform::RawStr,
    html: crate::platform::RawStr,
    has_html: bool,
) {
    // SAFETY: the caller's.
    let (text, html) = unsafe {
        (
            String::from_utf8_lossy(crate::bytes(text.at, text.len)),
            String::from_utf8_lossy(crate::bytes(html.at, html.len)),
        )
    };
    // SAFETY: the caller's.
    unsafe {
        zgx_script::native::areas::events::copy_answer(out, &text, has_html.then_some(&*html));
    }
}

/// A type of the app's own beside a copy's answer: `mime` and its `text`,
/// written into `out` after its `zgx_copy_answer`, as Luau's `on_copy`
/// answers with `types`.
///
/// # Safety
/// As [`zgx_copy_answer`]'s, called after it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_copy_answer_type(
    out: *mut std::ffi::c_void,
    mime: crate::platform::RawStr,
    text: crate::platform::RawStr,
) {
    // SAFETY: the caller's.
    let (mime, text) = unsafe {
        (
            String::from_utf8_lossy(crate::bytes(mime.at, mime.len)),
            String::from_utf8_lossy(crate::bytes(text.at, text.len)),
        )
    };
    // SAFETY: the caller's.
    unsafe { zgx_script::native::areas::events::copy_answer_type(out, &mime, &text) }
}
