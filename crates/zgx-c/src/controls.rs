//! The C functions of zgx's `controls` area (`zgx_script::native::areas::controls`):
//! declared in `include/zgx_controls.h`, called from `bindings/odin/zgx/controls.odin`.
//!
//! A combobox's items are listed by the app's function into
//! [`zgx_combo_item`].
use crate::{platform::RawStr, text};
use zgx_script::native::areas::controls::{ComboItems, SelectItems, TabLabel};

/// Lists an item in a combobox's list (`out`, as its items function was
/// given it): its value, what it shows (its value if empty), and a detail
/// after it if `has_detail`.
///
/// # Safety
/// `out` is the list an items function was given, during its call; each
/// text is as long as it says, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_combo_item(
    out: *mut ComboItems,
    value: RawStr,
    label: RawStr,
    detail: RawStr,
    has_detail: bool,
) {
    // SAFETY: the caller's, as each below.
    let value = unsafe { text(value.at, value.len) }.unwrap_or("");
    let label = match unsafe { text(label.at, label.len) } {
        Some("") | None => value,
        Some(label) => label,
    };
    let detail = has_detail.then(|| unsafe { text(detail.at, detail.len) }.unwrap_or(""));
    unsafe { &mut *out }.push(value, label, detail);
}

/// Writes what a tab shows (its word's, as its label function was given
/// `out`) and whether it closes.
///
/// # Safety
/// `out` is what a tab label function was given, during its call; `label`
/// is as long as it says, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_tab_label(out: *mut TabLabel, label: RawStr, closable: bool) {
    // SAFETY: the caller's, as below.
    let label = unsafe { text(label.at, label.len) }.unwrap_or("");
    let out = unsafe { &mut *out };
    out.label = label.to_owned();
    out.closable = closable;
}

/// Lists an option in a select's options (`out`, as its function was
/// given it): its value, what it shows (its value if empty), and whether it
/// is shown but not chosen.
///
/// # Safety
/// `out` is what a select's options function was given, during its call;
/// each text is as long as it says, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_select_option(
    out: *mut SelectItems,
    value: RawStr,
    label: RawStr,
    disabled: bool,
) {
    // SAFETY: the caller's, as each below.
    let value = unsafe { text(value.at, value.len) }.unwrap_or("");
    let label = match unsafe { text(label.at, label.len) } {
        Some("") | None => value,
        Some(label) => label,
    };
    unsafe { &mut *out }.push(value, label, disabled);
}

/// Makes the `controls` area's kinds and properties work: called before an app
/// first builds one (the Odin bindings' controls.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_controls() {
    zgx_script::native::areas::controls::enable();
}
