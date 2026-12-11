//! anime.js `createDraggable(target, params)`: drags an element's
//! translation with the pointer, within a container if given, and on
//! release throws it with its velocity onto a snap point with a spring.
//! Everything per move and per frame runs in Rust; scripts and apps hear the
//! callbacks they set. Its parameters are read through `P` and `Tbl`, a
//! script's or an app's alike.
use super::{
    build::{self, Ctx},
    ease::{Ease, Spring},
    engine::{Callbacks, Clip, Engine},
    param::{AppFn, ClipOwner, Func, P, Targets, Tbl},
    target::{Key, Target},
    value::V,
};
use crate::time::Instant;
use crate::{
    element::Element,
    node::{Lit, Prop},
};
use mlua::{Lua, MetaMethod, Table, UserData, UserDataMethods};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use zgx::input::{EventContext, InputEvent, PointerButton};

#[derive(Clone, Default)]
enum Snap {
    #[default]
    None,
    Step(f64),
    Points(Vec<f64>),
}
impl Snap {
    fn apply(&self, v: f64) -> f64 {
        match self {
            Snap::None => v,
            Snap::Step(step) if *step > 0. => (v / step).round() * step,
            Snap::Step(_) => v,
            Snap::Points(points) => points
                .iter()
                .copied()
                .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
                .unwrap_or(v),
        }
    }
}

#[derive(Clone, Default)]
struct Axis {
    enabled: bool,
    snap: Snap,
}

enum Container {
    None,
    /// Translation limits: top, right, bottom, left.
    Bounds([f64; 4]),
    /// An element's box (the first `Targets` names).
    Target(Targets),
}

#[derive(Default)]
struct DragState {
    /// Weak: the element's listener holds the draggable.
    element: Option<Weak<Element>>,
    listener: Option<crate::element::Listener>,
    enabled: bool,
    dragging: bool,
    pointer: (f64, f64),
    start: (f64, f64),
    limits: [f64; 4],
    velocity: (f64, f64),
    last: Option<(Instant, f64, f64)>,
    release: Option<Rc<Clip>>,
}

pub(crate) struct Draggable {
    engine: Rc<Engine>,
    /// Whose it is, a script's or an app's: weakly, so it keeps neither
    /// from going.
    owner: ClipOwner,
    x: Axis,
    y: Axis,
    container: Container,
    padding: [f64; 4],
    friction: f64,
    drag_speed: f64,
    velocity_multiplier: f64,
    max_velocity: f64,
    min_velocity: f64,
    release: (f64, f64, f64),
    cursor: bool,
    callbacks: [Option<Func>; 6],
    state: RefCell<DragState>,
    this: RefCell<Weak<Draggable>>,
}
const GRAB: usize = 0;
const DRAG: usize = 1;
const UPDATE: usize = 2;
const RELEASE: usize = 3;
const SNAP: usize = 4;
const SETTLE: usize = 5;

impl Draggable {
    fn element(&self) -> Option<Rc<Element>> {
        self.state.borrow().element.as_ref().and_then(Weak::upgrade)
    }
    fn position(&self) -> (f64, f64) {
        self.element().map_or((0., 0.), |e| {
            let (x, y) = e.translate();
            (x as f64, y as f64)
        })
    }
    fn call(&self, which: usize) {
        let Some(f) = &self.callbacks[which] else {
            return;
        };
        let Some(this) = self.this.borrow().upgrade() else {
            return;
        };
        match f {
            Func::Script(f) => f.draggable(&this),
            Func::App(f) => {
                if let AppFn::Drag(f) = &**f {
                    f(&this)
                }
            }
        }
    }
    /// The script it belongs to, if a live one does.
    pub(crate) fn owner(&self) -> &ClipOwner {
        &self.owner
    }
    fn ctx(&self) -> Ctx {
        Ctx {
            script: self.owner.vm(),
            engine: self.engine.clone(),
        }
    }
    /// Translation limits from the container, as [top, right, bottom, left].
    fn limits(&self, element: &Element) -> [f64; 4] {
        let unbounded = [
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        let own = element.read(|s, id| s.bounds(id));
        match &self.container {
            Container::None => unbounded,
            Container::Bounds(b) => *b,
            Container::Target(targets) => {
                if !self.owner.alive() {
                    return unbounded;
                }
                let Ok(targets) = build::targets(&self.ctx(), targets) else {
                    return unbounded;
                };
                let Some(Target::Element(container)) = targets.into_iter().next() else {
                    return unbounded;
                };
                let (Some(c), Some(t)) = (container.read(|s, id| s.bounds(id)), own) else {
                    return unbounded;
                };
                let [pt, pr, pb, pl] = self.padding;
                [
                    (c.y - t.y) as f64 + pt,
                    ((c.x + c.width) - (t.x + t.width)) as f64 - pr,
                    ((c.y + c.height) - (t.y + t.height)) as f64 - pb,
                    (c.x - t.x) as f64 + pl,
                ]
            }
        }
    }
    /// Past a limit, a drag moves `1 - friction` as far.
    fn resist(&self, v: f64, min: f64, max: f64) -> f64 {
        let give = 1. - self.friction.clamp(0., 1.);
        if v < min {
            min - (min - v) * give
        } else if v > max {
            max + (v - max) * give
        } else {
            v
        }
    }
    fn write(&self, x: f64, y: f64) {
        let Some(element) = self.element() else {
            return;
        };
        let target = Target::Element(element);
        let mut writes = Vec::new();
        if self.x.enabled {
            writes.push((target.clone(), Key::X, V::Num(x), None));
        }
        if self.y.enabled {
            writes.push((target, Key::Y, V::Num(y), None));
        }
        self.engine.set_now(writes);
    }
    fn on_event(self: &Rc<Self>, event: &mut EventContext) {
        if !self.state.borrow().enabled {
            return;
        }
        match event.event.clone() {
            InputEvent::PointerDown {
                x,
                y,
                button: PointerButton::Primary,
            } => {
                let Some(element) = self.element() else {
                    return;
                };
                if let Some(release) = self.state.borrow_mut().release.take() {
                    release.cancel();
                }
                let limits = self.limits(&element);
                let start = self.position();
                let (x, y) = in_parent(&element, x, y);
                {
                    let mut s = self.state.borrow_mut();
                    s.dragging = true;
                    s.pointer = (x as f64, y as f64);
                    s.start = start;
                    s.limits = limits;
                    s.velocity = (0., 0.);
                    // The interface's clock, which the throw's speed is
                    // read on (a test's or an offline render's own).
                    s.last = Some((zgx::clock::now(), start.0, start.1));
                }
                if self.cursor {
                    element.set_style(Prop::Cursor, Lit::Str("grabbing".into()));
                    self.engine.set_now(Vec::new());
                }
                event.capture_pointer();
                event.stop_propagation();
                self.call(GRAB);
            }
            InputEvent::PointerMove { x, y } if self.state.borrow().dragging => {
                let (x, y) = match self.element() {
                    Some(element) => in_parent(&element, x, y),
                    None => (x, y),
                };
                let (nx, ny) = {
                    let s = self.state.borrow();
                    let dx = (x as f64 - s.pointer.0) * self.drag_speed;
                    let dy = (y as f64 - s.pointer.1) * self.drag_speed;
                    let [top, right, bottom, left] = s.limits;
                    (
                        self.resist(s.start.0 + dx, left, right),
                        self.resist(s.start.1 + dy, top, bottom),
                    )
                };
                let now = zgx::clock::now();
                {
                    let mut s = self.state.borrow_mut();
                    if let Some((at, px, py)) = s.last {
                        let ms = (now - at).as_secs_f64() * 1000.;
                        if ms > 0. {
                            // Smoothed px/ms, so one jittery move does not
                            // decide the throw.
                            let (vx, vy) = ((nx - px) / ms, (ny - py) / ms);
                            s.velocity =
                                (s.velocity.0 * 0.5 + vx * 0.5, s.velocity.1 * 0.5 + vy * 0.5);
                        }
                    }
                    s.last = Some((now, nx, ny));
                }
                self.write(nx, ny);
                self.call(DRAG);
                self.call(UPDATE);
            }
            InputEvent::PointerUp { .. } | InputEvent::PointerCancel
                if self.state.borrow().dragging =>
            {
                self.state.borrow_mut().dragging = false;
                event.release_pointer();
                self.throw();
            }
            _ => {}
        }
    }
    /// Projects the release velocity, clamps and snaps, then springs there.
    fn throw(self: &Rc<Self>) {
        let Some(element) = self.element() else {
            return;
        };
        if self.cursor {
            element.set_style(Prop::Cursor, Lit::Str("grab".into()));
        }
        self.call(RELEASE);
        let (x, y) = self.position();
        let (limits, (vx, vy)) = {
            let s = self.state.borrow();
            (s.limits, s.velocity)
        };
        let clamp_v = |v: f64| {
            let speed =
                (v.abs() * self.velocity_multiplier).clamp(self.min_velocity, self.max_velocity);
            speed * v.signum()
        };
        // Velocity in px/ms carried for about a sixth of a second.
        let projected = (x + clamp_v(vx) * 160., y + clamp_v(vy) * 160.);
        let [top, right, bottom, left] = limits;
        let tx = self
            .x
            .snap
            .apply(projected.0)
            .clamp(left.min(right), right.max(left));
        let ty = self
            .y
            .snap
            .apply(projected.1)
            .clamp(top.min(bottom), bottom.max(top));
        let snapped = (tx, ty) != projected;
        let (mass, stiffness, damping) = self.release;
        let spring = Rc::new(Spring::new(mass, stiffness, damping, 0.));
        let duration = spring.settle * 1000.;
        let target = Target::Element(element);
        let mut writes = Vec::new();
        if self.x.enabled {
            writes.push((target.clone(), Key::X, V::Num(tx)));
        }
        if self.y.enabled {
            writes.push((target, Key::Y, V::Num(ty)));
        }
        let settle = self.callbacks[SETTLE].as_ref().map(|_| {
            let this = Rc::downgrade(self);
            // The settle callback receives the draggable, not the clip.
            Func::App(Rc::new(AppFn::Clip(Box::new(move |_| {
                if let Some(this) = this.upgrade() {
                    this.call(SETTLE);
                }
            }))))
        });
        let clip = self.engine.tween(
            self.owner.clone(),
            writes,
            duration,
            Ease::Spring(spring),
            Callbacks {
                complete: settle,
                ..Default::default()
            },
        );
        self.state.borrow_mut().release = Some(clip);
        if snapped {
            self.call(SNAP);
        }
    }
    /// Attaches to the target once it is mounted. The element's listener
    /// keeps the draggable alive, as anime.js keeps draggables whether or
    /// not a script holds them.
    fn attach(self: &Rc<Self>, element: Rc<Element>) {
        let this = self.clone();
        let listener: crate::element::Listener = Rc::new(move |event| this.on_event(event));
        element.listen(listener.clone());
        if self.cursor {
            element.set_style(Prop::Cursor, Lit::Str("grab".into()));
            self.engine.set_now(Vec::new());
        }
        let mut s = self.state.borrow_mut();
        s.element = Some(Rc::downgrade(&element));
        s.listener = Some(listener);
    }
    fn detach(&self) {
        let mut s = self.state.borrow_mut();
        let listener = s.listener.take();
        if let (Some(element), Some(listener)) =
            (s.element.as_ref().and_then(Weak::upgrade), listener)
        {
            element
                .listeners
                .borrow_mut()
                .retain(|l| !Rc::ptr_eq(l, &listener));
        }
        if let Some(release) = s.release.take() {
            release.cancel();
        }
    }
}

/// What [`Draggable::act`] does, or reads.
pub(crate) mod op {
    pub const ENABLE: u32 = 0;
    pub const DISABLE: u32 = 1;
    /// Stops its throw where it is.
    pub const STOP: u32 = 2;
    /// Back to where it began, dragging on.
    pub const RESET: u32 = 3;
    /// Back to where it began, dragging no more.
    pub const REVERT: u32 = 4;
    /// Its `x` (or `y`) made `arg`.
    pub const SET_X: u32 = 5;
    pub const SET_Y: u32 = 6;
    // What it is: `arg` unused.
    pub const X: u32 = 32;
    pub const Y: u32 = 33;
    pub const DRAGGING: u32 = 34;
    pub const ENABLED: u32 = 35;
    /// How fast it moves, px/ms.
    pub const VELOCITY: u32 = 36;
}

impl Draggable {
    /// Does `op` with `arg`, or reads what it names: what it read (a
    /// boolean 0 or 1), 0 for what it did.
    pub(crate) fn act(&self, op: u32, arg: f64) -> f64 {
        let flag = |b: bool| b as u8 as f64;
        match op {
            op::ENABLE => self.state.borrow_mut().enabled = true,
            op::DISABLE => self.state.borrow_mut().enabled = false,
            op::STOP => {
                if let Some(release) = self.state.borrow_mut().release.take() {
                    release.cancel();
                }
            }
            op::RESET => self.write(0., 0.),
            op::REVERT => {
                self.detach();
                self.write(0., 0.);
            }
            op::SET_X => {
                let y = self.position().1;
                self.write(arg, y);
            }
            op::SET_Y => {
                let x = self.position().0;
                self.write(x, arg);
            }
            op::X => return self.position().0,
            op::Y => return self.position().1,
            op::DRAGGING => return flag(self.state.borrow().dragging),
            op::ENABLED => return flag(self.state.borrow().enabled),
            op::VELOCITY => {
                let (vx, vy) = self.state.borrow().velocity;
                return (vx * vx + vy * vy).sqrt();
            }
            _ => {}
        }
        0.
    }
}

#[derive(Clone)]
pub(crate) struct DraggableUd(pub Rc<Draggable>);
impl UserData for DraggableUd {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            let d = this.0.clone();
            let read = |op| mlua::Value::Number(d.act(op, 0.));
            Ok(match key.as_str() {
                "x" => read(op::X),
                "y" => read(op::Y),
                "isDragging" => mlua::Value::Boolean(d.act(op::DRAGGING, 0.) != 0.),
                "enabled" => mlua::Value::Boolean(d.act(op::ENABLED, 0.) != 0.),
                "velocity" => read(op::VELOCITY),
                "enable" | "disable" | "reset" | "revert" | "stop" | "setX" | "setY" => {
                    let which = match key.as_str() {
                        "enable" => op::ENABLE,
                        "disable" => op::DISABLE,
                        "stop" => op::STOP,
                        "reset" => op::RESET,
                        "setX" => op::SET_X,
                        "setY" => op::SET_Y,
                        _ => op::REVERT,
                    };
                    let f = lua.create_function(move |_, args: mlua::MultiValue| {
                        let mut args: Vec<mlua::Value> = args.into_iter().collect();
                        if matches!(args.first(), Some(mlua::Value::UserData(ud)) if ud.is::<DraggableUd>()) {
                            args.remove(0);
                        }
                        let arg = match args.first() {
                            Some(mlua::Value::Integer(n)) => *n as f64,
                            Some(mlua::Value::Number(n)) => *n,
                            _ => 0.,
                        };
                        d.act(which, arg);
                        Ok(())
                    })?;
                    mlua::Value::Function(f)
                }
                _ => mlua::Value::Nil,
            })
        });
    }
}

fn axis(v: P) -> Result<Axis, String> {
    Ok(match v {
        P::Nil | P::Bool(true) => Axis {
            enabled: true,
            snap: Snap::None,
        },
        P::Bool(false) => Axis::default(),
        P::Table(t) => Axis {
            enabled: true,
            snap: snap(t.get("snap"))?,
        },
        other => {
            return Err(format!(
                "an axis is true, false or a table, not {}",
                other.type_name()
            ));
        }
    })
}
fn number(v: &P) -> Result<f64, String> {
    build::number(v).ok_or_else(|| format!("expected a number, got {}", v.type_name()))
}
fn snap(v: P) -> Result<Snap, String> {
    Ok(match v {
        P::Nil => Snap::None,
        P::Num(n) => Snap::Step(n),
        P::Table(t) => Snap::Points(t.list()?.iter().map(number).collect::<Result<_, _>>()?),
        other => {
            return Err(format!(
                "snap is a step or a list of points, not {}",
                other.type_name()
            ));
        }
    })
}
fn four(v: &P) -> Result<[f64; 4], String> {
    Ok(match v {
        P::Num(n) => [*n; 4],
        P::Table(t) => {
            let v: Vec<f64> = t.list()?.iter().map(number).collect::<Result<_, _>>()?;
            match v.as_slice() {
                [a] => [*a; 4],
                [a, b] => [*a, *b, *a, *b],
                [a, b, c, d] => [*a, *b, *c, *d],
                _ => return Err("give one, two or four values".into()),
            }
        }
        _ => [0.; 4],
    })
}

/// A draggable of `params` for `owner`, its container given: attached by
/// [`attach_when_mounted`].
fn new(
    engine: Rc<Engine>,
    owner: ClipOwner,
    params: &Tbl,
    container: Container,
) -> Result<Rc<Draggable>, String> {
    let get = |k: &str| params.get(k);
    let number = |k: &str, d: f64| -> Result<f64, String> {
        match get(k) {
            P::Nil => Ok(d),
            v => number(&v).map_err(|e| format!("{k}: {e}")),
        }
    };
    let mut x = axis(get("x"))?;
    let mut y = axis(get("y"))?;
    // A shared `snap` applies to both axes.
    if let s @ (Snap::Step(_) | Snap::Points(_)) = snap(get("snap"))? {
        if matches!(x.snap, Snap::None) {
            x.snap = s.clone();
        }
        if matches!(y.snap, Snap::None) {
            y.snap = s;
        }
    }
    let callback = |names: [&str; 2]| match names.map(get) {
        [P::Func(f), _] | [_, P::Func(f)] => Some(f),
        _ => None,
    };
    let draggable = Rc::new(Draggable {
        engine,
        owner,
        x,
        y,
        container,
        padding: four(&get("containerPadding"))?,
        friction: number("containerFriction", 0.8)?,
        drag_speed: number("dragSpeed", 1.)?,
        velocity_multiplier: number("velocityMultiplier", 1.)?,
        max_velocity: number("maxVelocity", 50.)?,
        min_velocity: number("minVelocity", 0.)?,
        release: (
            number("releaseMass", 1.)?,
            number("releaseStiffness", 80.)?,
            number("releaseDamping", 20.)?,
        ),
        cursor: !matches!(get("cursor"), P::Bool(false)),
        callbacks: [
            callback(["onGrab", "on_grab"]),
            callback(["onDrag", "on_drag"]),
            callback(["onUpdate", "on_update"]),
            callback(["onRelease", "on_release"]),
            callback(["onSnap", "on_snap"]),
            callback(["onSettle", "on_settle"]),
        ],
        state: RefCell::new(DragState {
            enabled: true,
            ..Default::default()
        }),
        this: RefCell::default(),
    });
    *draggable.this.borrow_mut() = Rc::downgrade(&draggable);
    Ok(draggable)
}

/// Attaches `draggable` to the first element `target` names once it is
/// mounted. Until then the pending attachment keeps the draggable.
fn attach_when_mounted(draggable: &Rc<Draggable>, target: Targets) {
    let (this, attached) = (draggable.clone(), Rc::new(Cell::new(false)));
    draggable.engine.defer(Rc::new(move || {
        if attached.get() {
            return true;
        }
        if !this.owner.alive() {
            return true;
        }
        let Ok(targets) = build::targets(&this.ctx(), &target) else {
            return true;
        };
        match targets.into_iter().find_map(|t| match t {
            Target::Element(e) => Some(e),
            _ => None,
        }) {
            Some(element) => {
                this.attach(element);
                attached.set(true);
                true
            }
            None => false,
        }
    }));
}

/// `anime.createDraggable(target, params)`.
pub(crate) fn create(
    lua: &Lua,
    target: mlua::Value,
    params: Option<Table>,
) -> mlua::Result<DraggableUd> {
    let env = crate::node::env(lua)?;
    crate::reloads::top_level(lua, "anime.createDraggable");
    let engine = env.engine.clone();
    let owner: Weak<dyn super::script::ScriptVm> = env.vm.clone();
    drop(env);
    let params = match params {
        Some(p) => p,
        None => lua.create_table()?,
    };
    let container = match params.get::<mlua::Value>("container")? {
        mlua::Value::Nil => Container::None,
        mlua::Value::Table(t) if t.raw_len() == 4 => Container::Bounds(
            four(&P::from_lua(mlua::Value::Table(t))).map_err(mlua::Error::runtime)?,
        ),
        other => Container::Target(Targets::Lua(super::script::value(other))),
    };
    let draggable = new(
        engine,
        ClipOwner::Script(owner),
        &super::script::table(params),
        container,
    )
    .map_err(mlua::Error::runtime)?;
    attach_when_mounted(&draggable, Targets::Lua(super::script::value(target)));
    Ok(DraggableUd(draggable))
}

/// `createDraggable(target, params)` for an app (Odin's, C's): the first
/// element `target` names (`#id`, `.class`) dragged, its container
/// (`container`) a selector or four limits.
#[cfg_attr(not(feature = "native"), allow(dead_code))]
pub(crate) fn create_app(
    engine: Rc<Engine>,
    owner: ClipOwner,
    target: &str,
    params: &Tbl,
) -> Result<Rc<Draggable>, String> {
    let container = match params.get("container") {
        P::Nil => Container::None,
        P::Str(s) => Container::Target(Targets::Selectors(s)),
        bounds @ P::Table(_) => Container::Bounds(four(&bounds)?),
        other => {
            return Err(format!(
                "a container is a selector or four limits, not {}",
                other.type_name()
            ));
        }
    };
    let draggable = new(engine, owner, params, container)?;
    attach_when_mounted(&draggable, Targets::Selectors(Rc::from(target)));
    Ok(draggable)
}

/// Window point (`x`, `y`) in the space the element's `x` and `y` move it
/// in, its parent's: a zoomed or scaled one follows the pointer.
fn in_parent(element: &crate::element::Element, x: f32, y: f32) -> (f32, f32) {
    element
        .read(|scene, id| {
            scene
                .parent(id)
                .and_then(|parent| scene.point_in(parent, x, y))
        })
        .flatten()
        .unwrap_or((x, y))
}
