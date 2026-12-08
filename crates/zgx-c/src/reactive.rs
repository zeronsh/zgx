//! The C functions of zgx's `reactive` area (`zgx_script::native::areas::reactive`):
//! declared in `include/zgx_reactive.h`, called from `bindings/odin/zgx/reactive.odin`.
//!
//! Effects (`ui.effect`), batches (`ui.batch`), timers (`ui.every`,
//! `ui.after`), the time (`ui.now`) and refs (`ui.ref`: the mounted nodes
//! that hold one, focused, measured and scrolled to through it).
use crate::Runtime;
use std::{ffi::c_void, rc::Rc, time::Duration};
use zgx::compose::{RowAlign, ScrollIntoView};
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
