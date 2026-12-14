//! What animations are made from, whoever made them: a script's tables and
//! functions, or an app's (Odin's, C's) built in Rust. `build` reads both
//! through `P` and `Tbl`, so a script's parameters are read where they are,
//! as before, and an app's run the same code.
use super::{
    ease::Ease,
    engine::{Clip, Modifier},
    script::{ScriptFn, ScriptTable, ScriptValue, ScriptVm},
    stagger::Stagger,
    target::Target,
};
use crate::{Vm, value::Value};
use std::rc::{Rc, Weak};

/// A function an animation calls: a script's, or an app's.
#[derive(Clone)]
pub(crate) enum Func {
    Script(ScriptFn),
    App(Rc<AppFn>),
}
/// An app's function, by what it is given (only native interfaces make
/// apps' parameters).
#[cfg_attr(not(feature = "native"), allow(dead_code))]
pub(crate) enum AppFn {
    /// An ease or a modifier: a number to a number.
    Num(Box<dyn Fn(f64) -> f64>),
    /// A callback: the animation it is about.
    Clip(Box<ClipFn>),
    /// A value per target: the target, its index and how many there are.
    Target(Box<TargetFn>),
    /// A draggable's callback: the draggable it is about.
    Drag(Box<DragFn>),
}
type ClipFn = dyn Fn(&Rc<Clip>);
type TargetFn = dyn Fn(&Target, usize, usize) -> P;
type DragFn = dyn Fn(&Rc<super::draggable::Draggable>);
impl std::fmt::Debug for Func {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Func::Script(_) => "a script's function",
            Func::App(_) => "an app's function",
        })
    }
}
impl PartialEq for Func {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Func::Script(a), Func::Script(b)) => a.same(b),
            (Func::App(a), Func::App(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}
impl Func {
    /// A script's function.
    pub fn script(f: mlua::Function) -> Func {
        Func::Script(super::script::func(f))
    }
    /// A number through it (an ease's progress, a modifier's value); `n`
    /// unchanged where it can't run (its script gone, or no such function).
    /// Out of line: a frame's eases and modifiers only call it for a
    /// function's.
    #[inline(never)]
    pub fn num(&self, n: f64, vm: Option<&Vm>) -> f64 {
        match self {
            Func::Script(f) => vm.map_or(n, |vm| f.num(n, vm)),
            Func::App(f) => match &**f {
                AppFn::Num(f) => f(n),
                _ => n,
            },
        }
    }
    /// Tells it about `clip` (a callback), reporting a script's error.
    pub fn clip(&self, clip: &Rc<Clip>) {
        match self {
            Func::Script(f) => f.clip(clip),
            Func::App(f) => {
                if let AppFn::Clip(f) = &**f {
                    f(clip)
                }
            }
        }
    }
}

/// Who an animation belongs to: it plays while they live.
#[derive(Clone)]
pub(crate) enum ClipOwner {
    Script(Weak<dyn ScriptVm>),
    /// An app's interface (Odin's, C's): its token, dropped as it goes.
    #[cfg_attr(not(feature = "native"), allow(dead_code))]
    App(Weak<AppHost>),
}
/// An app's interface, as its animations know it.
pub(crate) struct AppHost {
    /// Where an animation's error goes (`ui.animate`'s, a build's).
    pub report: Box<dyn Fn(&str)>,
}
impl ClipOwner {
    /// The script, if a live one owns it.
    pub fn vm(&self) -> Option<Rc<dyn ScriptVm>> {
        match self {
            ClipOwner::Script(vm) => vm.upgrade(),
            ClipOwner::App(_) => None,
        }
    }
    pub fn alive(&self) -> bool {
        match self {
            ClipOwner::Script(vm) => vm.strong_count() > 0,
            ClipOwner::App(host) => host.strong_count() > 0,
        }
    }
    /// Reports `error` where its owner shows errors.
    pub fn report(&self, error: String) {
        match self {
            ClipOwner::Script(vm) => {
                if let Some(vm) = vm.upgrade() {
                    vm.report(error);
                }
            }
            ClipOwner::App(host) => {
                if let Some(host) = host.upgrade() {
                    (host.report)(&error);
                }
            }
        }
    }
}

/// A parameter's value.
#[derive(Clone)]
pub(crate) enum P {
    Nil,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    Table(Tbl),
    Func(Func),
    Ease(Ease),
    Stagger(Rc<Stagger>),
    Modifier(Modifier),
    /// A value along a motion path (`svg.createMotionPath`).
    Path(Rc<super::svg::Sampler>, super::svg::Axis),
    /// `autoplay = onScroll(…)`: what links it to the scroll (an app's
    /// animation; a script's links from its own table).
    #[cfg_attr(not(feature = "native"), allow(dead_code))]
    Scroll(Rc<super::scroll::ScrollParams>),
    /// A script's value of another kind (a colour, a state's): what it
    /// converts to.
    Other(ScriptValue),
}
impl P {
    pub fn is_nil(&self) -> bool {
        matches!(self, P::Nil)
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            P::Nil => "nil",
            P::Bool(_) => "boolean",
            P::Num(_) => "number",
            P::Str(_) => "string",
            P::Table(_) => "table",
            P::Func(_) => "function",
            P::Ease(_) | P::Stagger(_) | P::Modifier(_) | P::Path(..) | P::Scroll(_) => "userdata",
            P::Other(v) => v.type_name(),
        }
    }
    /// A script's value as a parameter.
    pub fn from_lua(v: mlua::Value) -> P {
        use super::api::{EaseUd, ModifierUd, PathValueUd, StaggerUd};
        match v {
            mlua::Value::Nil => P::Nil,
            mlua::Value::Boolean(b) => P::Bool(b),
            mlua::Value::Integer(n) => P::Num(n as f64),
            mlua::Value::Number(n) => P::Num(n),
            mlua::Value::String(s) => P::Str(super::script::text(&s)),
            mlua::Value::Table(t) => P::Table(super::script::table(t)),
            mlua::Value::Function(f) => P::Func(Func::script(f)),
            mlua::Value::UserData(ud) => {
                if let Ok(s) = ud.borrow::<StaggerUd>() {
                    P::Stagger(s.0.clone())
                } else if let Ok(e) = ud.borrow::<EaseUd>() {
                    P::Ease(e.0.clone())
                } else if let Ok(m) = ud.borrow::<ModifierUd>() {
                    P::Modifier(m.0.clone())
                } else if let Ok(p) = ud.borrow::<PathValueUd>() {
                    P::Path(p.0.clone(), p.1)
                } else if let Ok(s) = ud.borrow::<super::scroll::ScrollUd>() {
                    P::Scroll(s.0.clone())
                } else {
                    P::Other(super::script::value(mlua::Value::UserData(ud)))
                }
            }
            other => P::Other(super::script::value(other)),
        }
    }
    /// The value it is, as state holds values: tables in full.
    pub fn value(&self, lua: Option<&mlua::Lua>) -> Result<Value, String> {
        Ok(match self {
            P::Nil => Value::Nil,
            P::Bool(b) => Value::Bool(*b),
            P::Num(n) => Value::Num(*n),
            P::Str(s) => Value::from(&**s),
            P::Table(Tbl::Lua(t)) => match lua {
                Some(lua) => t.value(lua)?,
                None => return Err("a script's table outside its script".into()),
            },
            P::Table(Tbl::App(t)) => {
                if t.keys.is_empty() {
                    Value::List(
                        t.seq
                            .iter()
                            .map(|p| p.value(lua))
                            .collect::<Result<Vec<_>, _>>()?
                            .into(),
                    )
                } else {
                    Value::record(
                        t.keys
                            .iter()
                            .map(|(k, p)| Ok((k.clone(), p.value(lua)?)))
                            .collect::<Result<Vec<_>, String>>()?,
                    )
                }
            }
            P::Other(v) => match lua {
                Some(lua) => v.value(lua)?,
                None => return Err(format!("no value from a {}", v.type_name())),
            },
            other => return Err(format!("no value from a {}", other.type_name())),
        })
    }
}

/// A table of parameters: a script's, read where it is, or an app's.
#[derive(Clone)]
pub(crate) enum Tbl {
    Lua(ScriptTable),
    #[cfg_attr(not(feature = "native"), allow(dead_code))]
    App(Rc<AppTable>),
}
/// An app's table: a list, named entries, or both.
#[derive(Default)]
pub(crate) struct AppTable {
    pub seq: Vec<P>,
    pub keys: Vec<(Rc<str>, P)>,
}
impl Tbl {
    /// The entry named `key`: nil when there is none.
    pub fn get(&self, key: &str) -> P {
        match self {
            Tbl::Lua(t) => t.get(key),
            Tbl::App(t) => t
                .keys
                .iter()
                .find(|(k, _)| &**k == key)
                .map_or(P::Nil, |(_, v)| v.clone()),
        }
    }
    pub fn has(&self, key: &str) -> bool {
        !self.get(key).is_nil()
    }
    /// How long its list is.
    pub fn len(&self) -> usize {
        match self {
            Tbl::Lua(t) => t.len(),
            Tbl::App(t) => t.seq.len(),
        }
    }
    /// Its list, in order.
    pub fn list(&self) -> Result<Vec<P>, String> {
        match self {
            Tbl::Lua(t) => t.list(),
            Tbl::App(t) => Ok(t.seq.clone()),
        }
    }
    /// Its named entries (a script's in its table's order), but those in
    /// `skip`.
    pub fn named(&self, skip: &[&str]) -> Result<Vec<(Rc<str>, P)>, String> {
        match self {
            Tbl::Lua(t) => t.named(skip),
            Tbl::App(t) => Ok(t
                .keys
                .iter()
                .filter(|(k, _)| !skip.contains(&&**k))
                .cloned()
                .collect()),
        }
    }
    /// The script's table it is, if a script's.
    pub fn lua(&self) -> Option<&mlua::Table> {
        match self {
            Tbl::Lua(t) => Some(t.lua()),
            Tbl::App(_) => None,
        }
    }
}

/// What an animation animates, found as it builds (elements mount after
/// the call that makes it).
#[derive(Clone)]
pub(crate) enum Targets {
    /// A script's: selectors, refs, elements, states, tables, lists of them.
    Lua(ScriptValue),
    /// An app's selectors (`#id`, `.class`, kinds, comma-separated).
    #[cfg_attr(not(feature = "native"), allow(dead_code))]
    Selectors(Rc<str>),
    /// An app's number states (Odin's and C's), seen as a script's.
    #[cfg(feature = "native")]
    Nums(Rc<Nums>),
}

/// An app's number states as anime's targets, each seen as a script's
/// state: a state of values kept equal to it both ways, made once as the
/// animation is, so what animates them each frame is a script state's path,
/// unchanged (the native feature's alone; Luau apps don't build it). Named,
/// they are one target's fields, as a Luau table's: each state takes only
/// the property of its name, chosen as the animation builds.
#[cfg(feature = "native")]
pub(crate) struct Nums(Vec<(Rc<Bridge>, bool)>);
/// A number state's state of values: one per state while an animation
/// holds it, so animations of the same state compose as a script state's.
#[cfg(feature = "native")]
pub(crate) struct Bridge {
    of: usize,
    shown: zgx::reactive::Signal<Value>,
    _kept: [zgx::reactive::Effect; 2],
}
#[cfg(feature = "native")]
thread_local! {
    /// Each number state's bridge, by the state's address.
    static BRIDGES: std::cell::RefCell<Vec<(usize, Weak<Bridge>)>> = const {
        std::cell::RefCell::new(Vec::new())
    };
    /// Each field state's (its bridge's address) property.
    static FIELDS: std::cell::RefCell<Vec<(usize, Rc<str>)>> = const {
        std::cell::RefCell::new(Vec::new())
    };
}
#[cfg(feature = "native")]
impl Bridge {
    fn of(runtime: &zgx::reactive::Runtime, state: zgx::reactive::Signal<f64>) -> Rc<Self> {
        let of = state.addr();
        if let Some(kept) = BRIDGES.with(|b| {
            b.borrow()
                .iter()
                .find(|(at, _)| *at == of)
                .and_then(|(_, b)| b.upgrade())
        }) {
            return kept;
        }
        let shown = runtime.signal(Value::Num(state.with_untracked(|n| *n)));
        let (from, into) = (state.clone(), shown.clone());
        let followed = runtime.effect(move || {
            let n = from.get();
            if !into.with_untracked(|v| matches!(v, Value::Num(m) if *m == n)) {
                into.set(Value::Num(n));
            }
        });
        let (from, into) = (shown.clone(), state);
        let written = runtime.effect(move || {
            // A number, or one a unit follows (`"12px"`).
            let n = from.with(|v| match v {
                Value::Num(n) => Some(*n),
                Value::Str(s) => {
                    let end = s
                        .find(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c)))
                        .unwrap_or(s.len());
                    s[..end].parse().ok()
                }
                _ => None,
            });
            if let Some(n) = n
                && into.with_untracked(|m| *m != n)
            {
                into.set(n);
            }
        });
        let bridge = Rc::new(Self {
            of,
            shown,
            _kept: [followed, written],
        });
        BRIDGES.with(|b| b.borrow_mut().push((of, Rc::downgrade(&bridge))));
        bridge
    }
}
#[cfg(feature = "native")]
impl Drop for Bridge {
    fn drop(&mut self) {
        let of = self.of;
        BRIDGES.with(|b| b.borrow_mut().retain(|(at, _)| *at != of));
    }
}
#[cfg(feature = "native")]
impl Nums {
    /// `states`, each a target of its own, animated whatever the property
    /// (as a Luau state), or with `fields` each the property of its name.
    pub fn new(
        runtime: &zgx::reactive::Runtime,
        states: Vec<(Rc<str>, zgx::reactive::Signal<f64>)>,
        fields: bool,
    ) -> Self {
        Self(
            states
                .into_iter()
                .map(|(name, state)| {
                    let bridge = Bridge::of(runtime, state);
                    if fields {
                        let at = bridge.shown.addr();
                        FIELDS.with(|f| f.borrow_mut().push((at, name)));
                    }
                    (bridge, fields)
                })
                .collect(),
        )
    }
    pub fn targets(&self) -> Vec<Target> {
        self.0
            .iter()
            .map(|(b, _)| Target::State(b.shown.clone()))
            .collect()
    }
}
#[cfg(feature = "native")]
impl Drop for Nums {
    fn drop(&mut self) {
        // Its own entries: the first of each address of its fields'.
        for (bridge, field) in &self.0 {
            if *field {
                let at = bridge.shown.addr();
                FIELDS.with(|f| {
                    let mut f = f.borrow_mut();
                    if let Some(i) = f.iter().position(|(a, _)| *a == at) {
                        f.remove(i);
                    }
                });
            }
        }
    }
}
/// Whether `target` takes the property `name`: all do but an app's field
/// state (`Nums`) named another, as the animation builds.
#[cfg(feature = "native")]
pub(crate) fn takes(target: &Target, name: &str) -> bool {
    let Target::State(state) = target else {
        return true;
    };
    FIELDS.with(|f| {
        let f = f.borrow();
        f.is_empty() || {
            let at = state.addr();
            f.iter().all(|(a, field)| *a != at || &**field == name)
        }
    })
}
