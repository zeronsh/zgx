//! anime for an app's interface (Odin's, C's): `animate` and the
//! animations it makes, played by the engine scripts' are (`crate::anime`):
//! every frame stepped in Rust, nothing asked of the app but the callbacks
//! it gave.
//!
//! An app's elements are anime's by their id and classes (`ui.id`,
//! `ui.class`): from its first animation, as Luau's named elements always
//! are. Until then they cost nothing (no engine, no element), and the
//! trees built before it are built again once with them
//! (`native::kept`).
use crate::anime::{
    Engine,
    build::{self, Ctx, Params},
    engine::{Builder, Clip},
    param::{AppFn, AppHost, AppTable, ClipOwner, Func, P, Targets, Tbl},
    target::Target,
};
use crate::element::{Element, Elements};
use crate::native::{RawNode, RawProp, extra, kind, str_of, tag};
use std::{cell::RefCell, ffi::c_void, rc::Rc};
use zgx::compose::View;

/// The engine of the interface shown, and the token its animations live by.
struct Shown {
    host: u64,
    engine: Rc<Engine>,
    app: Rc<AppHost>,
}
thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

/// The interface shown's engine and what owns its animations, made as an
/// app first animates.
pub(crate) fn engine() -> Result<(Rc<Engine>, ClipOwner), String> {
    let host = super::super::reactive::host();
    let found = SHOWN.with(|s| {
        s.borrow()
            .as_ref()
            .filter(|s| s.host == host)
            .map(|s| (s.engine.clone(), ClipOwner::App(Rc::downgrade(&s.app))))
    });
    if let Some(found) = found {
        return Ok(found);
    }
    let shown = super::super::reactive::shown().ok_or("no interface shows yet")?;
    let elements = Rc::new(Elements::default());
    let engine = Engine::new(&shown.runtime, elements.clone());
    let weak = Rc::downgrade(&engine);
    elements.set_wake(Rc::new(move || {
        if let Some(engine) = weak.upgrade() {
            engine.wake();
        }
    }));
    if let (Some(tasks), Some(frames)) = (shown.tasks, shown.frames) {
        tasks.spawn(engine.clone().run(frames));
    }
    let app = Rc::new(AppHost {
        report: Box::new(|error| eprintln!("zgx: {error}")),
    });
    let owner = ClipOwner::App(Rc::downgrade(&app));
    SHOWN.with(|s| {
        *s.borrow_mut() = Some(Shown {
            host,
            engine: engine.clone(),
            app,
        })
    });
    thread_local! {
        static FORGETS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if !FORGETS.with(|f| f.replace(true)) {
        super::super::reactive::on_unhost(forget);
    }
    crate::native::animate_on(&ANIMATING);
    // Trees built before now are built again, their named elements anime's.
    crate::registry::made_signal(&shown.runtime).update(|n| *n += 1);
    Ok((engine, owner))
}
/// Lets go of interface `host`'s engine and animations as it goes.
fn forget(host: u64) {
    let gone = SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        match s.as_ref() {
            Some(shown) if shown.host == host => s.take(),
            _ => None,
        }
    });
    drop(gone);
}

/// How a native tree's named elements become anime's (`native::made`).
pub(crate) struct Animating {
    pub element: unsafe fn(View, &RawNode, &[RawProp]) -> View,
}
static ANIMATING: Animating = Animating { element };

/// `view` as an element anime animates, if its node has an id or classes.
///
/// # Safety
/// `own`'s texts are live for the call.
unsafe fn element(view: View, raw: &RawNode, own: &[RawProp]) -> View {
    let mut id = None;
    let mut classes: Vec<Rc<str>> = Vec::new();
    for p in own.iter().filter(|p| p.tag == tag::STR) {
        match p.prop {
            // SAFETY: the caller's.
            extra::ID => id = Some(Rc::from(unsafe { str_of(p) })),
            // SAFETY: the caller's.
            extra::CLASS => classes.push(Rc::from(unsafe { str_of(p) })),
            _ => {}
        }
    }
    if id.is_none() && classes.is_empty() {
        return view;
    }
    let Some(shown) = super::super::reactive::shown() else {
        return view;
    };
    let tag = match raw.kind {
        kind::ROW => "row",
        kind::DIV => "div",
        kind::TEXT => "text",
        kind::BUTTON => "button",
        kind::LIST => "list",
        kind::INPUT => "input",
        _ => "column",
    };
    let element = Element::new(&shown.runtime, id, classes.into(), tag);
    let styled = element.clone();
    view.reactive_style(move || crate::lower::with_animated(&styled, Vec::new()))
        .on_mount(move |handle| {
            let elements = SHOWN.with(|s| s.borrow().as_ref().map(|s| s.engine.elements.clone()));
            if let Some(elements) = elements {
                elements.register(&element, handle.clone());
            }
        })
}

/// `animate(targets, params)` for an app: what it animates found by
/// `selectors` as it first plays (elements mount after the call).
pub(crate) fn animate(selectors: &str, params: Tbl) -> Result<Rc<Clip>, String> {
    let (engine, owner) = engine()?;
    let ctx = Ctx {
        script: None,
        engine: engine.clone(),
    };
    let (timing, callbacks, id) = {
        let p = Params::new(&params, None);
        (
            build::timing(&ctx, &p)?,
            build::callbacks(&p),
            p.get(&["id"]),
        )
    };
    let autoplay = timing.autoplay;
    let targets = Targets::Selectors(Rc::from(selectors));
    let snaps = ["x", "y", "translateX", "translateY"]
        .iter()
        .any(|key| params.has(key));
    let own = params.clone();
    let builder: Builder = Box::new(move |clip| {
        let engine = clip.engine().ok_or("the interface went")?;
        let ctx = Ctx {
            script: None,
            engine,
        };
        let found = build::targets(&ctx, &targets)?;
        let compiled = build::compile(&ctx, &found, &Params::new(&own, None), &|_, _, _| None)?;
        *clip.tracks.borrow_mut() = compiled.tracks;
        clip.timing.borrow_mut().iteration = compiled.iteration;
        Ok(())
    });
    let clip = Clip::new(&engine, owner, timing, Some(builder));
    clip.snaps.set(snaps);
    *clip.callbacks.borrow_mut() = Rc::new(callbacks);
    if let P::Str(id) = id {
        *clip.label.borrow_mut() = Some(id.to_string());
    }
    if autoplay {
        clip.start();
        clip.prime();
    }
    Ok(clip)
}

/// `utils.set(targets, props)` for an app: `props` applied now.
pub(crate) fn set(selectors: &str, props: Tbl) -> Result<(), String> {
    let (engine, _) = engine()?;
    let ctx = Ctx {
        script: None,
        engine,
    };
    let found: Vec<Target> = build::targets(&ctx, &Targets::Selectors(Rc::from(selectors)))?;
    crate::anime::api::set(&ctx, &found, &props)
}

// The C ABI's (`zgx-c`'s `zgx_animate` and the rest).

/// A parameter's value, as `zgx_anime_put` takes it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawValue {
    /// What it is: one of [`value`].
    pub tag: u32,
    /// A number, or a boolean (0 false).
    pub num: f64,
    /// A text, `len` bytes (copied).
    pub text: *const u8,
    pub len: usize,
    /// A table (`value::TABLE`, taken), or a function.
    pub ptr: *const c_void,
    pub data: *mut c_void,
    pub user: *mut c_void,
}
/// What a [`RawValue`] is.
pub mod value {
    pub const NIL: u32 = 0;
    pub const BOOL: u32 = 1;
    pub const NUM: u32 = 2;
    pub const TEXT: u32 = 3;
    /// A table from `table_new` (taken).
    pub const TABLE: u32 = 4;
    /// A callback, `ptr` a [`super::ClipFn`].
    pub const CALLBACK: u32 = 5;
    /// An ease or a modifier, `ptr` a [`super::NumFn`].
    pub const NUM_FN: u32 = 6;
    /// A value per target, `ptr` a [`super::TargetFn`].
    pub const TARGET_FN: u32 = 7;
}
/// A callback: the animation it's about (lent for the call).
pub type ClipFn =
    unsafe extern "C" fn(animation: *const c_void, data: *mut c_void, user: *mut c_void);
/// An ease or a modifier: a number to a number.
pub type NumFn = unsafe extern "C" fn(n: f64, data: *mut c_void, user: *mut c_void) -> f64;
/// A value for target `index` of `count`, written to `out` (its text read
/// at once).
pub type TargetFn = unsafe extern "C" fn(
    index: u32,
    count: u32,
    out: *mut RawValue,
    data: *mut c_void,
    user: *mut c_void,
);

/// A table of parameters, filled by [`table_put`] and taken by
/// [`animate_raw`] (or a table it's put in).
#[doc(hidden)]
pub fn table_new() -> *mut c_void {
    Box::into_raw(Box::<AppTable>::default()).cast()
}
/// Lets go of a table nothing took.
///
/// # Safety
/// `table` came from [`table_new`], never taken.
#[doc(hidden)]
pub unsafe fn table_free(table: *mut c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(table.cast::<AppTable>()) });
}
/// Sets `key` (`key_len` bytes; none, null: the next of its list) to `v`.
///
/// # Safety
/// `table` came from [`table_new`] and is not taken; `key` and `v`'s text
/// are live for the call; a table `v` holds is taken; a function `v` holds
/// may be called with its `data` and `user` as long as what it is put in.
#[doc(hidden)]
pub unsafe fn table_put(table: *mut c_void, key: *const u8, key_len: usize, v: &RawValue) {
    // SAFETY: the caller's.
    let table = unsafe { &mut *table.cast::<AppTable>() };
    // SAFETY: the caller's.
    let v = unsafe { param(v) };
    if key.is_null() {
        table.seq.push(v);
    } else {
        // SAFETY: the caller's.
        let key = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(key, key_len) });
        match table.keys.iter_mut().find(|(k, _)| **k == *key) {
            Some((_, was)) => *was = v,
            None => table.keys.push((Rc::from(&*key), v)),
        }
    }
}
/// `v` as a parameter.
///
/// # Safety
/// As [`table_put`]'s.
unsafe fn param(v: &RawValue) -> P {
    let text = || {
        if v.text.is_null() {
            Rc::from("")
        } else {
            // SAFETY: the caller's.
            Rc::from(&*String::from_utf8_lossy(unsafe {
                std::slice::from_raw_parts(v.text, v.len)
            }))
        }
    };
    let (data, user) = (v.data, v.user);
    match v.tag {
        value::BOOL => P::Bool(v.num != 0.),
        value::NUM => P::Num(v.num),
        value::TEXT => P::Str(text()),
        value::TABLE if !v.ptr.is_null() => {
            // SAFETY: the caller's: a table from `table_new`, taken.
            let table = unsafe { Box::from_raw(v.ptr.cast_mut().cast::<AppTable>()) };
            P::Table(Tbl::App(Rc::from(table)))
        }
        value::CALLBACK if !v.ptr.is_null() => {
            // SAFETY: a function of this type, the caller's.
            let f = unsafe { std::mem::transmute::<*const c_void, ClipFn>(v.ptr) };
            P::Func(Func::App(Rc::new(AppFn::Clip(Box::new(move |clip| {
                // SAFETY: the caller's; the animation lent for the call.
                unsafe { f(Rc::as_ptr(clip).cast(), data, user) }
            })))))
        }
        value::NUM_FN if !v.ptr.is_null() => {
            // SAFETY: a function of this type, the caller's.
            let f = unsafe { std::mem::transmute::<*const c_void, NumFn>(v.ptr) };
            // SAFETY: the caller's.
            P::Func(Func::App(Rc::new(AppFn::Num(Box::new(move |n| unsafe {
                f(n, data, user)
            })))))
        }
        value::TARGET_FN if !v.ptr.is_null() => {
            // SAFETY: a function of this type, the caller's.
            let f = unsafe { std::mem::transmute::<*const c_void, TargetFn>(v.ptr) };
            P::Func(Func::App(Rc::new(AppFn::Target(Box::new(
                move |_, i, n| {
                    let mut out = RawValue {
                        tag: value::NIL,
                        num: 0.,
                        text: std::ptr::null(),
                        len: 0,
                        ptr: std::ptr::null(),
                        data: std::ptr::null_mut(),
                        user: std::ptr::null_mut(),
                    };
                    // SAFETY: the caller's; what it writes is read at once.
                    unsafe {
                        f(i as u32, n as u32, &mut out, data, user);
                        param(&out)
                    }
                },
            )))))
        }
        _ => P::Nil,
    }
}

/// `animate(targets, params)`: the animation's handle (counted: let go of
/// by [`animation_release`]), playing while the interface shows whether
/// held or not.
///
/// # Safety
/// `params` came from [`table_new`] (taken).
#[doc(hidden)]
pub unsafe fn animate_raw(targets: &str, params: *mut c_void) -> Result<*const c_void, String> {
    // SAFETY: the caller's.
    let table = unsafe { Box::from_raw(params.cast::<AppTable>()) };
    let clip = animate(targets, Tbl::App(Rc::from(table)))?;
    Ok(Rc::into_raw(clip).cast())
}
/// `utils.set(targets, props)`.
///
/// # Safety
/// `props` came from [`table_new`] (taken).
#[doc(hidden)]
pub unsafe fn set_raw(targets: &str, props: *mut c_void) -> Result<(), String> {
    // SAFETY: the caller's.
    let table = unsafe { Box::from_raw(props.cast::<AppTable>()) };
    set(targets, Tbl::App(Rc::from(table)))
}

/// What [`animation_do`] does.
pub mod op {
    pub const PLAY: u32 = 0;
    pub const PAUSE: u32 = 1;
    pub const RESUME: u32 = 2;
    pub const RESTART: u32 = 3;
    pub const REVERSE: u32 = 4;
    pub const ALTERNATE: u32 = 5;
    pub const COMPLETE: u32 = 6;
    pub const CANCEL: u32 = 7;
    pub const REVERT: u32 = 8;
    pub const RESET: u32 = 9;
    /// Built again as it next plays (function values asked again).
    pub const REFRESH: u32 = 10;
    /// Built now.
    pub const INIT: u32 = 11;
    /// To `arg` ms.
    pub const SEEK: u32 = 12;
    /// Its duration made `arg` ms.
    pub const STRETCH: u32 = 13;
    pub const SET_SPEED: u32 = 14;
    /// Seeks to `arg` of its duration (0 to 1).
    pub const SET_PROGRESS: u32 = 15;
    /// Pauses (`arg` not 0) or resumes.
    pub const SET_PAUSED: u32 = 16;
    // What it is: `arg` unused.
    pub const CURRENT_TIME: u32 = 32;
    pub const DURATION: u32 = 33;
    pub const ITERATION_DURATION: u32 = 34;
    pub const PROGRESS: u32 = 35;
    pub const ITERATION_PROGRESS: u32 = 36;
    pub const ITERATION_CURRENT_TIME: u32 = 37;
    pub const CURRENT_ITERATION: u32 = 38;
    pub const PAUSED: u32 = 39;
    pub const BEGAN: u32 = 40;
    pub const COMPLETED: u32 = 41;
    pub const REVERSED: u32 = 42;
    pub const SPEED: u32 = 43;
    /// Its number (one per animation the interface made).
    pub const ID: u32 = 44;
}

/// Does `op` to an animation, or reads it: what it reads (a boolean 0 or
/// 1); 0 for what does.
///
/// # Safety
/// `animation` is a live handle (from [`animate_raw`], or lent to a
/// callback).
#[doc(hidden)]
pub unsafe fn animation_do(animation: *const c_void, op: u32, arg: f64) -> f64 {
    // SAFETY: the caller's.
    let clip = unsafe { std::mem::ManuallyDrop::new(Rc::from_raw(animation.cast::<Clip>())) };
    let clip: &Rc<Clip> = &clip;
    let ms = |v: f64| clip.engine().map_or(v, |engine| engine.ms(v));
    let flag = |b: bool| b as u8 as f64;
    match op {
        op::PLAY => clip.play(),
        op::PAUSE => clip.pause(),
        op::RESUME => clip.resume(),
        op::RESTART => clip.restart(),
        op::REVERSE => clip.reverse(),
        op::ALTERNATE => clip.alternate(),
        op::COMPLETE => clip.complete(),
        op::CANCEL => clip.cancel(),
        op::REVERT => clip.revert(),
        op::RESET => clip.reset(),
        op::REFRESH => clip.invalidate(),
        op::INIT => clip.ensure_built(),
        op::SEEK => clip.seek(ms(arg)),
        op::STRETCH => clip.stretch(ms(arg)),
        op::SET_SPEED => clip.set_speed(arg),
        op::SET_PROGRESS => {
            let total = clip.total();
            if total.is_finite() {
                clip.seek(total * arg.clamp(0., 1.));
            }
        }
        op::SET_PAUSED if arg != 0. => clip.pause(),
        op::SET_PAUSED => clip.resume(),
        op::CURRENT_TIME => return clip.time(),
        op::DURATION => return clip.total(),
        op::ITERATION_DURATION => {
            clip.ensure_built();
            return clip.timing.borrow().iteration;
        }
        op::PROGRESS => {
            let total = clip.total();
            return if total.is_finite() && total > 0. {
                clip.time() / total
            } else {
                0.
            };
        }
        op::ITERATION_PROGRESS => {
            let within = clip.iteration_time();
            let iteration = clip.timing.borrow().iteration;
            return if iteration > 0. && iteration.is_finite() {
                within / iteration
            } else {
                0.
            };
        }
        op::ITERATION_CURRENT_TIME => return clip.iteration_time(),
        op::CURRENT_ITERATION => return clip.iteration(),
        op::PAUSED => {
            return flag(clip.is_paused() || !clip.is_playing() && !clip.is_completed());
        }
        op::BEGAN => return flag(clip.has_began()),
        op::COMPLETED => return flag(clip.is_completed()),
        op::REVERSED => return flag(clip.is_backwards()),
        op::SPEED => return clip.timing.borrow().speed,
        op::ID => return clip.id as f64,
        _ => {}
    }
    0.
}
/// Calls `f` with the animation once it completes (at once if it has):
/// `then`.
///
/// # Safety
/// As [`animation_do`]'s; `f` may be called with `data` and `user` until
/// it is.
#[doc(hidden)]
pub unsafe fn animation_then(
    animation: *const c_void,
    f: ClipFn,
    data: *mut c_void,
    user: *mut c_void,
) {
    // SAFETY: the caller's.
    let clip = unsafe { std::mem::ManuallyDrop::new(Rc::from_raw(animation.cast::<Clip>())) };
    if clip.is_completed() {
        // SAFETY: the caller's.
        unsafe { f(animation, data, user) };
        return;
    }
    let then = Func::App(Rc::new(AppFn::Clip(Box::new(move |clip| {
        // SAFETY: the caller's.
        unsafe { f(Rc::as_ptr(clip).cast(), data, user) }
    }))));
    let mut callbacks = clip.callbacks.borrow_mut();
    let mut updated = (**callbacks).clone_callbacks();
    updated.then.push(then);
    *callbacks = Rc::new(updated);
}
/// Lets go of an animation's handle (it plays on while the interface shows).
///
/// # Safety
/// `animation` came from [`animate_raw`], once.
#[doc(hidden)]
pub unsafe fn animation_release(animation: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(animation.cast::<Clip>()) });
}
