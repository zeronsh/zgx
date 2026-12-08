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
