//! Refs, cleanups and timers, made as node.rs makes a script's: `ui.ref()`
//! (`extra::REF`, the mounted nodes a handle follows), `ui.on_cleanup`
//! (`extra::ON_CLEANUP`, called as its node goes) and `ui.every` /
//! `ui.after` ([`timer`], on zgx's own clock, waking the app only as they
//! fire). Effects and batches are the runtime's own (zgx-c's
//! `zgx_effect_new`, `zgx_batch`).
//!
//! Kinds `5 * kind::AREA..`, properties `0xF000 + 5 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra};
use crate::native::{Callback, RawNode, RawProp, Tree, called, tag};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    rc::Rc,
    time::Duration,
};
use zgx::{
    compose::{NodeHandle, View, component},
    reactive::{Runtime, Signal},
};

/// This area's number.
pub const AREA_NUMBER: u16 = 5;

pub(super) const AREA: Area = Area {
    name: "reactive",
    number: AREA_NUMBER,
    kinds: &[],
    extras: &[
        ("REF", extra::REF),
        ("ON_CLEANUP", extra::ON_CLEANUP),
        ("MAP", extra::MAP),
        ("MAP_TO", extra::MAP_TO),
    ],
};

/// This area's kinds.
pub mod kind {}
/// This area's properties.
pub mod extra {
    const AT: u16 = super::first_extra(super::AREA_NUMBER);
    /// The ref (`a`, a [`super::NodeRef`] handle) that holds this node
    /// while it is mounted.
    pub const REF: u16 = AT;
    /// Called (a `Callback`) as the node goes.
    pub const ON_CLEANUP: u16 = AT + 1;
    /// A style following a number state, mapped from one range to another
    /// in Rust (`ui.map`), with `MAP_TO` after it: `a` the state (`tag`
    /// `STATE_NUM` or `STATE_F32`), `b` and `c` the range it maps from;
    /// `word` the style (its low 16 bits), held within the range it maps
    /// to (bit 16), and which ends are number states, not numbers (bits
    /// 17 to 20: from's start and end, to's).
    pub const MAP: u16 = AT + 2;
    /// The range a `MAP` maps to: `a` its start, `b` its end.
    pub const MAP_TO: u16 = AT + 3;
}

/// The view of a node of one of this area's kinds: none yet.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    _tree: &Tree,
    _at: usize,
    _raw: &RawNode,
    _own: &[RawProp],
) -> Option<Made> {
    None
}

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp]) -> View {
    let mut map = None;
    for p in own {
        match p.prop {
            extra::REF if p.a != 0 => {
                let raw = p.a as usize as *const NodeRef;
                // SAFETY: the caller's live handle, counted once more here.
                let r = unsafe {
                    Rc::increment_strong_count(raw);
                    Rc::from_raw(raw)
                };
                view = view.on_mount(move |handle| r.attach(handle));
            }
            extra::MAP => map = Some(p),
            extra::MAP_TO => {
                if let Some(map) = map.take() {
                    // SAFETY: the caller's.
                    view = unsafe { mapped(view, map, p) };
                }
            }
            extra::ON_CLEANUP if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: Callback = unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
                let cleanup = Cleanup(called(f, p));
                view = view.on_mount(move |handle| handle.retain(cleanup));
            }
            _ => {}
        }
    }
    view
}

/// Calls its function as it drops: with its node.
struct Cleanup((Callback, *mut c_void, *mut c_void));
impl Drop for Cleanup {
    fn drop(&mut self) {
        let (f, data, user) = self.0;
        // SAFETY: the caller's, live while the node is.
        unsafe { f(data, user) }
    }
}

/// `ui.ref()`: the nodes mounted with `extra::REF` set to it, in the order
/// they mounted. Reading it (`count`, `first`) in an effect or computed
/// follows it: it changes as they mount and go.
#[doc(hidden)]
pub struct NodeRef {
    nodes: RefCell<Vec<NodeHandle>>,
    /// Bumped on each mount and removal.
    changed: Signal<u64>,
}
impl NodeRef {
    pub fn new(runtime: &Runtime) -> Rc<Self> {
        Rc::new(Self {
            nodes: RefCell::default(),
            changed: runtime.signal(0),
        })
    }
    fn attach(self: &Rc<Self>, handle: NodeHandle) {
        self.nodes.borrow_mut().retain(NodeHandle::is_mounted);
        self.nodes.borrow_mut().push(handle.clone());
        handle.retain(Detach {
            r: Rc::downgrade(self),
            node: handle.clone(),
        });
        self.changed.update(|n| *n += 1);
    }
    /// How many of its nodes are mounted (tracked).
    pub fn count(&self) -> usize {
        self.changed.with(|_| ());
        let nodes = self.nodes.borrow();
        nodes.iter().filter(|n| n.is_mounted()).count()
    }
    /// The first of its nodes mounted (tracked).
    pub fn first(&self) -> Option<NodeHandle> {
        self.changed.with(|_| ());
        self.peek()
    }
    /// The first of its nodes mounted, untracked.
    pub fn peek(&self) -> Option<NodeHandle> {
        let nodes = self.nodes.borrow();
        nodes.iter().find(|n| n.is_mounted()).cloned()
    }
}
/// Takes a node off its ref as the node goes, and tells whoever reads it.
struct Detach {
    r: std::rc::Weak<NodeRef>,
    node: NodeHandle,
}
impl Drop for Detach {
    fn drop(&mut self) {
        let Some(r) = self.r.upgrade() else { return };
        let gone = self.node.node();
        r.nodes.borrow_mut().retain(|n| n.node() != gone);
        r.changed.update(|n| *n += 1);
    }
}

thread_local! {
    /// Where this thread's timers run: the tasks of the interface shown
    /// ([`hosted`]); those made before it mounts wait there.
    static TIMERS: crate::timers::Timers = crate::timers::Timers::default();
    /// The platform of the interface shown: clipboard, URLs, notifications.
    static PLATFORM: RefCell<Option<zgx::platform::PlatformService>> =
        const { RefCell::new(None) };
    /// The frames of the interface shown: what steps a model's clip a pose
    /// a frame (zgx-c's scenes).
    static FRAMES: RefCell<Option<zgx::frame::FrameClock>> = const { RefCell::new(None) };
    /// Which interface shown set them: the last to mount.
    static HOST: Cell<u64> = const { Cell::new(0) };
}

/// Lets go of what an interface set as it goes, unless a later one set it
/// since.
struct Unhost(u64);
impl Drop for Unhost {
    fn drop(&mut self) {
        if HOST.with(Cell::get) == self.0 {
            TIMERS.with(|timers| timers.forget_tasks());
            PLATFORM.with(|p| p.borrow_mut().take());
            FRAMES.with(|f| f.borrow_mut().take());
        }
    }
}

/// `view` as an app's (or a headless interface's) whole interface: its
/// tasks run this thread's timers, its platform serves the clipboard and
/// the rest of `areas::platform`, and toasts show over it.
#[doc(hidden)]
pub fn hosted(view: View) -> View {
    component(move |cx| {
        let host = HOST.with(|h| {
            h.set(h.get() + 1);
            h.get()
        });
        cx.retain(Unhost(host));
        if cx.try_service::<zgx::compose::TaskRunner>().is_some() {
            let tasks = cx.tasks();
            TIMERS.with(|timers| timers.set_tasks(tasks));
            // A host without frames (a test's) has none to step a clip by.
            let frames = cx.try_service::<zgx::frame::FrameClock>();
            FRAMES.with(|f| *f.borrow_mut() = frames.map(|f| (*f).clone()));
        }
        let platform = cx.try_service::<zgx::platform::PlatformService>();
        PLATFORM.with(|p| *p.borrow_mut() = platform.map(|p| (*p).clone()));
        super::overlays::with_toasts(view)
    })
}

/// The platform of the interface shown, if it has one.
#[doc(hidden)]
pub fn platform() -> Option<zgx::platform::PlatformService> {
    PLATFORM.with(|p| p.borrow().clone())
}

/// The frames of the interface shown, if one is: for a task [`spawn`]
/// runs, which runs once one shows.
#[doc(hidden)]
pub fn frames() -> Option<zgx::frame::FrameClock> {
    FRAMES.with(|f| f.borrow().clone())
}

/// Runs `task` with this thread's timers (once the interface shows).
#[doc(hidden)]
pub fn spawn(task: impl std::future::Future<Output = ()> + 'static) {
    TIMERS.with(|timers| timers.spawn(task));
}

/// A timer: stops as it drops.
#[doc(hidden)]
pub struct Timer(#[allow(dead_code)] crate::timers::Stop, Rc<Cell<bool>>);
impl Timer {
    /// Whether it still runs (stopped, or `fire` said stop, or it fired
    /// once and doesn't repeat: not).
    pub fn running(&self) -> bool {
        self.1.get()
    }
}

/// `ui.every(ms, fire)` (`repeat`) or `ui.after(ms, fire)`: `fire` after
/// `period`, then every `period` while `repeat` and it returns true. `ui.after(0)`
/// runs before the next frame; `ui.every` ticks no faster than every
/// millisecond.
#[doc(hidden)]
pub fn timer(period: Duration, repeat: bool, fire: impl FnMut() -> bool + 'static) -> Timer {
    let period = match repeat {
        true => period.max(Duration::from_millis(1)),
        false => period,
    };
    let stop = TIMERS.with(|timers| timers.start(period, repeat, fire));
    let handle = stop.handle();
    Timer(stop, handle)
}

/// Where `needle` is in `text`, as a script's `state:find` finds it: each
/// match's byte range (not overlapping, ASCII letters' case folded unless
/// `case`), at most `limit`, and whether there were more.
#[doc(hidden)]
pub fn find_text(
    text: &str,
    needle: &[u8],
    case: bool,
    limit: usize,
) -> (Vec<(usize, usize)>, bool) {
    crate::value::find_all(&[text.as_bytes()], needle, case, limit)
}

/// `view` with the style `map` names following its state, mapped from its
/// range to `to`'s, as a script's `ui.map` (`node::MapSpec`): in Rust, as
/// the states it reads change.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cold]
#[inline(never)]
unsafe fn mapped(view: View, map: &RawProp, to: &RawProp) -> View {
    enum End {
        Num(f64),
        State(Signal<f64>),
    }
    let Some(&prop) = crate::node::Prop::ALL.get(usize::from(map.word as u16)) else {
        return view;
    };
    let clamp = map.word & 1 << 16 != 0;
    let end = |bits: u64, n: u32| match map.word & 1 << (17 + n) != 0 {
        // SAFETY: the caller's.
        true if bits != 0 => End::State(unsafe { crate::native::held::<f64>(bits) }),
        true => End::Num(f64::NAN),
        false => End::Num(f64::from_bits(bits)),
    };
    let ends = [end(map.b, 0), end(map.c, 1), end(to.a, 2), end(to.b, 3)];
    let (num, single) = match (map.tag, map.a) {
        (_, 0) => return view,
        // SAFETY (each): the caller's.
        (tag::STATE_NUM, a) => (Some(unsafe { crate::native::held::<f64>(a) }), None),
        (tag::STATE_F32, a) => (None, Some(unsafe { crate::native::held::<f32>(a) })),
        _ => return view,
    };
    view.more_style(move |out| {
        let read = |end: &End| match end {
            End::Num(v) => *v,
            End::State(s) => s.get(),
        };
        let finite = |v: f64| v.is_finite().then_some(v);
        let at = match (&num, &single) {
            (Some(s), _) => s.get(),
            (_, Some(s)) => f64::from(s.get()),
            _ => f64::NAN,
        };
        let [a, b, c, d] = ends.each_ref().map(|e| finite(read(e)));
        let value = crate::node::map_number(finite(at), [a, b], [c, d], clamp);
        let styles = out.get_or_insert_with(zgx::style::Styles::new);
        crate::lower::apply(styles, prop, &crate::node::Lit::Num(value));
    })
}
