//! Drag and drop, as lower.rs's `with_drag` and `with_file_drop` make a
//! script's: a source's payload is a 64-bit word of the caller's (an
//! index, a handle), carried as [`Payload`] so only this interface's
//! destinations take it; files dragged in from other apps come as paths.
use super::super::Edit;
use super::{RawEvent, event, extra, held};
use crate::native::{RawProp, RawStr, RawTree, RowFn, build_row, tag};
use std::{
    cell::{Cell, OnceCell},
    ffi::c_void,
    rc::Rc,
};
use zgx::{
    compose::{NodeHandle, View},
    input::{DragPhase, EventPhase, InputEvent},
};

/// What a native drag carries: the word its source gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Payload(u64);

/// Where a drag is, as its handlers are told: in the window's points and
/// the node's own, the node's size; where it was grabbed (`ON_DRAG_OUTSIDE`)
/// and whether it was dropped on a destination (`ON_DRAG_END`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RawDrag {
    pub x: f32,
    pub y: f32,
    pub local_x: f32,
    pub local_y: f32,
    pub width: f32,
    pub height: f32,
    pub grab_x: f32,
    pub grab_y: f32,
    pub dropped: bool,
}

/// A source asked, as a press moves past the drag threshold, for what it
/// drags (into `payload`): false starts none, the press staying a press.
pub type DragFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, payload: *mut u64) -> bool;
/// A drag's handler, given its payload and where it is: what it returns
/// is read by `DROP_WHEN` (whether to take it), `ON_DRAG_SPRING` (false:
/// it didn't spring open) and `DRAG_MOVES_WINDOW`; others' is ignored.
pub type PayloadFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    payload: u64,
    at: *const RawDrag,
) -> bool;
/// Files dropped from another app: `count` paths, lent for the call.
pub type FilesFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    paths: *const RawStr,
    count: usize,
    at: *const RawDrag,
) -> bool;

/// What a drag carries to other apps, listed by its source's
/// [`ExportFn`] with [`DragExport::push`].
#[doc(hidden)]
#[derive(Default)]
pub struct DragExport(Vec<zgx::input::DragItem>);
impl DragExport {
    /// Adds an item: `kind` 0 text, 1 a URL, 2 a file's path, 3 an
    /// encoded image (PNG, JPEG, TIFF); text not UTF-8 is skipped.
    pub fn push(&mut self, kind: u32, bytes: &[u8]) {
        use zgx::input::DragItem;
        let text = || std::str::from_utf8(bytes).ok().map(str::to_owned);
        self.0.extend(match kind {
            0 => text().map(DragItem::Text),
            1 => text().map(DragItem::Url),
            2 => text().map(|path| DragItem::File(path.into())),
            3 => Some(DragItem::Image(bytes.into())),
            _ => None,
        });
    }
}
/// A source's export, given its payload, listing into `out` what other
/// apps take as the drag leaves the window.
#[doc(hidden)]
pub type ExportFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, payload: u64, out: *mut DragExport);

/// A function of the caller's and its two words.
#[derive(Clone, Copy)]
struct Fn3<F>(F, *mut c_void, *mut c_void);
impl Fn3<PayloadFn> {
    /// # Safety
    /// The caller's: live as long as the view.
    unsafe fn call(&self, payload: Payload, at: &RawDrag) -> bool {
        // SAFETY: the caller's.
        unsafe { (self.0)(self.1, self.2, payload.0, at) }
    }
}

/// The function a property holds, if it is one.
///
/// # Safety
/// `p.a` is a function of type `F`, the caller's.
unsafe fn fn_of<F: Copy>(p: &RawProp) -> Option<Fn3<F>> {
    (p.tag == tag::FN && p.a != 0).then(|| {
        // SAFETY: the caller's: a function pointer of type F.
        let f = unsafe { std::mem::transmute_copy::<usize, F>(&(p.a as usize)) };
        Fn3(f, p.b as usize as *mut c_void, p.c as usize as *mut c_void)
    })
}

/// A pair of numbers, `a` and `b` (an `f64` each).
fn pair(p: &RawProp) -> (f32, f32) {
    (f64::from_bits(p.a) as f32, f64::from_bits(p.b) as f32)
}

/// Every drag property of a node.
#[derive(Default)]
struct Drags {
    drag: Option<Fn3<DragFn>>,
    preview: Option<Fn3<RowFn>>,
    anchor: Option<(f32, f32)>,
    offset: Option<(f32, f32)>,
    end: Option<Fn3<PayloadFn>>,
    outside: Option<Fn3<PayloadFn>>,
    moves_window: Option<Fn3<PayloadFn>>,
    accept: Option<Fn3<PayloadFn>>,
    over: Option<Fn3<PayloadFn>>,
    leave: Option<Fn3<PayloadFn>>,
    drop: Option<Fn3<PayloadFn>>,
    spring: Option<Fn3<PayloadFn>>,
    file_drop: Option<Fn3<FilesFn>>,
    file_hover: Option<Fn3<super::EventFn>>,
    export: Option<Fn3<ExportFn>>,
}

/// Whether `own` gives any drag property (`apply` has work).
pub(super) fn given(own: &[RawProp]) -> bool {
    own.iter().any(|p| {
        matches!(
            p.prop,
            extra::ON_DRAG
                | extra::DRAG_PREVIEW
                | extra::DRAG_PREVIEW_ANCHOR
                | extra::DRAG_PREVIEW_OFFSET
                | extra::ON_DRAG_END
                | extra::ON_DRAG_OUTSIDE
                | extra::DRAG_MOVES_WINDOW
                | extra::DROP_WHEN
                | extra::ON_DRAG_OVER
                | extra::ON_DRAG_LEAVE
                | extra::ON_DROP
                | extra::ON_DRAG_SPRING
                | extra::ON_FILE_DROP
                | extra::ON_FILE_HOVER
                | extra::DRAG_EXPORT
        )
    })
}

/// `view` given its node's drag properties among `own`; untouched without.
///
/// # Safety
/// As [`crate::native::build`]'s: each handler lives as long as the view.
pub(super) unsafe fn apply(view: &mut View, own: &[RawProp]) {
    let mut d = Drags::default();
    for p in own {
        // SAFETY: the caller's: each property's function of its type.
        unsafe {
            match p.prop {
                extra::ON_DRAG => d.drag = fn_of(p),
                extra::DRAG_PREVIEW => d.preview = fn_of(p),
                extra::DRAG_PREVIEW_ANCHOR => d.anchor = Some(pair(p)),
                extra::DRAG_PREVIEW_OFFSET => d.offset = Some(pair(p)),
                extra::ON_DRAG_END => d.end = fn_of(p),
                extra::ON_DRAG_OUTSIDE => d.outside = fn_of(p),
                extra::DRAG_MOVES_WINDOW => d.moves_window = fn_of(p),
                extra::DROP_WHEN => d.accept = fn_of(p),
                extra::ON_DRAG_OVER => d.over = fn_of(p),
                extra::ON_DRAG_LEAVE => d.leave = fn_of(p),
                extra::ON_DROP => d.drop = fn_of(p),
                extra::ON_DRAG_SPRING => d.spring = fn_of(p),
                extra::ON_FILE_DROP => d.file_drop = fn_of(p),
                extra::ON_FILE_HOVER => d.file_hover = fn_of(p),
                extra::DRAG_EXPORT => d.export = fn_of(p),
                _ => {}
            }
        }
    }
    if let Some(Fn3(f, data, user)) = d.drag {
        // False starts no drag from this press: a row that drags only some
        // of what it shows.
        view.edit(|v| {
            v.on_drag_when(move || {
                let mut payload = 0;
                // SAFETY: the caller's.
                unsafe { f(data, user, &mut payload) }.then_some(Payload(payload))
            })
        });
    }
    if let Some(Fn3(f, data, user)) = d.preview {
        let build = move |payload: &Payload| {
            let mut out = RawTree::EMPTY;
            // SAFETY: the caller's: a whole tree written, or none.
            unsafe {
                f(data, user, payload.0, &mut out);
                build_row(&out)
            }
        };
        view.edit(|view| match (d.anchor, d.offset) {
            (None, None) => view.drag_preview(build),
            (anchor, offset) => view.drag_preview_anchored(
                anchor.unwrap_or_default(),
                offset.unwrap_or_default(),
                build,
            ),
        });
    }
    if let Some(end) = d.end {
        view.edit(|v| {
            v.on_drag_end(move |payload: &Payload, dropped| {
                let at = RawDrag {
                    dropped,
                    ..RawDrag::default()
                };
                // SAFETY: the caller's.
                unsafe { end.call(*payload, &at) };
            })
        });
    }
    if let Some(outside) = d.outside {
        view.edit(|v| {
            v.on_drag_outside(move |payload: &Payload, e| {
                let at = RawDrag {
                    x: e.x,
                    y: e.y,
                    grab_x: e.grab_x,
                    grab_y: e.grab_y,
                    ..RawDrag::default()
                };
                // SAFETY: the caller's.
                unsafe { outside.call(*payload, &at) };
            })
        });
    }
    if let Some(Fn3(f, data, user)) = d.export {
        view.edit(|v| {
            v.drag_export(move |payload: &Payload| {
                let mut out = DragExport::default();
                // SAFETY: the caller's.
                unsafe { f(data, user, payload.0, &mut out) };
                out.0
            })
        });
    }
    if let Some(moves) = d.moves_window {
        // SAFETY: the caller's.
        view.edit(|v| {
            v.drag_moves_window(move |payload: &Payload| unsafe {
                moves.call(*payload, &RawDrag::default())
            })
        });
    }
    let destination =
        d.drop.is_some() || d.over.is_some() || d.leave.is_some() || d.spring.is_some();
    if !destination && d.file_drop.is_none() && d.file_hover.is_none() {
        return;
    }
    let handle: Rc<OnceCell<NodeHandle>> = Rc::default();
    view.edit(|v| {
        v.on_mount({
            let handle = handle.clone();
            move |node| {
                let _ = handle.set(node);
            }
        })
    });
    // Where a point is, in the window's points and the node's own.
    let place = {
        let handle = handle.clone();
        move |x: f32, y: f32| {
            let mut at = RawDrag {
                x,
                y,
                local_x: x,
                local_y: y,
                ..RawDrag::default()
            };
            if let Some(h) = handle.get()
                && let Some(scene) = h.scene()
            {
                let scene = scene.borrow();
                (at.local_x, at.local_y) = scene.local_point(h.node(), x, y);
                let bounds = scene.bounds(h.node());
                (at.width, at.height) = (bounds.width, bounds.height);
            }
            at
        }
    };
    if destination {
        let place = place.clone();
        view.edit(|v| {
            v.on_event(move |cx| {
                if cx.phase == EventPhase::Capture {
                    return;
                }
                let InputEvent::Drag(e) = cx.event.clone() else {
                    return;
                };
                let Some(&payload) = e.payload.downcast_ref::<Payload>() else {
                    return;
                };
                let at = place(e.x, e.y);
                // SAFETY: the caller's, as each call below.
                let accepts = || d.accept.is_none_or(|f| unsafe { f.call(payload, &at) });
                match e.phase {
                    DragPhase::Over if accepts() => {
                        cx.accept_drag();
                        // The nearest accepting destination is the one that shows it.
                        cx.stop_propagation();
                        if let Some(f) = d.over {
                            // SAFETY: the caller's.
                            unsafe { f.call(payload, &at) };
                        }
                    }
                    DragPhase::Leave => {
                        if let Some(f) = d.leave {
                            // SAFETY: the caller's.
                            unsafe { f.call(payload, &at) };
                        }
                    }
                    DragPhase::Drop if !cx.default_prevented() && accepts() => {
                        if let Some(f) = d.drop {
                            // SAFETY: the caller's.
                            unsafe { f.call(payload, &at) };
                        }
                        cx.prevent_default();
                        cx.stop_propagation();
                    }
                    // Sprang open unless it returned false.
                    DragPhase::Spring if !cx.default_prevented() && accepts() => {
                        // SAFETY: the caller's.
                        if let Some(f) = d.spring
                            && unsafe { f.call(payload, &at) }
                        {
                            cx.prevent_default();
                            cx.stop_propagation();
                        }
                    }
                    _ => {}
                }
            })
        });
    }
    if d.file_drop.is_some() || d.file_hover.is_some() {
        let over = Cell::new(false);
        view.edit(|v| {
            v.on_event(move |cx| {
                if cx.phase == EventPhase::Capture {
                    return;
                }
                let now = match &cx.event {
                    InputEvent::FileHover { .. } => true,
                    InputEvent::FileHoverCancelled
                    | InputEvent::FilesDrop { .. }
                    | InputEvent::FilesDropRejected { .. } => false,
                    _ => return,
                };
                if over.replace(now) != now
                    && let Some(Fn3(f, data, user)) = d.file_hover
                {
                    let e = RawEvent {
                        kind: event::FILE_HOVER,
                        flags: if now { held::ON } else { 0 },
                        ..RawEvent::default()
                    };
                    // SAFETY: the caller's.
                    unsafe { f(data, user, &e) };
                }
                let InputEvent::FilesDrop { x, y, paths } = &cx.event else {
                    return;
                };
                let Some(Fn3(f, data, user)) = d.file_drop else {
                    return;
                };
                if cx.default_prevented() {
                    return;
                }
                let paths: Vec<String> = paths
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                let raw: Vec<RawStr> = paths
                    .iter()
                    .map(|p| RawStr {
                        at: p.as_ptr(),
                        len: p.len(),
                    })
                    .collect();
                let at = place(*x, *y);
                // SAFETY: the caller's.
                unsafe { f(data, user, raw.as_ptr(), raw.len(), &at) };
                cx.prevent_default();
                cx.stop_propagation();
            })
        });
    }
}
