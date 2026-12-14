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
    api::Scope,
    build::{self, Ctx, Params},
    draggable::Draggable,
    engine::{Builder, Clip},
    param::{AppFn, AppHost, AppTable, ClipOwner, Func, P, Targets, Tbl},
    svg::Sampler,
    target::Target,
};
use crate::element::{Element, Elements};
use crate::native::{RawNode, RawProp, extra, kind, str_of, tag};
use std::{cell::RefCell, ffi::c_void, rc::Rc};
use zgx::{compose::View, reactive::Signal};

/// An interface's engine, and the token its animations live by.
struct Shown {
    host: u64,
    engine: Rc<Engine>,
    app: Rc<AppHost>,
}
thread_local! {
    /// Each mounted interface's that has animated: an app's stays as a stage
    /// drawn on its thread animates its own.
    static SHOWN: RefCell<Vec<Shown>> = const { RefCell::new(Vec::new()) };
}

/// The interface shown's engine and what owns its animations, made as an
/// app first animates.
pub(crate) fn engine() -> Result<(Rc<Engine>, ClipOwner), String> {
    let host = super::super::reactive::host();
    let found = SHOWN.with(|s| {
        s.borrow()
            .iter()
            .find(|s| s.host == host)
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
        s.borrow_mut().push(Shown {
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
        let at = s.iter().position(|shown| shown.host == host)?;
        Some(s.swap_remove(at))
    });
    drop(gone);
}

/// The engine of the interface shown, if it has animated.
fn shown_engine() -> Option<Rc<Engine>> {
    let host = super::super::reactive::host();
    SHOWN.with(|s| {
        s.borrow()
            .iter()
            .find(|s| s.host == host)
            .map(|s| s.engine.clone())
    })
}

/// How a native tree's named elements become anime's (`native::made`).
pub(crate) struct Animating {
    pub element: unsafe fn(View, &RawNode, &[RawProp]) -> View,
    /// Whether an engine takes elements now: a tree built without one (the
    /// next interface a thread shows, before it animates) is built again
    /// as one is made.
    pub engine: fn() -> bool,
}
static ANIMATING: Animating = Animating {
    element,
    engine: || shown_engine().is_some(),
};

/// `view` as an element anime animates, if its node has an id, classes or
/// a ref.
///
/// # Safety
/// `own`'s texts are live for the call.
unsafe fn element(view: View, raw: &RawNode, own: &[RawProp]) -> View {
    let mut id = None;
    let mut classes: Vec<Rc<str>> = Vec::new();
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            extra::ID if p.tag == tag::STR => id = Some(Rc::from(unsafe { str_of(p) })),
            // SAFETY: the caller's.
            extra::CLASS if p.tag == tag::STR => classes.push(Rc::from(unsafe { str_of(p) })),
            // Its ref's class, held for animations (`c`, and the node
            // named for it): what an animation of the ref names.
            super::super::reactive::extra::REF if p.a != 0 && p.c & 1 != 0 => {
                classes.push(ref_class(p.a));
            }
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
    // SAFETY: the caller's.
    unsafe { scrolls(&element, raw, own) };
    let styled = element.clone();
    view.reactive_style(move || crate::lower::with_animated(&styled, Vec::new()))
        .on_mount(move |handle| {
            let elements = shown_engine().map(|engine| engine.elements.clone());
            if let Some(elements) = elements {
                elements.register(&element, handle.clone());
            }
        })
}

/// The class an element holding the ref at `at` has, while anime runs:
/// `zgx-ref-` and the address in hex, so an animation of a ref (Odin's
/// `animate(r, …)`) names its elements as a selector does, wherever one is
/// taken.
fn ref_class(at: u64) -> Rc<str> {
    Rc::from(format!("zgx-ref-{at:x}"))
}

/// A scroll view's element told its offset, for animations following the
/// scroll (`onScroll`).
///
/// # Safety
/// As [`element`]'s.
unsafe fn scrolls(element: &Element, raw: &RawNode, own: &[RawProp]) {
    use crate::native::areas::containers::{extra, kind};
    let horizontal = match raw.kind {
        kind::SCROLL => false,
        kind::SCROLL_X => true,
        _ => return,
    };
    if let Some(p) = own
        .iter()
        .find(|p| p.prop == extra::SCROLL_OFFSET && p.tag == tag::STATE_F32)
    {
        // SAFETY: the caller's: a live state's handle.
        let offset = unsafe { crate::native::held::<f32>(p.a) };
        let _ = element.scroll.set((offset, horizontal));
    }
}

/// `animate(targets, params)` for an app: what it animates found by
/// `selectors` as it first plays (elements mount after the call).
pub(crate) fn animate(selectors: &str, params: Tbl) -> Result<Rc<Clip>, String> {
    animate_targets(Targets::Selectors(Rc::from(selectors)), params)
}
/// `animate(targets, params)` for an app, `targets` found as it first
/// plays.
fn animate_targets(targets: Targets, params: Tbl) -> Result<Rc<Clip>, String> {
    let (engine, owner) = engine()?;
    let (params, scope) = scoped(&engine, params);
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
    let scroll = params.get("autoplay");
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
    scrolled(&engine, &clip, scroll);
    if let Some(scope) = scope {
        scope.clips.borrow_mut().push(clip.clone());
    }
    Ok(clip)
}

/// `params` given the defaults of the scope being added to (`scope_add`)
/// where it has none of its own, and that scope, to hold the animation.
fn scoped(engine: &Engine, params: Tbl) -> (Tbl, Option<Rc<Scope>>) {
    let scopes = engine.scopes.borrow();
    let Some((defaults, scope)) = scopes.last() else {
        return (params, None);
    };
    let params = match (defaults, &params) {
        (Some(Tbl::App(defaults)), Tbl::App(own)) => {
            let mut keys = own.keys.clone();
            let missing = defaults
                .keys
                .iter()
                .filter(|(k, _)| !own.keys.iter().any(|(o, _)| o == k));
            keys.extend(missing.cloned());
            Tbl::App(Rc::new(AppTable {
                seq: own.seq.clone(),
                keys,
            }))
        }
        _ => params,
    };
    (params, scope.upgrade())
}

/// `createAnimatable(targets, params)` for an app: each property it names
/// animated to a value as the app asks ([`Animatable::to`]), for following
/// the pointer and similar.
pub(crate) struct Animatable {
    selectors: Rc<str>,
    /// Each property's own parameters (a bare number its duration).
    props: Vec<(Rc<str>, Tbl)>,
    /// Those every property takes: `duration`, `ease`, `modifier`,
    /// `composition`.
    defaults: Vec<(Rc<str>, P)>,
    playing: RefCell<Vec<Rc<Clip>>>,
}
pub(crate) fn animatable(selectors: &str, params: Tbl) -> Result<Rc<Animatable>, String> {
    let (mut defaults, mut props) = (Vec::new(), Vec::new());
    for (key, v) in params.named(&[])? {
        match (&*key, v) {
            ("duration" | "ease" | "modifier" | "composition", v) => defaults.push((key, v)),
            (_, P::Table(config)) => props.push((key, config)),
            (_, v) => props.push((
                key,
                Tbl::App(Rc::new(AppTable {
                    seq: Vec::new(),
                    keys: vec![(Rc::from("duration"), v)],
                })),
            )),
        }
    }
    Ok(Rc::new(Animatable {
        selectors: Rc::from(selectors),
        props,
        defaults,
        playing: RefCell::default(),
    }))
}
impl Animatable {
    /// Animates property `name` to `value`, in `duration` and by `ease`
    /// where given (nil: its own).
    pub(crate) fn to(&self, name: &str, value: P, duration: P, ease: P) -> Result<(), String> {
        let (_, config) = self
            .props
            .iter()
            .find(|(n, _)| &**n == name)
            .ok_or_else(|| format!("`{name}` is not one of the animatable's properties"))?;
        let mut keys = self.defaults.clone();
        let mut put = |key: Rc<str>, v: P| match keys.iter_mut().find(|(k, _)| *k == key) {
            Some((_, was)) => *was = v,
            None => keys.push((key, v)),
        };
        for (key, v) in config.named(&[])? {
            put(key, v);
        }
        if !duration.is_nil() {
            put(Rc::from("duration"), duration);
        }
        if !ease.is_nil() {
            put(Rc::from("ease"), ease);
        }
        put(Rc::from(name), value);
        let clip = animate(
            &self.selectors,
            Tbl::App(Rc::new(AppTable {
                seq: Vec::new(),
                keys,
            })),
        )?;
        let mut playing = self.playing.borrow_mut();
        playing.retain(|c| c.is_playing());
        playing.push(clip);
        Ok(())
    }
    /// Property `name` of its first target now.
    pub(crate) fn get(&self, name: &str) -> Result<Option<Got>, String> {
        get(&self.selectors, name)
    }
    /// Stops what it plays where it is, or (`revert`) as it was before.
    pub(crate) fn stop(&self, revert: bool) {
        let playing = std::mem::take(&mut *self.playing.borrow_mut());
        for clip in playing {
            if revert { clip.revert() } else { clip.cancel() }
        }
    }
}

/// `createScope({ defaults })` for an app: the animations made in
/// [`scope_add`] take `defaults` and are reverted together.
pub(crate) fn scope(defaults: Option<Tbl>) -> Rc<Scope> {
    Rc::new(Scope {
        defaults,
        clips: RefCell::default(),
    })
}
/// `scope:add(f)`: calls `f`, the animations it makes `scope`'s.
pub(crate) fn scope_add(scope: &Rc<Scope>, f: impl FnOnce()) -> Result<(), String> {
    let (engine, _) = engine()?;
    let entry = (scope.defaults.clone(), Rc::downgrade(scope));
    engine.scopes.borrow_mut().push(entry);
    f();
    engine.scopes.borrow_mut().pop();
    Ok(())
}
/// `scope:revert()`: what its animations set as it was before.
pub(crate) fn scope_revert(scope: &Scope) {
    let clips = std::mem::take(&mut *scope.clips.borrow_mut());
    for clip in clips {
        clip.revert();
    }
}

/// `utils.set(targets, props)` for an app: `props` applied now.
pub(crate) fn set(selectors: &str, props: Tbl) -> Result<(), String> {
    set_targets(&Targets::Selectors(Rc::from(selectors)), props)
}
fn set_targets(targets: &Targets, props: Tbl) -> Result<(), String> {
    let (engine, _) = engine()?;
    let ctx = Ctx {
        script: None,
        engine,
    };
    let found: Vec<Target> = build::targets(&ctx, targets)?;
    crate::anime::api::set(&ctx, &found, &props)
}

/// Number states as anime's targets: each a target of its own animated
/// whatever the property (as a Luau state), or with `fields` one target,
/// each state the property of its name (as a Luau table's fields).
fn nums(states: Vec<(Rc<str>, Signal<f64>)>, fields: bool) -> Result<Targets, String> {
    if states.is_empty() {
        return Err("no states to animate".into());
    }
    let shown = super::super::reactive::shown().ok_or("no interface shows yet")?;
    Ok(Targets::Nums(Rc::new(crate::anime::param::Nums::new(
        &shown.runtime,
        states,
        fields,
    ))))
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
    /// A stagger: `ptr` a table (taken) of its value (`value`, a number,
    /// a text or a list of two) and its parameters.
    pub const STAGGER: u32 = 8;
    /// A modifier rounding to `num` decimals (`utils.round(n)`), in Rust.
    pub const ROUND: u32 = 9;
    /// A draggable's callback, `ptr` a [`super::ClipFn`] given the
    /// draggable (lent for the call).
    pub const DRAG_FN: u32 = 16;
    /// A value along a motion path: `ptr` the path ([`super::motion_path`]'s,
    /// lent), `num` what it gives (0 x, 1 y, 2 its angle).
    pub const PATH: u32 = 17;
    /// `autoplay`'s: the animation follows the scroll (`onScroll`), `ptr` a
    /// table (taken) of how.
    pub const SCROLL: u32 = 18;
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
        value::STAGGER if !v.ptr.is_null() => {
            // SAFETY: the caller's: a table from `table_new`, taken.
            let table = Tbl::App(Rc::from(unsafe {
                Box::from_raw(v.ptr.cast_mut().cast::<AppTable>())
            }));
            match build::stagger(&table.get("value"), &table) {
                Ok(stagger) => P::Stagger(Rc::new(stagger)),
                // Read as it builds: the animation says why.
                Err(e) => P::Str(Rc::from(format!("stagger: {e}"))),
            }
        }
        value::ROUND => P::Modifier(crate::anime::engine::Modifier::Round(v.num)),
        value::DRAG_FN if !v.ptr.is_null() => {
            // SAFETY: a function of this type, the caller's.
            let f = unsafe { std::mem::transmute::<*const c_void, ClipFn>(v.ptr) };
            P::Func(Func::App(Rc::new(AppFn::Drag(Box::new(move |d| {
                // SAFETY: the caller's; the draggable lent for the call.
                unsafe { f(Rc::as_ptr(d).cast(), data, user) }
            })))))
        }
        value::PATH if !v.ptr.is_null() => {
            // SAFETY: the caller's: a live path, counted once more here.
            let path = unsafe {
                Rc::increment_strong_count(v.ptr.cast::<Sampler>());
                Rc::from_raw(v.ptr.cast::<Sampler>())
            };
            let axis = match v.num as u32 {
                0 => crate::anime::svg::Axis::X,
                1 => crate::anime::svg::Axis::Y,
                _ => crate::anime::svg::Axis::Angle,
            };
            P::Path(path, axis)
        }
        value::SCROLL if !v.ptr.is_null() => {
            // SAFETY: the caller's: a table from `table_new`, taken.
            let table = Tbl::App(Rc::from(unsafe {
                Box::from_raw(v.ptr.cast_mut().cast::<AppTable>())
            }));
            let selectors = |k: &str| match table.get(k) {
                P::Str(s) => Some(Targets::Selectors(s)),
                _ => None,
            };
            let (container, target) = (selectors("container"), selectors("target"));
            match crate::anime::scroll::params(&table, container, target) {
                Ok(scroll) => P::Scroll(Rc::new(scroll)),
                // Read as it builds: the animation says why.
                Err(e) => P::Str(Rc::from(format!("onScroll: {e}"))),
            }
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
/// `animate(states, params)`: [`animate_raw`] of number states, each a
/// target of its own, or with `fields` one target whose properties they
/// are, by name.
///
/// # Safety
/// `params` came from [`table_new`] (taken).
#[doc(hidden)]
pub unsafe fn animate_states_raw(
    states: Vec<(Rc<str>, Signal<f64>)>,
    fields: bool,
    params: *mut c_void,
) -> Result<*const c_void, String> {
    // SAFETY: the caller's.
    let table = unsafe { Box::from_raw(params.cast::<AppTable>()) };
    let clip = animate_targets(nums(states, fields)?, Tbl::App(Rc::from(table)))?;
    Ok(Rc::into_raw(clip).cast())
}
/// `utils.set(states, props)`, the states as [`animate_states_raw`]'s.
///
/// # Safety
/// `props` came from [`table_new`] (taken).
#[doc(hidden)]
pub unsafe fn set_states_raw(
    states: Vec<(Rc<str>, Signal<f64>)>,
    fields: bool,
    props: *mut c_void,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let table = unsafe { Box::from_raw(props.cast::<AppTable>()) };
    set_targets(&nums(states, fields)?, Tbl::App(Rc::from(table)))
}
/// `utils.set(targets, props)`.
///
/// # Safety
/// `props` came from [`table_new`] (taken).
/// Makes the showing interface's engine now if it has none: what is built
/// after names elements anime's at once (trees built before are built
/// again). Whether one is there (none before an interface shows).
#[doc(hidden)]
pub fn engine_ready() -> bool {
    engine().is_ok()
}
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

/// `createAnimatable(targets, params)` (`params` taken): its handle, the
/// caller's until [`animatable_release`].
///
/// # Safety
/// `params` came from [`table_new`] (taken).
#[doc(hidden)]
pub unsafe fn animatable_raw(targets: &str, params: *mut c_void) -> Result<*const c_void, String> {
    // SAFETY: the caller's.
    let a = animatable(targets, unsafe { taken(params) })?;
    Ok(Rc::into_raw(a).cast())
}
/// An animatable's property `name` to `value` (in `duration` ms, by
/// `ease`, where given).
///
/// # Safety
/// `a` is a live handle; `value` as [`table_put`]'s.
#[doc(hidden)]
pub unsafe fn animatable_to_raw(
    a: *const c_void,
    name: &str,
    value: &RawValue,
    duration: Option<f64>,
    ease: Option<&str>,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let (a, value) = unsafe { (&*a.cast::<Animatable>(), param(value)) };
    let duration = duration.map_or(P::Nil, P::Num);
    let ease = ease.map_or(P::Nil, |e| P::Str(Rc::from(e)));
    a.to(name, value, duration, ease)
}
/// An animatable's property `name` now (its first target's).
///
/// # Safety
/// `a` is a live handle.
#[doc(hidden)]
pub unsafe fn animatable_get(a: *const c_void, name: &str) -> Result<Option<Got>, String> {
    // SAFETY: the caller's.
    unsafe { &*a.cast::<Animatable>() }.get(name)
}
/// Stops what an animatable plays where it is, or (`revert`) as before.
///
/// # Safety
/// `a` is a live handle.
#[doc(hidden)]
pub unsafe fn animatable_stop(a: *const c_void, revert: bool) {
    // SAFETY: the caller's.
    unsafe { &*a.cast::<Animatable>() }.stop(revert)
}
/// Lets go of an animatable's handle (what it plays plays on).
///
/// # Safety
/// `a` came from [`animatable_raw`], once.
#[doc(hidden)]
pub unsafe fn animatable_release(a: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(a.cast::<Animatable>()) });
}

/// A scope's callback: the scope (lent for the call).
pub type ScopeFn = unsafe extern "C" fn(scope: *const c_void, data: *mut c_void, user: *mut c_void);
/// `createScope({ defaults })` (`defaults` null, or a table taken): its
/// handle, the caller's until [`scope_release`].
///
/// # Safety
/// As [`taken`]'s.
#[doc(hidden)]
pub unsafe fn scope_raw(defaults: *mut c_void) -> *const c_void {
    // SAFETY: the caller's.
    let defaults = (!defaults.is_null()).then(|| unsafe { taken(defaults) });
    Rc::into_raw(scope(defaults)).cast()
}
/// `scope:add(f)`: calls `f` with the scope, the animations it makes the
/// scope's.
///
/// # Safety
/// `scope` is a live handle; `f` may be called with `data` and `user`
/// during the call.
#[doc(hidden)]
pub unsafe fn scope_add_raw(
    scope: *const c_void,
    f: ScopeFn,
    data: *mut c_void,
    user: *mut c_void,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let held = std::mem::ManuallyDrop::new(unsafe { Rc::from_raw(scope.cast::<Scope>()) });
    // SAFETY: the caller's.
    scope_add(&held, || unsafe { f(scope, data, user) })
}
/// `scope:revert()`.
///
/// # Safety
/// `scope` is a live handle.
#[doc(hidden)]
pub unsafe fn scope_revert_raw(scope: *const c_void) {
    // SAFETY: the caller's.
    scope_revert(unsafe { &*scope.cast::<Scope>() })
}
/// Lets go of a scope's handle (its animations play on).
///
/// # Safety
/// `scope` came from [`scope_raw`], once.
#[doc(hidden)]
pub unsafe fn scope_release(scope: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(scope.cast::<Scope>()) });
}
/// The mass, stiffness, damping and velocity of anime's `spring({ bounce,
/// duration })` (`duration` ms), for a `spring(…)` ease.
#[doc(hidden)]
pub fn spring_perceived(bounce: f64, duration: f64) -> [f64; 4] {
    crate::anime::ease::Spring::perceived(bounce, duration / 1000.)
}

/// The context an app's animation builds in.
fn app_ctx(engine: Rc<Engine>) -> Ctx {
    Ctx {
        script: None,
        engine,
    }
}

/// `createTimeline(params)` for an app: empty, filled by [`timeline_op`].
pub(crate) fn timeline(params: Tbl) -> Result<Rc<Clip>, String> {
    let (engine, owner) = engine()?;
    let ctx = app_ctx(engine.clone());
    let p = Params::new(&params, None);
    let timing = build::timing(&ctx, &p)?;
    let autoplay = timing.autoplay;
    let builder: Builder = Box::new(move |clip| {
        let ctx = app_ctx(clip.engine().ok_or("the interface went")?);
        let ops = std::mem::take(&mut *clip.ops.borrow_mut());
        let defaults = clip.defaults.borrow().clone();
        let result = build::build_timeline(&ctx, clip, &ops, defaults.as_ref());
        *clip.ops.borrow_mut() = ops;
        result
    });
    let clip = Clip::new(&engine, owner, timing, Some(builder));
    clip.is_timeline.set(true);
    *clip.callbacks.borrow_mut() = Rc::new(build::callbacks(&p));
    if let P::Table(defaults) = p.get(&["defaults"]) {
        *clip.defaults.borrow_mut() = Some(defaults);
    }
    if autoplay {
        clip.start();
    }
    scrolled(&engine, &clip, params.get("autoplay"));
    Ok(clip)
}

/// `createTimer(params)` for an app: an animation of nothing, endless
/// unless given a duration.
pub(crate) fn timer(params: Tbl) -> Result<Rc<Clip>, String> {
    let (engine, owner) = engine()?;
    let ctx = app_ctx(engine.clone());
    let p = Params::new(&params, None);
    let mut timing = build::timing(&ctx, &p)?;
    let time = |v: P, none: f64| match v {
        P::Nil => Ok(none),
        v => build::number(&v)
            .map(|d| engine.ms(d))
            .ok_or_else(|| format!("expected a time, got {}", v.type_name())),
    };
    timing.iteration = time(p.get(&["duration"]), f64::INFINITY)?;
    timing.delay = time(p.get(&["delay"]), 0.)?;
    let autoplay = timing.autoplay;
    let clip = Clip::new(&engine, owner, timing, None);
    *clip.callbacks.borrow_mut() = Rc::new(build::callbacks(&p));
    if autoplay {
        clip.start();
    }
    scrolled(&engine, &clip, params.get("autoplay"));
    Ok(clip)
}

/// Adds `op` to timeline `clip` (`add`, `set`, `call`, `label`, `sync`).
pub(crate) fn timeline_op(clip: &Rc<Clip>, op: build::TlOp) -> Result<(), String> {
    if !clip.is_timeline.get() {
        return Err("only a timeline takes add, set, call, label and sync".into());
    }
    clip.ops.borrow_mut().push(op);
    clip.invalidate();
    Ok(())
}

/// Drops what `selectors` names from timeline `clip` (`remove`).
pub(crate) fn timeline_remove(clip: &Rc<Clip>, selectors: &str) -> Result<(), String> {
    let ctx = app_ctx(clip.engine().ok_or("the interface went")?);
    let gone = build::targets(&ctx, &Targets::Selectors(Rc::from(selectors)))?;
    clip.ensure_built();
    clip.tracks
        .borrow_mut()
        .retain(|t| !gone.iter().any(|g| g.same(&t.target)));
    Ok(())
}

/// A property's value now, as anime reads it: a number (angles in
/// degrees) or a text (colours, values with units).
#[doc(hidden)]
pub enum Got {
    Num(f64),
    Text(String),
}
/// `utils.get(targets, property)`: the first target's.
#[doc(hidden)]
pub fn get(selectors: &str, name: &str) -> Result<Option<Got>, String> {
    use crate::anime::{target::Unit, value::V};
    let (engine, _) = engine()?;
    let found = build::targets(&app_ctx(engine), &Targets::Selectors(Rc::from(selectors)))?;
    let Some(target) = found.first() else {
        return Ok(None);
    };
    let key = target.key_for(name)?;
    Ok(Some(match target.read(&key) {
        V::Num(n) if key.unit() == Unit::Angle => Got::Num(n.to_degrees()),
        V::Num(n) => Got::Num(n),
        V::Color(c) => Got::Text(crate::anime::value::format_color(c)),
        V::Complex { pieces, numbers } => {
            Got::Text(crate::anime::value::compose(&pieces, &numbers))
        }
        V::Discrete(v) => match v {
            crate::value::Value::Num(n) => Got::Num(n),
            crate::value::Value::Bool(b) => Got::Num(b as u8 as f64),
            crate::value::Value::Str(s) => Got::Text(s.to_string()),
            _ => return Ok(None),
        },
    }))
}
/// `utils.remove(targets)`: stops every animation of what `selectors` names.
#[doc(hidden)]
pub fn remove(selectors: &str) -> Result<(), String> {
    let (engine, _) = engine()?;
    let found = build::targets(
        &app_ctx(engine.clone()),
        &Targets::Selectors(Rc::from(selectors)),
    )?;
    engine.remove_targets(&found);
    Ok(())
}
/// `utils.cleanInlineStyles`: gives back what animations set on `targets`
/// (named elements, or an animation's), only `props` if any are named.
pub(crate) fn clean(targets: Result<&str, &Rc<Clip>>, props: &[&str]) -> Result<(), String> {
    let keys = props
        .iter()
        .map(|name| {
            crate::anime::Key::for_element(name)
                .ok_or_else(|| format!("`{name}` is not an animatable property"))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let list = match targets {
        Ok(selectors) => {
            let (engine, _) = engine()?;
            build::targets(&app_ctx(engine), &Targets::Selectors(Rc::from(selectors)))?
        }
        Err(clip) => {
            clip.ensure_built();
            clip.tracks
                .borrow()
                .iter()
                .map(|t| t.target.clone())
                .collect()
        }
    };
    let keys = (!keys.is_empty()).then_some(&keys[..]);
    for target in list {
        if let Target::Element(e) = target {
            e.clear_only(keys);
        }
    }
    Ok(())
}

/// What [`engine_do`] does, to the shown interface's engine.
pub mod engine_op {
    pub const SPEED: u32 = 0;
    pub const SET_SPEED: u32 = 1;
    /// Frames a second it ticks at (0: every display frame).
    pub const FPS: u32 = 2;
    pub const SET_FPS: u32 = 3;
    /// Whether times are seconds (1) or milliseconds (0).
    pub const SECONDS: u32 = 4;
    pub const SET_SECONDS: u32 = 5;
    pub const CURRENT_TIME: u32 = 6;
    pub const PAUSED: u32 = 7;
    pub const PAUSE: u32 = 8;
    pub const RESUME: u32 = 9;
}
/// `anime.engine`: does `op`, or reads what it names (a boolean 0 or 1).
#[doc(hidden)]
pub fn engine_do(op: u32, arg: f64) -> Result<f64, String> {
    let (engine, _) = engine()?;
    let flag = |b: bool| b as u8 as f64;
    Ok(match op {
        engine_op::SPEED => engine.speed.get(),
        engine_op::SET_SPEED => {
            engine.speed.set(arg.max(0.));
            0.
        }
        engine_op::FPS => engine.fps.get().unwrap_or(0.),
        engine_op::SET_FPS => {
            engine.fps.set(Some(arg).filter(|v| *v > 0.));
            0.
        }
        engine_op::SECONDS => flag(engine.seconds.get()),
        engine_op::SET_SECONDS => {
            engine.seconds.set(arg != 0.);
            0.
        }
        engine_op::CURRENT_TIME => engine.script_time(engine.now.get()),
        engine_op::PAUSED => flag(engine.paused.get()),
        engine_op::PAUSE => {
            engine.paused.set(true);
            0.
        }
        engine_op::RESUME => {
            engine.paused.set(false);
            engine.wake();
            0.
        }
        other => return Err(format!("no engine operation {other}")),
    })
}

// Timelines, timers, the engine and `utils`, for the C ABI.

/// A table's parameters, or none (null).
///
/// # Safety
/// `table` is null or came from [`table_new`] (taken).
unsafe fn taken(table: *mut c_void) -> Tbl {
    if table.is_null() {
        return Tbl::App(Rc::default());
    }
    // SAFETY: the caller's.
    Tbl::App(Rc::from(unsafe { Box::from_raw(table.cast::<AppTable>()) }))
}
/// A position (`at`): null, or a value.
///
/// # Safety
/// `at` is null or live for the call (as [`table_put`]'s value).
unsafe fn position(at: *const RawValue) -> P {
    // SAFETY: the caller's.
    unsafe { at.as_ref() }.map_or(P::Nil, |at| unsafe { param(at) })
}
/// An animation lent: `animation`'s, not taken.
///
/// # Safety
/// `animation` is a live handle.
unsafe fn lent(animation: *const c_void) -> std::mem::ManuallyDrop<Rc<Clip>> {
    // SAFETY: the caller's.
    std::mem::ManuallyDrop::new(unsafe { Rc::from_raw(animation.cast::<Clip>()) })
}

/// `createTimeline(params)` (`params` null, or a table taken): its handle,
/// as [`animate_raw`]'s.
///
/// # Safety
/// As [`taken`]'s.
#[doc(hidden)]
pub unsafe fn timeline_raw(params: *mut c_void) -> Result<*const c_void, String> {
    // SAFETY: the caller's.
    timeline(unsafe { taken(params) }).map(|clip| Rc::into_raw(clip).cast())
}
/// `createTimer(params)`: its handle, as [`animate_raw`]'s.
///
/// # Safety
/// As [`taken`]'s.
#[doc(hidden)]
pub unsafe fn timer_raw(params: *mut c_void) -> Result<*const c_void, String> {
    // SAFETY: the caller's.
    timer(unsafe { taken(params) }).map(|clip| Rc::into_raw(clip).cast())
}
/// A timeline's `add(targets, params, at)`, or with no `targets`
/// `add(timerParams, at)`; with `set`, its `set(targets, params, at)`.
///
/// # Safety
/// `timeline` is a live handle; `params` and `at` as [`taken`]'s and
/// [`position`]'s.
#[doc(hidden)]
pub unsafe fn timeline_add_raw(
    timeline: *const c_void,
    targets: Option<&str>,
    params: *mut c_void,
    at: *const RawValue,
    set: bool,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let (clip, params, position) = unsafe { (lent(timeline), taken(params), position(at)) };
    let targets = targets.map(|t| Targets::Selectors(Rc::from(t)));
    timeline_add(&clip, targets, params, position, set)
}
/// [`timeline_add_raw`] of number states, as [`animate_states_raw`] takes
/// them.
///
/// # Safety
/// As [`timeline_add_raw`]'s.
#[doc(hidden)]
pub unsafe fn timeline_add_states_raw(
    timeline: *const c_void,
    states: Vec<(Rc<str>, Signal<f64>)>,
    fields: bool,
    params: *mut c_void,
    at: *const RawValue,
    set: bool,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let (clip, params, position) = unsafe { (lent(timeline), taken(params), position(at)) };
    timeline_add(&clip, Some(nums(states, fields)?), params, position, set)
}
fn timeline_add(
    clip: &Rc<Clip>,
    targets: Option<Targets>,
    params: Tbl,
    position: P,
    set: bool,
) -> Result<(), String> {
    let op = match (targets, set) {
        (Some(targets), false) => build::TlOp::Add {
            targets,
            params,
            position,
        },
        (Some(targets), true) => build::TlOp::Set {
            targets,
            params,
            position,
        },
        (None, false) => build::TlOp::Timer { params, position },
        (None, true) => return Err("set names its targets".into()),
    };
    timeline_op(clip, op)
}
/// A timeline's `call(f, at)`.
///
/// # Safety
/// As [`timeline_add_raw`]'s; `f` may be called with `data` and `user`
/// while the timeline lives.
#[doc(hidden)]
pub unsafe fn timeline_call_raw(
    timeline: *const c_void,
    f: ClipFn,
    data: *mut c_void,
    user: *mut c_void,
    at: *const RawValue,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let (clip, position) = unsafe { (lent(timeline), position(at)) };
    let f = Func::App(Rc::new(AppFn::Clip(Box::new(move |clip| {
        // SAFETY: the caller's.
        unsafe { f(Rc::as_ptr(clip).cast(), data, user) }
    }))));
    timeline_op(&clip, build::TlOp::Call { f, position })
}
/// A timeline's `label(name, at)`.
///
/// # Safety
/// As [`timeline_add_raw`]'s.
#[doc(hidden)]
pub unsafe fn timeline_label_raw(
    timeline: *const c_void,
    name: &str,
    at: *const RawValue,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let (clip, position) = unsafe { (lent(timeline), position(at)) };
    let name = name.to_owned();
    timeline_op(&clip, build::TlOp::Label { name, position })
}
/// A timeline's `sync(animation, at)`.
///
/// # Safety
/// As [`timeline_add_raw`]'s; `animation` a live handle.
#[doc(hidden)]
pub unsafe fn timeline_sync_raw(
    timeline: *const c_void,
    animation: *const c_void,
    at: *const RawValue,
) -> Result<(), String> {
    // SAFETY: the caller's.
    let (clip, other, position) = unsafe { (lent(timeline), lent(animation), position(at)) };
    let clip_other: Rc<Clip> = (*other).clone();
    timeline_op(
        &clip,
        build::TlOp::Sync {
            clip: clip_other,
            position,
        },
    )
}
/// A timeline's `remove(targets)`.
///
/// # Safety
/// `timeline` is a live handle.
#[doc(hidden)]
pub unsafe fn timeline_remove_raw(timeline: *const c_void, targets: &str) -> Result<(), String> {
    // SAFETY: the caller's.
    let clip = unsafe { lent(timeline) };
    timeline_remove(&clip, targets)
}
/// Where a timeline's label `name` is (its `labels`), in the engine's time
/// unit.
///
/// # Safety
/// `animation` is a live handle.
#[doc(hidden)]
pub unsafe fn label_at(animation: *const c_void, name: &str) -> Option<f64> {
    // SAFETY: the caller's.
    let clip = unsafe { lent(animation) };
    clip.ensure_built();
    let at = clip.labels.borrow().get(name).copied()?;
    Some(clip.engine().map_or(at, |engine| engine.script_time(at)))
}
/// `utils.cleanInlineStyles(animation, props)`.
///
/// # Safety
/// `animation` is a live handle.
#[doc(hidden)]
pub unsafe fn clean_animation(animation: *const c_void, props: &[&str]) -> Result<(), String> {
    // SAFETY: the caller's.
    let clip = unsafe { lent(animation) };
    clean(Err(&clip), props)
}
/// `utils.cleanInlineStyles(targets, props)`.
#[doc(hidden)]
pub fn clean_targets(selectors: &str, props: &[&str]) -> Result<(), String> {
    clean(Ok(selectors), props)
}

// Draggables, scroll-linked animations and motion paths, for the C ABI.

/// `clip` following the scroll, if `autoplay` (`scroll`) says so.
fn scrolled(engine: &Rc<Engine>, clip: &Rc<Clip>, scroll: P) {
    if let P::Scroll(scroll) = scroll {
        crate::anime::scroll::link(engine, clip.clone(), scroll);
    }
}

/// `createDraggable(target, params)` (`params` null, or a table taken): the
/// draggable's handle, counted (let go of by [`draggable_release`]); it
/// drags on whether held or not, while the interface shows.
///
/// # Safety
/// As [`taken`]'s.
#[doc(hidden)]
pub unsafe fn draggable_raw(target: &str, params: *mut c_void) -> Result<*const c_void, String> {
    let (engine, owner) = engine()?;
    // SAFETY: the caller's.
    let params = unsafe { taken(params) };
    let made = crate::anime::draggable::create_app(engine, owner, target, &params)?;
    Ok(Rc::into_raw(made).cast())
}
/// Does `op` (`draggable::op`) to a draggable with `arg`, or reads what it
/// names: what it read (a boolean 0 or 1), 0 for what it did.
///
/// # Safety
/// `draggable` is a live handle (from [`draggable_raw`], or lent to a
/// callback).
#[doc(hidden)]
pub unsafe fn draggable_do(draggable: *const c_void, op: u32, arg: f64) -> f64 {
    // SAFETY: the caller's.
    let d = std::mem::ManuallyDrop::new(unsafe { Rc::from_raw(draggable.cast::<Draggable>()) });
    d.act(op, arg)
}
/// Lets go of a draggable's handle: it drags on while the interface shows.
///
/// # Safety
/// `draggable` came from [`draggable_raw`], once.
#[doc(hidden)]
pub unsafe fn draggable_release(draggable: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(draggable.cast::<Draggable>()) });
}

/// A motion path (`svg.createMotionPath`) of SVG path data `d`: its handle,
/// counted (let go of by [`motion_path_release`]), for [`value::PATH`]s.
#[doc(hidden)]
pub fn motion_path(d: &str) -> Result<*const c_void, String> {
    let path = Sampler::new(crate::anime::svg::parse(d)?);
    Ok(Rc::into_raw(Rc::new(path)).cast())
}
/// A motion path's length (`svg.getTotalLength`).
///
/// # Safety
/// `path` is a live handle from [`motion_path`].
#[doc(hidden)]
pub unsafe fn motion_path_length(path: *const c_void) -> f64 {
    // SAFETY: the caller's.
    unsafe { &*path.cast::<Sampler>() }.length()
}
/// Lets go of a motion path's handle (animations along it keep theirs).
///
/// # Safety
/// `path` came from [`motion_path`], once.
#[doc(hidden)]
pub unsafe fn motion_path_release(path: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(path.cast::<Sampler>()) });
}
