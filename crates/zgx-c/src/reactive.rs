//! The C functions of zgx's `reactive` area (`zgx_script::native::areas::reactive`):
//! declared in `include/zgx_reactive.h`, called from `bindings/odin/zgx/reactive.odin`.
//!
//! Effects (`ui.effect`), batches (`ui.batch`), timers (`ui.every`,
//! `ui.after`), the time (`ui.now`) and refs (`ui.ref`: the mounted nodes
//! that hold one, focused, measured and scrolled to through it).
use crate::Runtime;
use std::{ffi::c_void, rc::Rc, time::Duration};
use zgx::compose::{RowAlign, ScrollIntoView};
use zgx::reactive::Signal;
use zgx_script::native::{
    Callback,
    areas::reactive::{NodeRef, Timer, timer},
};

/// `f` (with `data` and `user`) now, then again each time a state it read
/// changes, until [`zgx_effect_release`]. What it sets updates what shows
/// it after it returns.
///
/// # Safety
/// `runtime` is live; `f` may be called with `data` and `user` until the
/// effect is released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_effect_new(
    runtime: *const Runtime,
    f: Callback,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut c_void {
    // SAFETY: the caller's.
    let runtime = unsafe { &*runtime };
    // SAFETY: the caller's.
    let effect = runtime.effect(move || unsafe { f(data, user) });
    Box::into_raw(Box::new(effect)).cast()
}

/// Stops an effect.
///
/// # Safety
/// `effect` came from [`zgx_effect_new`], released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_effect_release(effect: *mut c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(effect.cast::<zgx::reactive::Effect>()) });
}

/// Calls `f` with `data` and `user`, what it sets updating what follows it
/// once, after it returns (`ui.batch`).
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_batch(
    runtime: *const Runtime,
    f: Callback,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { &*runtime }.batch(|| unsafe { f(data, user) });
}

/// A timer's function: false stops it.
pub type TickFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> bool;

/// Calls `f` after `ms` milliseconds, then every `ms` while `repeat` (no
/// faster than each millisecond) and it returns true: `ui.every` and
/// `ui.after`, on zgx's clock, the app woken only as it fires. Runs on the
/// tasks of the interface shown (one made before it shows starts as it
/// does), until [`zgx_timer_stop`].
///
/// # Safety
/// `f` may be called with `data` and `user` until the timer is stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timer_new(
    ms: f64,
    repeat: bool,
    f: TickFn,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut c_void {
    let period = Duration::from_secs_f64(ms.max(0.) / 1000.);
    // SAFETY: the caller's.
    let timer = timer(period, repeat, move || unsafe { f(data, user) });
    Box::into_raw(Box::new(timer)).cast()
}

/// Whether a timer still runs: not once stopped by its function, or fired
/// once when it doesn't repeat.
///
/// # Safety
/// `timer` came from [`zgx_timer_new`], not yet stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timer_running(timer: *mut c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { &*timer.cast::<Timer>() }.running()
}

/// Stops a timer and lets go of it.
///
/// # Safety
/// `timer` came from [`zgx_timer_new`], stopped once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_timer_stop(timer: *mut c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(timer.cast::<Timer>()) });
}

/// The time, in milliseconds since 1970 (`ui.now`): a virtual clock's
/// where one runs. Not followed.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_now() -> f64 {
    zgx::clock::system_now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64() * 1000.)
}

/// A ref: what nodes with `extra::REF` set to it hold while mounted.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_new(runtime: *const Runtime) -> *const c_void {
    // SAFETY: the caller's.
    Rc::into_raw(NodeRef::new(unsafe { &*runtime })).cast()
}

/// Lets go of the caller's ref (the nodes holding it keep it).
///
/// # Safety
/// `r` came from [`zgx_ref_new`], released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_release(r: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(r.cast::<NodeRef>()) });
}

/// The ref behind a handle.
///
/// # Safety
/// `r` came from [`zgx_ref_new`] and is live.
unsafe fn node_ref<'a>(r: *const c_void) -> &'a NodeRef {
    // SAFETY: the caller's.
    unsafe { &*r.cast::<NodeRef>() }
}

/// How many nodes hold the ref now: followed.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_count(r: *const c_void) -> u32 {
    // SAFETY: the caller's.
    unsafe { node_ref(r) }.count() as u32
}

/// Where its first node is laid out in the window: `x`, `y`, width and
/// height into `out`, followed as nodes mount and go. False while none is
/// mounted.
///
/// # Safety
/// `r` is a live ref; `out` holds four `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_bounds(r: *const c_void, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let Some(bounds) = unsafe { node_ref(r) }
        .first()
        .and_then(|n| n.window_bounds())
    else {
        return false;
    };
    let at = [bounds.x, bounds.y, bounds.width, bounds.height];
    // SAFETY: the caller's: four floats.
    unsafe { std::ptr::copy_nonoverlapping(at.as_ptr(), out, 4) };
    true
}

/// Its first mounted node, untracked: what an action acts on.
///
/// # Safety
/// `r` is a live ref.
pub(crate) unsafe fn first(r: *const c_void) -> Option<zgx::compose::NodeHandle> {
    // SAFETY: the caller's.
    unsafe { node_ref(r) }.peek()
}

/// Focuses its first node (scrolled into view); whether it took focus.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_focus(r: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { first(r) }.is_some_and(|n| n.focus())
}

/// Takes focus from its first node, if it has it.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_blur(r: *const c_void) {
    // SAFETY: the caller's.
    if let Some(n) = unsafe { first(r) } {
        n.blur();
    }
}

/// Selects all of its first node's text (an input's, or selectable
/// text's); whether it holds text.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_select_all(r: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { first(r) }.is_some_and(|n| n.select_all())
}

/// A place as `RowAlign`: 0 start, 1 center, 2 end, else nearest.
pub(crate) fn row_align(align: u32) -> RowAlign {
    match align {
        0 => RowAlign::Start,
        1 => RowAlign::Center,
        2 => RowAlign::End,
        _ => RowAlign::Nearest,
    }
}

/// Scrolls what holds its first node until it shows, `block` placing it
/// down and `inline` across (0 start, 1 center, 2 end, 3 nearest), eased
/// unless the system reduces motion. Whether anything holds it.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_scroll_into_view(
    r: *const c_void,
    block: u32,
    inline: u32,
) -> bool {
    let how = ScrollIntoView {
        block: row_align(block),
        inline: row_align(inline),
        ..ScrollIntoView::default()
    };
    // SAFETY: the caller's.
    unsafe { first(r) }.is_some_and(|n| n.scroll_into_view(how))
}

/// Scrolls its first node (a list) to row `index`, placed by `align` (0
/// start, 1 center, 2 end, 3 nearest). Whether it is a list.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_scroll_to_row(r: *const c_void, index: u64, align: u32) -> bool {
    // SAFETY: the caller's.
    unsafe { first(r) }.is_some_and(|n| n.scroll_to_row(index as usize, row_align(align)))
}

/// Locks the pointer to its first node (hidden, moves told as deltas);
/// whether the system locked it.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_lock_pointer(r: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { first(r) }.is_some_and(|n| n.lock_pointer())
}

/// Lets the pointer go, if its first node locked it.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_unlock_pointer(r: *const c_void) {
    // SAFETY: the caller's.
    if let Some(n) = unsafe { first(r) } {
        n.unlock_pointer();
    }
}

// Lists: a state holding words in order (an app's ids, indexes or
// handles), changed in place as `State:push`, `:insert`, `:remove` and
// `:set_key` change a script's list, each change updating what follows
// it once. `each` makes a row per word, keyed by it (`extra::EACH_LIST`).

/// The list behind a handle.
///
/// # Safety
/// `list` came from [`zgx_list_new`] and is live.
unsafe fn list(list: *const c_void) -> std::mem::ManuallyDrop<zgx::reactive::Signal<Vec<u64>>> {
    // SAFETY: the caller's.
    unsafe { crate::lent::<Vec<u64>>(list) }
}

/// A list state holding `count` words from `items`.
///
/// # Safety
/// `runtime` is live; `items` is `count` words, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_new(
    runtime: *const Runtime,
    items: *const u64,
    count: usize,
) -> *const c_void {
    // SAFETY: the caller's.
    let items = unsafe { words(items, count) }.to_vec();
    // SAFETY: the caller's.
    unsafe { &*runtime }.signal(items).into_raw().cast()
}

/// `count` words at `at`, or none.
///
/// # Safety
/// `at` is `count` words.
unsafe fn words<'a>(at: *const u64, count: usize) -> &'a [u64] {
    match count {
        0 => &[],
        // SAFETY: the caller's.
        n => unsafe { std::slice::from_raw_parts(at, n) },
    }
}

/// Lets go of the caller's handle; the list lives on while views show it.
///
/// # Safety
/// `list` is a live list, let go once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_release(list: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Signal::<Vec<u64>>::from_raw(list.cast()) });
}

/// How many words it holds: followed.
///
/// # Safety
/// `l` is a live list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_len(l: *const c_void) -> u64 {
    // SAFETY: the caller's.
    unsafe { list(l) }.with(|v| v.len() as u64)
}

/// The word at `index` into `out`: false past its end. Followed.
///
/// # Safety
/// `l` is a live list; `out` one word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_at(l: *const c_void, index: u64, out: *mut u64) -> bool {
    // SAFETY: the caller's.
    let found = unsafe { list(l) }.with(|v| v.get(index as usize).copied());
    // SAFETY: the caller's: one word.
    found.inspect(|w| unsafe { *out = *w }).is_some()
}

/// Its words, up to `room` of them, into `out`; how many it holds (more
/// than `room`: not all were written). Followed.
///
/// # Safety
/// `l` is a live list; `out` has `room` words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_read(l: *const c_void, out: *mut u64, room: u64) -> u64 {
    // SAFETY: the caller's.
    unsafe { list(l) }.with(|v| {
        let n = v.len().min(room as usize);
        // SAFETY: the caller's: `room` words.
        unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, n) };
        v.len() as u64
    })
}

/// Where `word` first is, or -1. Followed.
///
/// # Safety
/// `l` is a live list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_index_of(l: *const c_void, word: u64) -> i64 {
    // SAFETY: the caller's.
    unsafe { list(l) }.with(|v| v.iter().position(|w| *w == word).map_or(-1, |i| i as i64))
}

/// Adds `word` at its end.
///
/// # Safety
/// `l` is a live list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_push(l: *const c_void, word: u64) {
    // SAFETY: the caller's.
    unsafe { list(l) }.update(|v| v.push(word));
}

/// Puts `word` at `index` (its end, past it).
///
/// # Safety
/// `l` is a live list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_insert(l: *const c_void, index: u64, word: u64) {
    // SAFETY: the caller's.
    unsafe { list(l) }.update(|v| v.insert((index as usize).min(v.len()), word));
}

/// Takes out the word at `index` into `out`; false (nothing changed) past
/// its end.
///
/// # Safety
/// `l` is a live list; `out` one word, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_remove(l: *const c_void, index: u64, out: *mut u64) -> bool {
    // SAFETY: the caller's.
    let l = unsafe { list(l) };
    if index >= l.with_untracked(|v| v.len() as u64) {
        return false;
    }
    let mut gone = 0;
    l.update(|v| gone = v.remove(index as usize));
    if !out.is_null() {
        // SAFETY: the caller's: one word.
        unsafe { *out = gone };
    }
    true
}

/// Sets the word at `index`; false (nothing changed) past its end.
///
/// # Safety
/// `l` is a live list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_set(l: *const c_void, index: u64, word: u64) -> bool {
    // SAFETY: the caller's.
    let l = unsafe { list(l) };
    let i = index as usize;
    match l.with_untracked(|v| v.get(i).copied()) {
        None => false,
        Some(w) if w == word => true,
        Some(_) => {
            l.update(|v| v[i] = word);
            true
        }
    }
}

/// Moves the word at `from` to `to` (each clamped to its end); a keyed
/// row moves with it, keeping its view.
///
/// # Safety
/// `l` is a live list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_move(l: *const c_void, from: u64, to: u64) {
    // SAFETY: the caller's.
    let l = unsafe { list(l) };
    let len = l.with_untracked(Vec::len);
    let (from, to) = (from as usize, (to as usize).min(len.saturating_sub(1)));
    if from >= len || from == to {
        return;
    }
    l.update(|v| {
        let w = v.remove(from);
        v.insert(to, w);
    });
}

/// Holds `count` words from `items` in place of what it held.
///
/// # Safety
/// `l` is a live list; `items` is `count` words, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_list_replace(l: *const c_void, items: *const u64, count: usize) {
    // SAFETY: the caller's.
    let items = unsafe { words(items, count) };
    // SAFETY: the caller's.
    let l = unsafe { list(l) };
    if l.with_untracked(|v| v.as_slice() != items) {
        l.set(items.to_vec());
    }
}

// States read without being followed, and text states read in part.

macro_rules! peeks {
    ($($ty:ty: $peek:ident;)*) => {$(
        /// The state's value, not followed: a computed value or an effect
        /// reading it isn't run again as it changes.
        ///
        /// # Safety
        #[doc = concat!("`state` is a live `", stringify!($ty), "` state.")]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $peek(state: *const c_void) -> $ty {
            // SAFETY: the caller's.
            unsafe { crate::lent::<$ty>(state) }.with_untracked(|v| *v)
        }
    )*};
}
peeks! {
    i64: zgx_state_int_peek;
    f64: zgx_state_num_peek;
    bool: zgx_state_bool_peek;
}

/// Copies as much of `bytes` as fits into `out` (`cap` bytes); its length.
///
/// # Safety
/// `out` has room for `cap` bytes (null for 0).
unsafe fn copy_out(bytes: &[u8], out: *mut u8, cap: usize) -> usize {
    let n = bytes.len().min(cap);
    if n > 0 {
        // SAFETY: the caller's: room for `cap` bytes.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, n) };
    }
    bytes.len()
}

/// `zgx_state_str_get`, not followed.
///
/// # Safety
/// As `zgx_state_str_get`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_peek(
    state: *const c_void,
    out: *mut u8,
    cap: usize,
) -> usize {
    // SAFETY: the caller's.
    unsafe { crate::lent::<String>(state) }
        // SAFETY: the caller's.
        .with_untracked(|text| unsafe { copy_out(text.as_bytes(), out, cap) })
}

/// Bytes `from` to `to` (not included) of a text state's text, past its
/// end cut short: as much as fits copied into `out`, their length returned.
/// Only those bytes are copied (a draft's line, not the whole draft);
/// followed as `zgx_state_str_get` is.
///
/// # Safety
/// As `zgx_state_str_get`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_sub(
    state: *const c_void,
    from: usize,
    to: usize,
    out: *mut u8,
    cap: usize,
) -> usize {
    // SAFETY: the caller's.
    unsafe { crate::lent::<String>(state) }.with(|text| {
        let bytes = text.as_bytes();
        let to = to.min(bytes.len());
        let from = from.min(to);
        // SAFETY: the caller's.
        unsafe { copy_out(&bytes[from..to], out, cap) }
    })
}

/// Where `query` (`len` bytes) is in a text state's text, searched where
/// it is held: each match's byte range, `from` then `to`, written as two
/// words into `out` while there is room (`cap` matches), at most `limit`
/// (ASCII letters' case folded unless `match_case`). Returns how many
/// there are up to `limit` (more than `cap`: call again with room), and
/// `more` whether there were more than `limit`. Followed as
/// `zgx_state_str_get` is.
///
/// # Safety
/// As `zgx_state_str_get`; `query` is `len` bytes; `out` has room for
/// `cap` pairs of words; `more` is writable or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_find(
    state: *const c_void,
    query: *const u8,
    len: usize,
    match_case: bool,
    limit: usize,
    out: *mut u64,
    cap: usize,
    more: *mut bool,
) -> usize {
    let needle = if query.is_null() || len == 0 {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(query, len) }
    };
    // SAFETY: the caller's.
    let (found, past) = unsafe { crate::lent::<String>(state) }.with(|text| {
        zgx_script::native::areas::reactive::find_text(text, needle, match_case, limit)
    });
    for (i, &(from, to)) in found.iter().take(cap).enumerate() {
        // SAFETY: the caller's: room for `cap` pairs.
        unsafe {
            *out.add(2 * i) = from as u64;
            *out.add(2 * i + 1) = to as u64;
        }
    }
    if !more.is_null() {
        // SAFETY: the caller's.
        unsafe { *more = past };
    }
    found.len()
}
