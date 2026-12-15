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

/// Its first node's laid-out width and height into `out`, followed (Luau's
/// `ref.width` and `ref.height`, a container query): read in an effect or
/// a computed, it runs again as layout resizes the node, before the frame
/// shows, and as nodes mount and go. False while none is mounted.
///
/// # Safety
/// `r` is a live ref; `out` holds two `f32`s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_size(r: *const c_void, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let Some((w, h)) = unsafe { node_ref(r) }
        .first()
        .and_then(|n| n.observe_size())
        .map(|size| size.get())
    else {
        return false;
    };
    // SAFETY: the caller's: two floats.
    unsafe { std::ptr::copy_nonoverlapping([w, h].as_ptr(), out, 2) };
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

/// Takes the ref's first node out of the flow where layout put it, to play
/// its exit while what follows closes up: absolute in its parent (made a
/// containing block) at its offset and size, without margins, and leaving
/// (`NodeHandle::leave`: no input, no focus, not offered to assistive
/// technology) until it unmounts. False if it holds none, or one never
/// laid out (never shown: it just goes).
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_hold_out(r: *const c_void) -> bool {
    // SAFETY: the caller's.
    let Some(handle) = (unsafe { first(r) }) else {
        return false;
    };
    let Some(scene) = handle.scene() else {
        return false;
    };
    let node = handle.node();
    {
        let mut scene = scene.borrow_mut();
        if !scene.contains(node) {
            return false;
        }
        let Some(parent) = scene.parent(node) else {
            return false;
        };
        let b = scene.layout_bounds(node);
        if b == zgx::scene::Rect::default() {
            return false;
        }
        let origin = scene.layout_bounds(parent);
        let mut outer = scene.style(parent);
        if !outer.relative {
            outer.relative = true;
            scene.set_style(parent, outer);
        }
        let mut style = scene.style(node);
        let px = zgx::layout::Length::Px;
        let mut options = style.layout_options.as_deref().copied().unwrap_or_default();
        options.inset = zgx::layout::EdgeLengths {
            top: Some(px(b.y - origin.y)),
            left: Some(px(b.x - origin.x)),
            ..Default::default()
        };
        options.inset_inline = Default::default();
        options.margin = Default::default();
        options.margin_inline = Default::default();
        style.layout_options = Some(std::sync::Arc::new(options));
        style.absolute = true;
        style.margin = zgx::scene::Insets::all(0.);
        style.width = Some(b.width);
        style.height = Some(b.height);
        style.width_percent = None;
        style.height_percent = None;
        scene.set_style(node, style);
    }
    handle.leave();
    true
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
    f32: zgx_state_f32_peek;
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
/// `more` whether there were more than `limit`. Kept: the same search of
/// the same text again (a letter typed and taken back, an editor's marks of
/// the query) reads nothing again. Followed as `zgx_state_str_get` is.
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
    let kept = zgx_script::native::areas::reactive::find_text(
        // SAFETY: the caller's.
        &*unsafe { crate::lent::<String>(state) },
        needle,
        match_case,
        limit,
    );
    let (found, past) = (&kept.0, kept.1);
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

/// How many times `query` (`len` bytes) is in a text state's text, as
/// `zgx_state_str_find` finds them (at most `limit`), with none copied out;
/// `more` whether there were more than `limit`. The search is kept as
/// `zgx_state_str_find`'s (an editor's marks of the same query read nothing
/// again). Followed as `zgx_state_str_get` is.
///
/// # Safety
/// As `zgx_state_str_find`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_state_str_count(
    state: *const c_void,
    query: *const u8,
    len: usize,
    match_case: bool,
    limit: usize,
    more: *mut bool,
) -> usize {
    let needle = if query.is_null() || len == 0 {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(query, len) }
    };
    let kept = zgx_script::native::areas::reactive::find_text(
        // SAFETY: the caller's.
        &*unsafe { crate::lent::<String>(state) },
        needle,
        match_case,
        limit,
    );
    if !more.is_null() {
        // SAFETY: the caller's.
        unsafe { *more = kept.1 };
    }
    kept.0.len()
}

// What a ref's first element is beyond its box: an input's selection and
// text, a scroll view's extent, a picture of it.

/// The first element's editor, if it is an input.
///
/// # Safety
/// `r` is a live ref.
unsafe fn editor_of(r: *const c_void) -> Option<zgx::widgets::EditorHandle> {
    // SAFETY: the caller's.
    unsafe { first(r) }.and_then(|n| n.editor())
}

/// An input's selection, its anchor and focus (where the caret is) written
/// to `out`: in characters (Unicode code points from 0), or in bytes with
/// `bytes`. False for other elements.
///
/// # Safety
/// `r` is a live ref; `out` has room for two words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_selection(r: *const c_void, bytes: bool, out: *mut u64) -> bool {
    // SAFETY: the caller's.
    let Some(editor) = (unsafe { editor_of(r) }) else {
        return false;
    };
    let (anchor, focus) = editor.selection();
    let (anchor, focus) = if bytes {
        (anchor, focus)
    } else {
        let text = editor.editor.borrow();
        let chars = |byte: usize| text.slice(0..byte).chars().count();
        (chars(anchor), chars(focus))
    };
    // SAFETY: the caller's: two words.
    unsafe { *out = anchor as u64 };
    unsafe { *out.add(1) = focus as u64 };
    true
}

/// Selects an input's text from `anchor` to `focus` (equal: a caret), in
/// characters, or in bytes with `bytes` (then scrolled into view, focused or
/// not). False for other elements.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_set_selection(
    r: *const c_void,
    anchor: u64,
    focus: u64,
    bytes: bool,
) -> bool {
    // SAFETY: the caller's.
    let Some(editor) = (unsafe { editor_of(r) }) else {
        return false;
    };
    let (anchor, focus) = if bytes {
        (anchor as usize, focus as usize)
    } else {
        let held = editor.editor.borrow();
        let text = held.text();
        let byte = |chars: u64| {
            text.char_indices()
                .nth(chars as usize)
                .map_or(text.len(), |(at, _)| at)
        };
        (byte(anchor), byte(focus))
    };
    editor.set_selection(anchor, focus);
    true
}

/// Replaces an input's selection with the `len` bytes at `text`, as typing
/// them would (one step of undo): a search's Replace, a snippet. False
/// for other elements.
///
/// # Safety
/// `r` is a live ref; `text` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_replace_selection(
    r: *const c_void,
    text: *const u8,
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let (Some(editor), Some(text)) = (unsafe { editor_of(r) }, unsafe { crate::text(text, len) })
    else {
        return false;
    };
    editor.paste(text);
    true
}

/// Runs edit `edit` on an input as its key would (`zgx::text_edit::EditAction`'s
/// order: 0 left … 18 transpose), a move extending the selection with
/// `extend`: whether the selection or the text changed. False for other
/// elements, an edit past the last, and a change to a read-only field.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_edit(r: *const c_void, edit: u32, extend: bool) -> bool {
    let Some(&(_, edit)) = zgx::text_edit::EditAction::ALL.get(edit as usize) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { editor_of(r) }.is_some_and(|editor| editor.edit(edit, extend))
}

/// Bounds an input's undo and redo stacks each to `entries` steps and
/// `bytes` of the text they keep (`TextEditor::set_history_limits`): a
/// long log's field that keeps little history. False for other elements.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_history_limits(
    r: *const c_void,
    entries: u64,
    bytes: u64,
) -> bool {
    // SAFETY: the caller's.
    let Some(editor) = (unsafe { editor_of(r) }) else {
        return false;
    };
    let clamp = |n: u64| usize::try_from(n).unwrap_or(usize::MAX);
    editor
        .editor
        .borrow_mut()
        .set_history_limits(clamp(entries), clamp(bytes));
    true
}

/// Selects all of the selectable text holding the ref's first node (the
/// window's text selection, not a field's): false where none holds it.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_select_all_text(r: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { first(r) }.is_some_and(|n| n.ui().is_some_and(|ui| ui.select_all_text(n.node())))
}

/// An input's selected text, as its Copy puts on the clipboard (nothing in
/// a password field), lent to `f` (with `data` and `user`) for the call;
/// with `cut`, then deleted where the field is editable. False, `f` not
/// called, for other elements.
///
/// # Safety
/// `r` is a live ref; `f` is called with `data` and `user` during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_copy(
    r: *const c_void,
    cut: bool,
    f: crate::platform::TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(editor) = (unsafe { editor_of(r) }) else {
        return false;
    };
    let text = if cut { editor.cut() } else { editor.copy() };
    // SAFETY: the caller's.
    unsafe { f(data, user, text.as_ptr(), text.len()) };
    true
}

/// The box (x, y, width, height in the window's points) of each line an
/// input's text from `start` to `end` runs on, in order, in characters or
/// in bytes with `bytes`: the first `cap` written to `out`, how many there
/// are returned (0 for other elements).
///
/// # Safety
/// `r` is a live ref; `out` has room for `cap` boxes of four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_range_boxes(
    r: *const c_void,
    start: u64,
    end: u64,
    bytes: bool,
    out: *mut f32,
    cap: usize,
) -> usize {
    // SAFETY: the caller's.
    let Some(editor) = (unsafe { editor_of(r) }) else {
        return 0;
    };
    let (start, end) = if bytes {
        (start as usize, end as usize)
    } else {
        let held = editor.editor.borrow();
        let text = held.text();
        let byte = |chars: u64| {
            text.char_indices()
                .nth(chars as usize)
                .map_or(text.len(), |(at, _)| at)
        };
        (byte(start), byte(end))
    };
    let boxes = editor.range_boxes(start..end);
    for (i, b) in boxes.iter().take(cap).enumerate() {
        // SAFETY: the caller's: room for `cap` boxes.
        unsafe {
            std::ptr::copy_nonoverlapping([b.x, b.y, b.width, b.height].as_ptr(), out.add(i * 4), 4)
        };
    }
    boxes.len()
}

/// How far a scroll view, list or text area is scrolled along its axis and
/// how far it can go, in points, written to `out`. False for other elements.
///
/// # Safety
/// `r` is a live ref; `out` has room for two floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_scroll_info(r: *const c_void, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let Some((offset, range)) = (unsafe { first(r) }).and_then(|n| n.scroll_extent()) else {
        return false;
    };
    // SAFETY: the caller's: two floats.
    unsafe { *out = offset };
    unsafe { *out.add(1) = range };
    true
}

/// An input's text measured as if laid out `width` points wide: its widest
/// line, its width unwrapped, its height wrapped and a line's, in points,
/// and its text's revision.
#[repr(C)]
#[derive(Default)]
pub struct RawTextMetrics {
    pub width: f32,
    pub unwrapped_width: f32,
    pub wrapped_height: f32,
    pub line_height: f32,
    pub revision: u64,
}

/// An input's text measured at `width` points (`RawTextMetrics`), written to
/// `out`; false for other elements, a width not positive, or a secure
/// input.
///
/// # Safety
/// `r` is a live ref; `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_text_metrics(
    r: *const c_void,
    width: f32,
    out: *mut RawTextMetrics,
) -> bool {
    // SAFETY: the caller's.
    let Some(m) = (unsafe { editor_of(r) }).and_then(|e| e.text_metrics(width)) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe {
        *out = RawTextMetrics {
            width: m.width,
            unwrapped_width: m.unwrapped_width,
            wrapped_height: m.wrapped_height,
            line_height: m.line_height,
            revision: m.revision,
        }
    };
    true
}

/// A picture of the first element as the window last showed it, at most
/// `max_width` pixels wide: a bitmap (`zgx_bitmap_release` lets go of
/// it), or null if it isn't laid out or the host takes none (the desktop
/// host on macOS does). Native views in it show as what is under them.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_snapshot(r: *const c_void, max_width: u32) -> *const c_void {
    // SAFETY: the caller's.
    match unsafe { first(r) }.and_then(|n| n.snapshot(max_width)) {
        Some(image) => std::sync::Arc::into_raw(image).cast(),
        None => std::ptr::null(),
    }
}

/// Records the interface's frames from now (`ui.frames`): until `window_ms`
/// has passed with two frames at least (0: until zgx_frames_finish, 30 s
/// at most), then tells `done` what they came to, once, on the interface's
/// thread; with no interface shown, at once with none. A handle to end it
/// with, or let go of with zgx_frames_free.
///
/// # Safety
/// `done` may be called with `data` and `user` until it has been, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_frames_begin(
    window_ms: f64,
    done: zgx_script::native::areas::reactive::FramesFn,
    data: *mut c_void,
    user: *mut c_void,
) -> *const zgx_script::native::areas::reactive::FrameMeasure {
    // SAFETY: the caller's.
    Rc::into_raw(unsafe {
        zgx_script::native::areas::reactive::frames_begin(window_ms, done, data, user)
    })
}

/// Ends the measure now (its `done` hears what it has) and lets go of it.
///
/// # Safety
/// `measure` came from zgx_frames_begin, not yet let go of.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_frames_finish(
    measure: *const zgx_script::native::areas::reactive::FrameMeasure,
) {
    // SAFETY: the caller's.
    let measure = unsafe { Rc::from_raw(measure) };
    measure.finish();
}

/// Lets go of the measure, which runs on to its window.
///
/// # Safety
/// As zgx_frames_finish.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_frames_free(
    measure: *const zgx_script::native::areas::reactive::FrameMeasure,
) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(measure) });
}

/// The value the nearest node above provided under `name` (`extra::PROVIDE`),
/// read in a component's build (`kind::COMPONENT`); false when none did.
///
/// # Safety
/// `name` is `len` bytes, live for the call; `out` is writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_use_context(name: *const u8, len: usize, out: *mut u64) -> bool {
    // SAFETY: the caller's.
    let Some(name) = (unsafe { crate::text(name, len) }) else {
        return false;
    };
    let Some(value) = zgx_script::native::areas::reactive::use_context(name) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { *out = value };
    true
}

// Persisted states (`ui.persist`): each key one JSON file in the app's
// storage, read as it is first asked for, saved within 250 ms of a change,
// off the interface's thread.

/// Where this thread's persisted states are saved from now on: the
/// platform's directory for application `app_id`'s data (`~/Library/
/// Application Support/<id>`, `%APPDATA%\\<id>`, `$XDG_DATA_HOME/<id>`), or,
/// with no id, `dir` itself; neither: nowhere (they last until the app
/// quits). False for an id that isn't one name.
///
/// # Safety
/// `app_id` and `dir` are as long as they say, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_persist_storage(
    app_id: *const u8,
    app_id_len: usize,
    dir: *const u8,
    dir_len: usize,
) -> bool {
    // SAFETY: the caller's.
    let (app_id, dir) = unsafe { (crate::text(app_id, app_id_len), crate::text(dir, dir_len)) };
    let to = match (
        app_id.filter(|a| !a.is_empty()),
        dir.filter(|d| !d.is_empty()),
    ) {
        (Some(id), _) => match zgx_script::app_data_dir(id) {
            Some(dir) => Some(dir),
            None => return false,
        },
        (None, Some(dir)) => Some(dir.into()),
        (None, None) => None,
    };
    zgx_script::native::areas::reactive::persist_dir(to);
    true
}

macro_rules! persisted {
    ($($ty:ty: $new:ident;)*) => {$(
        #[doc = concat!("The `", stringify!($ty), "` state saved under `key`: its file's value the")]
        /// first time it is asked for (`initial` with none), the same state
        /// after; what it is set to is saved. Null if `key` holds a state
        /// of another type.
        ///
        /// # Safety
        /// `runtime` is live; `key` is `len` bytes, live for the call.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $new(
            runtime: *const Runtime,
            key: *const u8,
            len: usize,
            initial: $ty,
        ) -> *const c_void {
            // SAFETY: the caller's.
            let (runtime, key) = unsafe { (&*runtime, crate::text(key, len).unwrap_or("")) };
            zgx_script::native::areas::reactive::persisted(runtime, key, initial)
                .map_or(std::ptr::null(), |state| state.into_raw().cast())
        }
    )*};
}
persisted! {
    i64: zgx_persist_int;
    f64: zgx_persist_num;
    bool: zgx_persist_bool;
}

/// The text state saved under `key` (`initial` the `initial_len` bytes at
/// `initial`), as [`zgx_persist_int`].
///
/// # Safety
/// `runtime` is live; `key` and `initial` are as long as they say, live
/// for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_persist_str(
    runtime: *const Runtime,
    key: *const u8,
    len: usize,
    initial: *const u8,
    initial_len: usize,
) -> *const c_void {
    // SAFETY: the caller's.
    let (runtime, key) = unsafe { (&*runtime, crate::text(key, len).unwrap_or("")) };
    // SAFETY: the caller's.
    let initial =
        String::from_utf8_lossy(unsafe { crate::bytes(initial, initial_len) }).into_owned();
    zgx_script::native::areas::reactive::persisted(runtime, key, initial)
        .map_or(std::ptr::null(), |state| state.into_raw().cast())
}

/// Saves the persisted states that changed now, returning once they are
/// on disk (an app's quit saves them as well).
#[unsafe(no_mangle)]
pub extern "C" fn zgx_persist_save() {
    zgx_script::native::areas::reactive::save_persisted();
}

// What a Rust component reads of its node (`NodeHandle`'s), through a ref's
// first mounted node.

/// Whether `other`'s first node lies inside `r`'s (a descendant, not the
/// node itself), in the same window.
///
/// # Safety
/// `r` and `other` are live refs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_holds(r: *const c_void, other: *const c_void) -> bool {
    // SAFETY: the caller's.
    match unsafe { (first(r), first(other)) } {
        (Some(r), Some(other)) => r.holds(&other),
        _ => false,
    }
}

/// Whether a text field holds keyboard focus in the ref's interface: a
/// bare-key shortcut (`j`, `k`) gives way to typing then.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_editing(r: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { first(r) }.is_some_and(|n| n.editing())
}

/// Whether assistive technology reads the ref's interface now: read in a
/// computed value or an effect, followed as a reader starts and stops.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_assistive(r: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { node_ref(r) }
        .first()
        .and_then(|n| n.observe_assistive_technology())
        .is_some_and(|reading| reading.get())
}

/// The refresh period of the display the ref's interface shows on, in
/// milliseconds (0 while none shows): how often what arrives from
/// elsewhere is worth reading for a frame.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_refresh_ms(r: *const c_void) -> f64 {
    // SAFETY: the caller's.
    unsafe { first(r) }
        .and_then(|n| n.refresh_interval())
        .map_or(0., |d| d.as_secs_f64() * 1000.)
}

/// Where the pointer last was over the ref's window (where it stays while
/// locked), in points, into `out` (two floats); false outside it.
///
/// # Safety
/// `r` is a live ref; `out` has room for two floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_pointer(r: *const c_void, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let Some((x, y)) = unsafe { first(r) }.and_then(|n| n.pointer()) else {
        return false;
    };
    // SAFETY: the caller's: two floats.
    unsafe { std::ptr::copy_nonoverlapping([x, y].as_ptr(), out, 2) };
    true
}

/// The ref's first node's world bounds (x, y, width, height) into `out`,
/// followed: a computed value or an effect reading them runs again after
/// a frame's layout moves or resizes the node. False while none is
/// mounted.
///
/// # Safety
/// `r` is a live ref; `out` has room for four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_layout_bounds(r: *const c_void, out: *mut f32) -> bool {
    // SAFETY: the caller's.
    let Some(bounds) = unsafe { node_ref(r) }
        .first()
        .and_then(|n| n.observe_bounds())
    else {
        return false;
    };
    let b = bounds.get();
    // SAFETY: the caller's: four floats.
    unsafe { std::ptr::copy_nonoverlapping([b.x, b.y, b.width, b.height].as_ptr(), out, 4) };
    true
}

/// A number that changes when text's geometry may have (the window's scale
/// factor, the font backend), followed: for what measures text by device
/// pixels, to measure again. 0 while the ref holds no node.
///
/// # Safety
/// `r` is a live ref.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_text_geometry(r: *const c_void) -> u64 {
    // SAFETY: the caller's.
    unsafe { node_ref(r) }
        .first()
        .and_then(|n| n.observe_text_geometry())
        .map_or(0, |s| s.get())
}

/// Calls `f` (with `data` and `user`) once after the next frame's layout,
/// before that frame is drawn: for reading where a change just put things.
/// False if the ref holds no node.
///
/// # Safety
/// `r` is a live ref; `f` may be called with `data` and `user` until then.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_after_layout(
    r: *const c_void,
    f: Callback,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(n) = (unsafe { first(r) }) else {
        return false;
    };
    // SAFETY: the caller's.
    n.after_layout(move || unsafe { f(data, user) });
    true
}

/// Calls `f` (with `data` and `user`) after every layout pass that changes
/// the layout (not frames that only move, fade or scroll), until the ref's
/// first node is removed. False if the ref holds no node.
///
/// # Safety
/// `r` is a live ref; `f` may be called with `data` and `user` while the
/// node is mounted.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_ref_on_layout(
    r: *const c_void,
    f: Callback,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let Some(n) = (unsafe { first(r) }) else {
        return false;
    };
    // SAFETY: the caller's.
    n.on_layout(move || unsafe { f(data, user) });
    true
}

/// Calls `f` (with `data` and `user`), what it reads not followed by the
/// computed value or effect running it.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_untracked(
    runtime: *const Runtime,
    f: Callback,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    unsafe { &*runtime }.untracked(|| unsafe { f(data, user) });
}

/// Runs what waits to follow the states set so far now, even inside a
/// batch (React's `flushSync`): for code about to read what an effect
/// writes.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_settle(runtime: *const Runtime) {
    // SAFETY: the caller's.
    unsafe { &*runtime }.settle();
}
