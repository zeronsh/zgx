//! Handlers past `on_click`: keys, pointer, wheel, pinch, focus, double
//! and aux clicks, resize and mount; and the flags that steer input
//! (`capture_keys`, `focusable`, `focus_on_press`, `pointer_events`,
//! `window_drag`). One listener a node hears them all through, as lower.rs
//! gives a script's, each handler an [`EventFn`] given a [`RawEvent`].
//!
//! Kinds `2 * kind::AREA..`, properties `0xF000 + 2 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra};

mod drag;
use crate::native::{RawNode, RawProp, Tree, tag};
#[doc(hidden)]
pub use drag::{DragExport, ExportFn};
#[doc(hidden)]
pub use drag::{DragFn, FilesFn, PayloadFn, RawDrag};
use std::{
    cell::{Cell, OnceCell, RefCell},
    ffi::c_void,
    rc::Rc,
};
use zgx::{
    compose::{NodeHandle, View},
    input::{EventPhase, InputEvent, Key, Modifiers, PointerButton},
};

/// This area's number.
pub const AREA_NUMBER: u16 = 2;

pub(super) const AREA: Area = Area {
    name: "events",
    number: AREA_NUMBER,
    kinds: &[],
    extras: &[
        ("ON_KEY", extra::ON_KEY),
        ("ON_KEY_UP", extra::ON_KEY_UP),
        ("ON_PRESS", extra::ON_PRESS),
        ("ON_RELEASE", extra::ON_RELEASE),
        ("ON_POINTER_MOVE", extra::ON_POINTER_MOVE),
        ("ON_HOVER", extra::ON_HOVER),
        ("ON_FOCUS", extra::ON_FOCUS),
        ("ON_BLUR", extra::ON_BLUR),
        ("ON_WHEEL", extra::ON_WHEEL),
        ("ON_PINCH", extra::ON_PINCH),
        ("ON_DOUBLE_CLICK", extra::ON_DOUBLE_CLICK),
        ("ON_AUX_CLICK", extra::ON_AUX_CLICK),
        ("ON_RESIZE", extra::ON_RESIZE),
        ("ON_MOUNT", extra::ON_MOUNT),
        ("CAPTURE_KEYS", extra::CAPTURE_KEYS),
        ("FOCUSABLE", extra::FOCUSABLE),
        ("FOCUS_ON_PRESS", extra::FOCUS_ON_PRESS),
        ("POINTER_EVENTS", extra::POINTER_EVENTS),
        ("WINDOW_DRAG", extra::WINDOW_DRAG),
        ("ON_VISIBLE", extra::ON_VISIBLE),
        ("VISIBLE_MARGIN", extra::VISIBLE_MARGIN),
        ("ON_DRAG", extra::ON_DRAG),
        ("DRAG_PREVIEW", extra::DRAG_PREVIEW),
        ("DRAG_PREVIEW_ANCHOR", extra::DRAG_PREVIEW_ANCHOR),
        ("DRAG_PREVIEW_OFFSET", extra::DRAG_PREVIEW_OFFSET),
        ("ON_DRAG_END", extra::ON_DRAG_END),
        ("ON_DRAG_OUTSIDE", extra::ON_DRAG_OUTSIDE),
        ("DRAG_MOVES_WINDOW", extra::DRAG_MOVES_WINDOW),
        ("DROP_WHEN", extra::DROP_WHEN),
        ("ON_DRAG_OVER", extra::ON_DRAG_OVER),
        ("ON_DRAG_LEAVE", extra::ON_DRAG_LEAVE),
        ("ON_DROP", extra::ON_DROP),
        ("ON_DRAG_SPRING", extra::ON_DRAG_SPRING),
        ("ON_FILE_DROP", extra::ON_FILE_DROP),
        ("ON_FILE_HOVER", extra::ON_FILE_HOVER),
        ("DRAG_EXPORT", extra::DRAG_EXPORT),
        ("ON_NAVIGATE", extra::ON_NAVIGATE),
        ("ON_POINTER_LOCK", extra::ON_POINTER_LOCK),
        ("FOCUS_GROUP", extra::FOCUS_GROUP),
        ("ZOOMABLE", extra::ZOOMABLE),
        ("ON_PASTE", extra::ON_PASTE),
    ],
};

/// This area's kinds.
pub mod kind {}
/// This area's properties: each handler an [`EventFn`](crate::native::areas::events::EventFn) (`a`) and its
/// two words (`b`, `c`), each flag a boolean.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// A key pressed while it (or what it holds) has focus; `true` back
    /// takes it (nothing else hears it).
    pub const ON_KEY: u16 = AT;
    pub const ON_KEY_UP: u16 = AT + 1;
    /// The primary button pressed on it (`clicks`: 2 for a double click's
    /// second). With `ON_POINTER_MOVE` or `ON_RELEASE`, the pointer is
    /// its until released, wherever it goes.
    pub const ON_PRESS: u16 = AT + 2;
    pub const ON_RELEASE: u16 = AT + 3;
    /// The pointer moved over it (`dx`, `dy` since the last move).
    pub const ON_POINTER_MOVE: u16 = AT + 4;
    /// The pointer came over it (`ON` set) or left.
    pub const ON_HOVER: u16 = AT + 5;
    pub const ON_FOCUS: u16 = AT + 6;
    pub const ON_BLUR: u16 = AT + 7;
    /// A wheel or trackpad scroll over it (`dx`, `dy` in its points);
    /// `true` back takes it from the scroll views around it.
    pub const ON_WHEEL: u16 = AT + 8;
    /// A pinch over it (`scale`); `true` back takes it.
    pub const ON_PINCH: u16 = AT + 9;
    pub const ON_DOUBLE_CLICK: u16 = AT + 10;
    /// A press and release of a button past the primary (`button`).
    pub const ON_AUX_CLICK: u16 = AT + 11;
    /// Its size changed (`width`, `height`), first as it is laid out.
    pub const ON_RESIZE: u16 = AT + 12;
    /// It was mounted.
    pub const ON_MOUNT: u16 = AT + 13;
    /// Keys go to it before the focused element's own handling.
    pub const CAPTURE_KEYS: u16 = AT + 14;
    pub const FOCUSABLE: u16 = AT + 15;
    /// Pressing it moves focus to it (false: focus stays where it was).
    pub const FOCUS_ON_PRESS: u16 = AT + 16;
    /// Whether the pointer reaches it (false: it goes through).
    pub const POINTER_EVENTS: u16 = AT + 17;
    /// Dragging it drags the window (a custom title bar).
    pub const WINDOW_DRAG: u16 = AT + 18;
    /// Any of it came into view (`ON` set), or all of it left (inside
    /// every clip and scroll viewport above it), and at its first layout:
    /// once a frame, after it, as an IntersectionObserver reports.
    pub const ON_VISIBLE: u16 = AT + 19;
    /// With `ON_VISIBLE`, points (a number): it counts as in view once any
    /// of it comes within that many of showing.
    pub const VISIBLE_MARGIN: u16 = AT + 20;
    /// A drag starts from it (a `drag::DragFn` giving its payload).
    pub const ON_DRAG: u16 = AT + 21;
    /// What follows the pointer while it drags: a `RowFn` given the payload.
    pub const DRAG_PREVIEW: u16 = AT + 22;
    /// The preview's point (`a`, `b`: fractions of its size, `f64`s) ...
    pub const DRAG_PREVIEW_ANCHOR: u16 = AT + 23;
    /// ... goes these points (`a`, `b`) from the pointer.
    pub const DRAG_PREVIEW_OFFSET: u16 = AT + 24;
    /// The drag from it ended (`dropped` said); each below a `drag::PayloadFn`.
    pub const ON_DRAG_END: u16 = AT + 25;
    /// Released outside every window of the app (macOS).
    pub const ON_DRAG_OUTSIDE: u16 = AT + 26;
    /// True back moves the window with the drag instead of a preview (macOS).
    pub const DRAG_MOVES_WINDOW: u16 = AT + 27;
    /// Whether it takes a payload (without it, every one).
    pub const DROP_WHEN: u16 = AT + 28;
    /// A drag it takes moves over it.
    pub const ON_DRAG_OVER: u16 = AT + 29;
    /// The drag left it.
    pub const ON_DRAG_LEAVE: u16 = AT + 30;
    /// A drag it takes is released over it.
    pub const ON_DROP: u16 = AT + 31;
    /// A drag it takes rested on it: false back says it didn't spring open.
    pub const ON_DRAG_SPRING: u16 = AT + 32;
    /// Files from another app dropped on it (a `drag::FilesFn`).
    pub const ON_FILE_DROP: u16 = AT + 33;
    /// Files from another app came over it (`ON` set) or left (an `EventFn`).
    pub const ON_FILE_HOVER: u16 = AT + 34;
    /// What a drag from it carries to other apps as it leaves the window
    /// (a `drag::ExportFn`).
    pub const DRAG_EXPORT: u16 = AT + 35;
    /// A step back or forward made over it (an `EventFn`, its `button` 0
    /// back, 1 forward): on macOS a trackpad's swipe between pages, where
    /// nothing under the fingers scrolls that way. The nearest takes it.
    pub const ON_NAVIGATE: u16 = AT + 36;
    /// It took the pointer's lock (an `EventFn`, `ON` held), then lost it.
    pub const ON_POINTER_LOCK: u16 = AT + 37;
    /// One Tab stop for the focusable things inside, the arrows moving
    /// among them: 0 up and down, 1 left and right, 2 all four (a number).
    pub const FOCUS_GROUP: u16 = AT + 38;
    /// Its zoom, bound both ways to a number state: Control with the wheel
    /// and a pinch over it change it, from 0.25 to 5.
    pub const ZOOMABLE: u16 = AT + 39;
    /// A paste into it (an editor) before it goes in: a
    /// [`PasteFn`](crate::native::areas::events::PasteFn); true
    /// back takes it, so nothing goes in.
    pub const ON_PASTE: u16 = AT + 40;
}

/// Which event a [`RawEvent`] is.
pub mod event {
    pub const KEY: u32 = 0;
    pub const KEY_UP: u32 = 1;
    pub const PRESS: u32 = 2;
    pub const RELEASE: u32 = 3;
    pub const POINTER_MOVE: u32 = 4;
    pub const HOVER: u32 = 5;
    pub const FOCUS: u32 = 6;
    pub const BLUR: u32 = 7;
    pub const WHEEL: u32 = 8;
    pub const PINCH: u32 = 9;
    pub const DOUBLE_CLICK: u32 = 10;
    pub const AUX_CLICK: u32 = 11;
    pub const RESIZE: u32 = 12;
    pub const MOUNT: u32 = 13;
    pub const VISIBLE: u32 = 14;
    pub const FILE_HOVER: u32 = 15;
    pub const NAVIGATE: u32 = 16;
    pub const POINTER_LOCK: u32 = 17;
}
/// A [`RawEvent`]'s `flags`: the keys held and what else is true of it.
pub mod held {
    pub const SHIFT: u32 = 1;
    pub const CTRL: u32 = 2;
    pub const ALT: u32 = 4;
    pub const META: u32 = 8;
    /// The platform's shortcut key: Command on macOS, Control elsewhere.
    pub const CMD: u32 = 16;
    /// A key held down, repeating.
    pub const REPEAT: u32 = 32;
    /// A key while text is being edited in it.
    pub const EDITING: u32 = 64;
    /// Hover: the pointer came over it (else left); visible: it shows.
    pub const ON: u32 = 128;
    /// A move while the pointer is locked: `dx`, `dy` as the mouse moved.
    pub const LOCKED: u32 = 256;
}

/// An event, as a handler is given it: live for the call.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawEvent {
    /// Which ([`event`]).
    pub kind: u32,
    /// The keys held and more ([`held`]).
    pub flags: u32,
    /// A press's count (2 for a double click's second).
    pub clicks: u32,
    /// An aux click's button: 1 the middle, 3 and up others; a
    /// navigation's direction: 0 back, 1 forward.
    pub button: u32,
    /// Where, in the window's points, and in its own.
    pub x: f32,
    pub y: f32,
    pub local_x: f32,
    pub local_y: f32,
    /// A move's, or a wheel's (in its own points), distance.
    pub dx: f32,
    pub dy: f32,
    /// A pinch's scale change.
    pub scale: f32,
    /// Its size, as it resizes.
    pub width: f32,
    pub height: f32,
    /// A key's name (`"a"`, `"Enter"`, `"ArrowLeft"`), UTF-8.
    pub key: *const u8,
    pub key_len: usize,
    /// A key's physical code (`"KeyA"`), if known.
    pub code: *const u8,
    pub code_len: usize,
}

/// A paste's handler, given the clipboard's text (`has_text` false where
/// it holds none, as with an image), lent for the call: true takes it.
pub type PasteFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    text: *const u8,
    len: usize,
    has_text: bool,
) -> bool;

/// A handler: true back takes the event (for keys, wheels and pinches).
pub type EventFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, event: *const RawEvent) -> bool;

/// The view of a node of one of this area's kinds: it has none.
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

#[derive(Clone, Copy)]
struct Handler(EventFn, *mut c_void, *mut c_void);
impl Handler {
    /// # Safety
    /// The caller's: the function and its words live as long as the view.
    unsafe fn call(&self, e: &RawEvent) -> bool {
        // SAFETY: the caller's.
        unsafe { (self.0)(self.1, self.2, e) }
    }
}

/// Every handler of a node, by its event.
#[derive(Default)]
struct Handlers([Option<Handler>; 15], Option<f32>);

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s: each handler lives as long as the view.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp]) -> View {
    // SAFETY: the caller's.
    view = unsafe { drag::apply(view, own) };
    let mut handlers = Handlers::default();
    let mut any = false;
    for p in own {
        let flag = p.tag == tag::BOOL && p.word != 0;
        match p.prop {
            extra::CAPTURE_KEYS => view = view.capture_keys(flag),
            extra::FOCUSABLE => view = view.focusable(flag),
            extra::FOCUS_ON_PRESS => view = view.focus_on_press(flag),
            extra::POINTER_EVENTS => view = view.pointer_events(flag),
            extra::WINDOW_DRAG if flag => view = view.window_drag(),
            prop if (extra::ON_KEY..=extra::ON_MOUNT).contains(&prop)
                && p.tag == tag::FN
                && p.a != 0 =>
            {
                // SAFETY: a function of this type, the caller's.
                let f: EventFn = unsafe { std::mem::transmute::<usize, EventFn>(p.a as usize) };
                handlers.0[(prop - extra::ON_KEY) as usize] = Some(Handler(
                    f,
                    p.b as usize as *mut c_void,
                    p.c as usize as *mut c_void,
                ));
                any = true;
            }
            extra::ON_VISIBLE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: EventFn = unsafe { std::mem::transmute::<usize, EventFn>(p.a as usize) };
                handlers.0[event::VISIBLE as usize] = Some(Handler(
                    f,
                    p.b as usize as *mut c_void,
                    p.c as usize as *mut c_void,
                ));
                any = true;
            }
            extra::ON_NAVIGATE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: EventFn = unsafe { std::mem::transmute::<usize, EventFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view = view.on_navigate(move |navigation| {
                    let e = RawEvent {
                        kind: event::NAVIGATE,
                        button: u32::from(navigation == zgx::input::Navigation::Forward),
                        ..RawEvent::default()
                    };
                    // SAFETY: the caller's.
                    unsafe { f(data, user, &e) };
                });
            }
            extra::ON_POINTER_LOCK if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: EventFn = unsafe { std::mem::transmute::<usize, EventFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view = view.on_event(move |cx| {
                    if cx.phase == EventPhase::Target
                        && let InputEvent::PointerLockChange(locked) = cx.event
                    {
                        let e = RawEvent {
                            kind: event::POINTER_LOCK,
                            flags: if locked { held::ON } else { 0 },
                            ..RawEvent::default()
                        };
                        // SAFETY: the caller's.
                        unsafe { f(data, user, &e) };
                    }
                });
            }
            extra::FOCUS_GROUP if p.tag == tag::NUM => {
                use zgx::input::FocusGroup;
                view = view.focus_group(match f64::from_bits(p.a) as u32 {
                    0 => FocusGroup::Vertical,
                    1 => FocusGroup::Horizontal,
                    _ => FocusGroup::Both,
                });
            }
            extra::ZOOMABLE if p.tag == tag::STATE_NUM && p.a != 0 => {
                // SAFETY: the caller's: a number state, live as the view.
                let zoom = unsafe { crate::native::held::<f64>(p.a) };
                let (read, written) = (zoom.clone(), zoom.clone());
                view = view.zoomable_with(
                    Box::new(move || zoom.get() as f32),
                    Box::new(move || read.with_untracked(|z| *z as f32)),
                    Box::new(move |next| {
                        written.set(f64::from(next));
                    }),
                );
            }
            extra::ON_PASTE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: PasteFn = unsafe { std::mem::transmute::<usize, PasteFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view = view.on_paste(move |text| {
                    let (at, len) = text.map_or((std::ptr::null(), 0), |t| (t.as_ptr(), t.len()));
                    // SAFETY: the caller's.
                    unsafe { f(data, user, at, len, text.is_some()) }
                });
            }
            extra::VISIBLE_MARGIN if p.tag == tag::NUM => {
                handlers.1 = Some(f64::from_bits(p.a) as f32);
            }
            _ => {}
        }
    }
    if !any {
        return view;
    }
    let handlers = Rc::new(handlers);
    let handle: Rc<OnceCell<NodeHandle>> = Rc::default();
    view = mounted(view, &handlers, handle.clone());
    let input = (event::KEY..=event::AUX_CLICK).any(|e| handlers.0[e as usize].is_some());
    if input {
        view = listened(view, handlers, handle);
    }
    view
}

fn get(handlers: &Handlers, which: u32) -> Option<Handler> {
    match DENIED.get() & (1 << which) {
        0 => handlers.0[which as usize],
        _ => None,
    }
}

thread_local! {
    /// The handlers what filters them at an element stopped, by [`event`]
    /// kind, while its listener runs (`gated`).
    static DENIED: Cell<u32> = const { Cell::new(0) };
}
/// `run`, an element's listener, with the handlers of the kinds in `denied`
/// (a mask of [`event`]s) not called: what composition's filters stopped
/// at a native tree's element, one listener hearing all its handlers.
pub(crate) fn gated(denied: u32, run: impl FnOnce()) {
    let was = DENIED.replace(denied);
    run();
    DENIED.set(was);
}
/// The [`event`] kind of a handler named as scripts name it, of those the
/// one listener calls.
pub(crate) fn kind_of(name: &str) -> Option<u32> {
    Some(match name {
        "on_key" => event::KEY,
        "on_key_up" => event::KEY_UP,
        "on_press" => event::PRESS,
        "on_release" => event::RELEASE,
        "on_pointer_move" => event::POINTER_MOVE,
        "on_hover" => event::HOVER,
        "on_focus" => event::FOCUS,
        "on_blur" => event::BLUR,
        "on_wheel" => event::WHEEL,
        "on_pinch" => event::PINCH,
        "on_double_click" => event::DOUBLE_CLICK,
        "on_aux_click" => event::AUX_CLICK,
        _ => return None,
    })
}

fn flags_of(m: Modifiers) -> u32 {
    let mut flags = 0;
    for (on, bit) in [
        (m.shift, held::SHIFT),
        (m.control, held::CTRL),
        (m.alt, held::ALT),
        (m.meta, held::META),
        (m.primary_shortcut(), held::CMD),
    ] {
        if on {
            flags |= bit;
        }
    }
    flags
}

/// A key's name, as a script's handler gets it.
fn key_name(key: &Key) -> String {
    match key {
        Key::Character(c) => c.clone(),
        Key::Space => " ".into(),
        Key::Function(n) => format!("F{n}"),
        other => format!("{other:?}"),
    }
}

/// The handle as it mounts (for points in its own space), with `ON_MOUNT`
/// and `ON_RESIZE` heard there.
fn mounted(view: View, handlers: &Rc<Handlers>, handle: Rc<OnceCell<NodeHandle>>) -> View {
    let (mount, resize) = (get(handlers, event::MOUNT), get(handlers, event::RESIZE));
    let (visible, margin) = (get(handlers, event::VISIBLE), handlers.1);
    view.on_mount(move |node| {
        if let Some(h) = visible {
            on_visible(&node, h, margin);
        }
        let _ = handle.set(node.clone());
        if let Some(h) = mount {
            let e = RawEvent {
                kind: event::MOUNT,
                ..RawEvent::default()
            };
            // SAFETY: the caller's.
            unsafe { h.call(&e) };
        }
        // An observer only for a handler: each costs every frame that
        // moves anything. Size changes only: moving does not report.
        if let Some(h) = resize
            && let Some(sizes) = node.observe_size()
            && let Some(ui) = node.ui()
        {
            let runtime = ui.runtime.clone();
            drop(ui);
            let last = Cell::new(None::<(f32, f32)>);
            let inner = runtime.clone();
            let effect = runtime.effect(move || {
                let size = sizes.get();
                if last.get().is_none() && size == (0., 0.) {
                    return;
                }
                if last.replace(Some(size)) == Some(size) {
                    return;
                }
                let e = RawEvent {
                    kind: event::RESIZE,
                    width: size.0,
                    height: size.1,
                    ..RawEvent::default()
                };
                // SAFETY: the caller's.
                inner.untracked(|| unsafe { h.call(&e) });
            });
            node.retain(effect);
        }
    })
}

/// `ON_VISIBLE` heard at `node`, as lower.rs hears a script's: changes
/// only, and the first layout's answer, delivered after the frame (an
/// IntersectionObserver's way), so what the handler builds or drops lays
/// out next frame, never feeding back into the layout that reported it.
fn on_visible(node: &NodeHandle, h: Handler, margin: Option<f32>) {
    let shown = match margin {
        Some(margin) => node.observe_visibility_within(margin),
        None => node.observe_visibility(),
    };
    let (Some(shown), Some(ui)) = (shown, node.ui()) else {
        return;
    };
    let runtime = ui.runtime.clone();
    drop(ui);
    let sizes = node.observe_size();
    let latest = Rc::new(Cell::new(None::<bool>));
    let told = Rc::new(Cell::new(None::<bool>));
    let pending: Rc<RefCell<Option<super::reactive::Timer>>> = Rc::default();
    let deliver = {
        let (latest, told, pending, inner) = (
            latest.clone(),
            told.clone(),
            pending.clone(),
            runtime.clone(),
        );
        Rc::new(move || {
            pending.borrow_mut().take();
            let Some(on) = latest.get() else { return };
            if told.replace(Some(on)) == Some(on) {
                return;
            }
            let e = RawEvent {
                kind: event::VISIBLE,
                flags: if on { held::ON } else { 0 },
                ..RawEvent::default()
            };
            // SAFETY: the caller's.
            inner.untracked(|| unsafe { h.call(&e) });
        })
    };
    let effect = runtime.effect(move || {
        let on = shown.get();
        // Nothing to report before the first layout.
        if latest.get().is_none() && sizes.as_ref().is_some_and(|s| s.get() == (0., 0.)) {
            return;
        }
        latest.set(Some(on));
        if pending.borrow().is_some() {
            return;
        }
        // The first report is due at once (what a list's new rows build
        // lays out before that frame is drawn); a change after waits a
        // millisecond, past this frame.
        let wait = match told.get() {
            None => std::time::Duration::ZERO,
            Some(_) => std::time::Duration::from_millis(1),
        };
        let deliver = deliver.clone();
        let timer = super::reactive::timer(wait, false, move || {
            deliver();
            false
        });
        *pending.borrow_mut() = Some(timer);
    });
    node.retain(effect);
}

/// One listener for the input handlers, as lower.rs's `with_events`.
fn listened(view: View, handlers: Rc<Handlers>, handle: Rc<OnceCell<NodeHandle>>) -> View {
    let captures = get(&handlers, event::PRESS).is_some()
        && (get(&handlers, event::POINTER_MOVE).is_some()
            || get(&handlers, event::RELEASE).is_some());
    // Where the last move was, for the next one's `dx`, `dy`.
    let mut last: Option<(f32, f32)> = None;
    let mut double_armed = false;
    let mut aux_pressed: Option<PointerButton> = None;
    view.on_event(move |cx| {
        let local = |x: f32, y: f32| {
            handle
                .get()
                .and_then(|h| h.scene().map(|s| s.borrow().local_point(h.node(), x, y)))
                .unwrap_or((x, y))
        };
        let pointer = |kind: u32, x: f32, y: f32, flags: u32| {
            let (local_x, local_y) = local(x, y);
            RawEvent {
                kind,
                flags,
                x,
                y,
                local_x,
                local_y,
                ..RawEvent::default()
            }
        };
        let held_now = flags_of(cx.pointer_modifiers());
        if captures
            && cx.phase == EventPhase::Target
            && matches!(
                cx.event,
                InputEvent::PointerDown {
                    button: PointerButton::Primary,
                    ..
                }
            )
        {
            cx.capture_pointer();
        }
        // A child's events reach this node going down and coming back up:
        // the handlers hear them once, as they bubble.
        if cx.phase == EventPhase::Capture {
            return;
        }
        // SAFETY (every call): the caller's.
        match &cx.event {
            InputEvent::PointerDown {
                x,
                y,
                button: PointerButton::Primary,
            } => {
                double_armed = cx.click_count() == 2;
                if let Some(h) = get(&handlers, event::PRESS) {
                    let mut e = pointer(event::PRESS, *x, *y, held_now);
                    e.clicks = u32::from(cx.click_count());
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::PointerUp {
                x,
                y,
                button: PointerButton::Primary,
            } => {
                if let Some(h) = get(&handlers, event::RELEASE) {
                    unsafe { h.call(&pointer(event::RELEASE, *x, *y, held_now)) };
                }
                if std::mem::take(&mut double_armed)
                    && let Some(h) = get(&handlers, event::DOUBLE_CLICK)
                {
                    let e = pointer(event::DOUBLE_CLICK, *x, *y, held_now);
                    cx.stop_propagation();
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::PointerDown { button, .. } if *button != PointerButton::Primary => {
                aux_pressed = Some(*button);
            }
            InputEvent::PointerUp { x, y, button } if *button != PointerButton::Primary => {
                if aux_pressed.take() == Some(*button)
                    && let Some(h) = get(&handlers, event::AUX_CLICK)
                {
                    let mut e = pointer(event::AUX_CLICK, *x, *y, held_now);
                    e.button = match button {
                        PointerButton::Middle => 1,
                        PointerButton::Secondary => 2,
                        PointerButton::Other(n) => u32::from(*n),
                        PointerButton::Primary => 0,
                    };
                    cx.stop_propagation();
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::PointerMove { x, y } => {
                let (dx, dy) = last.map_or((0., 0.), |(lx, ly)| (x - lx, y - ly));
                last = Some((*x, *y));
                if let Some(h) = get(&handlers, event::POINTER_MOVE) {
                    let mut e = pointer(event::POINTER_MOVE, *x, *y, held_now);
                    (e.dx, e.dy) = (dx, dy);
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::PointerMotion { dx, dy } => {
                let (x, y) = handle.get().and_then(|h| h.pointer()).unwrap_or_default();
                if let Some(h) = get(&handlers, event::POINTER_MOVE) {
                    let mut e = pointer(event::POINTER_MOVE, x, y, held_now | held::LOCKED);
                    (e.dx, e.dy) = (*dx, *dy);
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::PointerEnter => {
                if let Some(h) = get(&handlers, event::HOVER) {
                    let e = RawEvent {
                        kind: event::HOVER,
                        flags: held::ON,
                        ..RawEvent::default()
                    };
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::PointerLeave => {
                last = None;
                double_armed = false;
                aux_pressed = None;
                if let Some(h) = get(&handlers, event::HOVER) {
                    let e = RawEvent {
                        kind: event::HOVER,
                        ..RawEvent::default()
                    };
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } => {
                if let Some(h) = get(&handlers, event::KEY) {
                    let name = key_name(key);
                    let code = cx.key_code().unwrap_or_default().to_string();
                    let mut flags = flags_of(*modifiers);
                    if *repeat {
                        flags |= held::REPEAT;
                    }
                    if handle.get().is_some_and(|h| h.editing()) {
                        flags |= held::EDITING;
                    }
                    let e = RawEvent {
                        kind: event::KEY,
                        flags,
                        key: name.as_ptr(),
                        key_len: name.len(),
                        code: code.as_ptr(),
                        code_len: code.len(),
                        ..RawEvent::default()
                    };
                    if unsafe { h.call(&e) } {
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                }
            }
            InputEvent::KeyUp { key, modifiers, .. } => {
                if let Some(h) = get(&handlers, event::KEY_UP) {
                    let name = key_name(key);
                    let e = RawEvent {
                        kind: event::KEY_UP,
                        flags: flags_of(*modifiers),
                        key: name.as_ptr(),
                        key_len: name.len(),
                        ..RawEvent::default()
                    };
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::Focus => {
                if let Some(h) = get(&handlers, event::FOCUS) {
                    let e = RawEvent {
                        kind: event::FOCUS,
                        ..RawEvent::default()
                    };
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::Blur => {
                if let Some(h) = get(&handlers, event::BLUR) {
                    let e = RawEvent {
                        kind: event::BLUR,
                        ..RawEvent::default()
                    };
                    unsafe { h.call(&e) };
                }
            }
            InputEvent::Scroll {
                x,
                y,
                delta_x,
                delta_y,
            } => {
                if let Some(h) = get(&handlers, event::WHEEL) {
                    // In the box's own points, as `local_x` is.
                    let (dx, dy) = handle
                        .get()
                        .and_then(|h| {
                            let scene = h.scene()?;
                            let delta = (*delta_x, *delta_y);
                            Some(scene.borrow().local_delta(h.node(), (*x, *y), delta))
                        })
                        .unwrap_or((*delta_x, *delta_y));
                    let mut e = pointer(event::WHEEL, *x, *y, held_now);
                    (e.dx, e.dy) = (dx, dy);
                    if unsafe { h.call(&e) } {
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                }
            }
            InputEvent::Pinch { x, y, delta } => {
                if let Some(h) = get(&handlers, event::PINCH) {
                    let mut e = pointer(event::PINCH, *x, *y, held_now);
                    e.scale = *delta;
                    if unsafe { h.call(&e) } {
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                }
            }
            _ => {}
        }
    })
}
