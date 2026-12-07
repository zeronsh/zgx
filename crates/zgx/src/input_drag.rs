//! One window's typed drag session, and drags from other windows over it.
//!
//! A host with several windows carries a drag between them: while the
//! pointer is over another window, the source's session is away
//! (`set_drag_away`) and that window's destinations hear it as a visit
//! (`drag_over`, `drag_out`, `drag_drop`); the source then learns how it
//! ended (`end_drag_elsewhere`). A host handing it to the platform as it
//! leaves the app's windows (to other apps) reads what it carries from
//! `drag_state`.
use super::*;
use crate::actions::Action;
/// Which point a drag between nodes is at (see [`DragEvent`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DragPhase {
    /// It began; sent to the source.
    Start,
    /// The pointer moved; sent to the source.
    Move,
    /// The pointer is over a node with listeners, which takes the drag as
    /// its destination by calling `accept_drag`.
    Over,
    /// The pointer left the destination, or the drag ended over it; sent to
    /// the destination.
    Leave,
    /// The primary button came up over the destination, which takes the
    /// drop by calling `prevent_default`.
    Drop,
    /// It ended, dropped or not; sent to the source.
    End,
    /// The pointer has rested on the destination for the spring-loading
    /// delay (`set_spring_delay`), or Space was pressed there: sent to the
    /// destination, which springs open (a tab shows, a folder opens) and
    /// says so with `prevent_default`. Once per destination: moving within
    /// it does not start the delay again; leaving it does.
    Spring,
}
/// How long a drag rests on a destination before it springs open, where the
/// host does not say (`InputDispatcher::set_spring_delay`): macOS's default,
/// and Chrome's for its tabs.
pub const SPRING_DELAY: std::time::Duration = std::time::Duration::from_millis(500);
/// The destination a drag rests on, from when, and whether it sprang.
#[derive(Clone, Copy)]
pub(super) struct SpringArm {
    node: NodeId,
    since: Instant,
    fired: bool,
}
/// A drag between nodes, at one of its phases.
#[derive(Clone, Debug, PartialEq)]
pub struct DragEvent {
    /// Which phase.
    pub phase: DragPhase,
    /// What it carries.
    pub payload: Action,
    /// The node it started from.
    pub source: NodeId,
    /// The pointer, across the window.
    pub x: f32,
    /// The pointer, down the window.
    pub y: f32,
    /// The press's distance from the source's left edge. Subtracting it and
    /// `grab_y` from `x`/`y` keeps a preview under the original grab point.
    pub grab_x: f32,
    /// The press's distance from the source's top edge (see `grab_x`).
    pub grab_y: f32,
    /// Whether something took the drop: on `End`, and on the destination's
    /// final `Leave`. A destination here consumed `Drop`, or another app took
    /// it.
    pub accepted: bool,
    /// On End: released outside every window of the app (where its host
    /// can tell), as a tab torn off its window is.
    pub outside: bool,
    /// From another window of the app (`InputDispatcher::drag_over`):
    /// `source` and the grab point are not this window's.
    pub visiting: bool,
}
/// Text dragged out of an editor or selectable text, as AppKit's text views
/// and browsers drag a selection: an editor takes it where it is dropped (a
/// view accepts it with `View::on_drop::<DraggedText>`), and other apps take
/// it as plain text.
#[derive(Debug)]
pub struct DraggedText {
    text: String,
    /// The same as HTML, where another app offered it (a browser's
    /// selection, a document's): a rich destination drops it as it pastes
    /// HTML.
    html: Option<String>,
    /// The editor it was selected in (its scene's `identity`, as node ids
    /// are each window's own, and its node), and where: a drop there moves
    /// it.
    pub(crate) from: Option<(u64, NodeId, std::ops::Range<usize>)>,
    /// A destination took it to keep (moved, not copied): its source lets
    /// it go as the drag ends.
    pub(crate) taken: std::cell::Cell<bool>,
}
impl DraggedText {
    /// Dragged text that no editor gives up: copied wherever it is dropped.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            html: None,
            from: None,
            taken: std::cell::Cell::new(false),
        }
    }
    /// Text dragged in from another app with its HTML (`public.html`,
    /// `text/html`, `CF_HTML`'s fragment): copied wherever it is dropped.
    #[doc(hidden)]
    pub fn with_html(text: impl Into<String>, html: Option<String>) -> Self {
        Self {
            html,
            ..Self::new(text)
        }
    }
    pub(crate) fn from_editor(
        text: String,
        scene: u64,
        editor: NodeId,
        range: std::ops::Range<usize>,
    ) -> Self {
        Self {
            text,
            html: None,
            from: Some((scene, editor, range)),
            taken: std::cell::Cell::new(false),
        }
    }
    /// Where in editor `editor` of the scene `scene` (its `identity`) it was
    /// selected, if there.
    pub(crate) fn taken_from(&self, scene: u64, editor: NodeId) -> Option<&std::ops::Range<usize>> {
        self.from
            .as_ref()
            .filter(|(of, node, _)| *of == scene && *node == editor)
            .map(|(.., range)| range)
    }
    /// Where in `editor` it was selected, when it was dragged out of that
    /// very editor (that window's): none from another editor, another
    /// window's, selectable text or another app. For an app moving it
    /// itself in its `on_drop` on the editor (a move keeping structure the
    /// plain text drops); a drop it takes leaves the source to it, nothing
    /// deleted as the drag ends. (Pin line.)
    #[doc(hidden)]
    pub fn source_range(
        &self,
        editor: &crate::widgets::EditorHandle,
    ) -> Option<std::ops::Range<usize>> {
        // Its scene's identity: a node id is each window's own. Read here,
        // not kept by every editor handle.
        self.taken_from(editor.scene.borrow().identity(), editor.node)
            .cloned()
    }
    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// The same as HTML, where the app it came from offered it: what a
    /// rich destination drops, run through its paste of HTML. Known as it
    /// drops, as the text is.
    #[doc(hidden)]
    pub fn html(&self) -> Option<&str> {
        self.html.as_deref()
    }
}
/// What a drag carries to other apps, when a host hands it to the platform
/// as it leaves the window (`View::drag_export`).
#[derive(Clone, Debug, PartialEq)]
pub enum DragItem {
    /// Plain text.
    Text(String),
    /// A URL.
    Url(String),
    /// A file, by its path.
    File(std::path::PathBuf),
    /// An encoded image (PNG, JPEG, TIFF).
    Image(Rc<[u8]>),
}
/// A window's drag, as its host reads it (`InputDispatcher::drag_state`).
#[derive(Clone, Debug)]
pub struct DragState {
    /// What it carries.
    pub payload: Action,
    /// The node it started from.
    pub source: NodeId,
    /// The pointer, in the window's coordinates.
    pub x: f32,
    /// The pointer's y, in the window's coordinates.
    pub y: f32,
    /// The node shown as its preview, if one is set (`set_drag_preview`).
    pub preview: Option<NodeId>,
    /// Where the preview's top-left goes, where a host shows it in a window
    /// of its own (`set_drag_preview_origin`).
    pub preview_origin: Option<(f32, f32)>,
    /// What it carries to other apps, if its source set any as it started
    /// (`View::drag_export`).
    pub export: Option<Rc<[DragItem]>>,
    /// Over another window (`set_drag_away`).
    pub away: bool,
    /// It moves its window, the grab point under the pointer, rather than
    /// showing a preview (`View::drag_moves_window`): a window's only tab.
    pub moves_window: bool,
}
/// How a window's drag ended, for its host (a preview shown in a window of
/// its own slides back to its source when nothing took it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragEnded {
    /// The node it started from.
    pub source: NodeId,
    /// Its preview node, if it had one.
    pub preview: Option<NodeId>,
    /// Whether something took it: a destination here took the drop, or
    /// the host reported another app did (`end_drag_elsewhere`).
    pub accepted: bool,
    /// Released outside the app's windows and taken there by its source
    /// (`View::on_drag_outside`: a tab torn off into a window of its own).
    pub outside: bool,
}
/// A visit: another window's drag over this one.
#[derive(Clone)]
pub(super) struct Visit {
    payload: Action,
    x: f32,
    y: f32,
    destination: Option<NodeId>,
}
#[derive(Clone)]
pub(super) struct DragSession {
    pub(super) id: u64,
    pub(super) source: NodeId,
    payload: Action,
    x: f32,
    y: f32,
    grab: (f32, f32),
    destination: Option<NodeId>,
    preview: Option<NodeId>,
    preview_origin: Option<(f32, f32)>,
    export: Option<Rc<[DragItem]>>,
    away: bool,
    /// The pointer left the window (`PointerLeave`) and has not moved over
    /// it since.
    left: bool,
    moves_window: bool,
}
/// Where a drag over the window is, for a scroll view it holds near an edge
/// (`drag_scroll`): the window's own, another window's or app's, or files.
pub(crate) struct DragPoint {
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// The window's own drag's preview, not under the pointer.
    pub(crate) preview: Option<NodeId>,
    kind: PointKind,
}
enum PointKind {
    Own,
    Visit(Action),
    Files(std::path::PathBuf),
}
impl Visit {
    /// The node it names.
    pub(super) fn node(&self) -> Option<NodeId> {
        self.destination
    }
}
/// Stack of live `(session_id, source)` entries in one drag lifecycle phase.
/// Allocates zero heap memory when idle (`Empty`) or during ordinary non-nested
/// drags (`One`), spilling to a `Vec` only on reentrant same-dispatcher drags
/// and releasing that buffer as soon as nesting unwinds.
#[derive(Default)]
pub(super) enum DragSlots {
    #[default]
    Empty,
    One(u64, NodeId),
    Many(Vec<(u64, NodeId)>),
}
impl DragSlots {
    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }
    #[inline]
    pub(super) fn push(&mut self, id: u64, source: NodeId) {
        match std::mem::take(self) {
            Self::Empty => *self = Self::One(id, source),
            Self::One(a_id, a_source) => *self = Self::Many(vec![(a_id, a_source), (id, source)]),
            Self::Many(mut list) => {
                list.push((id, source));
                *self = Self::Many(list);
            }
        }
    }
    #[inline]
    pub(super) fn remove(&mut self, id: u64) {
        match self {
            Self::Empty => {}
            Self::One(cur, _) => {
                if *cur == id {
                    *self = Self::Empty;
                }
            }
            Self::Many(list) => {
                if let Some(pos) = list.iter().rposition(|(cur, _)| *cur == id) {
                    list.remove(pos);
                    match list.len() {
                        0 => *self = Self::Empty,
                        1 => {
                            let (a_id, a_source) = list[0];
                            *self = Self::One(a_id, a_source);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    #[inline]
    pub(super) fn contains(&self, id: u64) -> bool {
        match self {
            Self::Empty => false,
            Self::One(cur, _) => *cur == id,
            Self::Many(list) => list.iter().any(|(cur, _)| *cur == id),
        }
    }
    #[inline]
    pub(super) fn contains_source(&self, source: NodeId) -> bool {
        match self {
            Self::Empty => false,
            Self::One(_, cur) => *cur == source,
            Self::Many(list) => list.iter().any(|(_, cur)| *cur == source),
        }
    }
    /// Visit entries newest-first.
    #[inline]
    pub(super) fn for_each_rev(&self, mut f: impl FnMut(u64, NodeId)) {
        match self {
            Self::Empty => {}
            Self::One(id, source) => f(*id, *source),
            Self::Many(list) => {
                for &(id, source) in list.iter().rev() {
                    f(id, source);
                }
            }
        }
    }
    #[inline]
    pub(super) fn sources(&self) -> impl Iterator<Item = NodeId> + '_ {
        let slice: &[(u64, NodeId)] = match self {
            Self::Empty | Self::One(..) => &[],
            Self::Many(list) => list.as_slice(),
        };
        let one = match self {
            Self::One(_, source) => Some(*source),
            _ => None,
        };
        one.into_iter()
            .chain(slice.iter().map(|(_, source)| *source))
    }
}
impl DragSession {
    /// The nodes it names.
    pub(super) fn nodes(&self) -> impl Iterator<Item = NodeId> {
        [Some(self.source), self.destination, self.preview]
            .into_iter()
            .flatten()
    }
    fn event(&self, phase: DragPhase, accepted: bool) -> InputEvent {
        InputEvent::Drag(DragEvent {
            phase,
            payload: self.payload.clone(),
            source: self.source,
            x: self.x,
            y: self.y,
            grab_x: self.grab.0,
            grab_y: self.grab.1,
            accepted,
            outside: false,
            visiting: false,
        })
    }
}
impl Visit {
    fn event(&self, phase: DragPhase, root: NodeId) -> InputEvent {
        InputEvent::Drag(DragEvent {
            phase,
            payload: self.payload.clone(),
            source: root,
            x: self.x,
            y: self.y,
            grab_x: 0.,
            grab_y: 0.,
            accepted: false,
            outside: false,
            visiting: true,
        })
    }
}
impl InputDispatcher {
    /// Whether a drag is under way.
    pub fn is_dragging(&self) -> bool {
        self.state.borrow().drag.is_some()
    }
    /// Whether a drag under way moves its window (`View::drag_moves_window`).
    pub fn drag_moves_window(&self) -> bool {
        self.state
            .borrow()
            .drag
            .as_ref()
            .is_some_and(|drag| drag.moves_window)
    }
    /// Exclude a retained preview subtree from drag hit testing.
    pub fn set_drag_preview(&self, node: Option<NodeId>) {
        if let Some(drag) = &mut self.state.borrow_mut().drag {
            drag.preview = node;
        }
    }
    /// Where the preview's top-left goes, in window coordinates, for a host
    /// showing it in a window of its own (it is then not moved in the scene).
    pub fn set_drag_preview_origin(&self, origin: Option<(f32, f32)>) {
        if let Some(drag) = &mut self.state.borrow_mut().drag {
            drag.preview_origin = origin;
        }
    }
    /// Whether any drag session is active, starting, pending, or ending on
    /// this dispatcher.
    #[inline(always)]
    pub(crate) fn has_drag_session(&self) -> bool {
        let state = self.state.borrow();
        state.drag.is_some()
            || !state.drag_starting.is_empty()
            || !state.drag_pending.is_empty()
            || !state.drag_ending.is_empty()
    }
    /// Whether `session` is still live in any active, starting, pending, or
    /// ending drag slot on this dispatcher (including suspended outer sessions
    /// during nested same-dispatcher dispatch).
    #[inline]
    pub(crate) fn is_drag_session_active(&self, session: u64) -> bool {
        drag_session_active(&self.state.borrow(), session)
    }
    /// Visit every live drag session on this dispatcher in priority order
    /// (active, starting, pending, ending; newest first within each phase).
    pub(crate) fn for_each_drag_session(&self, mut f: impl FnMut(u64, NodeId)) {
        let state = self.state.borrow();
        if let Some(drag) = &state.drag {
            f(drag.id, drag.source);
        }
        state.drag_starting.for_each_rev(&mut f);
        state.drag_pending.for_each_rev(&mut f);
        state.drag_ending.for_each_rev(&mut f);
    }
    /// Drain drag-end notifications and detached source listeners deferred
    /// during a caught panic unwind. No-op while an unwind is still in flight
    /// (for example when a destructor reenters input dispatch or frame
    /// preparation before `catch_unwind` returns).
    #[inline(always)]
    pub(crate) fn flush_deferred_drag_end(&self) {
        if self.state.try_borrow().is_ok_and(|s| {
            !s.deferred_drag_end_notify.is_empty() || !s.deferred_drag_orphans.is_empty()
        }) {
            self.flush_deferred_drag_end_slow();
        }
    }
    #[cold]
    #[inline(never)]
    fn flush_deferred_drag_end_slow(&self) {
        drain_deferred_drag_end(&self.state);
    }
    /// Notify `signal` once when drag `session` finishes clearing across all
    /// lifecycle phases (so lists that kept a folded dragged row can unmount
    /// it without waiting for another scroll or data write). If `session` has
    /// already ended, notifies immediately without retaining the signal.
    pub(crate) fn notify_on_drag_session_end(
        &self,
        session: u64,
        signal: crate::reactive::Signal<u64>,
    ) {
        let still_active = {
            let mut s = self.state.borrow_mut();
            let active = drag_session_active(&s, session);
            if active {
                s.drag_end_notify.push((session, signal.clone()));
            }
            active
        };
        if !still_active {
            signal.update(|v| *v = v.wrapping_add(1));
        }
    }
    /// The drag under way, if any.
    pub fn drag_state(&self) -> Option<DragState> {
        self.state.borrow().drag.as_ref().map(|drag| DragState {
            payload: drag.payload.clone(),
            source: drag.source,
            x: drag.x,
            y: drag.y,
            preview: drag.preview,
            preview_origin: drag.preview_origin,
            export: drag.export.clone(),
            away: drag.away,
            moves_window: drag.moves_window,
        })
    }
    /// How the last drag ended, once.
    pub fn take_drag_ended(&self) -> Option<DragEnded> {
        self.state.borrow_mut().drag_ended.take()
    }
    /// The drag ended where the window does not see it: over another of the
    /// app's windows, handed to the platform (another app took it or none
    /// did), or, `outside`, released over none of the app's windows. The
    /// source hears it end, `accepted` or not, and nothing here is dropped
    /// on.
    pub fn end_drag_elsewhere(&self, scene: &Rc<RefCell<Scene>>, accepted: bool, outside: bool) {
        self.finish(scene, false, accepted, outside);
    }
    /// The pointer is over another window (or back over this one): no
    /// destination here hears the drag meanwhile; the source still hears it
    /// move.
    pub fn set_drag_away(&self, scene: &Rc<RefCell<Scene>>, away: bool) {
        let drag = match &self.state.borrow().drag {
            Some(drag) if drag.away != away => drag.clone(),
            _ => return,
        };
        if let Some(active) = &mut self.state.borrow_mut().drag {
            active.away = away;
            if away {
                active.destination = None;
            }
        }
        if away {
            // Back over a destination here, its delay starts again.
            self.arm_spring(None);
        }
        if away && let Some(id) = drag.destination.filter(|id| scene.borrow().contains(*id)) {
            self.route(scene, id, drag.event(DragPhase::Leave, false));
        }
    }
    /// Another window's drag carrying `payload` is at window point `(x, y)`
    /// here: destinations here hear it over them (`DragEvent::visiting`).
    /// Returns whether one accepts it.
    pub fn drag_over(&self, scene: &Rc<RefCell<Scene>>, payload: &Action, x: f32, y: f32) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        let previous = {
            let mut state = self.state.borrow_mut();
            let visit = state.visit.get_or_insert_with(|| Visit {
                payload: payload.clone(),
                x,
                y,
                destination: None,
            });
            // What it carries can be known only as it drops (another app's
            // text: X11 hands it over then): where it was over hears it.
            if visit.payload != *payload {
                visit.payload = payload.clone();
            }
            visit.x = x;
            visit.y = y;
            visit.clone()
        };
        let root = scene.borrow().root();
        // Back over its own window, the drag's preview is not under it.
        let preview = self
            .state
            .borrow()
            .drag
            .as_ref()
            .and_then(|drag| drag.preview);
        let hit = self.drag_hit(&scene.borrow(), x, y, preview);
        let destination = hit
            .and_then(|hit| {
                self.route(scene, hit, previous.event(DragPhase::Over, root))
                    .drag_accepted
            })
            .filter(|id| self.enabled(&scene.borrow(), *id));
        if previous.destination != destination
            && let Some(old) = previous
                .destination
                .filter(|id| scene.borrow().contains(*id))
        {
            self.route(scene, old, previous.event(DragPhase::Leave, root));
        }
        if let Some(visit) = &mut self.state.borrow_mut().visit {
            visit.destination = destination;
        }
        destination.is_some()
    }
    /// Another window's drag left this one.
    pub fn drag_out(&self, scene: &Rc<RefCell<Scene>>) {
        let Some(visit) = self.state.borrow_mut().visit.take() else {
            return;
        };
        let root = scene.borrow().root();
        if let Some(id) = visit.destination.filter(|id| scene.borrow().contains(*id)) {
            self.route(scene, id, visit.event(DragPhase::Leave, root));
        }
    }
    /// Another window's drag was released at window point `(x, y)` here:
    /// whether a destination here took it.
    pub fn drag_drop(&self, scene: &Rc<RefCell<Scene>>, payload: &Action, x: f32, y: f32) -> bool {
        self.drag_over(scene, payload, x, y);
        let Some(visit) = self.state.borrow_mut().visit.take() else {
            return false;
        };
        let root = scene.borrow().root();
        let (accepted, focus) = visit
            .destination
            .filter(|id| self.enabled(&scene.borrow(), *id))
            .map_or((false, None), |id| {
                let cx = self.route(scene, id, visit.event(DragPhase::Drop, root));
                (cx.prevented, cx.focus)
            });
        if let Some(id) = visit.destination.filter(|id| scene.borrow().contains(*id)) {
            self.route(scene, id, visit.event(DragPhase::Leave, root));
        }
        self.focus_dropped(scene, focus);
        if accepted {
            let hovered = self.hit_target(&scene.borrow(), x, y);
            self.set_hover(scene, hovered);
        }
        accepted
    }
    /// A destination taking a drop asked for focus (an editor, as AppKit's
    /// text views and a browser's fields): it has it once the drop is over.
    fn focus_dropped(&self, scene: &Rc<RefCell<Scene>>, focus: Option<NodeId>) {
        if let Some(focus) = focus.filter(|id| self.enabled(&scene.borrow(), *id)) {
            self.focus(scene, Some(focus));
        }
    }
    /// End the drag without a drop: the destination hears `Leave`, and the
    /// source `End`, not accepted.
    pub fn cancel_drag(&self, scene: &Rc<RefCell<Scene>>) {
        self.finish_drag(scene, false);
    }
    /// Cancel the drag if its source shows but can no longer take input
    /// (disabled, or outside the modal scope), and let go of a destination
    /// that can't, which hears `Leave`. A source hidden or removed keeps
    /// its drag, as a browser's and AppKit's do: what it carries may be
    /// dropped where the drag itself led (a pane held over a tab, whose
    /// tab then shows, its own hidden), and its listeners still hear the
    /// drag move and end.
    pub fn validate_drag(&self, scene: &Rc<RefCell<Scene>>) {
        let source = self.state.borrow().drag.as_ref().map(|drag| drag.source);
        if source.is_some_and(|source| {
            let scene = scene.borrow();
            scene.layout_visible(source) && !self.enabled(&scene, source)
        }) {
            self.cancel_drag(scene);
            return;
        }
        let drag = self.state.borrow().drag.clone();
        if let Some(drag) = drag
            && let Some(destination) = drag.destination
            && !self.enabled(&scene.borrow(), destination)
        {
            if let Some(active) = &mut self.state.borrow_mut().drag {
                active.destination = None;
            }
            self.arm_spring(None);
            if scene.borrow().contains(destination) {
                self.route(scene, destination, drag.event(DragPhase::Leave, false));
            }
        }
    }
    pub(super) fn begin_drag(
        &self,
        scene: &Rc<RefCell<Scene>>,
        request: super::DragRequest,
        (x, y): (f32, f32),
        pending: Option<super::PendingDragGuard>,
    ) {
        let (source, payload, pressed_at, session) = request;
        let pressed_at = pressed_at.unwrap_or((x, y));
        if self.is_dragging() || !self.enabled(&scene.borrow(), source) {
            return;
        }
        self.cancel_pending_keys();
        self.set_hover(scene, None);
        if self.is_dragging() || !self.enabled(&scene.borrow(), source) {
            return;
        }
        // From where it shows: a preview goes in the window's points.
        let origin = scene.borrow().transformed_bounds(source);
        let drag = DragSession {
            id: session,
            source,
            payload,
            x,
            y,
            grab: (pressed_at.0 - origin.x, pressed_at.1 - origin.y),
            destination: None,
            preview: None,
            preview_origin: None,
            export: None,
            away: false,
            left: false,
            moves_window: false,
        };
        let (pressed, orphans) = {
            let mut state = self.state.borrow_mut();
            state.drag = Some(drag.clone());
            state.spring = None;
            let pressed = state.pressed.take();
            state.key_pressed = None;
            state.clicks.0 = None;
            let orphans = take_dead_drag_orphans(&mut state);
            (pressed, orphans)
        };
        // Hand off from `drag_pending` to the now-active `state.drag` before
        // `PointerCancel`, `DragPhase::Start`, or `update_drag` can cancel it.
        drop(pending);
        // A last drag's orphaned listeners, out of the borrow (see `finish`).
        drop(orphans);
        if let Some(pressed) = pressed.filter(|id| *id != source && scene.borrow().contains(*id)) {
            self.route(scene, pressed, InputEvent::PointerCancel);
        }
        self.route(scene, source, InputEvent::PointerCancel);
        let started = self.route(scene, source, drag.event(DragPhase::Start, false));
        if let Some(active) = &mut self.state.borrow_mut().drag {
            active.export = started.drag_export;
            active.moves_window = started.drag_moves_window;
        }
        self.update_drag(scene, x, y);
    }
    fn drag_hit(&self, scene: &Scene, x: f32, y: f32, preview: Option<NodeId>) -> Option<NodeId> {
        'hits: for hit in scene.hit_test_all(x, y) {
            if preview.is_some_and(|preview| {
                hit == preview || scene.ancestors(hit).any(|id| id == preview)
            }) || self.boxless(scene, hit)
            {
                continue;
            }
            let mut node = Some(hit);
            while let Some(id) = node {
                // `pointer_events = "none"`: drops land on what is under it.
                if self
                    .options(id)
                    .is_some_and(|options| self.passes(scene, id, &options))
                {
                    continue 'hits;
                }
                if !self.enabled(scene, id) {
                    break;
                }
                if self.has_listeners(id) {
                    return Some(id);
                }
                node = scene.parent(id);
            }
        }
        None
    }
    fn update_drag(&self, scene: &Rc<RefCell<Scene>>, x: f32, y: f32) {
        self.validate_drag(scene);
        let Some(mut drag) = self.state.borrow().drag.clone() else {
            return;
        };
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        drag.x = x;
        drag.y = y;
        if let Some(active) = &mut self.state.borrow_mut().drag {
            active.x = x;
            active.y = y;
            active.left = false;
        }
        self.to_source(
            scene,
            drag.id,
            drag.source,
            drag.event(DragPhase::Move, false),
        );
        // Over another window, its destinations hear it (`drag_over`).
        if drag.away {
            return;
        }
        self.drag_over_here(scene, drag);
    }
    /// What is under the window's drag hears it over it, and what it left
    /// hears it leave.
    fn drag_over_here(&self, scene: &Rc<RefCell<Scene>>, drag: DragSession) {
        let (x, y) = (drag.x, drag.y);
        if !self
            .state
            .borrow()
            .drag
            .as_ref()
            .is_some_and(|active| active.source == drag.source && active.payload == drag.payload)
        {
            return;
        }
        let hit = self.drag_hit(&scene.borrow(), x, y, drag.preview);
        let destination = hit
            .and_then(|hit| {
                self.route(scene, hit, drag.event(DragPhase::Over, false))
                    .drag_accepted
            })
            .filter(|id| self.enabled(&scene.borrow(), *id));
        if drag.destination != destination
            && let Some(old) = drag.destination.filter(|id| scene.borrow().contains(*id))
        {
            self.route(scene, old, drag.event(DragPhase::Leave, false));
        }
        if let Some(active) = &mut self.state.borrow_mut().drag {
            active.destination = destination;
        }
        self.arm_spring(destination);
    }
    /// The spring-loading delay starts as a drag comes to rest on a new
    /// destination (or stops, on none); within the same one it runs on.
    fn arm_spring(&self, destination: Option<NodeId>) {
        let mut state = self.state.borrow_mut();
        if state.spring.map(|arm| arm.node) != destination {
            // On the interface's clock (`clock`): what the delay is
            // compared with (`advance_interactions`) is its time.
            state.spring = destination.map(|node| SpringArm {
                node,
                since: crate::clock::now(),
                fired: false,
            });
        }
    }
    /// How long a drag rests on a destination before it springs open
    /// (`DragPhase::Spring`): the platform's setting, which the host reads
    /// (macOS's spring-loading delay), or `None` where it is turned off.
    /// [`SPRING_DELAY`] until set.
    pub fn set_spring_delay(&self, delay: Option<std::time::Duration>) {
        self.state.borrow_mut().spring_delay = Some(delay);
    }
    fn spring_delay(&self) -> Option<std::time::Duration> {
        self.state
            .borrow()
            .spring_delay
            .unwrap_or(Some(SPRING_DELAY))
    }
    /// When the destination a drag rests on springs open, if one is waiting.
    pub fn next_spring_deadline(&self) -> Option<Instant> {
        let delay = self.spring_delay()?;
        let state = self.state.borrow();
        let destination = state.drag.as_ref()?.destination;
        // Only for the destination it rests on now: nothing stale stays due.
        state
            .spring
            .filter(|arm| !arm.fired && Some(arm.node) == destination)
            .map(|arm| arm.since + delay)
    }
    /// Spring open the destination the drag has rested on long enough by
    /// `now`; whether one heard it.
    pub fn advance_spring(&self, scene: &Rc<RefCell<Scene>>, now: Instant) -> bool {
        match self.next_spring_deadline() {
            Some(at) if at <= now => self.spring_now(scene).is_some(),
            _ => false,
        }
    }
    /// Spring open the destination under the drag now: `None` if there is
    /// none waiting, else whether it took it (`prevent_default`).
    fn spring_now(&self, scene: &Rc<RefCell<Scene>>) -> Option<bool> {
        self.spring_delay()?;
        let drag = self.state.borrow().drag.clone()?;
        let node = {
            let mut state = self.state.borrow_mut();
            let arm = state.spring.as_mut()?;
            if arm.fired || Some(arm.node) != drag.destination {
                return None;
            }
            arm.fired = true;
            arm.node
        };
        if !self.enabled(&scene.borrow(), node) {
            return None;
        }
        Some(
            self.route(scene, node, drag.event(DragPhase::Spring, false))
                .prevented,
        )
    }
    fn finish_drag(&self, scene: &Rc<RefCell<Scene>>, drop: bool) {
        self.finish(scene, drop, false, false);
    }
    /// End the drag: dropped here (`drop`), or ended elsewhere, taken there
    /// (`elsewhere`) or released `outside` the app's windows.
    fn finish(&self, scene: &Rc<RefCell<Scene>>, drop: bool, elsewhere: bool, outside: bool) {
        let drag = {
            let mut state = self.state.borrow_mut();
            let Some(drag) = state.drag.take() else {
                return;
            };
            state.spring = None;
            state.pressed = None;
            state.captured = None;
            state.capture_button = None;
            state.drag_ending.push(drag.id, drag.source);
            drag
        };
        struct ClearEnding<'a> {
            state: &'a Rc<RefCell<State>>,
            id: u64,
        }
        impl Drop for ClearEnding<'_> {
            fn drop(&mut self) {
                if let Ok(mut state) = self.state.try_borrow_mut() {
                    state.drag_ending.remove(self.id);
                    if crate::reactive::unwinding() {
                        defer_drag_end_notify(&mut state, self.id);
                        defer_drag_orphans(&mut state, self.id);
                    }
                }
            }
        }
        let _clear_ending = ClearEnding {
            state: &self.state,
            id: drag.id,
        };
        let (dropped, focus) = drag
            .destination
            .filter(|id| drop && !elsewhere && self.enabled(&scene.borrow(), *id))
            .map_or((false, None), |id| {
                let cx = self.route(scene, id, drag.event(DragPhase::Drop, false));
                (cx.prevented, cx.focus)
            });
        let accepted = elsewhere || dropped;
        if let Some(id) = drag.destination.filter(|id| scene.borrow().contains(*id)) {
            self.route(scene, id, drag.event(DragPhase::Leave, accepted));
        }
        self.focus_dropped(scene, focus);
        let mut end = drag.event(DragPhase::End, accepted);
        if let InputEvent::Drag(event) = &mut end {
            event.outside = outside;
        }
        let torn = self.to_source(scene, drag.id, drag.source, end).prevented;
        // The source's orphaned listeners go out of the borrow: what they
        // hold (a preview's view, say) may reach input as it drops.
        let orphans = {
            let mut state = self.state.borrow_mut();
            state.drag_ending.remove(drag.id);
            take_drag_orphans_for_session(&mut state, drag.id)
        };
        std::mem::drop(orphans);
        self.state.borrow_mut().drag_ended = Some(DragEnded {
            source: drag.source,
            preview: drag.preview,
            accepted,
            outside: outside && torn,
        });
        if drop && !self.is_dragging() {
            let hovered = self.hit_target(&scene.borrow(), drag.x, drag.y);
            self.set_hover(scene, hovered);
        }
        flush_drag_end_notify(&self.state, drag.id);
    }
    /// `event` to the drag's source; or, the source gone during the drag,
    /// to its own listeners for `session`, which still learn how it goes (and
    /// whether it was taken), at the target phase.
    fn to_source(
        &self,
        scene: &Rc<RefCell<Scene>>,
        session: u64,
        source: NodeId,
        event: InputEvent,
    ) -> EventContext {
        if scene.borrow().contains(source) {
            return self.route(scene, source, event);
        }
        let orphans: Vec<super::Callback> = self
            .state
            .borrow()
            .drag_orphans
            .iter()
            .filter(|(id, _)| *id == session)
            .map(|(_, callback)| callback.clone())
            .collect();
        let mut cx = EventContext {
            state: Some(self.state.clone()),
            ..EventContext::new(event, source)
        };
        for callback in orphans {
            if let Ok(mut callback) = callback.try_borrow_mut() {
                callback(&mut cx);
            }
        }
        cx
    }
    pub(super) fn dispatch_drag(&self, scene: &Rc<RefCell<Scene>>, event: &InputEvent) -> bool {
        self.validate_drag(scene);
        if !self.is_dragging() {
            return false;
        }
        match event {
            InputEvent::PointerMove { x, y } => {
                self.update_drag(scene, *x, *y);
                true
            }
            InputEvent::PointerUp {
                x,
                y,
                button: PointerButton::Primary,
            } => {
                self.update_drag(scene, *x, *y);
                self.finish_drag(scene, true);
                true
            }
            InputEvent::PointerCancel
            | InputEvent::Blur
            | InputEvent::KeyDown {
                key: Key::Escape, ..
            } => {
                self.cancel_drag(scene);
                true
            }
            // Space springs the destination open at once, as in Finder
            // (taken only if it did: otherwise the key goes on as usual).
            InputEvent::KeyDown {
                key: Key::Space, ..
            } if self.spring_now(scene) == Some(true) => true,
            InputEvent::PointerLeave => {
                let drag = self.state.borrow().drag.clone().unwrap();
                if let Some(id) = drag.destination.filter(|id| scene.borrow().contains(*id)) {
                    self.route(scene, id, drag.event(DragPhase::Leave, false));
                }
                if let Some(drag) = &mut self.state.borrow_mut().drag {
                    drag.destination = None;
                    drag.left = true;
                }
                self.arm_spring(None);
                true
            }
            _ => false,
        }
    }
    /// Where a drag over the window is: the window's own (unless it is over
    /// another window or left this one), another window's or app's
    /// (`drag_over`), or files from outside (`InputEvent::FileHover`). None
    /// once it left, dropped or ended.
    pub(crate) fn drag_point(&self) -> Option<DragPoint> {
        let state = self.state.borrow();
        if let Some(drag) = &state.drag {
            return (!drag.away && !drag.left).then(|| DragPoint {
                x: drag.x,
                y: drag.y,
                preview: drag.preview,
                kind: PointKind::Own,
            });
        }
        if let Some(visit) = &state.visit {
            return Some(DragPoint {
                x: visit.x,
                y: visit.y,
                preview: None,
                kind: PointKind::Visit(visit.payload.clone()),
            });
        }
        let (x, y, path) = state.file_point.as_ref()?;
        Some(DragPoint {
            x: *x,
            y: *y,
            preview: None,
            kind: PointKind::Files(path.clone()),
        })
    }
    /// The drag at `point` is over what scrolled under it: what is there
    /// now hears it over it (and what it left, leave), as if it had moved.
    pub(crate) fn drag_over_again(&self, scene: &Rc<RefCell<Scene>>, point: DragPoint) {
        match point.kind {
            PointKind::Own => {
                self.validate_drag(scene);
                let drag = self.state.borrow().drag.clone();
                if let Some(drag) = drag.filter(|drag| !drag.away && !drag.left) {
                    self.drag_over_here(scene, drag);
                }
            }
            PointKind::Visit(payload) => {
                self.drag_over(scene, &payload, point.x, point.y);
            }
            PointKind::Files(path) => {
                self.dispatch(
                    scene,
                    InputEvent::FileHover {
                        x: point.x,
                        y: point.y,
                        path,
                    },
                );
            }
        }
    }
}

thread_local! {
    /// Monotonic id for drag sessions so per-list drag memory resets cleanly
    /// if a new drag starts on the same node without an intervening list pass.
    static NEXT_DRAG_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

pub(super) fn next_drag_id() -> u64 {
    NEXT_DRAG_ID.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1).max(1));
        id
    })
}

/// Run `payload` while recording `source` as a starting drag on `state` (if
/// present). Per-dispatcher storage preserves outer starting sessions across
/// nested dispatch to other windows, and session-specific cleanup handles
/// reentrancy and unwinds cleanly.
pub(super) fn starting_drag<R>(
    state: Option<&Rc<RefCell<State>>>,
    source: NodeId,
    payload: impl FnOnce() -> R,
) -> (u64, R) {
    struct Reset<'a> {
        state: &'a Rc<RefCell<State>>,
        id: u64,
    }
    impl Drop for Reset<'_> {
        fn drop(&mut self) {
            if let Ok(mut s) = self.state.try_borrow_mut() {
                s.drag_starting.remove(self.id);
                if crate::reactive::unwinding() {
                    defer_drag_end_notify(&mut s, self.id);
                }
            }
        }
    }
    let id = next_drag_id();
    let _reset = state.map(|state| {
        state.borrow_mut().drag_starting.push(id, source);
        Reset { state, id }
    });
    (id, payload())
}

/// Preserve a detached listener for every active or ending drag session whose
/// source is `node`, tagged by session id so nested drags stay isolated.
#[inline(always)]
pub(super) fn save_drag_orphan(s: &mut State, node: NodeId, callback: &super::Callback) {
    if s.drag.is_none() && s.drag_ending.is_empty() {
        return;
    }
    save_drag_orphan_cold(s, node, callback);
}
#[cold]
#[inline(never)]
fn save_drag_orphan_cold(s: &mut State, node: NodeId, callback: &super::Callback) {
    if let Some(drag) = &s.drag
        && drag.source == node
    {
        s.drag_orphans.push((drag.id, callback.clone()));
    }
    let active_id = s.drag.as_ref().map(|drag| drag.id);
    let mut ending_ids: [u64; 4] = [0; 4];
    let mut extra_ids: Vec<u64> = Vec::new();
    let mut count = 0usize;
    s.drag_ending.for_each_rev(|id, source| {
        if source == node && Some(id) != active_id {
            if count < ending_ids.len() {
                ending_ids[count] = id;
                count += 1;
            } else {
                extra_ids.push(id);
            }
        }
    });
    for &id in &ending_ids[..count] {
        s.drag_orphans.push((id, callback.clone()));
    }
    for id in extra_ids {
        s.drag_orphans.push((id, callback.clone()));
    }
}

/// Preserve all detached listeners of `node` for every active or ending drag
/// session whose source is `node`, tagged by session id.
#[inline(always)]
pub(super) fn save_drag_orphans(s: &mut State, node: NodeId, entries: &[super::Entry]) {
    if s.drag.is_none() && s.drag_ending.is_empty() {
        return;
    }
    save_drag_orphans_cold(s, node, entries);
}
#[cold]
#[inline(never)]
fn save_drag_orphans_cold(s: &mut State, node: NodeId, entries: &[super::Entry]) {
    if s.drag.as_ref().is_none_or(|drag| drag.source != node)
        && !s.drag_ending.contains_source(node)
    {
        return;
    }
    for entry in entries {
        save_drag_orphan_cold(s, node, &entry.callback);
    }
}

/// Take orphaned listeners belonging to `session`, preserving listeners for
/// any other live drag session and freeing buffer capacity once empty.
fn take_drag_orphans_for_session(s: &mut State, session: u64) -> Vec<super::Callback> {
    if s.drag_orphans.is_empty() {
        return Vec::new();
    }
    let mut taken = Vec::new();
    let mut remaining = Vec::new();
    for (id, callback) in std::mem::take(&mut s.drag_orphans) {
        if id == session {
            taken.push(callback);
        } else {
            remaining.push((id, callback));
        }
    }
    s.drag_orphans = remaining;
    taken
}

/// Take orphaned listeners whose drag session is no longer active or ending,
/// preserving detached listeners belonging to any live outer ending drag.
fn take_dead_drag_orphans(s: &mut State) -> Vec<super::Callback> {
    if s.drag_orphans.is_empty() {
        return Vec::new();
    }
    let mut dead = Vec::new();
    let mut remaining = Vec::new();
    for (id, callback) in std::mem::take(&mut s.drag_orphans) {
        let live = s.drag.as_ref().is_some_and(|d| d.id == id) || s.drag_ending.contains(id);
        if live {
            remaining.push((id, callback));
        } else {
            dead.push(callback);
        }
    }
    s.drag_orphans = remaining;
    dead
}

fn drag_session_active(s: &State, session: u64) -> bool {
    s.drag.as_ref().is_some_and(|d| d.id == session)
        || s.drag_starting.contains(session)
        || s.drag_pending.contains(session)
        || s.drag_ending.contains(session)
}

/// Move any pending end notifications for `session` into the deferred queue
/// once `session` is no longer present in any lifecycle slot, without running
/// reactive effects. Returns `true` if any signal was moved.
pub(super) fn defer_drag_end_notify(s: &mut State, session: u64) -> bool {
    if s.drag_end_notify.is_empty() || drag_session_active(s, session) {
        return false;
    }
    let mut moved = false;
    let mut remaining = Vec::new();
    for (id, signal) in std::mem::take(&mut s.drag_end_notify) {
        if id == session {
            s.deferred_drag_end_notify.push(signal);
            moved = true;
        } else {
            remaining.push((id, signal));
        }
    }
    s.drag_end_notify = remaining;
    moved
}

/// Move detached listeners belonging to `session` into the deferred-drop queue
/// during an unwind once `session` is no longer live so their captures are
/// released on the next safe UI turn without dropping callbacks while
/// panicking.
fn defer_drag_orphans(s: &mut State, session: u64) {
    if s.drag_orphans.is_empty() || drag_session_active(s, session) {
        return;
    }
    let mut remaining = Vec::new();
    for (id, callback) in std::mem::take(&mut s.drag_orphans) {
        if id == session {
            s.deferred_drag_orphans.push(callback);
        } else {
            remaining.push((id, callback));
        }
    }
    s.drag_orphans = remaining;
}

/// Drain deferred drag-end notifications and detached listeners outside the
/// state borrow, popping one item at a time so an unwinding effect or
/// destructor leaves any remaining entries queued for a later turn and resets
/// queue capacity to zero once empty.
fn drain_deferred_drag_end(state: &Rc<RefCell<State>>) {
    if crate::reactive::unwinding() {
        return;
    }
    loop {
        let next = {
            let Ok(mut s) = state.try_borrow_mut() else {
                return;
            };
            let next = s.deferred_drag_end_notify.pop();
            if s.deferred_drag_end_notify.is_empty() {
                s.deferred_drag_end_notify = Vec::new();
            }
            next
        };
        let Some(signal) = next else {
            break;
        };
        signal.update(|v| *v = v.wrapping_add(1));
    }
    loop {
        let next = {
            let Ok(mut s) = state.try_borrow_mut() else {
                return;
            };
            let next = s.deferred_drag_orphans.pop();
            if s.deferred_drag_orphans.is_empty() {
                s.deferred_drag_orphans = Vec::new();
            }
            next
        };
        let Some(orphan) = next else {
            return;
        };
        drop(orphan);
    }
}

/// Flush any list notifications registered for `session` once `session` is no
/// longer present in any active, starting, pending, or ending drag slot on
/// `state`.
pub(super) fn flush_drag_end_notify(state: &Rc<RefCell<State>>, session: u64) {
    let moved = {
        let Ok(mut s) = state.try_borrow_mut() else {
            return;
        };
        defer_drag_end_notify(&mut s, session)
    };
    if moved {
        drain_deferred_drag_end(state);
    }
}
