//! The C functions of zgx's `components` area (`zgx_script::native::areas::components`):
//! declared in `include/zgx_components.h`, called from `bindings/odin/zgx/components.odin`.
//!
//! The components themselves are nodes of a tree (`ZGX_KIND_TREE` and the
//! rest, the functions they call `zgx_script::native::areas::components`'s
//! types); what is here is what an app asks of them outside a tree.
use crate::{
    bytes,
    platform::{RawStr, TextFn},
};
use std::ffi::c_void;

/// How many days month `month` (1 to 12) of `year` has; 0 for no month.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_days_in_month(year: i32, month: u8) -> u8 {
    if (1..=12).contains(&month) {
        zgx_components::days_in_month(year, month)
    } else {
        0
    }
}

/// Seconds since 1970 here: the system's clock in the local time zone
/// (`zgx::local_time::now_seconds`), what a calendar's today and a time
/// field's now are.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_local_seconds() -> i64 {
    zgx::local_time::now_seconds()
}
/// Seconds east of UTC local time is now (`zgx::local_time::offset`):
/// what the host says (an app's window reads the system's), else 0.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_utc_offset() -> i32 {
    zgx::local_time::offset()
}

/// Whether `year` has a 29th of February.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_is_leap_year(year: i32) -> bool {
    zgx_components::is_leap_year(year)
}

/// How well `candidate` matches `query` typed fuzzily, as the command
/// palette ranks (higher better), into `score`; false if it doesn't.
///
/// # Safety
/// `query` and `candidate` are as long as they say (null for 0); `score`
/// holds an `i32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_fuzzy_score(
    query: *const u8,
    query_len: usize,
    candidate: *const u8,
    candidate_len: usize,
    score: *mut i32,
) -> bool {
    // SAFETY: the caller's.
    let (query, candidate) = unsafe { (bytes(query, query_len), bytes(candidate, candidate_len)) };
    let found = zgx_components::fuzzy_score(
        &String::from_utf8_lossy(query),
        &String::from_utf8_lossy(candidate),
    );
    if let Some(s) = found {
        // SAFETY: the caller's.
        unsafe { *score = s };
    }
    found.is_some()
}

/// The editor a ref's first node is (an input or a text area).
///
/// # Safety
/// `r` is a live ref.
unsafe fn editor(r: *const c_void) -> Option<zgx::widgets::EditorHandle> {
    // SAFETY: the caller's.
    unsafe { crate::reactive::first(r) }.and_then(|n| n.editor())
}

/// Undoes (`which` 0) or redoes (1) its last step, as ⌘Z and ⌘⇧Z do;
/// whether there was one. 2 and 3: whether there is one to undo or redo.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_editor_step(r: *const c_void, which: u32) -> bool {
    use zgx::widgets::TextEdits;
    // SAFETY: the caller's.
    let Some(e) = (unsafe { editor(r) }) else {
        return false;
    };
    match which {
        0 => e.undo(),
        1 => e.redo(),
        2 => e.can_undo(),
        3 => e.can_redo(),
        _ => false,
    }
}

/// Scrolls line `line` (from 0) to `align` of its view (0 start, 1 center,
/// 2 end, else nearest), its caret left where it is; whether it is an
/// editor.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_editor_scroll_to_line(
    r: *const c_void,
    line: u64,
    align: u32,
) -> bool {
    // SAFETY: the caller's.
    let Some(e) = (unsafe { editor(r) }) else {
        return false;
    };
    e.scroll_to_line(line as usize, crate::reactive::row_align(align));
    true
}

/// The byte (from 0) a click at `x`, `y` (the window's points) would put
/// the caret at, into `out`; false before it has been laid out.
///
/// # Safety
/// `r` is a live ref; `out` holds a `u64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_editor_offset_at(
    r: *const c_void,
    x: f32,
    y: f32,
    out: *mut u64,
) -> bool {
    // SAFETY: the caller's.
    let Some(at) = (unsafe { editor(r) }).and_then(|e| e.offset_at(x, y)) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { *out = at as u64 };
    true
}

/// An atom as the bindings make and read one: its key, its bytes of the
/// text, its data (JSON), `bg` and the name a reader hears (empty: none).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawAtom {
    pub key: RawStr,
    pub from: u64,
    pub to: u64,
    pub data: RawStr,
    pub bg: RawStr,
    pub name: RawStr,
}

/// Makes `label` an atom over bytes `from..to` of its text (`from` past
/// `to`: at the caret, over the selection), with `atom`'s key (empty: a
/// fresh one, given to `key`), data, `bg` and name; one undo step. False
/// for a read-only editor or a range that isn't text.
///
/// # Safety
/// `r` is a live ref; `label` and `atom`'s texts are as long as they say.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_editor_insert_atom(
    r: *const c_void,
    label: *const u8,
    label_len: usize,
    atom: *const RawAtom,
    key: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    use zgx_script::native::areas::components::atoms;
    // SAFETY: the caller's.
    let (Some(e), atom) = (unsafe { editor(r) }, unsafe { &*atom }) else {
        return false;
    };
    // SAFETY (each): the caller's.
    let label = String::from_utf8_lossy(unsafe { bytes(label, label_len) }).into_owned();
    let some = |s: RawStr| {
        let text = String::from_utf8_lossy(unsafe { bytes(s.at, s.len) }).into_owned();
        (!text.is_empty()).then_some(text)
    };
    let bg = some(atom.bg);
    let (made, payload) = atoms::payload(
        &some(atom.key).unwrap_or_default(),
        some(atom.data),
        bg.clone(),
    );
    let range = (atom.from <= atom.to).then_some(atom.from as usize..atom.to as usize);
    let wash = bg.as_deref().and_then(atoms::wash);
    let Some(id) = e.insert_atom(&label, range, wash, Some(payload)) else {
        return false;
    };
    if let Some(name) = some(atom.name) {
        e.set_atom_name(id, Some(std::sync::Arc::from(name)));
    }
    if let Some(f) = key {
        // SAFETY: the caller's.
        unsafe { f(data, user, made.as_ptr(), made.len()) };
    }
    true
}

/// Its atoms, in order, handed to `f` for the call; false if it isn't an
/// editor.
pub type AtomsFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, atoms: *const RawAtom, len: usize);
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_editor_atoms(
    r: *const c_void,
    f: AtomsFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    use zgx_script::native::areas::components::atoms;
    // SAFETY: the caller's.
    let Some(e) = (unsafe { editor(r) }) else {
        return false;
    };
    let all = e.atoms();
    let read: Vec<_> = all.iter().map(|a| (a, atoms::read(a))).collect();
    let raw: Vec<RawAtom> = read
        .iter()
        .map(|(a, (key, data, bg))| RawAtom {
            key: RawStr::of(key),
            from: a.range.start as u64,
            to: a.range.end as u64,
            data: RawStr::of(data.unwrap_or("")),
            bg: RawStr::of(bg.unwrap_or("")),
            name: RawStr::of(a.name.as_deref().unwrap_or("")),
        })
        .collect();
    // SAFETY: the caller's; the atoms live through the call.
    unsafe { f(data, user, raw.as_ptr(), raw.len()) };
    true
}
