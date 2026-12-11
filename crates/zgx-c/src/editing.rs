//! The C functions of zgx's `editing` area (`zgx_script::native::areas::editing`):
//! declared in `include/zgx_editing.h`, called from `bindings/odin/zgx/editing.odin`.
use std::ffi::c_void;
use zgx::{
    reactive::{Runtime, Signal},
    text::TextValue,
};
use zgx_script::native::lent;

/// Makes the `editing` area's properties work: called before an app first
/// gives an input one (the Odin bindings' editing.odin does). An app that
/// never calls it doesn't link the area.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_area_editing() {
    zgx_script::native::areas::editing::enable();
}

// Long text states: a document an editor holds once with its binding
// (`zgx::compose::text_area_value`), past 64 KiB in chunks an edit's new
// value shares where it didn't touch them. UTF-8 in and out, copied, as a
// text state's (text that isn't UTF-8 is read with U+FFFD in its place).

/// A long text state on `runtime`, holding the `len` bytes at `text`.
///
/// # Safety
/// `runtime` is live; `text` is `len` bytes, live for the call.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_text_new(
    runtime: *const Runtime,
    text: *const u8,
    len: usize,
) -> *const c_void {
    // SAFETY: the caller's.
    let value = String::from_utf8_lossy(unsafe { crate::bytes(text, len) });
    // SAFETY: the caller's.
    let value = TextValue::from(&*value);
    unsafe { &*runtime }.signal(value).into_raw().cast()
}
/// The state's text: as much as fits copied into `out` (`cap` bytes), and
/// its whole length returned (more than `cap`: call again with room).
/// Read in a computed value or an effect, followed.
///
/// # Safety
/// `state` is a live long text state; `out` has room for `cap` bytes (null
/// for 0).
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_text_get(
    state: *const c_void,
    out: *mut u8,
    cap: usize,
) -> usize {
    // SAFETY: the caller's.
    unsafe { lent::<TextValue>(state) }.with(|text| {
        let mut at = 0;
        for chunk in text.chunks() {
            let n = chunk.len().min(cap - at);
            if n > 0 {
                // SAFETY: the caller's: room for `cap` bytes.
                unsafe { std::ptr::copy_nonoverlapping(chunk.as_ptr(), out.add(at), n) };
            }
            at += n;
        }
        text.len()
    })
}
/// Sets the state to the `len` bytes at `text`: what reads it updates if it
/// changed.
///
/// # Safety
/// `state` is a live long text state; `text` is `len` bytes, live for the
/// call.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_text_set(state: *const c_void, text: *const u8, len: usize) {
    // SAFETY: the caller's.
    let value = String::from_utf8_lossy(unsafe { crate::bytes(text, len) });
    // SAFETY: the caller's.
    let state = unsafe { lent::<TextValue>(state) };
    if state.with_untracked(|now| now.len() != value.len() || now.to_cow() != value) {
        state.set(TextValue::from(&*value));
    }
}
/// Adds the `len` bytes at `text` to the state's end: a long text's new
/// value shares every chunk but its last (a log, a reply streamed in), a
/// short one's goes into chunks once it grows long.
///
/// # Safety
/// `state` is a live long text state; `text` is `len` bytes, live for the
/// call.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_text_append(state: *const c_void, text: *const u8, len: usize) {
    // SAFETY: the caller's.
    let value = String::from_utf8_lossy(unsafe { crate::bytes(text, len) });
    if value.is_empty() {
        return;
    }
    // SAFETY: the caller's.
    let state = unsafe { lent::<TextValue>(state) };
    let next = match state.with_untracked(Clone::clone) {
        TextValue::Long(mut long) => {
            long.append(&value);
            TextValue::Long(long)
        }
        TextValue::Flat(mut flat) => {
            flat.push_str(&value);
            TextValue::from(flat)
        }
    };
    state.set(next);
}
/// Lets go of the caller's handle; the state lives on while views show it.
///
/// # Safety
/// `state` is a live long text state, let go once.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_text_release(state: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Signal::<TextValue>::from_raw(state.cast()) });
}
