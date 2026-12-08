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
    extras: &[("REF", extra::REF), ("ON_CLEANUP", extra::ON_CLEANUP)],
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
    /// The frame clock of the interface shown, where it has one: what
    /// steps animations and a model's clip a pose a frame (zgx-c's scenes).
    static FRAMES: RefCell<Option<zgx::frame::FrameClock>> = const { RefCell::new(None) };
    /// The runtime and tasks of the interface shown.
    static RUNTIME: RefCell<Option<(zgx::reactive::Runtime, Option<zgx::compose::Tasks>)>> =
        const { RefCell::new(None) };
    /// What lets go of an area's own as the interface shown goes (anime's
    /// engine), set by the area as it makes it.
    static UNHOSTS: RefCell<Vec<fn(u64)>> = const { RefCell::new(Vec::new()) };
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
            RUNTIME.with(|r| r.borrow_mut().take());
            let unhosts = UNHOSTS.with(|u| u.borrow().clone());
            for unhost in unhosts {
                unhost(self.0);
            }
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
        }
        let platform = cx.try_service::<zgx::platform::PlatformService>();
        PLATFORM.with(|p| *p.borrow_mut() = platform.map(|p| (*p).clone()));
        // A host without frames (a test's) has none to step a clip by.
        let frames = cx.try_service::<zgx::frame::FrameClock>();
        FRAMES.with(|f| *f.borrow_mut() = frames.map(|f| (*f).clone()));
        let tasks = cx
            .try_service::<zgx::compose::TaskRunner>()
            .map(|_| cx.tasks());
        RUNTIME.with(|r| *r.borrow_mut() = Some((cx.runtime().clone(), tasks)));
        super::overlays::with_toasts(view)
    })
}

/// The interface shown: its runtime, tasks and frames.
pub(crate) struct Shown {
    pub runtime: zgx::reactive::Runtime,
    pub tasks: Option<zgx::compose::Tasks>,
    pub frames: Option<zgx::frame::FrameClock>,
}
/// The interface shown, if one is.
pub(crate) fn shown() -> Option<Shown> {
    let (runtime, tasks) = RUNTIME.with(|r| r.borrow().clone())?;
    Some(Shown {
        runtime,
        tasks,
        frames: frames(),
    })
}
/// Which interface shows: a number each one mounted takes.
pub(crate) fn host() -> u64 {
    HOST.with(Cell::get)
}
/// Calls `unhost` with an interface's number as each goes, from now on:
/// an area adds its own once.
pub(crate) fn on_unhost(unhost: fn(u64)) {
    UNHOSTS.with(|u| u.borrow_mut().push(unhost));
}

/// The platform of the interface shown, if it has one.
#[doc(hidden)]
pub fn platform() -> Option<zgx::platform::PlatformService> {
    PLATFORM.with(|p| p.borrow().clone())
}

/// The frame clock of the interface shown, if it has one: for a task
/// [`spawn`] runs, which runs once one shows.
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
