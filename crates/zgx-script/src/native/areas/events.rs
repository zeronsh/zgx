//! Handlers past `on_click`: keys, pointer, wheel, pinch, focus, double
//! and aux clicks, resize and mount; and the flags that steer input
//! (`capture_keys`, `focusable`, `focus_on_press`, `pointer_events`,
//! `window_drag`). One listener a node hears them all through, as lower.rs
//! gives a script's, each handler an [`EventFn`] given a [`RawEvent`].
//!
//! Kinds `2 * kind::AREA..`, properties `0xF000 + 2 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::Edit;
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

/// This area's entry points, reached once it is enabled.
static ENTRY: super::Entry = super::Entry::new(made::<false>, made::<true>, apply_kinded);

/// Makes this area's kinds and properties work (zgx-c's `zgx_area_events`):
/// an app that never enables it doesn't link it.
#[doc(hidden)]
pub fn enable() {
    super::enable(AREA_NUMBER, &ENTRY);
}

/// [`apply`], as every area's entry takes it.
///
/// # Safety
/// As [`apply`]'s.
unsafe fn apply_kinded(view: &mut View, own: &[RawProp], _kind: u16) {
    // SAFETY: the caller's.
    unsafe { apply(view, own) }
}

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
        ("ON_DOCUMENT_EVENT", extra::ON_DOCUMENT_EVENT),
        ("ON_EVENT", extra::ON_EVENT),
        ("KEYMAP", extra::KEYMAP),
        ("KEY_CONTEXT", extra::KEY_CONTEXT),
        ("ON_ACTION", extra::ON_ACTION),
        ("UNFOCUSED_KEYS", extra::UNFOCUSED_KEYS),
        ("ON_CLICK_WITH", extra::ON_CLICK_WITH),
        ("ON_LIST_END", extra::ON_LIST_END),
        ("ON_LIST_START", extra::ON_LIST_START),
        ("ON_AT_END", extra::ON_AT_END),
        ("LIST_NAVIGATION", extra::LIST_NAVIGATION),
        ("ON_COPY", extra::ON_COPY),
        ("DISABLED", extra::DISABLED),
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
    /// Every key, press, release, move and wheel the window is given while
    /// it is mounted, before it goes where it goes, and one that goes
    /// nowhere (a key with nothing focused): an `EventFn`, its answer
    /// unread.
    pub const ON_DOCUMENT_EVENT: u16 = AT + 41;
    /// With nothing focused, keys go to it and bubble from it, as a page's
    /// go to its body (a boolean): where an app's shortcuts listen.
    pub const UNFOCUSED_KEYS: u16 = AT + 42;
    /// Clicked, or pressed from the keyboard once focused, told the keys
    /// held (an `EventFn`, its `flags`): a Command-click opening in full.
    pub const ON_CLICK_WITH: u16 = AT + 43;
    /// A virtual list's end within `word` points (an `f32`'s bits) of its
    /// viewport's bottom: an `EventFn`, once each time and again once its
    /// content has grown (an infinite scroll's next page).
    pub const ON_LIST_END: u16 = AT + 44;
    /// Its start within `word` points of the top: an `EventFn` (a
    /// history's earlier page; rows added above keep those in view).
    pub const ON_LIST_START: u16 = AT + 45;
    /// Whether a virtual list rests at its end, once laid out and as that
    /// changes: an `EventFn`, `ON` held at its end.
    pub const ON_AT_END: u16 = AT + 46;
    /// A virtual list's rows moved among with the arrow keys, Home, End and
    /// the page keys (a boolean).
    pub const LIST_NAVIGATION: u16 = AT + 47;
    /// A copy out of a selectable region: a [`CopyFn`](super::CopyFn),
    /// answering with `copy_answer`, or nothing for the selection's own
    /// text.
    pub const ON_COPY: u16 = AT + 48;
    /// Every key, press, release, move and wheel coming to it or bubbling
    /// up through it (an `EventFn`): answering true stops it there.
    pub const ON_EVENT: u16 = AT + 49;
    /// Key bindings it adds (`View::keymap`): `a` points at `b`
    /// [`RawKeyBinding`](super::RawKeyBinding)s, live for the build.
    pub const KEYMAP: u16 = AT + 50;
    /// A flag set on its key context (`Keymap::context`): a string, what
    /// a binding's `when` names.
    pub const KEY_CONTEXT: u16 = AT + 51;
    /// An action a keymap bound, coming to it or bubbling up through it
    /// (an [`ActionFn`](super::ActionFn)): answering true handles it there.
    pub const ON_ACTION: u16 = AT + 52;
    /// Disabled: it takes no clicks or focus, shows its disabled styles,
    /// and assistive technology reports it disabled (a boolean, or a
    /// boolean state followed).
    pub const DISABLED: u16 = AT + 53;
}

/// A key binding as a node gives it (`extra::KEYMAP`): its strokes
/// (`"cmd+k cmd+s"`: one to four, apart by spaces; for a physical key,
/// its modifiers alone), the app's action number, where it applies (a
/// context expression, empty: everywhere), the physical key it binds
/// instead (`"Numpad1"`, empty: none), and whether pages and terminals
/// never get it first.
#[doc(hidden)]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawKeyBinding {
    pub keys: crate::native::RawStr,
    pub when: crate::native::RawStr,
    pub code: crate::native::RawStr,
    pub action: u64,
    pub reserved: bool,
}
/// Told an action a keymap bound (its number); true handles it: it goes no
/// further and its key does nothing else.
#[doc(hidden)]
pub type ActionFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, action: u64) -> bool;

/// The typed action of a binding a node gave: the app's own number.
#[derive(Clone, Copy, Debug)]
struct Bound(u64);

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
    pub const CLICK: u32 = 18;
    pub const LIST_END: u32 = 19;
    pub const LIST_START: u32 = 20;
    pub const AT_END: u32 = 21;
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
/// A copy out of a selectable region (`ON_COPY`): what is selected, its
/// text and HTML, lent for the call. The handler writes what goes on the
/// clipboard with [`copy_answer`] into `out` and returns true, or returns
/// false for the selection's own text.
pub type CopyFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    text: *const u8,
    text_len: usize,
    html: *const u8,
    html_len: usize,
    out: *mut c_void,
) -> bool;

/// What a copy puts on the clipboard, from an `ON_COPY` handler: `text`,
/// and `html` beside it if given.
///
/// # Safety
///
/// `out` is the answer an `ON_COPY` handler was given, during its call.
pub unsafe fn copy_answer(out: *mut c_void, text: &str, html: Option<&str>) {
    // SAFETY: the caller's.
    let out = unsafe { &mut *out.cast::<Option<zgx::widgets::ClipboardContent>>() };
    *out = Some(zgx::widgets::ClipboardContent::new(
        text.to_owned(),
        html.map(str::to_owned),
    ));
}

/// A type of the app's own beside the answer [`copy_answer`] wrote:
/// `mime` and its `text`.
///
/// # Safety
///
/// As [`copy_answer`]'s, after it.
pub unsafe fn copy_answer_type(out: *mut c_void, mime: &str, text: &str) {
    // SAFETY: the caller's.
    let out = unsafe { &mut *out.cast::<Option<zgx::widgets::ClipboardContent>>() };
    if let Some(content) = out {
        content.types.push((mime.to_owned(), text.to_owned()));
    }
}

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
pub(super) unsafe fn apply(view: &mut View, own: &[RawProp]) {
    // Moved through only where it drags: a view is hundreds of bytes.
    if drag::given(own) {
        // SAFETY: the caller's.
        unsafe { drag::apply(view, own) };
    }
    let mut handlers = Handlers::default();
    let mut any = false;
    for p in own {
        let flag = p.tag == tag::BOOL && p.word != 0;
        match p.prop {
            extra::CAPTURE_KEYS => view.edit(|v| v.capture_keys(flag)),
            extra::FOCUSABLE => view.edit(|v| v.focusable(flag)),
            extra::FOCUS_ON_PRESS => view.edit(|v| v.focus_on_press(flag)),
            extra::POINTER_EVENTS if p.tag == tag::BOOL => view.edit(|v| v.pointer_events(flag)),
            extra::DISABLED if p.tag == tag::BOOL => view.edit(|v| v.disabled(flag)),
            extra::DISABLED if p.tag == tag::STATE_BOOL && p.a != 0 => {
                // SAFETY: the caller's.
                let on = unsafe { crate::native::held::<bool>(p.a) };
                view.edit(|v| v.disabled_when(move || on.get()));
            }
            extra::WINDOW_DRAG if flag => view.edit(|v| v.window_drag()),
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
                view.edit(|v| {
                    v.on_navigate(move |navigation| {
                        let e = RawEvent {
                            kind: event::NAVIGATE,
                            button: u32::from(navigation == zgx::input::Navigation::Forward),
                            ..RawEvent::default()
                        };
                        // SAFETY: the caller's.
                        unsafe { f(data, user, &e) };
                    })
                });
            }
            extra::ON_POINTER_LOCK if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: EventFn = unsafe { std::mem::transmute::<usize, EventFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view.edit(|v| {
                    v.on_event(move |cx| {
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
                    })
                });
            }
            extra::FOCUS_GROUP if p.tag == tag::NUM => {
                use zgx::input::FocusGroup;
                view.edit(|v| {
                    v.focus_group(match f64::from_bits(p.a) as u32 {
                        0 => FocusGroup::Vertical,
                        1 => FocusGroup::Horizontal,
                        _ => FocusGroup::Both,
                    })
                });
            }
            extra::ZOOMABLE if p.tag == tag::STATE_NUM && p.a != 0 => {
                // SAFETY: the caller's: a number state, live as the view.
                let zoom = unsafe { crate::native::held::<f64>(p.a) };
                let (read, written) = (zoom.clone(), zoom.clone());
                view.edit(|v| {
                    v.zoomable_with(
                        Box::new(move || zoom.get() as f32),
                        Box::new(move || read.with_untracked(|z| *z as f32)),
                        Box::new(move |next| {
                            written.set(f64::from(next));
                        }),
                    )
                });
            }
            extra::ON_PASTE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: PasteFn = unsafe { std::mem::transmute::<usize, PasteFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view.edit(|v| {
                    v.on_paste(move |text| {
                        let (at, len) =
                            text.map_or((std::ptr::null(), 0), |t| (t.as_ptr(), t.len()));
                        // SAFETY: the caller's.
                        unsafe { f(data, user, at, len, text.is_some()) }
                    })
                });
            }
            // Followed: a boolean state.
            extra::POINTER_EVENTS if p.tag == tag::STATE_BOOL && p.a != 0 => {
                // SAFETY: the caller's.
                let on = unsafe { crate::native::held::<bool>(p.a) };
                view.edit(|v| v.pointer_events_when(move || on.get()));
            }
            extra::UNFOCUSED_KEYS if flag => view.edit(|v| v.takes_unfocused_keys()),
            extra::LIST_NAVIGATION => view.edit(|v| v.keyboard_navigation(flag)),
            extra::ON_DOCUMENT_EVENT
            | extra::ON_EVENT
            | extra::ON_CLICK_WITH
            | extra::ON_LIST_END
            | extra::ON_LIST_START
            | extra::ON_AT_END
                if p.tag == tag::FN && p.a != 0 =>
            {
                // SAFETY: a function of this type, the caller's.
                let f: EventFn = unsafe { std::mem::transmute::<usize, EventFn>(p.a as usize) };
                let h = Handler(f, p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                // SAFETY: the handler's data, the caller's.
                unsafe { told(view, p.prop, h, f32::from_bits(p.word)) };
            }
            extra::KEYMAP if p.a != 0 => {
                // SAFETY: the caller's: `b` bindings, live for the build.
                let raw = unsafe {
                    std::slice::from_raw_parts(p.a as usize as *const RawKeyBinding, p.b as usize)
                };
                view.edit(|v| v.keymap(keymap(raw)));
            }
            extra::KEY_CONTEXT if p.tag == tag::STR => {
                // SAFETY: the caller's: the bytes, live for the call.
                let name = unsafe { crate::native::str_of(p) };
                view.edit(|v| v.keymap(zgx::actions::Keymap::new().context(name)));
            }
            extra::ON_ACTION if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: ActionFn = unsafe { std::mem::transmute::<usize, ActionFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view.edit(|v| {
                    v.on_action(move |action: &Bound, cx| {
                        // SAFETY: the caller's.
                        if unsafe { f(data, user, action.0) } {
                            cx.prevent_default();
                            cx.stop_propagation();
                        }
                    })
                });
            }
            extra::ON_COPY if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: CopyFn = unsafe { std::mem::transmute::<usize, CopyFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view.edit(|v| {
                    v.on_selection_copy(move |request| {
                        let mut answer: Option<zgx::widgets::ClipboardContent> = None;
                        let out = (&raw mut answer).cast::<c_void>();
                        let (text, html) = (request.text, request.html);
                        // SAFETY: the caller's.
                        let answered = unsafe {
                            f(
                                data,
                                user,
                                text.as_ptr(),
                                text.len(),
                                html.as_ptr(),
                                html.len(),
                                out,
                            )
                        };
                        answer.filter(|_| answered)
                    })
                });
            }
            extra::VISIBLE_MARGIN if p.tag == tag::NUM => {
                handlers.1 = Some(f64::from_bits(p.a) as f32);
            }
            _ => {}
        }
    }
    if !any {
        return;
    }
    // Its node, kept as it mounts: where a pointer is on it, whether it
    // edits text for a key, what mounts or resizes it. Focus and blur alone
    // (a list's rows, focused by the arrows) ask none of it, and are told
    // with nothing more kept.
    let placed = (handlers.0.iter().enumerate())
        .any(|(e, h)| h.is_some() && !matches!(e as u32, event::FOCUS | event::BLUR));
    if !placed {
        return focused(view, &handlers);
    }
    let handlers = Rc::new(handlers);
    let handle: Rc<OnceCell<NodeHandle>> = Rc::default();
    mounted(view, &handlers, handle.clone());
    let input = (event::KEY..=event::AUX_CLICK).any(|e| handlers.0[e as usize].is_some());
    if input {
        listened(view, handlers, handle);
    }
}

/// The keymap of `raw`'s bindings; one whose keys or context don't parse
/// is left out. A letter binds in either case, as the app menu's do.
#[cold]
#[inline(never)]
fn keymap(raw: &[RawKeyBinding]) -> zgx::actions::Keymap {
    use zgx::actions::{Action, ContextPredicate, KeyBinding, Keymap};
    let mut map = Keymap::new();
    for b in raw {
        // SAFETY: the caller's: the bytes, live for the call.
        let (keys, when, code) = unsafe { (b.keys.text(), b.when.text(), b.code.text()) };
        let when = match when.trim() {
            "" => None,
            when => match ContextPredicate::parse(when) {
                Ok(when) => Some(when),
                Err(_) => continue,
            },
        };
        let action = Bound(b.action);
        let mut bindings = Vec::new();
        if code.is_empty() {
            let Some(lower) = strokes(keys) else {
                continue;
            };
            let mut upper = lower.clone();
            for stroke in &mut upper {
                if let Key::Character(c) = &mut stroke.key {
                    *c = c.to_uppercase();
                }
            }
            if upper != lower {
                bindings.extend(KeyBinding::new(upper, Action::new(action)).ok());
            }
            bindings.extend(KeyBinding::new(lower, Action::new(action)).ok());
        } else {
            let Some(held) = modifiers(keys.split('+').filter(|m| !m.trim().is_empty())) else {
                continue;
            };
            bindings.push(KeyBinding::code(code, held, Action::new(action)));
        }
        for mut binding in bindings {
            if let Some(when) = &when {
                binding = binding.when_predicate(when.clone());
            }
            if b.reserved {
                binding = binding.reserved();
            }
            map = map.bind(binding);
        }
    }
    map
}

/// `keys`' strokes (`"cmd+k cmd+s"`), a letter's lowercase.
fn strokes(keys: &str) -> Option<Vec<zgx::actions::Keystroke>> {
    keys.split_whitespace().map(stroke).collect()
}
/// One stroke: modifiers then the key, apart by `+` (`"cmd+shift+z"`,
/// `"ctrl++"`, `"f5"`, `"escape"`).
fn stroke(text: &str) -> Option<zgx::actions::Keystroke> {
    let (held, key) = match text.strip_suffix("++") {
        Some(held) => (held, "+"),
        None if text == "+" => ("", "+"),
        None => text.rsplit_once('+').unwrap_or(("", text)),
    };
    let held = modifiers(held.split('+').filter(|m| !m.is_empty()))?;
    let lower = key.to_lowercase();
    let key = match lower.as_str() {
        "tab" => Key::Tab,
        "enter" | "return" => Key::Enter,
        "space" => Key::Space,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "left" | "arrowleft" => Key::ArrowLeft,
        "right" | "arrowright" => Key::ArrowRight,
        "up" | "arrowup" => Key::ArrowUp,
        "down" | "arrowdown" => Key::ArrowDown,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "insert" => Key::Insert,
        "menu" | "contextmenu" => Key::ContextMenu,
        f if f.len() > 1
            && f.starts_with('f')
            && f[1..].parse::<u8>().is_ok_and(|n| (1..=35).contains(&n)) =>
        {
            Key::Function(f[1..].parse().ok()?)
        }
        c if c.chars().count() == 1 => Key::Character(lower),
        _ => return None,
    };
    Some(zgx::actions::Keystroke::new(key, held))
}
/// The modifiers `names` name: `cmd` the platform's shortcut key (Command
/// on macOS, Control elsewhere), `ctrl`, `alt` (`option`), `shift`,
/// `meta` (`super`, `win`).
fn modifiers<'a>(names: impl Iterator<Item = &'a str>) -> Option<Modifiers> {
    let mut held = Modifiers::default();
    for name in names {
        match name.trim().to_lowercase().as_str() {
            "cmd" | "command" if cfg!(target_os = "macos") => held.meta = true,
            "cmd" | "command" | "ctrl" | "control" => held.control = true,
            "alt" | "option" | "opt" => held.alt = true,
            "shift" => held.shift = true,
            "meta" | "super" | "win" => held.meta = true,
            _ => return None,
        }
    }
    Some(held)
}

/// `view` telling `h` of a document's events, a click with its keys, or a
/// virtual list's edges (`distance` points off), as `prop` says.
///
/// # Safety
/// The caller's: `h` lives as long as the view.
#[cold]
#[inline(never)]
unsafe fn told(view: &mut View, prop: u16, h: Handler, distance: f32) {
    let simple = move |kind: u32, flags: u32| {
        let e = RawEvent {
            kind,
            flags,
            ..RawEvent::default()
        };
        // SAFETY: the caller's.
        unsafe { h.call(&e) };
    };
    let distance = if distance.is_finite() { distance } else { 0. };
    view.edit(|view| match prop {
        extra::ON_CLICK_WITH => view.on_click_with(move |m| simple(event::CLICK, flags_of(m))),
        extra::ON_LIST_END => view.on_end(distance, move || simple(event::LIST_END, 0)),
        extra::ON_LIST_START => view.on_start(distance, move || simple(event::LIST_START, 0)),
        extra::ON_AT_END => {
            view.on_at_end(move |at| simple(event::AT_END, if at { held::ON } else { 0 }))
        }
        extra::ON_EVENT => view.on_event(move |cx| {
            if cx.phase == zgx::input::EventPhase::Capture {
                return;
            }
            // SAFETY: the caller's.
            if unsafe { told_event(&h, &cx.event) } {
                cx.stop_propagation();
            }
        }),
        _ => view.on_document_event(move |event| {
            // SAFETY: the caller's.
            unsafe { told_event(&h, event) };
        }),
    });
}

/// Tells `h` a key, press, release, move or wheel `event` as a script's
/// handler hears it (others not at all); its answer, false for those.
///
/// # Safety
/// `h`'s function and data are live.
unsafe fn told_event(h: &Handler, event: &InputEvent) -> bool {
    let (kind, x, y, dx, dy, flags, key) = match event {
        InputEvent::KeyDown {
            key,
            modifiers,
            repeat,
            ..
        } => (
            event::KEY,
            0.,
            0.,
            0.,
            0.,
            flags_of(*modifiers) | if *repeat { held::REPEAT } else { 0 },
            Some(key_name(key)),
        ),
        InputEvent::KeyUp { key, modifiers, .. } => (
            event::KEY_UP,
            0.,
            0.,
            0.,
            0.,
            flags_of(*modifiers),
            Some(key_name(key)),
        ),
        InputEvent::PointerDown { x, y, .. } => (event::PRESS, *x, *y, 0., 0., 0, None),
        InputEvent::PointerUp { x, y, .. } => (event::RELEASE, *x, *y, 0., 0., 0, None),
        InputEvent::PointerMove { x, y } => (event::POINTER_MOVE, *x, *y, 0., 0., 0, None),
        InputEvent::Scroll {
            x,
            y,
            delta_x,
            delta_y,
        } => (event::WHEEL, *x, *y, *delta_x, *delta_y, 0, None),
        _ => return false,
    };
    let key = key.unwrap_or_default();
    let e = RawEvent {
        kind,
        flags,
        x,
        y,
        local_x: x,
        local_y: y,
        dx,
        dy,
        key: key.as_ptr(),
        key_len: key.len(),
        ..RawEvent::default()
    };
    // SAFETY: the caller's.
    unsafe { h.call(&e) }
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
fn mounted(view: &mut View, handlers: &Rc<Handlers>, handle: Rc<OnceCell<NodeHandle>>) {
    let (mount, resize) = (get(handlers, event::MOUNT), get(handlers, event::RESIZE));
    let (visible, margin) = (get(handlers, event::VISIBLE), handlers.1);
    view.edit(|v| {
        v.on_mount(move |node| {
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
    });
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

/// Its focus and blur handlers alone, told as [`listened`] tells them.
fn focused(view: &mut View, handlers: &Handlers) {
    let (focus, blur) = (
        handlers.0[event::FOCUS as usize],
        handlers.0[event::BLUR as usize],
    );
    view.edit(|v| {
        v.on_event(move |cx| {
            // As they bubble, once.
            if cx.phase == EventPhase::Capture {
                return;
            }
            let (h, kind) = match cx.event {
                InputEvent::Focus => (focus, event::FOCUS),
                InputEvent::Blur => (blur, event::BLUR),
                _ => return,
            };
            if let Some(h) = h.filter(|_| DENIED.get() & (1 << kind) == 0) {
                let e = RawEvent {
                    kind,
                    ..RawEvent::default()
                };
                // SAFETY: the caller's.
                unsafe { h.call(&e) };
            }
        })
    });
}

/// One listener for the input handlers, as lower.rs's `with_events`.
fn listened(view: &mut View, handlers: Rc<Handlers>, handle: Rc<OnceCell<NodeHandle>>) {
    let captures = get(&handlers, event::PRESS).is_some()
        && (get(&handlers, event::POINTER_MOVE).is_some()
            || get(&handlers, event::RELEASE).is_some());
    // Where the last move was, for the next one's `dx`, `dy`.
    let mut last: Option<(f32, f32)> = None;
    let mut double_armed = false;
    let mut aux_pressed: Option<PointerButton> = None;
    view.edit(|v| {
        v.on_event(move |cx| {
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
    });
}
