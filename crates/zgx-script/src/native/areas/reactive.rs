//! Refs, cleanups and timers, made as node.rs makes a script's: `ui.ref()`
//! (`extra::REF`, the mounted nodes a handle follows), `ui.on_cleanup`
//! (`extra::ON_CLEANUP`, called as its node goes) and `ui.every` /
//! `ui.after` ([`timer`], on zgx's own clock, waking the app only as they
//! fire). Effects and batches are the runtime's own (zgx-c's
//! `zgx_effect_new`, `zgx_batch`).
//!
//! Kinds `5 * kind::AREA..`, properties `0xF000 + 5 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra, first_kind};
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
    style::Styled,
};

/// This area's number.
pub const AREA_NUMBER: u16 = 5;

pub(super) const AREA: Area = Area {
    name: "reactive",
    number: AREA_NUMBER,
    kinds: &[("COMPONENT", kind::COMPONENT), ("CHILDREN", kind::CHILDREN)],
    extras: &[
        ("REF", extra::REF),
        ("ON_CLEANUP", extra::ON_CLEANUP),
        ("PROVIDE", extra::PROVIDE),
        ("BUILD_FN", extra::BUILD_FN),
        ("LABEL_FOLLOWED", extra::LABEL_FOLLOWED),
        ("MAP", extra::MAP),
        ("MAP_TO", extra::MAP_TO),
        ("BUILD_FREE", extra::BUILD_FREE),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    /// A component: its `extra::BUILD_FN` makes its tree as it mounts,
    /// where `use_context` reads what is provided above it.
    pub const COMPONENT: u16 = first_kind(AREA_NUMBER);
    /// Where a component's tree shows the children its node was given
    /// (Luau's `props.children`); outside a component's build, nothing.
    pub const CHILDREN: u16 = first_kind(AREA_NUMBER) + 1;
}
/// This area's properties.
pub mod extra {
    const AT: u16 = super::first_extra(super::AREA_NUMBER);
    /// The ref (`a`, a [`super::NodeRef`] handle) that holds this node
    /// while it is mounted.
    pub const REF: u16 = AT;
    /// Called (a `Callback`) as the node goes.
    pub const ON_CLEANUP: u16 = AT + 1;
    /// A value given to the subtree (`a`) under a name (`b` its bytes, `c`
    /// their length), read by its components' builds (`use_context`).
    pub const PROVIDE: u16 = AT + 2;
    /// A component's build: a `RowFn` writing its tree (index 0).
    pub const BUILD_FN: u16 = AT + 3;
    /// What assistive technology names it, a text state (`a`) followed.
    pub const LABEL_FOLLOWED: u16 = AT + 4;
    /// A style following a number state, mapped from one range to another
    /// in Rust (`ui.map`), with `MAP_TO` after it: `a` the state (`tag`
    /// `STATE_NUM` or `STATE_F32`), `b` and `c` the range it maps from;
    /// `word` the style (its low 16 bits), held within the range it maps
    /// to (bit 16), and which ends are number states, not numbers (bits
    /// 17 to 20: from's start and end, to's).
    pub const MAP: u16 = AT + 5;
    /// The range a `MAP` maps to: `a` its start, `b` its end.
    pub const MAP_TO: u16 = AT + 6;
    /// A component's: called (a `Callback`, with `b` and `c`) once, as
    /// the instance goes, or as its view does if it never mounted: what
    /// frees the data its build is given.
    pub const BUILD_FREE: u16 = AT + 7;
}

/// What the components below a node are given: each name's value, the
/// nearest last.
#[derive(Default)]
struct Provided(Vec<(Rc<str>, u64)>);

thread_local! {
    /// What the component or row building now was given (`use_context`).
    static GIVEN: RefCell<Option<Rc<Provided>>> = const { RefCell::new(None) };
    /// Whether a node has provided anything on this thread: until one has,
    /// a row builds without looking up what it was given.
    static PROVIDING: Cell<bool> = const { Cell::new(false) };
    /// The children of each component building now, the innermost last,
    /// taken by the first `kind::CHILDREN` in its tree.
    static CHILDREN: RefCell<Vec<Vec<View>>> = const { RefCell::new(Vec::new()) };
}

/// `build`'s result, built in `cx` (a row's or a component's): what the
/// nodes above provided is given to the `use_context` calls it makes.
/// `build` is called in one place, so it inlines into a list's row as it
/// did before anything was provided.
#[inline(always)]
pub fn given<R>(cx: &zgx::compose::Context, build: impl FnOnce() -> R) -> R {
    let outer = PROVIDING.get().then(|| enter(cx));
    let made = build();
    if let Some(outer) = outer {
        leave(outer);
    }
    made
}
/// `given`'s, for a component, which always looks up what it was given.
#[cold]
#[inline(never)]
fn given_in<R>(cx: &zgx::compose::Context, build: impl FnOnce() -> R) -> R {
    let outer = enter(cx);
    let made = build();
    leave(outer);
    made
}
/// What was given before `cx`'s, `cx`'s given from now (`given`).
#[cold]
#[inline(never)]
fn enter(cx: &zgx::compose::Context) -> Option<Rc<Provided>> {
    GIVEN.with(|g| g.replace(cx.try_service::<Provided>()))
}
/// What was given before (`enter`), given again.
#[cold]
#[inline(never)]
fn leave(outer: Option<Rc<Provided>>) {
    GIVEN.with(|g| g.replace(outer));
}

/// The value the nearest node above the component building now provided
/// under `name`: read in a component's build (`kind::COMPONENT`).
#[doc(hidden)]
pub fn use_context(name: &str) -> Option<u64> {
    GIVEN.with_borrow(|given| {
        given
            .as_ref()?
            .0
            .iter()
            .rev()
            .find(|(n, _)| &**n == name)
            .map(|(_, v)| *v)
    })
}

/// The view of a node of one of this area's kinds: none yet.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    if raw.kind == kind::CHILDREN {
        let given = CHILDREN.with_borrow_mut(|c| c.last_mut().map(std::mem::take));
        let mut view = zgx::compose::div().display_contents();
        view.children_mut().extend(given.into_iter().flatten());
        return Some(Made {
            view,
            kids_made: true,
        });
    }
    if raw.kind != kind::COMPONENT {
        return None;
    }
    let p = own
        .iter()
        .find(|p| p.prop == extra::BUILD_FN && p.tag == tag::FN && p.a != 0)?;
    // SAFETY: a function of this type, the caller's.
    let f: crate::native::RowFn =
        unsafe { std::mem::transmute::<usize, crate::native::RowFn>(p.a as usize) };
    let (f, data, user) = called(f, p);
    let freed = own
        .iter()
        .find(|p| p.prop == extra::BUILD_FREE && p.tag == tag::FN && p.a != 0)
        .map(|p| {
            // SAFETY: a function of this type, the caller's.
            let f = unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
            // As it goes, or as a build of its tree taking its place does.
            Cleanup(called(f, p))
        });
    // Its children, made now from this tree (live only while it builds),
    // shown where its own tree puts `kind::CHILDREN`.
    let range = raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize);
    let kids: Vec<View> = tree
        .kids
        .get(range)
        .unwrap_or(&[])
        .iter()
        .filter(|&&kid| (kid as usize) < at)
        // SAFETY: the caller's.
        .map(|&kid| unsafe { crate::native::made::<COMPOSED>(tree, kid as usize) })
        .collect();
    // In a kept tree: what it builds, recorded, so the tree built again in
    // its place makes it from that, keeping what its build made.
    let recorded = tree.keeping.as_ref().map(|keeping| keeping.slot(at));
    let view = component(move |cx| {
        if let Some(freed) = freed {
            cx.retain(freed);
        }
        CHILDREN.with_borrow_mut(|c| c.push(kids));
        struct Leave;
        impl Drop for Leave {
            fn drop(&mut self) {
                CHILDREN.with_borrow_mut(|c| c.pop());
            }
        }
        let _leave = Leave;
        let Some(recorded) = recorded else {
            return given_in(cx, || {
                let mut out = crate::native::RawTree::EMPTY;
                // SAFETY: the caller's: a whole tree written, or none.
                unsafe {
                    f(data, user, 0, &mut out);
                    crate::native::build_row(&out)
                }
            });
        };
        let view = given_in(cx, || {
            // SAFETY: the caller's: a whole tree written, or none; the
            // record's texts live as long as the instance (retained).
            unsafe { crate::native::recorded(&recorded, |out| f(data, user, 0, out)) }
        });
        cx.retain(recorded);
        view
    });
    // Its own children go where its tree shows them.
    Some(Made {
        view,
        kids_made: true,
    })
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
            extra::LABEL_FOLLOWED if p.tag == tag::STATE_STR && p.a != 0 => {
                // SAFETY: the caller's.
                let label = unsafe { crate::native::held::<String>(p.a) };
                view = view.accessible_label_when(move || label.get());
            }
            extra::PROVIDE if p.b != 0 => {
                // SAFETY: the caller's: the name's bytes, live for the call.
                let name: Rc<str> = unsafe {
                    String::from_utf8_lossy(std::slice::from_raw_parts(
                        p.b as usize as *const u8,
                        p.c as usize,
                    ))
                }
                .into();
                PROVIDING.set(true);
                // Rows ask what they were given from now (`native::row_view`).
                crate::native::hooked_on();
                let (value, mut child) = (p.a, Some(view));
                view = component(move |cx| {
                    let mut given = cx
                        .try_service::<Provided>()
                        .map_or_else(Vec::new, |p| p.0.clone());
                    given.push((name.clone(), value));
                    let child = child.take().unwrap_or_else(zgx::compose::div);
                    zgx::compose::provide(Provided(given), child)
                });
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

/// Calls its function as it drops: with its node (unless a build of its
/// tree taking its place calls it instead, `native::carried`).
struct Cleanup((Callback, *mut c_void, *mut c_void));
impl Drop for Cleanup {
    fn drop(&mut self) {
        let (f, data, user) = self.0;
        if crate::native::carried((
            f as usize as u64,
            data as usize as u64,
            user as usize as u64,
        )) {
            return;
        }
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
    /// The runtime and tasks of the interface shown.
    static RUNTIME: RefCell<Option<(zgx::reactive::Runtime, Option<zgx::compose::Tasks>)>> =
        const { RefCell::new(None) };
    /// What lets go of an area's own as the interface shown goes (anime's
    /// engine), set by the area as it makes it.
    static UNHOSTS: RefCell<Vec<fn(u64)>> = const { RefCell::new(Vec::new()) };
    /// Which interface shown set them: the last to mount of those still
    /// mounted.
    static HOST: Cell<u64> = const { Cell::new(0) };
    /// The number the next interface mounted takes.
    static NEXT_HOST: Cell<u64> = const { Cell::new(0) };
    /// The interfaces mounted on this thread, the shown one last: what each
    /// set, to set again when it shows once more.
    static HOSTED: RefCell<Vec<Hosting>> = const { RefCell::new(Vec::new()) };
}

/// What an interface mounted sets for this thread's timers, platform and
/// runtime.
#[derive(Clone)]
struct Hosting {
    host: u64,
    runtime: zgx::reactive::Runtime,
    tasks: Option<zgx::compose::Tasks>,
    frames: Option<zgx::frame::FrameClock>,
    platform: Option<zgx::platform::PlatformService>,
}
impl Hosting {
    /// Shows it: what it set, set.
    fn show(self) {
        HOST.with(|h| h.set(self.host));
        TIMERS.with(|timers| {
            if let Some(tasks) = &self.tasks {
                timers.set_tasks(tasks.clone());
            }
            match self.frames {
                Some(frames) => timers.set_frames(frames),
                None => timers.forget_frames(),
            }
        });
        PLATFORM.with(|p| *p.borrow_mut() = self.platform);
        RUNTIME.with(|r| *r.borrow_mut() = Some((self.runtime, self.tasks)));
    }
}

/// Lets go of what an interface set as it goes, unless a later one set it
/// since; the one mounted before it, if still mounted, shows again (an
/// app's interface, after a stage drawn on its thread goes). What was its
/// alone (its animations) goes either way.
struct Unhost(u64);
impl Drop for Unhost {
    fn drop(&mut self) {
        let before = HOSTED.with(|hosted| {
            let mut hosted = hosted.borrow_mut();
            hosted.retain(|h| h.host != self.0);
            hosted.last().cloned()
        });
        if HOST.with(Cell::get) == self.0 {
            TIMERS.with(|timers| {
                timers.forget_tasks();
                timers.forget_frames();
            });
            PLATFORM.with(|p| p.borrow_mut().take());
            RUNTIME.with(|r| r.borrow_mut().take());
            if let Some(before) = before {
                before.show();
            }
        }
        let unhosts = UNHOSTS.with(|u| u.borrow().clone());
        for unhost in unhosts {
            unhost(self.0);
        }
    }
}

/// `view` as an app's (or a headless interface's, or a video stage's) whole
/// interface: its tasks run this thread's timers, its platform serves the
/// clipboard and the rest of `areas::platform`, anime animates it, and
/// toasts show over it. The last mounted shows; as it goes, the one before.
#[doc(hidden)]
pub fn hosted(view: View) -> View {
    component(move |cx| {
        let host = NEXT_HOST.with(|h| {
            h.set(h.get() + 1);
            h.get()
        });
        cx.retain(Unhost(host));
        let tasks = cx
            .try_service::<zgx::compose::TaskRunner>()
            .map(|_| cx.tasks());
        // The thread's one copy of the frame clock: what steps animations,
        // a model's clip a pose a frame, and frame measures. A host without
        // frames has none to step them by.
        let frames = cx
            .try_service::<zgx::frame::FrameClock>()
            .map(|frames| (*frames).clone());
        let platform = cx
            .try_service::<zgx::platform::PlatformService>()
            .map(|p| (*p).clone());
        let hosting = Hosting {
            host,
            runtime: cx.runtime().clone(),
            tasks,
            frames,
            platform,
        };
        HOSTED.with(|hosted| hosted.borrow_mut().push(hosting.clone()));
        hosting.show();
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

/// What a frame measure came to (`zgx_frames_begin`), lent for the call:
/// each frame's time from its start in ms; `duration_ms` to the second
/// frame, `settled_ms` and `blocked_ms` by the web's rules (NaN for none:
/// too few frames, or a window not covered); `capped` if it ran 30 s.
#[repr(C)]
pub struct RawFrames {
    pub start_ms: f64,
    pub times: *const f64,
    pub count: usize,
    pub long_frames: usize,
    pub duration_ms: f64,
    pub settled_ms: f64,
    pub blocked_ms: f64,
    pub capped: bool,
}
pub type FramesFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, frames: *const RawFrames);

/// A frame measure as it records (`ui.frames`'s, for native apps).
#[doc(hidden)]
pub struct FrameMeasure {
    ended: Cell<bool>,
    waker: RefCell<Option<std::task::Waker>>,
}
impl FrameMeasure {
    /// Ends it now: what it has is told, on the interface's thread.
    pub fn finish(&self) {
        self.ended.set(true);
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }
}

/// Records the interface's frames from now, until `window_ms` (with two
/// frames at least; 0 until [`FrameMeasure::finish`], 30 s at most), and
/// tells `done` what they came to, once; with no interface shown, at once
/// with no frames.
///
/// # Safety
/// `done` may be called with `data` and `user` until it has been, once.
#[doc(hidden)]
pub unsafe fn frames_begin(
    window_ms: f64,
    done: FramesFn,
    data: *mut c_void,
    user: *mut c_void,
) -> Rc<FrameMeasure> {
    use std::{future::Future, pin::pin, task::Poll};
    let measure = Rc::new(FrameMeasure {
        ended: Cell::new(false),
        waker: RefCell::default(),
    });
    let window = (window_ms.is_finite() && window_ms > 0.).then_some(window_ms);
    let start_ms = zgx::clock::system_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64() * 1000.);
    let tell = move |times: &[f64], capped: bool| {
        let covered = match window {
            Some(ms) => times.last().is_some_and(|at| *at >= ms),
            None => true,
        };
        let m = crate::frames::measured(times, covered);
        let raw = RawFrames {
            start_ms,
            times: times.as_ptr(),
            count: times.len(),
            long_frames: m.long_frames,
            duration_ms: m.duration_ms.unwrap_or(f64::NAN),
            settled_ms: m.settled_ms.unwrap_or(f64::NAN),
            blocked_ms: m.blocked_ms.unwrap_or(f64::NAN),
            capped,
        };
        // SAFETY: the caller's: once.
        unsafe { done(data, user, &raw) };
    };
    let Some(frames) = frames() else {
        tell(&[], false);
        return measure;
    };
    let now = zgx::clock::now();
    let start = frames.last().map_or(now, |last| last.time.max(now));
    let recording = measure.clone();
    spawn(async move {
        let deadline = match window {
            Some(ms) => Duration::from_secs_f64(ms / 1000.) + crate::frames::GRACE,
            None => crate::frames::CAP,
        };
        let mut sleep = pin!(zgx::timer::sleep_until(start + deadline));
        let (mut times, mut capped) = (Vec::new(), false);
        loop {
            let mut next = pin!(frames.next());
            let frame = std::future::poll_fn(|cx| {
                if recording.ended.get() {
                    return Poll::Ready(None);
                }
                if let Poll::Ready(frame) = next.as_mut().poll(cx) {
                    return Poll::Ready(Some(frame));
                }
                if sleep.as_mut().poll(cx).is_ready() {
                    capped = window.is_none();
                    return Poll::Ready(None);
                }
                *recording.waker.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            })
            .await;
            let Some(frame) = frame else { break };
            let at = frame.time.saturating_duration_since(start).as_secs_f64() * 1000.;
            times.push(at);
            if window.is_some_and(|ms| times.len() >= 2 && at >= ms) {
                break;
            }
        }
        tell(&times, capped);
    });
    measure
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
    TIMERS.with(crate::timers::Timers::frames)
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
    view.more_style(move |_, out| {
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

// Persisted states (`ui.persist`'s, for C and Odin): each key one JSON file
// in the storage directory, read the first time it is asked for, and saved
// as a script's are (`crate::persist`): a change begins 250 ms, after which
// every value changed since goes to a writer thread, which renames a whole
// file over the old one.

/// What a persisted state holds, as JSON.
#[doc(hidden)]
pub trait Persisted: Clone + PartialEq + 'static {
    /// `json` as one, if it is one.
    fn from_json(json: &serde_json::Value) -> Option<Self>;
    /// It as JSON text.
    fn to_json(&self) -> String;
}
impl Persisted for i64 {
    fn from_json(json: &serde_json::Value) -> Option<Self> {
        json.as_i64()
    }
    fn to_json(&self) -> String {
        self.to_string()
    }
}
impl Persisted for f64 {
    fn from_json(json: &serde_json::Value) -> Option<Self> {
        json.as_f64()
    }
    fn to_json(&self) -> String {
        serde_json::Number::from_f64(*self).map_or_else(|| "null".into(), |n| n.to_string())
    }
}
impl Persisted for bool {
    fn from_json(json: &serde_json::Value) -> Option<Self> {
        json.as_bool()
    }
    fn to_json(&self) -> String {
        self.to_string()
    }
}
impl Persisted for String {
    fn from_json(json: &serde_json::Value) -> Option<Self> {
        json.as_str().map(str::to_owned)
    }
    fn to_json(&self) -> String {
        serde_json::Value::String(self.clone()).to_string()
    }
}

/// A persisted state: its file, and its JSON if it changed since saved.
struct Kept {
    path: Option<std::path::PathBuf>,
    changed: Box<dyn Fn() -> Option<String>>,
    signal: Box<dyn std::any::Any>,
}
enum Saving {
    Write(std::path::PathBuf, String),
    Barrier(std::sync::mpsc::Sender<()>),
}
#[derive(Default)]
struct Store {
    dir: Option<std::path::PathBuf>,
    kept: std::collections::HashMap<String, Rc<Kept>>,
    watches: Vec<zgx::reactive::Effect>,
    dirty: Vec<String>,
    scheduled: bool,
    warned: bool,
    writer: Option<(std::sync::mpsc::Sender<Saving>, std::thread::JoinHandle<()>)>,
}
impl Drop for Store {
    fn drop(&mut self) {
        // What changed in the last 250 ms is saved before the thread goes.
        for key in std::mem::take(&mut self.dirty) {
            if let Some(kept) = self.kept.get(&key)
                && let (Some(path), Some(json)) = (&kept.path, (kept.changed)())
                && let Err(e) = crate::persist::write(path, &json)
            {
                eprintln!("zgx: persisted {}: {e}", path.display());
            }
        }
        if let Some((tx, thread)) = self.writer.take() {
            drop(tx);
            let _ = thread.join();
        }
    }
}
thread_local! {
    static STORE: RefCell<Store> = RefCell::default();
}

/// Where this thread's persisted states are saved from now on: a
/// directory (`crate::app_data_dir` of an app's id), or none (kept until
/// the app quits). States made before keep where they were.
#[doc(hidden)]
pub fn persist_dir(dir: Option<std::path::PathBuf>) {
    STORE.with(|store| store.borrow_mut().dir = dir);
}

/// The state saved under `key`: read from its file the first time (or
/// `initial`, with none or one that isn't a `T`), the same state after.
/// None if `key` holds another type's state.
#[doc(hidden)]
pub fn persisted<T: Persisted>(runtime: &Runtime, key: &str, initial: T) -> Option<Signal<T>> {
    if let Some(kept) = STORE.with(|store| store.borrow().kept.get(key).cloned()) {
        return kept.signal.downcast_ref::<Signal<T>>().cloned();
    }
    let path = STORE.with(|store| {
        let store = store.borrow();
        let dir = store.dir.as_ref()?;
        Some(dir.join(format!("{}.json", crate::persist::file_name(key))))
    });
    let loaded = path
        .as_deref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|json| T::from_json(&json));
    let value = loaded.unwrap_or(initial);
    let signal = runtime.signal(value.clone());
    let saved = Rc::new(RefCell::new(value));
    let changed = {
        let (signal, saved) = (signal.clone(), saved.clone());
        Box::new(move || {
            signal.with_untracked(|now| {
                let changed = *now != *saved.borrow();
                changed.then(|| {
                    *saved.borrow_mut() = now.clone();
                    now.to_json()
                })
            })
        })
    };
    let kept = Rc::new(Kept {
        path,
        changed,
        signal: Box::new(signal.clone()),
    });
    STORE.with(|store| store.borrow_mut().kept.insert(key.to_owned(), kept));
    let (key, watched) = (key.to_owned(), signal.clone());
    let watch = runtime.untracked(|| {
        runtime.effect(move || {
            if watched.with(|now| *now != *saved.borrow()) {
                mark(&key);
            }
        })
    });
    STORE.with(|store| store.borrow_mut().watches.push(watch));
    Some(signal)
}

fn mark(key: &str) {
    let start = STORE.with(|store| {
        let mut store = store.borrow_mut();
        if !store.dirty.iter().any(|k| k == key) {
            store.dirty.push(key.to_owned());
        }
        !std::mem::replace(&mut store.scheduled, true)
    });
    if !start {
        return;
    }
    // No interface shows (and so no timer): saved at once.
    if !TIMERS.with(crate::timers::Timers::has_tasks) {
        flush();
    } else {
        spawn(async {
            zgx::timer::sleep(Duration::from_millis(250)).await;
            flush();
        });
    }
}

/// Hands every changed value to the writer.
fn flush() {
    let changed: Vec<Rc<Kept>> = STORE.with(|store| {
        let mut store = store.borrow_mut();
        store.scheduled = false;
        let dirty = std::mem::take(&mut store.dirty);
        dirty
            .iter()
            .filter_map(|key| store.kept.get(key).cloned())
            .collect()
    });
    for kept in changed {
        let Some(json) = (kept.changed)() else {
            continue;
        };
        match &kept.path {
            Some(path) => send(Saving::Write(path.clone(), json)),
            None => STORE.with(|store| {
                if !std::mem::replace(&mut store.borrow_mut().warned, true) {
                    eprintln!(
                        "zgx: persisted states have no storage (an application id, or \
                         zgx_persist_storage), so they last until the app quits"
                    );
                }
            }),
        }
    }
}
fn send(job: Saving) {
    STORE.with(|store| {
        let mut store = store.borrow_mut();
        let (tx, _) = store.writer.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<Saving>();
            let thread = std::thread::Builder::new()
                .name("zgx-persisted".into())
                .stack_size(256 * 1024)
                .spawn(move || {
                    while let Ok(job) = rx.recv() {
                        match job {
                            Saving::Write(path, json) => {
                                if let Err(e) = crate::persist::write(&path, &json) {
                                    eprintln!("zgx: persisted {}: {e}", path.display());
                                }
                            }
                            Saving::Barrier(done) => {
                                let _ = done.send(());
                            }
                        }
                    }
                })
                .expect("start the persisted states' writer");
            (tx, thread)
        });
        let _ = tx.send(job);
    });
}

/// Saves what changed and waits until it is on disk.
#[doc(hidden)]
pub fn save_persisted() {
    flush();
    if STORE.with(|store| store.borrow().writer.is_none()) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    send(Saving::Barrier(tx));
    let _ = rx.recv();
}

/// The interface is over: what changed is saved, and its states let go
/// (the next interface reads its own from the files).
#[doc(hidden)]
pub fn end_persisted() {
    save_persisted();
    let (kept, watches) = STORE.with(|store| {
        let mut store = store.borrow_mut();
        (
            std::mem::take(&mut store.kept),
            std::mem::take(&mut store.watches),
        )
    });
    // Outside the borrow: a state let go may drop what reads it.
    drop((watches, kept));
}

#[cfg(test)]
mod tests {
    use super::{extra, kind};
    use crate::native::{RawNode, RawProp, RawTree, flag, tag};
    use std::{cell::Cell, ffi::c_void};

    thread_local! {
        static BUILT: Cell<u32> = const { Cell::new(0) };
        static FREED: Cell<u32> = const { Cell::new(0) };
        static CLEANED: Cell<u32> = const { Cell::new(0) };
    }
    fn node(kind: u16, flags: u16, props: (u32, u32), kids: (u32, u32)) -> RawNode {
        RawNode {
            kind,
            flags,
            props: props.0,
            props_len: props.1,
            kids: kids.0,
            kids_len: kids.1,
        }
    }
    fn prop(prop: u16, tag: u8, a: u64, b: u64, c: u64) -> RawProp {
        RawProp {
            prop,
            tag,
            slot: 0,
            word: 0,
            a,
            b,
            c,
        }
    }
    fn text(s: &'static str) -> RawProp {
        prop(
            crate::native::extra::TEXT,
            tag::STR,
            s.as_ptr() as u64,
            s.len() as u64,
            0,
        )
    }
    /// A component's build: "Inside", then its children, in a column, which
    /// lets go of what the build made as it goes (`cleaned`).
    unsafe extern "C" fn build(_: *mut c_void, _: *mut c_void, _: u64, out: *mut RawTree) {
        BUILT.set(BUILT.get() + 1);
        thread_local! {
            static TREE: (Vec<RawNode>, Vec<RawProp>, Vec<u32>) = (
                vec![
                    node(crate::native::kind::TEXT, 0, (0, 1), (0, 0)),
                    node(kind::CHILDREN, flag::AREA, (0, 0), (0, 0)),
                    node(crate::native::kind::COLUMN, flag::AREA, (1, 1), (0, 2)),
                ],
                vec![
                    text("Inside"),
                    prop(extra::ON_CLEANUP, tag::FN, cleaned as *const () as u64, 0, 0),
                ],
                vec![0, 1],
            );
        }
        TREE.with(|(nodes, props, kids)| {
            // SAFETY: the caller's out; the arrays live on this thread.
            unsafe {
                *out = RawTree {
                    nodes: nodes.as_ptr(),
                    nodes_len: nodes.len(),
                    props: props.as_ptr(),
                    props_len: props.len(),
                    kids: kids.as_ptr(),
                    kids_len: kids.len(),
                }
            }
        });
    }
    unsafe extern "C" fn free(_: *mut c_void, _: *mut c_void) {
        FREED.set(FREED.get() + 1);
    }
    unsafe extern "C" fn cleaned(_: *mut c_void, _: *mut c_void) {
        CLEANED.set(CLEANED.get() + 1);
    }
    /// A component given a child ("Given") and what frees its data; named
    /// `#card` if `named`.
    fn component(named: bool) -> zgx::compose::View {
        let id = "card";
        let nodes = [
            node(crate::native::kind::TEXT, 0, (0, 1), (0, 0)),
            match named {
                true => node(kind::COMPONENT, flag::AREA | flag::NAMED, (1, 3), (0, 1)),
                false => node(kind::COMPONENT, flag::AREA, (1, 2), (0, 1)),
            },
        ];
        let props = [
            text("Given"),
            prop(extra::BUILD_FN, tag::FN, build as *const () as u64, 0, 0),
            prop(extra::BUILD_FREE, tag::FN, free as *const () as u64, 0, 0),
            prop(
                crate::native::extra::ID,
                tag::STR,
                id.as_ptr() as u64,
                id.len() as u64,
                0,
            ),
        ];
        let kids = [0u32];
        let raw = RawTree {
            nodes: nodes.as_ptr(),
            nodes_len: nodes.len(),
            props: props.as_ptr(),
            props_len: props.len(),
            kids: kids.as_ptr(),
            kids_len: kids.len(),
        };
        // SAFETY: the arrays live through the call.
        unsafe { crate::native::build(&raw) }
    }
    fn texts(ui: &zgx::widgets::Ui) -> Vec<String> {
        let scene = ui.scene.borrow();
        let mut out = Vec::new();
        let mut stack = vec![scene.root()];
        while let Some(at) = stack.pop() {
            if let zgx::scene::NodeKind::Text { text, .. } = scene.kind(at) {
                out.push(text.to_string());
            }
            stack.extend(scene.children(at).iter().rev().copied());
        }
        out
    }

    #[test]
    fn a_component_shows_its_children_where_its_tree_puts_them_and_frees_once() {
        // Never mounted: freed as its view goes, never built.
        drop(component(false));
        assert_eq!((BUILT.get(), FREED.get()), (0, 1));
        let mut ui = zgx::widgets::Ui::new(200., 200.);
        let handle = ui.mount(component(false));
        ui.prepare_frame();
        assert_eq!(texts(&ui), ["Inside", "Given"]);
        assert_eq!((BUILT.get(), FREED.get()), (1, 1));
        // Freed as the instance goes, once.
        drop(handle);
        drop(ui);
        assert_eq!((BUILT.get(), FREED.get(), CLEANED.get()), (1, 2, 1));
    }

    #[test]
    fn a_named_component_keeps_what_its_build_made_as_an_owner_comes() {
        let mut ui = zgx::widgets::Ui::new(200., 200.);
        let handle = ui.mount(component(true));
        ui.prepare_frame();
        assert_eq!((BUILT.get(), FREED.get(), CLEANED.get()), (1, 0, 0));
        // Its tree is built again in its place, a mount point at `#card`,
        // the component made from what its build wrote, not built again:
        // what the build made (its state) is the same, and what the first
        // instance lets go of is the second's now.
        let registry = crate::registry::Registry::of(&ui.runtime);
        ui.prepare_frame();
        assert_eq!(texts(&ui), ["Inside", "Given"]);
        assert_eq!((BUILT.get(), FREED.get(), CLEANED.get()), (1, 0, 0));
        drop(handle);
        drop(ui);
        drop(registry);
        assert_eq!((BUILT.get(), FREED.get(), CLEANED.get()), (1, 1, 1));
    }
}
