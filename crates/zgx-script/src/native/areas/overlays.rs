//! What shows above the window's content: `ui.modal`, `ui.popover`,
//! `ui.menu`, `ui.menu_item`, `ui.submenu`, `ui.layer`, tooltips and
//! context menus, made as lower.rs makes a script's (each overlay built as
//! it first opens). An overlay's name for assistive technology is its
//! `extra::LABEL`; whether it is open, `extra::OPEN`, a boolean state both
//! ways.
//!
//! Kinds `4 * kind::AREA..`, properties `0xF000 + 4 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra, first_kind};
use crate::native::{
    Callback, RawNode, RawProp, RawTree, RowFn, Tree, animating, called, composed, held, slice,
    str_of, tag,
};
use std::ffi::c_void;
use zgx::{
    compose::{
        ModalPlacement, Placement, PlacementEdge, PlacementSide, View, component, div, hoist, menu,
        menu_item, modal, popover, submenu, switch_or_none,
    },
    reactive::Signal,
};

/// This area's number.
pub const AREA_NUMBER: u16 = 4;

/// This area's entry points, reached once it is enabled.
static ENTRY: super::Entry = super::Entry::new(made::<false>, made::<true>, apply_kinded);

/// Makes this area's kinds and properties work (zgx-c's `zgx_area_overlays`):
/// an app that never enables it doesn't link it.
#[doc(hidden)]
pub fn enable() {
    super::enable(AREA_NUMBER, &ENTRY);
}

/// [`apply`], as every area's entry takes it.
///
/// # Safety
/// As [`apply`]'s.
unsafe fn apply_kinded(view: View, own: &[RawProp], _kind: u16) -> View {
    // SAFETY: the caller's.
    unsafe { apply(view, own) }
}

pub(super) const AREA: Area = Area {
    name: "overlays",
    number: AREA_NUMBER,
    kinds: &[
        ("MODAL", kind::MODAL),
        ("POPOVER", kind::POPOVER),
        ("MENU", kind::MENU),
        ("SUBMENU", kind::SUBMENU),
        ("MENU_ITEM", kind::MENU_ITEM),
        ("LAYER", kind::LAYER),
        ("HOIST", kind::HOIST),
    ],
    extras: &[
        ("OPEN", extra::OPEN),
        ("AUTOFOCUS", extra::AUTOFOCUS),
        ("DISMISS_ON_BACKDROP", extra::DISMISS_ON_BACKDROP),
        ("PLACEMENT", extra::PLACEMENT),
        ("MODAL_PLACEMENT", extra::MODAL_PLACEMENT),
        ("ARROW", extra::ARROW),
        ("MATCH_ANCHOR_WIDTH", extra::MATCH_ANCHOR_WIDTH),
        ("AT_CARET", extra::AT_CARET),
        ("ON_CLOSE", extra::ON_CLOSE),
        ("KEEP_OPEN", extra::KEEP_OPEN),
        ("CHECKED", extra::CHECKED),
        ("RADIO", extra::RADIO),
        ("SHORTCUT", extra::SHORTCUT),
        ("TOOLTIP", extra::TOOLTIP),
        ("CONTEXT_MENU", extra::CONTEXT_MENU),
        ("CONTEXT_MENU_BELOW", extra::CONTEXT_MENU_BELOW),
        ("IN_LAYER", extra::IN_LAYER),
        ("TOOLTIP_PLACEMENT", extra::TOOLTIP_PLACEMENT),
        ("TOOLTIP_DELAY", extra::TOOLTIP_DELAY),
        ("TOOLTIP_INTERACTIVE", extra::TOOLTIP_INTERACTIVE),
        ("CONTEXT_MENU_OPEN", extra::CONTEXT_MENU_OPEN),
        ("OPEN_OVER", extra::OPEN_OVER),
        ("TRIGGER_ID", extra::TRIGGER_ID),
        ("BUILD", extra::BUILD),
        ("CONTEXT_MENU_SPAN", extra::CONTEXT_MENU_SPAN),
        ("HOIST_FILLS", extra::HOIST_FILLS),
        ("HOIST_SHOWN", extra::HOIST_SHOWN),
        ("LAZY", extra::LAZY),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// A dialog over the window while `OPEN`: its children.
    pub const MODAL: u16 = AT;
    /// Its first child the anchor, the rest shown beside it while `OPEN`.
    pub const POPOVER: u16 = AT + 1;
    /// Its first child the anchor, the rest (menu items, submenus,
    /// separators) a menu beside it while `OPEN`.
    pub const MENU: u16 = AT + 2;
    /// Its first child the row it opens from (a menu item), the rest its
    /// items, while `OPEN`.
    pub const SUBMENU: u16 = AT + 3;
    /// A menu's row: its label `extra::LABEL`, run by `on_click`.
    pub const MENU_ITEM: u16 = AT + 4;
    /// Over the window and non-modal (toasts): no focus, no backdrop; the
    /// pointer passes through but for what it holds.
    pub const LAYER: u16 = AT + 5;
    /// Its second child in the top layer, drawn and hit over its first (the
    /// holder, which stays in flow taking its room) and cut to what shows
    /// of it, wherever the holder is as it scrolls (`compose::hoist`).
    pub const HOIST: u16 = AT + 6;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// Whether it is open, both ways: a boolean state.
    pub const OPEN: u16 = AT;
    /// Focus moves into it as it opens (a boolean; true if not given).
    pub const AUTOFOCUS: u16 = AT + 1;
    /// A click outside closes it (a boolean).
    pub const DISMISS_ON_BACKDROP: u16 = AT + 2;
    /// Where an anchored one opens: `word` its side (bottom, top, left,
    /// right: 0 to 3) and alignment (start, center, end: 0 to 2) times 16,
    /// `a` its offset (an `f64`'s bits).
    pub const PLACEMENT: u16 = AT + 3;
    /// Where a modal sits: `word` across (start, center, end: 0 to 2) and
    /// down times 16, `a` its inset from the window's edges (a number), or
    /// its insets from each, top, right, bottom and left (`CORNERS`).
    pub const MODAL_PLACEMENT: u16 = AT + 4;
    /// A popover's arrow toward its anchor, this many points (a number).
    pub const ARROW: u16 = AT + 5;
    /// As wide as its anchor (a boolean).
    pub const MATCH_ANCHOR_WIDTH: u16 = AT + 6;
    /// At the text caret of the field it anchors to (a boolean).
    pub const AT_CARET: u16 = AT + 7;
    /// Called as it is dismissed: a [`crate::native::Callback`].
    pub const ON_CLOSE: u16 = AT + 8;
    /// A menu item that leaves its menu open as it runs (a boolean).
    pub const KEEP_OPEN: u16 = AT + 9;
    /// A menu item's check, shown while true: a boolean state. On any
    /// node, what assistive technology hears of a control of the app's
    /// own (a switch's, a radio's): a boolean or a boolean state.
    pub const CHECKED: u16 = AT + 10;
    /// A menu item that is one of a group's choices (a boolean).
    pub const RADIO: u16 = AT + 11;
    /// A menu item's keys, shown beside it (`"cmd+shift+z"`).
    pub const SHORTCUT: u16 = AT + 12;
    /// Shown as the pointer rests on it (any element): text (a string), or
    /// a tree a [`RowFn`](crate::native::RowFn) writes as it first shows.
    pub const TOOLTIP: u16 = AT + 13;
    /// The menu a secondary click on it opens (any element): a [`crate::native::RowFn`]
    /// writing a tree whose root's children are the menu's items.
    pub const CONTEXT_MENU: u16 = AT + 14;
    /// Its context menu opens below it, as a button's would (a boolean).
    pub const CONTEXT_MENU_BELOW: u16 = AT + 15;
    /// A modal raised as a layer (a boolean).
    pub const IN_LAYER: u16 = AT + 16;
    /// Where its tooltip sits: as `PLACEMENT`.
    pub const TOOLTIP_PLACEMENT: u16 = AT + 17;
    /// How long the pointer rests before its tooltip shows, in ms (a
    /// number).
    pub const TOOLTIP_DELAY: u16 = AT + 18;
    /// Its tooltip is a hover card the pointer can move into (a boolean).
    pub const TOOLTIP_INTERACTIVE: u16 = AT + 19;
    /// Kept saying whether its context menu shows, both ways: a boolean
    /// state. Internal, as Luau's `context_menu_open`.
    pub const CONTEXT_MENU_OPEN: u16 = AT + 20;
    /// A menu opens with the item of this id over its trigger: a string or
    /// a string state, read as it opens.
    pub const OPEN_OVER: u16 = AT + 21;
    /// A submenu's trigger's id (a string): what selectors and `open_over`
    /// find it by.
    pub const TRIGGER_ID: u16 = AT + 22;
    /// A modal's or popover's content, made each time it opens and kept
    /// while it closes: a [`RowFn`](crate::native::RowFn), given how many
    /// times it has opened.
    pub const BUILD: u16 = AT + 23;
    /// A context menu told where it was asked for and on which run of its
    /// paragraph: a [`SpanMenuFn`](super::SpanMenuFn).
    pub const CONTEXT_MENU_SPAN: u16 = AT + 24;
    /// Where a hoist's holder takes the content's size: `word` 1 across, 2
    /// down; elsewhere the holder's own.
    pub const HOIST_FILLS: u16 = AT + 25;
    /// Whether at least half of a hoist's content shows: a boolean state it
    /// writes.
    pub const HOIST_SHOWN: u16 = AT + 26;
    /// A modal's, popover's, menu's or layer's panel is made the first
    /// time it opens (a boolean; it is unless set false, `View::lazy`).
    pub const LAZY: u16 = AT + 27;
}

/// A context menu's items (`CONTEXT_MENU_SPAN`) for a press at `x`, `y`
/// (in the window; `local_x`, `local_y` in the view) with the keys `held`
/// ([`events::held`](super::events::held)'s bits) on run `span` of its
/// paragraph (-1 off its runs: `href` and `text` empty), written to `out`
/// as a row's tree (its root's children are the items).
pub type SpanMenuFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    at: *const [f32; 4],
    held: u32,
    span: i64,
    href: *const u8,
    href_len: usize,
    text: *const u8,
    text_len: usize,
    out: *mut RawTree,
);

/// What an overlay reads of its node.
#[derive(Default)]
struct Read {
    label: String,
    open: Option<Signal<bool>>,
    autofocus: Option<bool>,
    dismiss: Option<bool>,
    placement: Option<Placement>,
    modal_placement: Option<ModalPlacement>,
    arrow: Option<f32>,
    match_anchor: bool,
    at_caret: bool,
    on_close: Option<(Callback, usize, usize)>,
    keep_open: bool,
    checked: Option<Signal<bool>>,
    radio: bool,
    shortcut: Option<String>,
    in_layer: bool,
    /// The item of this id opens over the trigger (a menu's).
    open_over: Option<Box<dyn Fn() -> String>>,
    trigger_id: Option<String>,
    build: Option<crate::native::Called<RowFn>>,
    /// Its panel made as it mounts, not as it first opens.
    eager: bool,
}

/// `view` made as it first opens (`View::lazy`), unless its node said not.
fn lazy(view: View, r: &Read) -> View {
    if r.eager { view } else { view.lazy() }
}

/// A placement as `extra::PLACEMENT` gives it: `word` its side and
/// alignment, `a` its offset (`fallback` where it isn't a number).
fn placement(p: &RawProp, fallback: f32) -> Placement {
    let offset = f64::from_bits(p.a) as f32;
    Placement {
        side: match p.word & 15 {
            1 => PlacementSide::Top,
            2 => PlacementSide::Left,
            3 => PlacementSide::Right,
            _ => PlacementSide::Bottom,
        },
        align: edge(p.word >> 4),
        offset: if offset.is_finite() { offset } else { fallback },
    }
}

fn edge(n: u32) -> PlacementEdge {
    match n {
        0 => PlacementEdge::Start,
        2 => PlacementEdge::End,
        _ => PlacementEdge::Center,
    }
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn read(own: &[RawProp]) -> Read {
    let mut r = Read::default();
    for p in own {
        let on = p.tag == tag::BOOL && p.word != 0;
        match p.prop {
            // SAFETY: the caller's.
            crate::native::extra::LABEL if p.tag == tag::STR => {
                r.label = unsafe { str_of(p) }.to_string();
            }
            // SAFETY: the caller's.
            extra::OPEN if p.tag == tag::STATE_BOOL => r.open = Some(unsafe { held(p.a) }),
            extra::AUTOFOCUS => r.autofocus = Some(on),
            extra::DISMISS_ON_BACKDROP => r.dismiss = Some(on),
            extra::PLACEMENT => r.placement = Some(placement(p, Placement::default().offset)),
            // A string, or a string state followed as it opens.
            extra::OPEN_OVER if p.tag == tag::STR => {
                // SAFETY: the caller's.
                let id = unsafe { str_of(p) }.to_string();
                r.open_over = Some(Box::new(move || id.clone()));
            }
            // SAFETY: the caller's.
            extra::TRIGGER_ID if p.tag == tag::STR => {
                r.trigger_id = Some(unsafe { str_of(p) }.to_string())
            }
            extra::BUILD if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: RowFn = unsafe { std::mem::transmute::<usize, RowFn>(p.a as usize) };
                r.build = Some(called(f, p));
            }
            extra::OPEN_OVER if p.tag == tag::STATE_STR && p.a != 0 => {
                // SAFETY: the caller's.
                let id: Signal<String> = unsafe { held(p.a) };
                r.open_over = Some(Box::new(move || id.get()));
            }
            extra::MODAL_PLACEMENT => {
                // One inset for every edge, or each its own (top, right,
                // bottom, left: `CORNERS`' four).
                let side = |w: u64, high: bool| {
                    f32::from_bits(if high { (w >> 32) as u32 } else { w as u32 })
                };
                let insets = if p.tag == tag::CORNERS {
                    [
                        side(p.a, false),
                        side(p.a, true),
                        side(p.b, false),
                        side(p.b, true),
                    ]
                } else {
                    [f64::from_bits(p.a) as f32; 4]
                };
                r.modal_placement = Some(ModalPlacement {
                    x: edge(p.word & 15),
                    y: edge(p.word >> 4),
                    insets: insets.map(|inset| if inset.is_finite() { inset } else { 0. }),
                });
            }
            extra::ARROW if p.tag == tag::NUM => r.arrow = Some(f64::from_bits(p.a) as f32),
            extra::MATCH_ANCHOR_WIDTH => r.match_anchor = on,
            extra::AT_CARET => r.at_caret = on,
            extra::LAZY => r.eager = !on,
            extra::ON_CLOSE if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: Callback = unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
                r.on_close = Some((f, p.b as usize, p.c as usize));
            }
            extra::KEEP_OPEN => r.keep_open = on,
            // SAFETY: the caller's.
            extra::CHECKED if p.tag == tag::STATE_BOOL => r.checked = Some(unsafe { held(p.a) }),
            extra::RADIO => r.radio = on,
            // SAFETY: the caller's.
            extra::SHORTCUT if p.tag == tag::STR => {
                r.shortcut = Some(unsafe { str_of(p) }.to_string())
            }
            extra::IN_LAYER => r.in_layer = on,
            _ => {}
        }
    }
    r
}

/// `raw`'s children's views, in order.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn kids<const COMPOSED: bool>(tree: &Tree, at: usize, raw: &RawNode) -> Vec<View> {
    let range = raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize);
    tree.kids
        .get(range)
        .unwrap_or(&[])
        .iter()
        .filter(|&&kid| (kid as usize) < at)
        // SAFETY: the caller's.
        .map(|&kid| unsafe { crate::native::made::<COMPOSED>(tree, kid as usize) })
        .collect()
}

/// What every overlay takes: focus, dismissal, its close handler.
fn common(mut view: View, r: &Read) -> View {
    if r.autofocus == Some(false) {
        view = view.autofocus(false);
    }
    if let Some(dismiss) = r.dismiss {
        view = view.dismiss_on_backdrop(dismiss);
    }
    if let Some((f, data, user)) = r.on_close {
        // SAFETY: the caller's: the function and its words live as long as
        // the view.
        view = view.on_dismiss(move || unsafe { f(data as *mut _, user as *mut _) });
    }
    view
}

/// The view of a node of one of this area's kinds.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn made<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    if raw.kind == kind::HOIST {
        // SAFETY: the caller's.
        return Some(unsafe { hoisted::<COMPOSED>(tree, at, raw, own) });
    }
    // SAFETY: the caller's.
    let mut r = unsafe { read(own) };
    // An item holds no state of its own: the menu it is in closes it.
    if raw.kind == kind::MENU_ITEM {
        let mut item = menu_item(r.label.clone());
        if r.keep_open {
            item = item.keep_open();
        }
        if let Some(checked) = r.checked.clone() {
            item = item.menu_checked_when(move || checked.get());
        }
        if r.radio {
            item = item.menu_radio();
        }
        if let Some(keys) = r.shortcut.clone() {
            // As the platform shows them: "⇧⌘Z" on macOS.
            item = item.shortcut(crate::lower::shown_shortcut(keys));
        }
        return Some(Made {
            view: item,
            kids_made: false,
        });
    }
    // Every overlay opens and closes by its state: none, nothing made.
    let shown = r.open.clone()?;
    let open = || shown.clone();
    let (view, kids_made) = match raw.kind {
        kind::MODAL => {
            let mut view = common(lazy(modal(r.label.clone(), open()), &r), &r);
            if r.in_layer {
                view = view.layer();
            }
            if let Some(at) = r.modal_placement {
                view = view.modal_placement(at);
            }
            if let Some(f) = r.build {
                // SAFETY: the caller's: the function lives as long as the view.
                view = view.child(unsafe { built(shown.clone(), f) });
            }
            (view, false)
        }
        kind::POPOVER | kind::MENU => {
            // SAFETY: the caller's.
            let mut views = unsafe { kids::<COMPOSED>(tree, at, raw) }.into_iter();
            let anchor = views.next().unwrap_or_else(div);
            let view = match raw.kind {
                kind::MENU => menu(r.label.clone(), open(), anchor),
                _ => popover(r.label.clone(), open(), anchor),
            };
            let mut view = common(lazy(view, &r), &r);
            if let Some(size) = r.arrow {
                view = view.arrow(size);
            }
            if r.match_anchor {
                view = view.match_anchor_width();
            }
            if r.at_caret {
                view = view.at_caret();
            }
            if let Some(at) = r.placement {
                view = view.placement(at);
            }
            if let Some(id) = r.open_over.take() {
                view = view.open_over(id);
            }
            let mut view = views.fold(view, View::child);
            if let Some(f) = r.build {
                // SAFETY: the caller's: the function lives as long as the view.
                view = view.child(unsafe { built(shown.clone(), f) });
            }
            (view, true)
        }
        kind::SUBMENU => {
            // SAFETY: the caller's.
            let mut views = unsafe { kids::<COMPOSED>(tree, at, raw) }.into_iter();
            let mut view = common(submenu(r.label.clone(), open()), &r);
            if let Some(at) = r.placement {
                view = view.placement(at);
            }
            if let Some(id) = r.trigger_id.take() {
                view = view.trigger_id(id);
            }
            if let Some(trigger) = views.next() {
                view = view.trigger(trigger);
            }
            (views.fold(view, View::child), true)
        }
        kind::LAYER => (
            common(lazy(modal(r.label.clone(), open()).layer(), &r), &r),
            false,
        ),
        _ => return None,
    };
    Some(Made { view, kids_made })
}

/// `view` given this area's properties among its node's (`own`): a
/// tooltip and a context menu, on any element.
///
/// # Safety
/// As [`crate::native::build`]'s: the context menu's function lives as
/// long as the view.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp]) -> View {
    let mut tip = None;
    let (mut tip_at, mut tip_delay, mut tip_card) = (None, None, false);
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            extra::TOOLTIP if p.tag == tag::STR => {
                tip = Some(zgx::compose::Tooltip::from(
                    unsafe { str_of(p) }.to_string(),
                ));
            }
            extra::TOOLTIP if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: RowFn = unsafe { std::mem::transmute::<usize, RowFn>(p.a as usize) };
                // SAFETY: the caller's: it lives as long as the view.
                tip = Some(unsafe { tip_view(called(f, p)) }.into());
            }
            // Above it, 6 points off, unless it says.
            extra::TOOLTIP_PLACEMENT => tip_at = Some(placement(p, 6.)),
            extra::TOOLTIP_DELAY if p.tag == tag::NUM => {
                let ms = f64::from_bits(p.a);
                if ms.is_finite() && ms >= 0. {
                    tip_delay = Some(std::time::Duration::from_secs_f64(ms / 1000.));
                }
            }
            extra::TOOLTIP_INTERACTIVE => tip_card = p.tag == tag::BOOL && p.word != 0,
            extra::CONTEXT_MENU_OPEN if p.tag == tag::STATE_BOOL && p.a != 0 => {
                // SAFETY: the caller's.
                view = view.context_menu_open(unsafe { held(p.a) });
            }
            // Checked, to assistive technology (a menu item's own too): a
            // boolean or a boolean state, followed.
            extra::CHECKED if p.tag == tag::BOOL => {
                let on = p.word != 0;
                view = view.checked_when(move || on);
            }
            extra::CHECKED if p.tag == tag::STATE_BOOL && p.a != 0 => {
                // SAFETY: the caller's.
                let on = unsafe { held::<bool>(p.a) };
                view = view.checked_when(move || on.get());
            }
            extra::CONTEXT_MENU if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: RowFn = unsafe { std::mem::transmute::<usize, RowFn>(p.a as usize) };
                let (f, data, user) = called(f, p);
                view = view.context_menu(move |_| {
                    let mut out = RawTree::EMPTY;
                    // SAFETY: the caller's: a whole tree written, or none.
                    unsafe {
                        f(data, user, 0, &mut out);
                        items(&out)
                    }
                });
            }
            extra::CONTEXT_MENU_SPAN if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: SpanMenuFn =
                    unsafe { std::mem::transmute::<usize, SpanMenuFn>(p.a as usize) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view = view.context_menu_with_span(move |e, span| {
                    let at = [e.x, e.y, e.local_x, e.local_y];
                    let (index, href, text) = match span {
                        Some(s) => (s.index as i64, s.href.as_deref().unwrap_or(""), &*s.text),
                        None => (-1, "", ""),
                    };
                    let mut out = RawTree::EMPTY;
                    // SAFETY: the caller's: a whole tree written, or none.
                    unsafe {
                        f(
                            data,
                            user,
                            &at,
                            super::events::flags_of(e.modifiers),
                            index,
                            href.as_ptr(),
                            href.len(),
                            text.as_ptr(),
                            text.len(),
                            &mut out,
                        );
                        items(&out)
                    }
                });
            }
            extra::CONTEXT_MENU_BELOW => {
                view = view.context_menu_below(p.tag == tag::BOOL && p.word != 0)
            }
            _ => {}
        }
    }
    let Some(tip) = tip else {
        return view;
    };
    let mut tip = tip.interactive(tip_card);
    if let Some(at) = tip_at {
        tip = tip.placement(at);
    }
    if let Some(delay) = tip_delay {
        tip = tip.delay(delay);
    }
    view.tooltip(tip)
}

/// A context menu's items: the tree's root's children, each its own view.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn items(raw: &RawTree) -> Vec<View> {
    // SAFETY: the caller's.
    let tree = unsafe {
        Tree {
            nodes: slice(raw.nodes, raw.nodes_len),
            props: slice(raw.props, raw.props_len),
            kids: slice(raw.kids, raw.kids_len),
            composed: composed(),
            animating: animating(),
            ids: crate::native::ids(),
        }
    };
    let Some(root) = tree.nodes.len().checked_sub(1) else {
        return Vec::new();
    };
    let raw = &tree.nodes[root];
    // SAFETY: the caller's.
    match tree.hooked() {
        true => unsafe { kids::<true>(&tree, root, raw) },
        false => unsafe { kids::<false>(&tree, root, raw) },
    }
}

/// `view` with the runtime's toasts ([`toast`]) shown over it, as a
/// script's root holds them: the host (a portal on the window's layer,
/// leaving an absolute 0×0 node behind) goes before it, in a box laid out
/// as `view` alone (`View::contents`), so the app's layout is untouched.
/// Nothing is built until a toast shows.
#[cfg(feature = "components")]
pub(super) fn with_toasts(view: View) -> View {
    let host = zgx::compose::component(|cx| {
        let toaster = zgx_components::Toaster::of(&cx.runtime());
        div().contents().child_when(
            move || toaster.any().then_some(()),
            |_, _| zgx_components::toast_host(),
        )
    });
    div().contents().child(host).child(view)
}
#[cfg(not(feature = "components"))]
pub(super) fn with_toasts(view: View) -> View {
    view
}

/// A toast as the C interface gives it (`ui.toast`): its title, body and
/// action's label (each empty for none), kind (0 info, 1 success, 2
/// warning, 3 error), how long it stays in milliseconds (below 0: its
/// kind's default), and what its action runs.
#[doc(hidden)]
#[cfg(feature = "components")]
pub struct ToastSpec<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub kind: u32,
    pub duration_ms: f64,
    pub action_label: &'a str,
    pub action: Option<(Callback, *mut std::ffi::c_void, *mut std::ffi::c_void)>,
}

/// Shows a toast over the interface shown; its id dismisses it.
///
/// # Safety
/// `spec.action` may be called with its words while the toast shows.
#[doc(hidden)]
#[cfg(feature = "components")]
pub unsafe fn toast(runtime: &zgx::reactive::Runtime, spec: ToastSpec) -> u64 {
    use zgx_components::{Toast, ToastKind, Toaster};
    let mut toast = Toast::new(spec.title);
    if !spec.body.is_empty() {
        toast = toast.body(spec.body);
    }
    toast = toast.kind(match spec.kind {
        1 => ToastKind::Success,
        2 => ToastKind::Warning,
        3 => ToastKind::Error,
        _ => ToastKind::Info,
    });
    if spec.duration_ms >= 0. && spec.duration_ms.is_finite() {
        toast = toast.duration(std::time::Duration::from_secs_f64(spec.duration_ms / 1000.));
    }
    if let Some((f, data, user)) = spec.action
        && !spec.action_label.is_empty()
    {
        // SAFETY: the caller's.
        toast = toast.action(spec.action_label, move || unsafe { f(data, user) });
    }
    Toaster::of(runtime).show(toast)
}

/// Takes the toast `id` away, if it still shows.
#[doc(hidden)]
#[cfg(feature = "components")]
pub fn dismiss_toast(runtime: &zgx::reactive::Runtime, id: u64) {
    zgx_components::Toaster::of(runtime).dismiss(id);
}

/// A tooltip's own content (`TOOLTIP`'s function): made as the tip first
/// shows (its popover is lazy), never while the tree holding it builds.
///
/// # Safety
/// The caller's: the function lives as long as the view.
#[cold]
#[inline(never)]
unsafe fn tip_view((f, data, user): crate::native::Called<RowFn>) -> View {
    component(move |cx| {
        super::reactive::given(cx, || {
            let mut out = RawTree::EMPTY;
            // SAFETY: the caller's: a whole tree written, or none.
            unsafe {
                f(data, user, 0, &mut out);
                crate::native::build_row(&out)
            }
        })
    })
}

/// A modal's or popover's content (`BUILD`): made each time `open` turns
/// true, given how many times it has, and kept while it closes.
///
/// # Safety
/// The caller's: the function lives as long as the view.
#[cold]
#[inline(never)]
unsafe fn built(open: Signal<bool>, (f, data, user): crate::native::Called<RowFn>) -> View {
    component(move |cx| {
        let opened = cx.state(0u64);
        let count = opened.clone();
        cx.retain(cx.runtime().effect(move || {
            if open.get() {
                count.set(count.with_untracked(|n| *n) + 1);
            }
        }));
        switch_or_none(
            move || opened.get(),
            move |n, _| {
                (n > 0).then(|| {
                    let mut out = RawTree::EMPTY;
                    // SAFETY: the caller's: a whole tree written, or none.
                    unsafe {
                        f(data, user, n, &mut out);
                        crate::native::build_row(&out)
                    }
                })
            },
        )
        .contents()
    })
}

/// A hoist (`kind::HOIST`): its first child the holder, its second the
/// content hoisted over it.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn hoisted<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Made {
    let (mut label, mut fills, mut shown) = (String::new(), (false, false), None);
    for p in own {
        match p.prop {
            // SAFETY (each): the caller's.
            crate::native::extra::LABEL if p.tag == tag::STR => {
                label = unsafe { str_of(p) }.to_string()
            }
            extra::HOIST_FILLS => fills = (p.word & 1 != 0, p.word & 2 != 0),
            extra::HOIST_SHOWN if p.tag == tag::STATE_BOOL && p.a != 0 => {
                shown = Some(unsafe { held::<bool>(p.a) })
            }
            _ => {}
        }
    }
    // SAFETY: the caller's.
    let mut views = unsafe { kids::<COMPOSED>(tree, at, raw) }.into_iter();
    let (holder, content) = (
        views.next().unwrap_or_else(div),
        views.next().unwrap_or_else(div),
    );
    Made {
        view: component(move |cx| hoist(&cx.runtime(), holder, content, label, fills, shown)),
        kids_made: true,
    }
}
