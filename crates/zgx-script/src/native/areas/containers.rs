//! Containers past column, row and div (`ui.overlay`, `ui.grid`,
//! `ui.scroll`, `ui.scroll_x`, `ui.split`), and what shows its children as
//! state changes (`ui.show`, `ui.switch`, `ui.each`), made as lower.rs makes
//! a script's.
//!
//! Kinds `1 * kind::AREA..`, properties `0xF000 + 1 * 0x100..`: this
//! area's own, so it grows without touching another's.
use super::{Area, Made, first_extra, first_kind};
use crate::native::{
    Called, KeyedRowFn, KeysFn, RawNode, RawProp, RawTree, RowFn, StyleFn, Tree, build_row, called,
    held, str_of, tag,
};
use crate::{
    lower::apply as style,
    node::{Lit, Prop},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ffi::c_void,
    rc::Rc,
};
use zgx::{
    compose::ScrollbarStyle,
    compose::{
        Context, FocusHold, Keys, RowsWatch, SplitOptions, VariableHeights, View, confined, keyed,
        keyed_grown, measured_rows, measured_rows_watched, overlay, prelude::*, scroll, scroll_x,
        scrollbar, split, switch, switch_keeping_focus_held, switch_or_none, theme_scope,
        theme_scope_with, variable_virtual_list,
    },
    container_query::Query,
    reactive::Signal,
    scene::Insets,
    theme::ThemeOverride,
};

/// This area's number.
pub const AREA_NUMBER: u16 = 1;

/// This area's entry points, reached once it is enabled.
static ENTRY: super::Entry = super::Entry::new(made::<false>, made::<true>, apply_kinded);

/// Makes this area's kinds and properties work (zgx-c's `zgx_area_containers`):
/// an app that never enables it doesn't link it.
#[doc(hidden)]
pub fn enable() {
    super::enable(AREA_NUMBER, &ENTRY);
}

/// [`apply`], as every area's entry takes it.
///
/// # Safety
/// As [`apply`]'s.
unsafe fn apply_kinded(view: View, own: &[RawProp], kind: u16) -> View {
    // SAFETY: the caller's.
    unsafe { apply(view, own, kind) }
}

pub(super) const AREA: Area = Area {
    name: "containers",
    number: AREA_NUMBER,
    kinds: &[
        ("OVERLAY", kind::OVERLAY),
        ("GRID", kind::GRID),
        ("SCROLL", kind::SCROLL),
        ("SCROLL_X", kind::SCROLL_X),
        ("SPLIT", kind::SPLIT),
        ("SHOW", kind::SHOW),
        ("SWITCH", kind::SWITCH),
        ("EACH", kind::EACH),
        ("CONFINED", kind::CONFINED),
        ("SCROLLBAR", kind::SCROLLBAR),
        ("SIZED_LIST", kind::SIZED_LIST),
        ("PORTABLE", kind::PORTABLE),
    ],
    extras: &[
        ("SCROLL_OFFSET", extra::SCROLL_OFFSET),
        ("SCROLL_FOLLOW", extra::SCROLL_FOLLOW),
        ("SCROLL_CONTAIN", extra::SCROLL_CONTAIN),
        ("SCROLL_WHEEL_ACROSS", extra::SCROLL_WHEEL_ACROSS),
        ("SCROLL_PAGING", extra::SCROLL_PAGING),
        ("SCROLL_BAR", extra::SCROLL_BAR),
        ("SCROLL_PADDING", extra::SCROLL_PADDING),
        ("SPLIT_SIZE", extra::SPLIT_SIZE),
        ("SPLIT_VERTICAL", extra::SPLIT_VERTICAL),
        ("SPLIT_SECOND", extra::SPLIT_SECOND),
        ("SPLIT_MIN", extra::SPLIT_MIN),
        ("SPLIT_MAX", extra::SPLIT_MAX),
        ("SPLIT_MIN_REST", extra::SPLIT_MIN_REST),
        ("SHOW_WHEN", extra::SHOW_WHEN),
        ("SHOW_THEN", extra::SHOW_THEN),
        ("SHOW_OTHERWISE", extra::SHOW_OTHERWISE),
        ("SWITCH_VALUE", extra::SWITCH_VALUE),
        ("SWITCH_CASE", extra::SWITCH_CASE),
        ("EACH_COUNT", extra::EACH_COUNT),
        ("EACH_ROW", extra::EACH_ROW),
        ("EACH_KEYS", extra::EACH_KEYS),
        ("EACH_KEYED_ROW", extra::EACH_KEYED_ROW),
        ("EACH_LIST", extra::EACH_LIST),
        ("CONTAINER", extra::CONTAINER),
        ("QUERY", extra::QUERY),
        ("SCROLLBAR_STYLE", extra::SCROLLBAR_STYLE),
        ("CONTENTS", extra::CONTENTS),
        ("LIST_AHEAD", extra::LIST_AHEAD),
        ("VIRTUALIZE_ANCESTOR", extra::VIRTUALIZE_ANCESTOR),
        ("SWITCH_KEEP_FOCUS", extra::SWITCH_KEEP_FOCUS),
        ("SCROLLBAR_EXTENT", extra::SCROLLBAR_EXTENT),
        ("THEME", extra::THEME),
        ("LIST_HEIGHTS", extra::LIST_HEIGHTS),
        ("LIST_STICKY", extra::LIST_STICKY),
        ("LIST_STICKY_TOP", extra::LIST_STICKY_TOP),
        ("LIST_ESTIMATE", extra::LIST_ESTIMATE),
        ("PORTABLE_KEY", extra::PORTABLE_KEY),
    ],
};

/// This area's kinds.
pub mod kind {
    use super::{AREA_NUMBER, first_kind};
    const AT: u16 = first_kind(AREA_NUMBER);
    /// Children stacked in one box, each aligned on its own.
    pub const OVERLAY: u16 = AT;
    /// A div laid out as a grid (`grid = true`).
    pub const GRID: u16 = AT + 1;
    /// A vertical scroll view (`extra::SCROLL_*`).
    pub const SCROLL: u16 = AT + 2;
    /// A horizontal scroll view (`extra::SCROLL_*`).
    pub const SCROLL_X: u16 = AT + 3;
    /// Two resizable panes, its first two children (`extra::SPLIT_*`).
    pub const SPLIT: u16 = AT + 4;
    /// One branch while a boolean state is true, the other (or nothing)
    /// while false, each made as it shows (`extra::SHOW_*`).
    pub const SHOW: u16 = AT + 5;
    /// What a whole-number state's value makes, made as it changes
    /// (`extra::SWITCH_*`).
    pub const SWITCH: u16 = AT + 6;
    /// A row for each of a count's items, every one made (not virtual),
    /// by place or by key (`extra::EACH_*`).
    pub const EACH: u16 = AT + 7;
    /// Its child kept to its box, which fills its parent: drawn and hit
    /// inside it, the portals it opens mounted in it (`compose::confined`).
    pub const CONFINED: u16 = AT + 8;
    /// A vertical scrollbar drawn apart from its scroll view
    /// (`compose::scrollbar`): `extra::SCROLL_OFFSET` the view's offset,
    /// `extra::SCROLLBAR_EXTENT` its content's height; its own height the
    /// view's.
    pub const SCROLLBAR: u16 = AT + 9;
    /// A virtual list (the core's `LIST_*` properties) whose rows have
    /// heights it gives (`extra::LIST_HEIGHTS`), some sticking at its top
    /// (`extra::LIST_STICKY`), or rows measured and estimated until shown
    /// (`extra::LIST_ESTIMATE`): a script's `ui.list` with `heights`,
    /// `sticky` or `estimate`.
    pub const SIZED_LIST: u16 = AT + 10;
    /// Its child, moved with its nodes and state rather than made again
    /// when a build takes it out and mounts the same key
    /// (`extra::PORTABLE_KEY`) elsewhere before the next frame
    /// (`compose::portable`).
    pub const PORTABLE: u16 = AT + 11;
}
/// This area's properties.
pub mod extra {
    use super::{AREA_NUMBER, first_extra};
    const AT: u16 = first_extra(AREA_NUMBER);
    /// Where a scroll view is scrolled to: a 32-bit number state (one made
    /// if not given).
    pub const SCROLL_OFFSET: u16 = AT;
    /// Kept at its end as its content grows, until scrolled away (a boolean).
    pub const SCROLL_FOLLOW: u16 = AT + 1;
    /// A wheel over it stays with it, not its ancestors (a boolean:
    /// `overscroll = "contain"`).
    pub const SCROLL_CONTAIN: u16 = AT + 2;
    /// A mouse wheel moves a horizontal one (a boolean).
    pub const SCROLL_WHEEL_ACROSS: u16 = AT + 3;
    /// It comes to rest on whole pages (a boolean).
    pub const SCROLL_PAGING: u16 = AT + 4;
    /// An interactive scrollbar over its edge (a boolean).
    pub const SCROLL_BAR: u16 = AT + 5;
    /// Kept clear as what it holds scrolls into view: points on every side
    /// (a number or a number state), by side (`tag::CORNERS`: top, right,
    /// bottom, left), or a function giving either, followed (`tag::FN`, a
    /// [`StyleFn`](crate::native::StyleFn)).
    pub const SCROLL_PADDING: u16 = AT + 6;
    /// The sized pane's size, both ways: a 32-bit number state.
    pub const SPLIT_SIZE: u16 = AT + 7;
    /// One pane over the other (a boolean).
    pub const SPLIT_VERTICAL: u16 = AT + 8;
    /// The size is the second pane's (a boolean).
    pub const SPLIT_SECOND: u16 = AT + 9;
    pub const SPLIT_MIN: u16 = AT + 10;
    pub const SPLIT_MAX: u16 = AT + 11;
    /// The other pane's smallest size.
    pub const SPLIT_MIN_REST: u16 = AT + 12;
    /// Whether `SHOW_THEN` shows: a boolean state (or a computed one).
    pub const SHOW_WHEN: u16 = AT + 13;
    /// What shows while true: a [`RowFn`](crate::native::RowFn) (its index 1).
    pub const SHOW_THEN: u16 = AT + 14;
    /// What shows while false: a [`RowFn`](crate::native::RowFn) (its index 0); nothing if absent.
    pub const SHOW_OTHERWISE: u16 = AT + 15;
    /// What chooses: a whole-number state, a text state or a boolean state.
    pub const SWITCH_VALUE: u16 = AT + 16;
    /// What its value makes: a [`RowFn`](crate::native::RowFn) given the
    /// value as its index: a whole number as it is, a boolean 0 or 1, a
    /// text a `*const RawStr` lent for the call.
    pub const SWITCH_CASE: u16 = AT + 17;
    /// How many rows: a number, or a whole-number state.
    pub const EACH_COUNT: u16 = AT + 18;
    /// What makes a row by its place: a [`RowFn`](crate::native::RowFn).
    pub const EACH_ROW: u16 = AT + 19;
    /// Rows keyed by their items: a [`KeysFn`](crate::native::KeysFn), with `EACH_KEYED_ROW`.
    pub const EACH_KEYS: u16 = AT + 20;
    /// What makes a keyed row: a [`KeyedRowFn`](crate::native::KeyedRowFn).
    pub const EACH_KEYED_ROW: u16 = AT + 21;
    /// A row per word of a list state (`a`, zgx-c's `zgx_list_new`), keyed
    /// by it, with `EACH_KEYED_ROW`: in place of a count and keys.
    pub const EACH_LIST: u16 = AT + 22;
    /// Its descendants' queries (`QUERY`) read its size, as CSS's
    /// `container-type` (a boolean).
    pub const CONTAINER: u16 = AT + 23;
    /// Styles while the nearest container above is within bounds, as a
    /// CSS `@container` rule: the properties after it with
    /// [`slot::QUERY`](crate::native::slot::QUERY). Its bounds in points,
    /// `a` the least and most width and `b` height (each an `f32`'s bits,
    /// the least low), `word` which are set (1 least width, 2 most, 4 least
    /// height, 8 most). In order: the last that holds wins.
    pub const QUERY: u16 = AT + 24;
    /// Its scrollbar drawn and timed its own way (a scroll view, list or
    /// text area): `a` a `ScrollbarStyle` zgx-c's
    /// `zgx_scrollbar_style_new` made (an `Rc`'s), live for the build.
    pub const SCROLLBAR_STYLE: u16 = AT + 25;
    /// Laid out as its last child would be in its place, as CSS's
    /// `display: contents` (a boolean: false, a box of its own again).
    pub const CONTENTS: u16 = AT + 26;
    /// How many of its viewports of rows a virtual list builds ahead of each
    /// edge in spare time (a number; 0: only what shows).
    pub const LIST_AHEAD: u16 = AT + 27;
    /// A virtual list scrolling with the scroll view around it, not itself
    /// (a boolean).
    pub const VIRTUALIZE_ANCESTOR: u16 = AT + 28;
    /// A switch finding focus again in the branch it builds (a boolean), or
    /// where a focus hold took it (`a`, zgx-c's `zgx_focus_hold_new`).
    pub const SWITCH_KEEP_FOCUS: u16 = AT + 29;
    /// A scrollbar's content height (`kind::SCROLLBAR`): a number, or a
    /// number state followed.
    pub const SCROLLBAR_EXTENT: u16 = AT + 30;
    /// Its subtree's theme (itself included), as a script's `theme`: `a` a
    /// `ThemeOverride` zgx-c's `zgx_theme_new` made (an `Rc`'s), live for
    /// the build; or, as a [`super::ThemeFn`] (`FN`), the one it picks,
    /// asked again as a state it reads changes.
    pub const THEME: u16 = AT + 31;
    /// A sized list's rows' heights, by place: a [`super::HeightsFn`],
    /// asked again as the count or a state it reads changes.
    pub const LIST_HEIGHTS: u16 = AT + 32;
    /// Which of a sized list's rows stick at its top while their section
    /// shows (section headers), with `LIST_HEIGHTS`: a [`super::StickyFn`],
    /// asked as heights are.
    pub const LIST_STICKY: u16 = AT + 33;
    /// How far below the top sticky rows stick (a number).
    pub const LIST_STICKY_TOP: u16 = AT + 34;
    /// A measured row's height until it is shown, at the list's width: an
    /// [`super::EstimateFn`], asked again for the rows not shown as the
    /// width changes.
    pub const LIST_ESTIMATE: u16 = AT + 35;
    /// A portable's key (text): one mount per key at a time.
    pub const PORTABLE_KEY: u16 = AT + 36;
}

/// A sized list's rows' heights: `count` written at `out`, by place.
pub type HeightsFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, count: u64, out: *mut f32);
/// Which of a sized list's rows stick: `count` written at `out`, by place.
pub type StickyFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, count: u64, out: *mut bool);
/// A measured row's estimated height: the row at `index` keyed `key` (its
/// index, in a list by place), at `width` (0 until the list is laid out).
pub type EstimateFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    index: u64,
    key: u64,
    width: f32,
) -> f32;

/// Whether a node's property is its list's own (a scrollbar, an edge's
/// event, keys): a sized list gives these to the list it wraps.
pub(super) fn list_option(prop: u16) -> bool {
    use super::{events::extra as events, text::extra as text};
    matches!(
        prop,
        extra::SCROLL_CONTAIN
            | extra::SCROLL_BAR
            | extra::SCROLL_PADDING
            | extra::SCROLLBAR_STYLE
            | extra::LIST_AHEAD
            | extra::VIRTUALIZE_ANCESTOR
            | events::LIST_NAVIGATION
            | events::ON_LIST_END
            | events::ON_LIST_START
            | events::ON_AT_END
            | text::ROW_TEXT
    )
}

/// A portable `child` under its key (`extra::PORTABLE_KEY`, else none).
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cold]
unsafe fn portable_of(own: &[RawProp], child: View) -> View {
    let key = own
        .iter()
        .find(|p| p.prop == extra::PORTABLE_KEY && p.tag == tag::STR)
        // SAFETY: the caller's.
        .map_or("", |p| unsafe { str_of(p) });
    zgx::compose::portable(key, child)
}

/// The theme a subtree takes now: a `ThemeOverride` zgx-c made, live for
/// the call (null: the window's).
pub type ThemeFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void) -> *const c_void;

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
    let view = match raw.kind {
        kind::OVERLAY => overlay(),
        // A div with `grid = true`, as a script's `ui.grid`.
        kind::GRID => {
            let mut view = div();
            style(view.styles_mut(), Prop::Grid, &Lit::Bool(true));
            view
        }
        // SAFETY: the caller's.
        kind::SCROLL | kind::SCROLL_X => unsafe { scroll_of(raw.kind == kind::SCROLL_X, own) },
        kind::SPLIT => {
            // SAFETY: the caller's.
            let view = unsafe { split_of::<COMPOSED>(tree, at, raw, own) };
            return Some(Made {
                view,
                kids_made: true,
            });
        }
        // SAFETY (each): the caller's.
        kind::SHOW => unsafe { show_of(own) },
        kind::SWITCH => unsafe { switch_of(own) },
        kind::EACH => unsafe { each_of(own) },
        kind::SCROLLBAR => unsafe { scrollbar_of(own) },
        kind::SIZED_LIST => unsafe { sized_list_of(own) },
        kind::CONFINED | kind::PORTABLE => {
            let kid = (raw.kids_len > 0)
                .then(|| tree.kids.get(raw.kids as usize).copied())
                .flatten()
                .filter(|&kid| (kid as usize) < at);
            // SAFETY: the caller's.
            let child = kid.map_or_else(div, |kid| unsafe {
                crate::native::made::<COMPOSED>(tree, kid as usize)
            });
            let view = match raw.kind {
                kind::CONFINED => confined(child),
                // SAFETY: the caller's.
                _ => unsafe { portable_of(own, child) },
            };
            return Some(Made {
                view,
                kids_made: true,
            });
        }
        _ => return None,
    };
    Some(Made {
        view,
        kids_made: false,
    })
}

/// `view` given this area's properties among its node's (`own`): each is
/// read by its kind.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(mut view: View, own: &[RawProp], kind: u16) -> View {
    let mut query: Option<(Query, Vec<(Prop, Lit)>)> = None;
    for p in own {
        match p.prop {
            extra::CONTAINER if on(p) => view = view.container(),
            extra::CONTENTS if p.tag == tag::BOOL => {
                view = if on(p) {
                    view.contents()
                } else {
                    view.not_contents()
                };
            }
            extra::LIST_AHEAD => {
                if let Some(viewports) = number(p).filter(|v| v.is_finite() && *v >= 0.) {
                    view = view.list_ahead(viewports);
                }
            }
            extra::VIRTUALIZE_ANCESTOR if on(p) => view = view.virtualize_in_ancestor(),
            // A virtual list's, as a scroll view's are (`scroll_of`), as
            // lower.rs's `list_edges` sets a script's.
            extra::SCROLL_CONTAIN if on(p) && super::is_list(&view, kind) => {
                view = view.overscroll_contain();
            }
            extra::SCROLL_BAR if p.tag == tag::BOOL && super::is_list(&view, kind) => {
                view = view.scrollbar(on(p));
            }
            extra::SCROLL_PADDING if super::is_list(&view, kind) => {
                // SAFETY: the caller's.
                if let Some(padding) = unsafe { padding_of(p) } {
                    view = padding.on(view);
                }
            }
            extra::QUERY => {
                if let Some((query, styles)) = query.take() {
                    view = when_container(view, query, styles);
                }
                let bound = |bits: u64, set: u32| {
                    (p.word & set != 0).then_some(f32::from_bits(bits as u32))
                };
                query = Some((
                    Query {
                        min_w: bound(p.a, 1),
                        max_w: bound(p.a >> 32, 2),
                        min_h: bound(p.b, 4),
                        max_h: bound(p.b >> 32, 8),
                    },
                    Vec::new(),
                ));
            }
            extra::SCROLLBAR_STYLE if p.a != 0 => {
                // SAFETY: the caller's: a live style (zgx-c's).
                let style = unsafe { &*(p.a as usize as *const ScrollbarStyle) };
                view = view.scrollbar_style(style.clone());
            }
            extra::THEME if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: ThemeFn = unsafe { crate::native::prop_fn::<ThemeFn>(p.a) };
                let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                view = theme_scope_with(
                    // SAFETY: the caller's: a live `ThemeOverride`, or null.
                    move || match unsafe { f(data, user) } {
                        at if at.is_null() => ThemeOverride::new(),
                        at => unsafe { &*at.cast::<ThemeOverride>() }.clone(),
                    },
                    view,
                );
            }
            extra::THEME if p.a != 0 => {
                // SAFETY: the caller's: a live `ThemeOverride` (zgx-c's).
                let over = unsafe { &*(p.a as usize as *const ThemeOverride) };
                view = theme_scope(over.clone(), view);
            }
            prop if p.slot == crate::native::slot::QUERY => {
                if let (Some((_, styles)), Some(prop), Some(lit)) = (
                    query.as_mut(),
                    Prop::ALL.get(usize::from(prop)),
                    crate::native::lit(p),
                ) {
                    styles.push((*prop, lit));
                }
            }
            _ => {}
        }
    }
    if let Some((query, styles)) = query {
        view = when_container(view, query, styles);
    }
    view
}

/// `view` with `styles` while `query` holds (`View::when_container`).
#[cold]
#[inline(never)]
fn when_container(view: View, query: Query, styles: Vec<(Prop, Lit)>) -> View {
    view.when_container(query, move |s| crate::lower::apply_all(s, &styles))
}

fn on(p: &RawProp) -> bool {
    p.tag == tag::BOOL && p.word != 0
}
fn number(p: &RawProp) -> Option<f32> {
    (p.tag == tag::NUM).then(|| f64::from_bits(p.a) as f32)
}
fn row_fn(p: &RawProp) -> Option<Called<RowFn>> {
    (p.tag == tag::FN && p.a != 0).then(|| {
        // SAFETY: a function of this type, the caller's.
        let f: RowFn = unsafe { crate::native::prop_fn::<RowFn>(p.a) };
        called(f, p)
    })
}
/// The view a row function makes for `index`, in `cx` (given what the
/// nodes above it provided).
///
/// # Safety
/// The caller's: `f` writes a whole tree, or none.
unsafe fn row_view(cx: &Context, (f, data, user): Called<RowFn>, index: u64) -> View {
    super::reactive::given(cx, || {
        let mut out = RawTree::EMPTY;
        // SAFETY: the caller's.
        unsafe {
            f(data, user, index, &mut out);
            build_row(&out)
        }
    })
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn scroll_of(horizontal: bool, own: &[RawProp]) -> View {
    let mut offset = None;
    let (mut follow, mut contain, mut across, mut paging, mut bar) =
        (false, false, false, false, false);
    let mut padding = None;
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            extra::SCROLL_OFFSET if p.tag == tag::STATE_F32 => {
                offset = Some(unsafe { held::<f32>(p.a) })
            }
            extra::SCROLL_FOLLOW => follow = on(p),
            extra::SCROLL_CONTAIN => contain = on(p),
            extra::SCROLL_WHEEL_ACROSS => across = on(p),
            extra::SCROLL_PAGING => paging = on(p),
            extra::SCROLL_BAR => bar = on(p),
            // SAFETY: the caller's.
            extra::SCROLL_PADDING => padding = unsafe { padding_of(p) }.or(padding),
            _ => {}
        }
    }
    let Some(offset) = offset else {
        return column();
    };
    let mut view = match horizontal {
        true => scroll_x(offset),
        false => scroll(offset),
    };
    if follow {
        view = view.follow_end(true);
    }
    if contain {
        view = view.overscroll_contain();
    }
    if across {
        view = view.wheel_across();
    }
    if paging {
        view = view.paging(true);
    }
    if bar {
        view = view.scrollbar(true);
    }
    if let Some(padding) = padding {
        view = padding.on(view);
    }
    view
}

/// What a scroll view keeps clear (`extra::SCROLL_PADDING`).
enum Padding {
    Fixed(Insets),
    /// A number state, on every side.
    All(Signal<f64>),
    /// A function giving it (a style function's `tag::NUM` or
    /// `tag::CORNERS`), asked again as what it reads changes.
    Given(Called<StyleFn>),
}

/// Points on every side (`tag::NUM`), by side (`tag::CORNERS`: top, right,
/// bottom, left), a number state followed (`tag::STATE_NUM`), or a
/// [`StyleFn`] followed (`tag::FN`).
///
/// # Safety
/// The caller's: a state or function of its tag.
unsafe fn padding_of(p: &RawProp) -> Option<Padding> {
    match p.tag {
        tag::STATE_NUM if p.a != 0 => Some(Padding::All(unsafe { held::<f64>(p.a) })),
        tag::FN if p.a != 0 => {
            // SAFETY: a function of this type, the caller's.
            let f = unsafe { std::mem::transmute::<usize, StyleFn>(p.a as usize) };
            Some(Padding::Given(called(f, p)))
        }
        _ => insets(p).map(Padding::Fixed),
    }
}

fn insets(p: &RawProp) -> Option<Insets> {
    let half = |w: u64, high: bool| f32::from_bits(if high { (w >> 32) as u32 } else { w as u32 });
    match p.tag {
        tag::NUM => Some(Insets::all(f64::from_bits(p.a) as f32)),
        tag::CORNERS => Some(Insets {
            top: half(p.a, false),
            right: half(p.a, true),
            bottom: half(p.b, false),
            left: half(p.b, true),
        }),
        _ => None,
    }
}

impl Padding {
    fn on(self, view: View) -> View {
        match self {
            Self::Fixed(insets) => view.scroll_padding(insets),
            Self::All(all) => view.scroll_padding_with(move || Insets::all(all.get() as f32)),
            Self::Given((f, data, user)) => view.scroll_padding_with(move || {
                let mut out = RawProp {
                    prop: u16::MAX,
                    tag: 0,
                    slot: 0,
                    word: 0,
                    a: 0,
                    b: 0,
                    c: 0,
                };
                // SAFETY: the caller's: live as long as the view.
                unsafe { f(data, user, &mut out) };
                insets(&out).unwrap_or_default()
            }),
        }
    }
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn scrollbar_of(own: &[RawProp]) -> View {
    let (mut offset, mut fixed, mut extent) = (None, 0., None);
    for p in own {
        match (p.prop, p.tag) {
            // SAFETY (each): the caller's.
            (extra::SCROLL_OFFSET, tag::STATE_F32) => offset = Some(unsafe { held::<f32>(p.a) }),
            (extra::SCROLLBAR_EXTENT, tag::NUM) => fixed = f64::from_bits(p.a) as f32,
            (extra::SCROLLBAR_EXTENT, tag::STATE_NUM) if p.a != 0 => {
                extent = Some(unsafe { held::<f64>(p.a) })
            }
            _ => {}
        }
    }
    let Some(offset) = offset else {
        return div().hidden();
    };
    scrollbar(offset, move || {
        extent.as_ref().map_or(fixed, |e| e.get() as f32)
    })
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn split_of<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> View {
    let mut size = None;
    let mut options = SplitOptions::default();
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            extra::SPLIT_SIZE if p.tag == tag::STATE_F32 => {
                size = Some(unsafe { held::<f32>(p.a) })
            }
            extra::SPLIT_VERTICAL => options.vertical = on(p),
            extra::SPLIT_SECOND => options.second = on(p),
            extra::SPLIT_MIN => options.min = number(p).unwrap_or(options.min),
            extra::SPLIT_MAX => options.max = number(p).unwrap_or(options.max),
            extra::SPLIT_MIN_REST => options.min_rest = number(p).unwrap_or(options.min_rest),
            // What assistive technology calls the divider, as selectors
            // name it (`ui.label`).
            // SAFETY: the caller's.
            crate::native::extra::LABEL if p.tag == tag::STR => {
                options.label = Some(unsafe { str_of(p) }.to_string());
            }
            _ => {}
        }
    }
    let range = raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize);
    let mut panes = tree
        .kids
        .get(range)
        .unwrap_or(&[])
        .iter()
        .filter(|&&kid| (kid as usize) < at)
        // SAFETY: the caller's.
        .map(|&kid| unsafe { crate::native::made::<COMPOSED>(tree, kid as usize) });
    let (first, second) = (
        panes.next().unwrap_or_else(div),
        panes.next().unwrap_or_else(div),
    );
    let Some(size) = size else {
        return div();
    };
    split(size, options, first, second)
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn show_of(own: &[RawProp]) -> View {
    let (mut when, mut then, mut otherwise) = (None, None, None);
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            extra::SHOW_WHEN if p.tag == tag::STATE_BOOL => {
                when = Some(unsafe { held::<bool>(p.a) })
            }
            extra::SHOW_THEN => then = row_fn(p),
            extra::SHOW_OTHERWISE => otherwise = row_fn(p),
            _ => {}
        }
    }
    let Some(when) = when else {
        return div().hidden();
    };
    switch_or_none(
        move || when.get(),
        // SAFETY: the caller's: the functions live as long as the view.
        move |shown, cx| match (shown, then, otherwise) {
            (true, Some(f), _) => Some(unsafe { row_view(cx, f, 1) }),
            (false, _, Some(f)) => Some(unsafe { row_view(cx, f, 0) }),
            _ => None,
        },
    )
    // Lays out as what it shows, as if in its place.
    .contents()
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn switch_of(own: &[RawProp]) -> View {
    let (mut value, mut case, mut keep) = (None, None, None);
    let mut case_a = 0;
    for p in own {
        match p.prop {
            // SAFETY (each): the caller's.
            extra::SWITCH_VALUE if p.tag == tag::STATE_INT => {
                value = Some(Chooser::Int(unsafe { held::<i64>(p.a) }))
            }
            extra::SWITCH_VALUE if p.tag == tag::STATE_STR => {
                value = Some(Chooser::Text(unsafe { held::<String>(p.a) }))
            }
            extra::SWITCH_VALUE if p.tag == tag::STATE_BOOL => {
                value = Some(Chooser::Bool(unsafe { held::<bool>(p.a) }))
            }
            extra::SWITCH_CASE => {
                case = row_fn(p);
                case_a = p.a;
            }
            extra::SWITCH_KEEP_FOCUS if p.a != 0 => {
                // SAFETY: the caller's: a live hold (zgx-c's).
                keep = Some(unsafe { &*(p.a as usize as *const FocusHold) }.clone());
            }
            extra::SWITCH_KEEP_FOCUS if on(p) => keep = Some(FocusHold::default()),
            _ => {}
        }
    }
    let (Some(value), Some(case)) = (value, case) else {
        return div().hidden();
    };
    match value {
        Chooser::Int(value) => {
            // SAFETY: the caller's: the function lives as long as the view.
            let build = move |v: i64, cx: &mut Context| unsafe { row_view(cx, case, v as u64) };
            switch_by(keep, move || value.get(), build)
        }
        Chooser::Bool(value) => {
            // SAFETY: as above.
            let build = move |v: bool, cx: &mut Context| unsafe { row_view(cx, case, v as u64) };
            switch_by(keep, move || value.get(), build)
        }
        Chooser::Text(value) => {
            let (_, data, user) = case;
            // SAFETY: the case's function, read as the kind a text's is.
            let f = unsafe { crate::native::prop_fn::<CaseTextFn>(case_a) };
            switch_by(
                keep,
                move || value.get(),
                move |v: String, cx| {
                    let text = crate::native::RawStr::of(&v);
                    super::reactive::given(cx, || {
                        let mut out = RawTree::EMPTY;
                        // SAFETY: as above; `text` lent for the call, `v`
                        // outliving it.
                        unsafe {
                            f(data, user, &text, &mut out);
                            build_row(&out)
                        }
                    })
                },
            )
        }
    }
    .contents()
}

/// `SWITCH_CASE`'s function where the switch chooses by text: told the
/// text chosen (lent for the call) where a number's case is told its
/// number, as Odin's `call_case_str` reads it.
pub type CaseTextFn = unsafe extern "C" fn(
    data: *mut std::ffi::c_void,
    user: *mut std::ffi::c_void,
    text: *const crate::native::RawStr,
    out: *mut RawTree,
);

/// What a switch chooses by.
enum Chooser {
    Int(Signal<i64>),
    Text(Signal<String>),
    Bool(Signal<bool>),
}

fn switch_by<K: PartialEq + Clone + 'static>(
    keep: Option<FocusHold>,
    select: impl FnMut() -> K + 'static,
    build: impl FnMut(K, &mut Context) -> View + 'static,
) -> View {
    match keep {
        Some(hold) => switch_keeping_focus_held(hold, select, build),
        None => switch(select, build),
    }
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn each_of(own: &[RawProp]) -> View {
    // SAFETY: the caller's.
    unsafe { each_through(own, None) }
}

/// `each_of` for a list selectors name: its words (its items', its keys or
/// its places) pass through the `items` filters native owners and scripts
/// add at it, followed, rows made for what they give back.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cold]
#[inline(never)]
pub(crate) unsafe fn each_filtered(own: &[RawProp], filtering: &crate::points::Filtering) -> View {
    // SAFETY: the caller's.
    unsafe { each_through(own, Some(filtering.clone())) }
}

/// `words` through the `items` filters at `filtering`'s mount point, as
/// numbers: what comes back that is a whole number from 0 is a word.
#[cold]
#[inline(never)]
fn items_through(words: Vec<u64>, filtering: &crate::points::Filtering) -> Vec<u64> {
    use crate::Value;
    let entries = filtering.borrow().clone();
    let Some(entries) = entries else {
        return words;
    };
    let entries = entries();
    if !crate::points::filters(&entries, crate::node::Filtered::Items) {
        return words;
    }
    let list: Vec<Value> = words.iter().map(|&w| Value::Num(w as f64)).collect();
    match crate::points::filtered(
        &entries,
        crate::node::Filtered::Items,
        Value::List(list.as_slice().into()),
    ) {
        Value::List(back) => back
            .iter()
            .filter_map(|v| match v {
                Value::Num(n) if n.is_finite() && *n >= 0. && n.fract() == 0. => Some(*n as u64),
                _ => None,
            })
            .collect(),
        _ => words,
    }
}

/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn each_through(own: &[RawProp], filtering: Option<crate::points::Filtering>) -> View {
    let (mut fixed, mut state, mut row, mut keys, mut keyed_row) = (0, None, None, None, None);
    let mut list = None;
    for p in own {
        match (p.prop, p.tag) {
            // SAFETY: the caller's: a live list state.
            (extra::EACH_LIST, _) if p.a != 0 => list = Some(unsafe { held::<Vec<u64>>(p.a) }),
            (extra::EACH_COUNT, tag::NUM) => fixed = f64::from_bits(p.a).max(0.) as usize,
            // SAFETY: the caller's.
            (extra::EACH_COUNT, tag::STATE_INT) => state = Some(unsafe { held::<i64>(p.a) }),
            (extra::EACH_ROW, _) => row = row_fn(p),
            (extra::EACH_KEYS, tag::FN) if p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: KeysFn = unsafe { crate::native::prop_fn::<KeysFn>(p.a) };
                keys = Some(called(f, p));
            }
            (extra::EACH_KEYED_ROW, tag::FN) if p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: KeyedRowFn = unsafe { crate::native::prop_fn::<KeyedRowFn>(p.a) };
                keyed_row = Some(called(f, p));
            }
            _ => {}
        }
    }
    let count = move || match &state {
        Some(state) => state.get().max(0) as usize,
        None => fixed,
    };
    let through = move |words: Vec<u64>| match &filtering {
        Some(filtering) => items_through(words, filtering),
        None => words,
    };
    if let (Some(list), Some(keyed_row)) = (list, keyed_row) {
        // SAFETY: the caller's.
        return unsafe { each_keyed(move || through(list.with(Vec::clone)), keyed_row) };
    }
    match (keys, keyed_row, row) {
        // SAFETY: the caller's.
        (Some((keys, data, user)), Some(keyed_row), _) => unsafe {
            each_keyed(
                move || {
                    let mut now = vec![0; count()];
                    // Room for every key.
                    keys(data, user, now.len() as u64, now.as_mut_ptr());
                    through(now)
                },
                keyed_row,
            )
        },
        // A row by place: its index its key, so a row stays as others are
        // added after it.
        (_, _, Some(row)) => keyed(
            move || through((0..count() as u64).collect::<Vec<_>>()),
            // SAFETY: the caller's: the function lives as long as the view.
            move |index, cx| unsafe { row_view(cx, row, index) },
        ),
        _ => div().hidden(),
    }
}

/// Rows keyed by their items: each keeps its view as its item moves, its
/// place a state it reads (`Row.at`), kept current. Keys that grew at the
/// end (a streamed list's rows) are passed alone (`keyed_grown`): the rows
/// before them are neither compared by key nor placed again.
///
/// # Safety
/// As [`crate::native::build`]'s.
unsafe fn each_keyed(
    keys: impl Fn() -> Vec<u64> + 'static,
    (f, row_data, row_user): Called<KeyedRowFn>,
) -> View {
    // Each shown row's place, by its key: set as the keys change.
    let places: Rc<RefCell<HashMap<u64, Signal<i64>>>> = Rc::default();
    let set_places = places.clone();
    // The keys passed last, and this pass's keys with no row yet, by place.
    let known: RefCell<Vec<u64>> = RefCell::default();
    let fresh: Rc<RefCell<HashMap<u64, usize>>> = Rc::default();
    let read = fresh.clone();
    let made = move |key: u64, cx: &mut Context| {
        let index = read.borrow().get(&key).copied().unwrap_or(0);
        let place = cx.runtime().signal(index as i64);
        places.borrow_mut().insert(key, place.clone());
        let raw = place.into_raw();
        let mut out = RawTree::EMPTY;
        // SAFETY: the caller's: a whole tree written, or none; the handle
        // taken back once (the map keeps the state).
        let view = super::reactive::given(cx, || unsafe {
            f(row_data, row_user, key, index as u64, raw.cast(), &mut out);
            build_row(&out)
        });
        // SAFETY: the handle taken back once.
        drop(unsafe { Signal::<i64>::from_raw(raw) });
        view
    };
    keyed_grown(
        move || {
            let next = keys();
            let mut known = known.borrow_mut();
            let mut fresh = fresh.borrow_mut();
            fresh.clear();
            let from = known.len();
            if from > 0 && next.len() >= from && next[..from] == known[..] {
                let rest = next[from..].to_vec();
                fresh.extend(rest.iter().enumerate().map(|(i, key)| (*key, from + i)));
                *known = next;
                return Keys::Grown {
                    unchanged: from,
                    rest,
                };
            }
            let mut places = set_places.borrow_mut();
            let shown: HashSet<u64> = next.iter().copied().collect();
            places.retain(|key, _| shown.contains(key));
            for (i, key) in next.iter().enumerate() {
                match places.get(key) {
                    Some(place) if place.with_untracked(|at| *at) != i as i64 => {
                        place.set(i as i64);
                    }
                    Some(_) => {}
                    None => {
                        fresh.entry(*key).or_insert(i);
                    }
                }
            }
            known.clone_from(&next);
            Keys::All(next)
        },
        made,
    )
}

/// A sized list's view (`kind::SIZED_LIST`): its rows' heights given, or
/// measured and estimated until shown, with its sticky rows over it, as
/// lower.rs makes a script's `ui.list`.
///
/// # Safety
/// As [`crate::native::build`]'s.
#[cold]
#[inline(never)]
unsafe fn sized_list_of(own: &[RawProp]) -> View {
    use crate::native::extra as core;
    let (mut fixed, mut state, mut height, mut overscan) = (0, None, 20_f32, 2);
    let (mut offset, mut row, mut keys, mut keyed_row, mut follow) =
        (None, None, None, None, false);
    let (mut heights, mut sticky, mut inset, mut estimate) = (None, None, 0_f32, None);
    // The list's own properties, given to it as it is made: what wraps it
    // takes the rest (`super::apply`).
    let mut options = Vec::new();
    for p in own {
        match (p.prop, p.tag) {
            (core::LIST_COUNT, tag::NUM) => fixed = f64::from_bits(p.a).max(0.) as usize,
            // SAFETY (each state): the caller's.
            (core::LIST_COUNT, tag::STATE_INT) => state = Some(unsafe { held::<i64>(p.a) }),
            (core::LIST_ROW_HEIGHT, tag::NUM) => height = f64::from_bits(p.a) as f32,
            (core::LIST_OVERSCAN, tag::NUM) => overscan = f64::from_bits(p.a) as usize,
            (core::LIST_OFFSET, tag::STATE_F32) => offset = Some(unsafe { held::<f32>(p.a) }),
            (core::LIST_ROW, _) => row = row_fn(p),
            (core::LIST_FOLLOW, tag::BOOL) => follow = p.word != 0,
            // SAFETY (each function): one of this type, the caller's.
            (core::LIST_KEYS, tag::FN) if p.a != 0 => {
                let f: KeysFn = unsafe { crate::native::prop_fn::<KeysFn>(p.a) };
                keys = Some(called(f, p));
            }
            (core::LIST_KEYED_ROW, tag::FN) if p.a != 0 => {
                let f: KeyedRowFn = unsafe { crate::native::prop_fn::<KeyedRowFn>(p.a) };
                keyed_row = Some(called(f, p));
            }
            (extra::LIST_HEIGHTS, tag::FN) if p.a != 0 => {
                let f: HeightsFn = unsafe { crate::native::prop_fn::<HeightsFn>(p.a) };
                heights = Some(called(f, p));
            }
            (extra::LIST_STICKY, tag::FN) if p.a != 0 => {
                let f: StickyFn = unsafe { crate::native::prop_fn::<StickyFn>(p.a) };
                sticky = Some(called(f, p));
            }
            (extra::LIST_STICKY_TOP, tag::NUM) => inset = f64::from_bits(p.a) as f32,
            (extra::LIST_ESTIMATE, tag::FN) if p.a != 0 => {
                let f: EstimateFn = unsafe { crate::native::prop_fn::<EstimateFn>(p.a) };
                estimate = Some(called(f, p));
            }
            (prop, _) if list_option(prop) => options.push(*p),
            _ => {}
        }
    }
    let Some(offset) = offset else {
        return column();
    };
    if !(height.is_finite() && height > 0.) {
        return column();
    }
    let count = move || match &state {
        Some(state) => state.get().max(0) as usize,
        None => fixed,
    };
    // Every row's key (its place, in a list by place), asked as the count
    // or what the keys read changes: the last asked kept for the rows.
    let known: Rc<RefCell<Vec<u64>>> = Rc::default();
    let fill = {
        let (known, count) = (known.clone(), count.clone());
        move || {
            let n = count();
            let mut now = known.borrow_mut();
            now.clear();
            match keys {
                Some((keys, data, user)) => {
                    now.resize(n, 0);
                    // SAFETY: the caller's; `n` keys' room.
                    unsafe { keys(data, user, n as u64, now.as_mut_ptr()) };
                }
                None => now.extend(0..n as u64),
            }
            n
        }
    };
    let key_at = {
        let known = known.clone();
        move |i: usize| {
            known
                .borrow()
                .get(i)
                .copied()
                .unwrap_or(u64::MAX - i as u64)
        }
    };
    // A row: by its key, its place a state it reads; or by its place.
    let made = move |index: Signal<usize>, key: u64, cx: &mut Context| -> View {
        let now = index.with_untracked(|i| *i);
        match (keyed_row, row) {
            (Some((f, data, user)), _) => {
                let shown = cx.runtime().signal(now as i64);
                let set = shown.clone();
                cx.retain(cx.runtime().effect(move || {
                    set.set(index.get() as i64);
                }));
                let raw = shown.into_raw();
                let mut out = RawTree::EMPTY;
                // SAFETY: the caller's: a whole tree written, or none; the
                // handle taken back once (the effect's keeps the state).
                // Given what the nodes above provided, as each row is.
                super::reactive::given(cx, || unsafe {
                    f(data, user, key, now as u64, raw.cast(), &mut out);
                    let view = build_row(&out);
                    drop(Signal::<i64>::from_raw(raw));
                    view
                })
            }
            // SAFETY: the caller's: the function lives as long as the view.
            (None, Some(row)) => unsafe { row_view(cx, row, now as u64) },
            (None, None) => div(),
        }
    };
    zgx::compose::component(move |cx| {
        let mut rows = VariableHeights::new(&cx.runtime(), 0, height);
        if follow {
            rows = rows.anchor_end();
        }
        let list = match (heights, estimate) {
            // Heights given, by place: one effect asks them and the keys.
            (Some((f, data, user)), _) => {
                let (r, fill) = (rows.clone(), fill.clone());
                cx.retain(cx.runtime().effect(move || {
                    let n = fill();
                    let mut given = vec![0_f32; n];
                    // SAFETY: the caller's; `n` heights' room.
                    unsafe { f(data, user, n as u64, given.as_mut_ptr()) };
                    // As lower.rs's `list_heights`: 0 is no room (and not
                    // built), what isn't a height one point.
                    let _ = r.replace(given.into_iter().map(|h| match h {
                        h if h.is_finite() && h > 0. => h,
                        0. => f32::MIN_POSITIVE,
                        _ => 1.,
                    }));
                }));
                variable_virtual_list(offset.clone(), rows.clone(), overscan, key_at.clone(), made)
            }
            // Measured, estimated until shown: at the list's width, again
            // for the rows not shown as it changes.
            (None, Some(estimate)) => {
                let keys = {
                    let (fill, known) = (fill.clone(), known.clone());
                    move || {
                        fill();
                        known.borrow().clone()
                    }
                };
                let width = Rc::new(std::cell::Cell::new(0_f32));
                let (f, data, user) = estimate;
                let at = width.clone();
                // SAFETY: the caller's: the function lives as long as the view.
                let estimated = move |keys: &[u64], i: usize| unsafe {
                    f(data, user, i as u64, keys[i], at.get())
                };
                let watch = Rc::new(Estimated {
                    estimate,
                    width,
                    known: known.clone(),
                    rows: rows.clone(),
                });
                measured_rows_watched(
                    watch,
                    offset.clone(),
                    rows.clone(),
                    overscan,
                    keys,
                    estimated,
                    made,
                )
            }
            (None, None) => {
                let (fill, known) = (fill.clone(), known.clone());
                let keys = move || {
                    fill();
                    known.borrow().clone()
                };
                let none = |_: &[u64], _: usize| f32::NAN;
                measured_rows(offset.clone(), rows.clone(), overscan, keys, none, made)
            }
        };
        // SAFETY: the caller's: what the properties hold lives as long as
        // the view.
        let list = unsafe { super::apply_props(list, &options, kind::SIZED_LIST) };
        let (Some((f, data, user)), Some(_)) = (sticky, heights) else {
            return list;
        };
        // The sticky rows, from 0, sorted: asked as heights are.
        let indices = cx.state(Rc::<[usize]>::from([]));
        let set = indices.clone();
        cx.retain(cx.runtime().effect(move || {
            let n = count();
            let mut marked = vec![false; n];
            // SAFETY: the caller's; `n` rows' room.
            unsafe { f(data, user, n as u64, marked.as_mut_ptr()) };
            set.set((0..n).filter(|&i| marked[i]).collect());
        }));
        crate::lower::sticky_over(list, indices, inset, offset, rows, key_at, made)
    })
}

/// A measured list's estimates, made again for the rows not shown as its
/// width changes (`extra::LIST_ESTIMATE`).
struct Estimated {
    estimate: Called<EstimateFn>,
    width: Rc<std::cell::Cell<f32>>,
    /// The rows' keys, as the list last asked.
    known: Rc<RefCell<Vec<u64>>>,
    rows: VariableHeights,
}
impl RowsWatch for Estimated {
    fn pass(&self, width: f32, mounted: &mut dyn Iterator<Item = usize>) {
        if width <= 0. || self.width.replace(width) == width {
            return;
        }
        let shown: HashSet<usize> = mounted.collect();
        let (f, data, user) = self.estimate;
        let updates: Vec<(usize, f32)> = (self.known.borrow().iter().enumerate())
            .filter(|(i, _)| !shown.contains(i))
            // SAFETY: the caller's: the function lives as long as the view.
            .map(|(i, &key)| (i, unsafe { f(data, user, i as u64, key, width) }))
            .filter(|(_, h)| h.is_finite() && *h > 0.)
            .collect();
        self.rows.set_heights(&updates);
    }
}
