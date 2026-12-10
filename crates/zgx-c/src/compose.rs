//! Composition: owners adding at the elements selectors name, from C and
//! Odin. What a script owner's entries hold drops by the script side
//! (`zgx_script`'s `ScriptOnly`), so an app composing natively links none of
//! the script engine.
use crate::{View, take_view, text};
use std::ffi::c_void;
use zgx::reactive::Runtime;

// Composition: owners adding at the elements selectors name (an element's
// `extra::ID`, `CLASS`, `HOOK`, `ROLE`, `LABEL`, marked `flag::NAMED`), at
// once wherever they are mounted, trees built before the first owner
// included, and in every script host on the runtime.

/// Done.
pub const COMPOSE_OK: i32 = 0;
/// The owner was taken back (`zgx_retract`), or is no owner.
pub const COMPOSE_STALE_OWNER: i32 = -1;
/// The target is no selector (or not UTF-8).
pub const COMPOSE_BAD_TARGET: i32 = -2;
/// What is filtered is none of the props this function filters (or not
/// UTF-8).
pub const COMPOSE_BAD_PROP: i32 = -3;
/// It panicked inside zgx: nothing changed.
pub const COMPOSE_FAILED: i32 = -4;

/// What a contribution shows: a view `zgx_view_build` made, built each
/// time an element it goes at mounts.
pub type BuildFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> *mut View;
/// Lets go of a contribution's or a filter's data: called once, as what
/// it belongs to is taken back or its runtime ends.
pub type FreeFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void);
/// A text prop passed through: `text` as it is (UTF-8, `len` long, live for
/// the call); `zgx_text_out_set(out, …)` gives what it becomes (else it
/// stays).
pub type FilterTextFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    text: *const u8,
    len: usize,
    out: *mut TextOut,
);
/// A yes-or-no prop passed through: what it becomes.
pub type FilterBoolFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, value: bool) -> bool;

/// A number prop (a style: `opacity`, `p`, `w`…) passed through: `value`
/// as it is, a native tree's element's read back (NaN where it has none);
/// what it becomes.
pub type FilterNumberFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, value: f64) -> f64;
/// A handler (`on_click`…) passed through: whether the element's runs, with
/// what it was called with.
pub type FilterHandlerFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> bool;

/// Where a text filter puts what the text becomes.
pub struct TextOut(Option<String>);

/// A list's items passed through: its words as they are (`n` of them, live
/// for the call); `zgx_items_out_set(out, …)` gives what shows, in order
/// (else it stays).
pub type FilterItemsFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    words: *const u64,
    n: usize,
    out: *mut ItemsOut,
);
/// Where an items filter puts the words that show.
pub struct ItemsOut(Option<Vec<u64>>);

/// `zgx_contribute`'s place that wraps the element.
const WRAP: u32 = 6;

/// A caller's data, let go of (its `FreeFn`) once, as what holds it drops.
struct Held {
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
}
impl Drop for Held {
    fn drop(&mut self) {
        if let Some(free) = self.free {
            // SAFETY: the caller's: its data, let go of once.
            unsafe { free(self.data, self.user) }
        }
    }
}

fn composition(runtime: *const Runtime) -> zgx_script::Composition {
    // SAFETY: the caller's.
    zgx_script::Composition::of(unsafe { &*runtime })
}
/// Owner `raw` of `runtime`, lent: the caller's number keeps it, so the
/// handle never drops (a panic in `f` takes nothing back). Its code, or
/// `COMPOSE_STALE_OWNER` for a number no owner of `runtime`'s has.
fn with_owner(
    runtime: *const Runtime,
    raw: u64,
    f: impl FnOnce(&zgx_script::Owner) -> Result<(), zgx_script::ComposeError>,
) -> i32 {
    match zgx_script::Owner::from_raw(&composition(runtime), raw) {
        Some(owner) => code(f(&std::mem::ManuallyDrop::new(owner))),
        None => COMPOSE_STALE_OWNER,
    }
}
fn code(result: Result<(), zgx_script::ComposeError>) -> i32 {
    match result {
        Ok(()) => COMPOSE_OK,
        Err(zgx_script::ComposeError::BadTarget(_)) => COMPOSE_BAD_TARGET,
        Err(zgx_script::ComposeError::BadProp(_)) => COMPOSE_BAD_PROP,
    }
}
/// `f`'s code, or `COMPOSE_FAILED` if it panicked (never across the call).
fn guarded(f: impl FnOnce() -> i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(COMPOSE_FAILED)
}

/// A new owner on `runtime`, named `name` (owners of one priority apply in
/// their names' order): its number, never given again. 0 if `name` isn't
/// UTF-8.
///
/// # Safety
/// `runtime` is live; `name` is `len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_owner_new(
    runtime: *const Runtime,
    name: *const u8,
    len: usize,
) -> u64 {
    // SAFETY: the caller's.
    let Some(name) = (unsafe { text(name, len) }) else {
        return 0;
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        composition(runtime).owner(name).raw()
    }))
    .unwrap_or(0)
}

/// What `build` makes, added `place` (0 before, 1 after, 2 in place of,
/// 3 as the first child of, 4 as the last child of) each element `target`
/// names (`#id`, `.class`, `hook:name`, `role:button "Save"`), among other
/// owners' by `priority` (lower first); 5 removes the element (`build` is
/// never called; in a tree another language built, made once, it is
/// hidden, and shows again as the owner is taken back); 6 wraps it: what
/// `build` makes holds the element where its tree has a `kind::ORIGINAL`
/// node, and wraps stack by `priority`, the lowest innermost, the element
/// moved between them as they come and go, its state kept (a null view
/// leaves it unwrapped). Applies at once
/// where it is mounted, at any owner's elements but this one's, and never
/// inside what it built. `free`, if given, is called with `data` and
/// `user` once, as the owner is taken back or the runtime ends. A code:
/// `COMPOSE_OK`, `COMPOSE_STALE_OWNER`, `COMPOSE_BAD_TARGET` (nothing
/// changed; `free` is called at once).
///
/// # Safety
/// `runtime` is live; `target` is `len` bytes, live for the call; `build`
/// may be called with `data` and `user` until `free` is.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_contribute(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    place: u32,
    priority: i32,
    build: BuildFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let Some(target) = (unsafe { text(target, len) }) else {
        return COMPOSE_BAD_TARGET;
    };
    if place == WRAP {
        return guarded(|| {
            with_owner(runtime, owner, |o| {
                o.contribute(
                    target,
                    zgx_script::Placement::Wrap,
                    priority,
                    move |element: View| {
                        let held = &held;
                        // SAFETY: the caller's: live until `free`.
                        let wrapper = unsafe { build(held.data, held.user) };
                        if wrapper.is_null() {
                            return element;
                        }
                        // SAFETY: the caller's: `zgx_view_build`'s, taken once.
                        zgx_script::native::around(element, unsafe { take_view(wrapper) })
                    },
                )
            })
        });
    }
    let place = match place {
        0 => zgx_script::Placement::Before,
        1 => zgx_script::Placement::After,
        3 => zgx_script::Placement::Prepend,
        4 => zgx_script::Placement::Append,
        5 => zgx_script::Placement::Remove,
        _ => zgx_script::Placement::Replace,
    };
    guarded(|| {
        with_owner(runtime, owner, |o| {
            o.contribute(target, place, priority, move || {
                let held = &held;
                // SAFETY: the caller's: live until `free`.
                unsafe { take_view(build(held.data, held.user)) }
            })
        })
    })
}

/// Text prop `prop` (`text`, `label`, `tooltip`, `class`, a style written
/// as text: a colour's `#rrggbbaa`, `50%`, or `order`: the children's keys,
/// each its id or else its place from 1, apart by spaces, given back in the
/// order they go) of each element `target` names passed through `f`, after
/// the filters before it by `priority`; where it has none, `f` is given
/// empty text. As `zgx_contribute`, with `COMPOSE_BAD_PROP` for another
/// prop. Every element takes them, a native tree's too, its own value read
/// back.
///
/// # Safety
/// As `zgx_contribute`'s; `prop` is `prop_len` bytes, live for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_filter_text(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    prop: *const u8,
    prop_len: usize,
    priority: i32,
    f: FilterTextFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let (Some(target), prop) = (unsafe { text(target, len) }, unsafe {
        text(prop, prop_len)
    }) else {
        return COMPOSE_BAD_TARGET;
    };
    let Some(prop) = prop.filter(|prop| {
        !matches!(*prop, "hidden" | "disabled" | "items") && !prop.starts_with("on_")
    }) else {
        return COMPOSE_BAD_PROP;
    };
    guarded(|| {
        with_owner(runtime, owner, |o| {
            o.filter(target, prop, priority, move |value| {
                if let zgx_script::Value::List(keys) = &value {
                    return order_through(keys, |text, out| {
                        let held = &held;
                        // SAFETY: the caller's: live until `free`.
                        unsafe { f(held.data, held.user, text.as_ptr(), text.len(), out) }
                    });
                }
                let text = match &value {
                    zgx_script::Value::Str(text) => &**text,
                    zgx_script::Value::Nil => "",
                    _ => return value,
                };
                let held = &held;
                let mut out = TextOut(None);
                // SAFETY: the caller's: live until `free`.
                unsafe { f(held.data, held.user, text.as_ptr(), text.len(), &mut out) };
                match out.0 {
                    Some(text) => zgx_script::Value::Str(text.into()),
                    None => value,
                }
            })
        })
    })
}

/// `order`'s keys (ids, or places from 1) as text apart by spaces, through
/// `f`; what comes back, each word the key it names (an id before a place).
fn order_through(keys: &zgx_script::List, f: impl FnOnce(&str, &mut TextOut)) -> zgx_script::Value {
    use zgx_script::Value;
    let key = |key: &Value| match key {
        Value::Str(id) => id.to_string(),
        Value::Num(at) => format!("{at}"),
        other => other.to_string(),
    };
    let text: Vec<String> = keys.iter().map(key).collect();
    let mut out = TextOut(None);
    f(&text.join(" "), &mut out);
    let Some(back) = out.0 else {
        return Value::List(keys.clone());
    };
    let picked: Vec<Value> = back
        .split_whitespace()
        .filter_map(|word| {
            let at = text.iter().position(|k| k == word)?;
            Some(keys.get(at)?.clone())
        })
        .collect();
    Value::List(picked.as_slice().into())
}

/// Yes-or-no prop `prop` (`hidden` or `disabled`) of each element `target`
/// names passed through `f`. As `zgx_filter_text`.
///
/// # Safety
/// As `zgx_filter_text`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_filter_bool(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    prop: *const u8,
    prop_len: usize,
    priority: i32,
    f: FilterBoolFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let (Some(target), prop) = (unsafe { text(target, len) }, unsafe {
        text(prop, prop_len)
    }) else {
        return COMPOSE_BAD_TARGET;
    };
    let Some(prop @ ("hidden" | "disabled")) = prop else {
        return COMPOSE_BAD_PROP;
    };
    guarded(|| {
        with_owner(runtime, owner, |o| {
            o.filter(target, prop, priority, move |value| match value {
                zgx_script::Value::Bool(on) => {
                    let held = &held;
                    // SAFETY: the caller's: live until `free`.
                    zgx_script::Value::Bool(unsafe { f(held.data, held.user, on) })
                }
                other => other,
            })
        })
    })
}

/// Number prop `prop` (a style: `opacity`, `p`, `w`…) of each element
/// `target` names passed through `f`. As `zgx_filter_text`.
///
/// # Safety
/// As `zgx_filter_text`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_filter_number(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    prop: *const u8,
    prop_len: usize,
    priority: i32,
    f: FilterNumberFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let (Some(target), prop) = (unsafe { text(target, len) }, unsafe {
        text(prop, prop_len)
    }) else {
        return COMPOSE_BAD_TARGET;
    };
    let Some(prop) = prop.filter(|prop| {
        !matches!(
            *prop,
            "text" | "label" | "tooltip" | "class" | "hidden" | "disabled" | "items" | "order"
        ) && !prop.starts_with("on_")
    }) else {
        return COMPOSE_BAD_PROP;
    };
    guarded(|| {
        with_owner(runtime, owner, |o| {
            o.filter(target, prop, priority, move |value| {
                let given = match value {
                    zgx_script::Value::Num(n) => n,
                    zgx_script::Value::Nil => f64::NAN,
                    other => return other,
                };
                let held = &held;
                // SAFETY: the caller's: live until `free`.
                zgx_script::Value::Num(unsafe { f(held.data, held.user, given) })
            })
        })
    })
}

/// Handler `prop` (`on_click`…) of each element `target` names passed
/// through `f`: as it is called, the element's runs, with what it was
/// called with, if `f` says so: any of the 17 (`on_click`, `on_press`,
/// `on_key`, `on_hover`…). As `zgx_filter_text`.
///
/// # Safety
/// As `zgx_filter_text`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_filter_handler(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    prop: *const u8,
    prop_len: usize,
    priority: i32,
    f: FilterHandlerFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let (Some(target), prop) = (unsafe { text(target, len) }, unsafe {
        text(prop, prop_len)
    }) else {
        return COMPOSE_BAD_TARGET;
    };
    let Some(prop) = prop.filter(|prop| prop.starts_with("on_")) else {
        return COMPOSE_BAD_PROP;
    };
    guarded(|| {
        with_owner(runtime, owner, |o| {
            o.filter(target, prop, priority, move |args| {
                let held = &held;
                // SAFETY: the caller's: live until `free`.
                match unsafe { f(held.data, held.user) } {
                    true => args,
                    false => zgx_script::Value::Nil,
                }
            })
        })
    })
}

/// What a list shows of its items (`items`) at each element `target` names:
/// its words passed through `f`, after the filters before it by
/// `priority`. A native tree's list gives its words (its items', its keys,
/// or its places from 0); a script's list its numbers where every item is
/// a whole number from 0, else its items' places from 0, those `f` gives
/// back shown in that order. As `zgx_contribute`.
///
/// # Safety
/// As `zgx_contribute`'s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_filter_items(
    runtime: *const Runtime,
    owner: u64,
    target: *const u8,
    len: usize,
    priority: i32,
    f: FilterItemsFn,
    data: *mut c_void,
    user: *mut c_void,
    free: Option<FreeFn>,
) -> i32 {
    use zgx_script::Value;
    let held = Held { data, user, free };
    // SAFETY: the caller's.
    let Some(target) = (unsafe { text(target, len) }) else {
        return COMPOSE_BAD_TARGET;
    };
    let word = |v: &Value| match v {
        Value::Num(n) if n.is_finite() && *n >= 0. && n.fract() == 0. => Some(*n as u64),
        _ => None,
    };
    guarded(|| {
        with_owner(runtime, owner, |o| {
            o.filter(target, "items", priority, move |value| {
                let Value::List(items) = &value else {
                    return value;
                };
                let words: Option<Vec<u64>> = items.iter().map(word).collect();
                let (words, numbers) = match words {
                    Some(words) => (words, true),
                    None => ((0..items.len() as u64).collect(), false),
                };
                let mut out = ItemsOut(None);
                let held = &held;
                // SAFETY: the caller's: live until `free`.
                unsafe { f(held.data, held.user, words.as_ptr(), words.len(), &mut out) };
                let Some(back) = out.0 else {
                    return value;
                };
                let shown: Vec<Value> = match numbers {
                    true => back.iter().map(|&w| Value::Num(w as f64)).collect(),
                    false => back
                        .iter()
                        .filter_map(|&at| items.get(at as usize).cloned())
                        .collect(),
                };
                Value::List(shown.as_slice().into())
            })
        })
    })
}

/// What `zgx_filter_items`' filter gives: the `n` words at `words` (copied),
/// shown in that order.
///
/// # Safety
/// `out` is the one the filter was called with; `words` holds `n`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_items_out_set(out: *mut ItemsOut, words: *const u64, n: usize) {
    let words = match n {
        0 => Vec::new(),
        // SAFETY: the caller's.
        _ => unsafe { std::slice::from_raw_parts(words, n) }.to_vec(),
    };
    // SAFETY: the caller's.
    unsafe { &mut *out }.0 = Some(words);
}

/// What `zgx_text_out_set`'s filter gives: `text` (UTF-8, `len` long, copied).
/// Text that isn't UTF-8 leaves it as it was.
///
/// # Safety
/// `out` is the one the filter was called with; `text` is `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_text_out_set(out: *mut TextOut, text_at: *const u8, len: usize) {
    // SAFETY: the caller's.
    if let Some(text) = unsafe { text(text_at, len) } {
        // SAFETY: the caller's.
        unsafe { &mut *out }.0 = Some(text.to_owned());
    }
}

/// Owner `owner`'s additions taken back at once, wherever they show, its
/// data let go of (`free`), and the owner ended: later calls with it are
/// `COMPOSE_STALE_OWNER`, as this one is for an owner already ended.
///
/// # Safety
/// `runtime` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_retract(runtime: *const Runtime, owner: u64) -> i32 {
    guarded(
        || match zgx_script::Owner::from_raw(&composition(runtime), owner) {
            Some(owner) => {
                owner.retract();
                COMPOSE_OK
            }
            None => COMPOSE_STALE_OWNER,
        },
    )
}
