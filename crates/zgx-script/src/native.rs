//! Views built from a flat description another language writes (zgx-c's
//! callers): its nodes, each after its children (as calls nest:
//! `column({ text(…), row(…) })` makes the text and the row first), their
//! properties and their children's places. Read once, front to back,
//! straight into zgx's views: no script, no node tree. A literal style goes
//! through the same function a script's does (`lower::apply`), so a
//! property means here what it means there.
//!
//! Nodes carry what a plugin's selectors match (`extra::ID`, `CLASS`,
//! `HOOK`, `ROLE`, `LABEL`), for the targeting scripts' contributions and
//! filters use: none of it is read while nothing is registered.
use crate::{
    lower::{apply, apply_all, apply_in, apply_whole, is_corner, is_transform},
    node::{Lit, Prop, Ty},
    points::{Filtering, KidIds, Selectable, filtered, mount_point},
    variants::{Layer, Recipe, covers, over},
};
#[doc(hidden)]
pub mod areas;
/// A mesh's own triangles, made as a script's are (zgx-c's scenes).
#[cfg(feature = "scene3d")]
#[doc(hidden)]
pub use crate::scene3d::{Triangles, triangles};
/// `ui.number`'s formatting and `ui.shortcut_text`'s keys, for C and Odin.
#[doc(hidden)]
pub use crate::{data::format_number, lower::shortcut_label as shortcut_text};
use std::{ffi::c_void, mem::ManuallyDrop, rc::Rc};
use zgx::{
    compose::{View, prelude::*},
    layout::Length,
    reactive::Signal,
    scene::Color,
    style::Styled,
    theme::TokenId,
    widgets::EditorValue,
};

/// One node: its kind, where its properties are in the property array and
/// where its children's places (indices of earlier nodes) are in the
/// children array.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawNode {
    pub kind: u16,
    /// [`flag`]s: `STYLED` where any of its properties has a slot or a variant.
    pub flags: u16,
    pub props: u32,
    pub props_len: u32,
    pub kids: u32,
    pub kids_len: u32,
}

/// One property: which (`prop`, a style's index in [`prop_names`], or one
/// of the `TEXT_*`/`ON_*` below) and its value, as `tag` says.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawProp {
    pub prop: u16,
    pub tag: u8,
    /// A style's interaction slot: its own (0), or on hover, press, focus
    /// or while disabled ([`slot`]). A node with any not its own is
    /// [`flag::STYLED`].
    pub slot: u8,
    /// A colour (`0xRRGGBBAA`), a token's index or a boolean.
    pub word: u32,
    /// A number, a pointer or a function.
    pub a: u64,
    /// A length, or what a function is called with.
    pub b: u64,
    /// What a function is called with, second.
    pub c: u64,
}

pub mod kind {
    pub const COLUMN: u16 = 0;
    pub const ROW: u16 = 1;
    pub const DIV: u16 = 2;
    pub const TEXT: u16 = 3;
    pub const BUTTON: u16 = 4;
    /// A virtual list: its rows made as they come into view (`extra::LIST_*`).
    pub const LIST: u16 = 5;
    /// A text editor bound to a string state (`extra::INPUT_VALUE`), as a
    /// script's `ui.input` is: one line, or several with
    /// `extra::MULTILINE` (a script's `ui.textarea`).
    pub const INPUT: u16 = 6;
    /// What a wrap's tree holds in place of the element it wraps
    /// (`zgx_contribute`'s `ZGX_WRAP`): the element as the layers beneath
    /// leave it, moved in, its state kept. Takes no properties or
    /// children; outside a wrap it is empty.
    pub const ORIGINAL: u16 = 7;
    /// How many kinds an area has: area `n`'s are `n * AREA..` (the
    /// core's, these, area 0's; `areas`).
    pub const AREA: u16 = 64;
}
/// A node's `flags`.
pub mod flag {
    /// It has interaction styles (a property whose `slot` isn't `OWN`), a
    /// recipe's (`extra::VARIANT`) or followed ones (a style given a state,
    /// `extra::FOLLOW`): its styles take a path of their own. A node without
    /// it applies every style as its own, of a literal, and skips variants.
    pub const STYLED: u16 = 1;
    /// It has what selectors match (`extra::ID` to `extra::LABEL`): a tree
    /// holding one, built while the thread has no owner, is kept to build
    /// again as its runtime's first owner comes, its named elements then
    /// mount points, its lists' rows too. Until then the names cost
    /// nothing; a tree naming none is never kept (a list whose rows name
    /// theirs is named itself for them to follow a later owner).
    pub const NAMED: u16 = 2;
    /// It has an area's property (`extra::AREA..`): read by its area
    /// (`areas::apply`). A node without one reads none of them.
    pub const AREA: u16 = 4;
}
/// When a style applies (`RawProp::slot`): zgx's interaction styles.
pub mod slot {
    pub const OWN: u8 = 0;
    pub const HOVER: u8 = 1;
    pub const ACTIVE: u8 = 2;
    pub const FOCUS: u8 = 3;
    pub const DISABLED: u8 = 4;
    /// The context menu's panel (`context_menu_style`): plain values, as
    /// the others take.
    pub const CONTEXT_MENU: u8 = 5;
    /// A container query's styles (`queries`): the query is the
    /// containers area's `QUERY` before them.
    pub const QUERY: u8 = 6;
}
pub mod tag {
    /// A number of points (`a`, an `f64`'s bits).
    pub const NUM: u8 = 1;
    /// A fraction of the containing block (`a`, an `f64`'s bits; 0.5 is half).
    pub const PERCENT: u8 = 2;
    pub const COLOR: u8 = 3;
    /// A theme token: `word` is its id.
    pub const TOKEN: u8 = 4;
    pub const BOOL: u8 = 5;
    /// Text: `a` points at UTF-8, `b` long.
    pub const STR: u8 = 6;
    /// A whole-number state (`a`, a `Signal<i64>`'s handle).
    pub const STATE_INT: u8 = 7;
    /// A number state (`a`, a `Signal<f64>`'s handle).
    pub const STATE_NUM: u8 = 8;
    /// A function (`a`) and its data (`b`).
    pub const FN: u8 = 9;
    /// A 32-bit number state (`a`, a `Signal<f32>`'s handle): a scroll offset.
    pub const STATE_F32: u8 = 10;
    /// One of a style's words (`items = "center"`): `word` indexes [`super::WORDS`].
    pub const WORD: u8 = 11;
    /// A place among options (`a`): a variant's option.
    pub const INDEX: u8 = 12;
    /// A boolean state (`a`, a `Signal<bool>`'s handle).
    pub const STATE_BOOL: u8 = 13;
    /// A text state (`a`, a `Signal<String>`'s handle).
    pub const STATE_STR: u8 = 14;
    /// Two numbers (`a`, `b`, `f64`s' bits): a style's pair (`fade`,
    /// `border_dash`).
    pub const PAIR: u8 = 15;
    /// Four numbers, as a script lists them (corners `{ tl, tr, br, bl }`,
    /// sides `{ top, right, bottom, left }`): `f32`s' bits, the first in
    /// `a`'s low half and the second in its high half, the third and
    /// fourth so in `b`.
    pub const CORNERS: u8 = 16;
    /// A linear gradient: `a` points at `b` [`RawStop`](super::RawStop)s
    /// (two at least), `word` its CSS angle's `f32` bits (0 up, clockwise).
    pub const GRADIENT: u8 = 17;
    /// A radial gradient: its stops as `GRADIENT`'s (two or three, centre
    /// to edge), `c` pointing at its centre's fractions and radius (three
    /// `f32`s).
    pub const RADIAL: u8 = 18;
    /// Shadows: `a` points at `b` [`RawShadow`](super::RawShadow)s.
    pub const SHADOWS: u8 = 19;
    /// A long text's state (`a`, a `Signal<TextValue>`'s handle): a
    /// document an editor holds once with its binding, an edit costing the
    /// chunks it touched (`compose::text_area_value`).
    pub const STATE_TEXT: u8 = 20;
    /// Background layers (`bg_layers`): `a` points at `b`
    /// [`RawBackgroundLayer`](super::RawBackgroundLayer)s, the first on top.
    pub const LAYERS: u8 = 21;
}

/// A gradient's stop: where (0 to 1) and its colour, 0xRRGGBBAA.
#[doc(hidden)]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawStop {
    pub offset: f32,
    pub rgba: u32,
}
/// A shadow: its offset, blur (CSS's, twice the Gaussian's sigma) and
/// spread in points, and its colour, 0xRRGGBBAA.
#[doc(hidden)]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawShadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub rgba: u32,
}

/// A background layer (`tag::LAYERS`): a linear gradient (`stop_count`
/// [`RawStop`]s at `stops`, two at least, at CSS's `angle`), or else an
/// image by path (`bg_image`); and its `bg_size`, `bg_position`,
/// `bg_repeat`, `bg_clip`, `bg_origin` and `bg_attachment` in CSS's syntax,
/// each empty for the box's own or CSS's default.
#[doc(hidden)]
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawBackgroundLayer {
    pub angle: f32,
    pub stops: *const RawStop,
    pub stop_count: usize,
    pub bg_image: RawStr,
    pub bg_size: RawStr,
    pub bg_position: RawStr,
    pub bg_repeat: RawStr,
    pub bg_clip: RawStr,
    pub bg_origin: RawStr,
    pub bg_attachment: RawStr,
}
/// The words styles take (`items`, `justify`, `direction`, `overflow`…),
/// in the order of their indices: a word crosses as its index, and its
/// text is made once.
pub const WORDS: &[&str] = &[
    "start",
    "center",
    "end",
    "baseline",
    "stretch",
    "between",
    "around",
    "evenly",
    "row",
    "row_reverse",
    "column",
    "column_reverse",
    "hidden",
    "clip",
    "visible",
    "auto",
    "none",
];
/// Properties past the styles: what a text shows, in order, and handlers.
pub mod extra {
    pub const TEXT: u16 = 0xF000;
    pub const ON_CLICK: u16 = 0xF001;
    /// A list's rows: a number, or a whole-number state.
    pub const LIST_COUNT: u16 = 0xF002;
    pub const LIST_ROW_HEIGHT: u16 = 0xF003;
    pub const LIST_OVERSCAN: u16 = 0xF004;
    /// Where it is scrolled to: a 32-bit number state.
    pub const LIST_OFFSET: u16 = 0xF005;
    /// What makes a row ([`super::RowFn`]), and its two words (`b`, `c`).
    pub const LIST_ROW: u16 = 0xF006;
    /// Styles from a recipe (`a`, its handle: [`super::recipe_new`]), the element's
    /// own over them; its options chosen by `PICK`s (each axis its first
    /// option where none is).
    pub const VARIANT: u16 = 0xF007;
    /// Axis `word`'s option: a place (`tag::INDEX`), or a whole-number
    /// state holding one (followed).
    pub const PICK: u16 = 0xF008;
    /// Rows of their natural height (a boolean), measured as they mount;
    /// `LIST_ROW_HEIGHT` the estimate of those not yet.
    pub const LIST_MEASURED: u16 = 0xF009;
    /// Rows keyed by their items ([`super::KeysFn`], and its words): a row
    /// keeps its view as its item moves, made by `LIST_KEYED_ROW`.
    pub const LIST_KEYS: u16 = 0xF00A;
    /// What makes a keyed row ([`super::KeyedRowFn`]), and its words.
    pub const LIST_KEYED_ROW: u16 = 0xF00B;
    /// A measured list's view kept at its end as rows are added (a boolean):
    /// a chat's.
    pub const LIST_FOLLOW: u16 = 0xF00C;
    /// An input's text, both ways: a text state.
    pub const INPUT_VALUE: u16 = 0xF00D;
    /// What an empty input shows (never part of its text): a text, or a
    /// text state followed.
    pub const PLACEHOLDER: u16 = 0xF00E;
    /// An input of several lines (a boolean).
    pub const MULTILINE: u16 = 0xF00F;
    /// What selectors match (`#id`, `.class`, `hook:name`, `role:… "name"`):
    /// carried for the targeting plugins use, read only once one registers.
    pub const ID: u16 = 0xF010;
    pub const CLASS: u16 = 0xF011;
    pub const HOOK: u16 = 0xF012;
    pub const ROLE: u16 = 0xF013;
    pub const LABEL: u16 = 0xF014;
    /// What an input's submit calls ([`super::SubmitFn`]), and its words:
    /// Enter in a one-line input, ⌘Enter (Ctrl+Enter elsewhere) in one of
    /// several lines. An input's `LABEL` is also its accessible name.
    pub const ON_SUBMIT: u16 = 0xF015;
    /// A style that follows the states it reads (a [`super::StyleFn`]): it
    /// writes the style's property and value, as a literal one is given,
    /// asked again as they change. Its node is styled apart
    /// ([`super::flag::STYLED`]), as one given a style's state (`tag::STATE_*`
    /// on a style) is.
    pub const FOLLOW: u16 = 0xF016;
    /// The first area's first property: area `n`'s are `0xF000 + n * 0x100..`
    /// (`areas`).
    pub const AREA: u16 = 0xF100;
}

/// A flat tree for zgx to read: its nodes (the root last), their
/// properties and their children's places. The caller's, live for the call
/// that reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawTree {
    pub nodes: *const RawNode,
    pub nodes_len: usize,
    pub props: *const RawProp,
    pub props_len: usize,
    pub kids: *const u32,
    pub kids_len: usize,
}
impl RawTree {
    pub const EMPTY: RawTree = RawTree {
        nodes: std::ptr::null(),
        nodes_len: 0,
        props: std::ptr::null(),
        props_len: 0,
        kids: std::ptr::null(),
        kids_len: 0,
    };
}
// Each function the interface calls takes the two words it was given with
// it (`b` and `c`: a binding's own function and the app's data, say).

/// A list's row `index` (from 0), written into `out`.
pub type RowFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, index: u64, out: *mut RawTree);
/// A keyed list's keys, one a row in order: `count` written at `out`.
/// Called as the count or a state it reads changes, not as the list
/// scrolls; keys are unique among the rows in view.
pub type KeysFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, count: u64, out: *mut u64);
/// A keyed list's row: the item keyed `key`, at `index` (from 0), written
/// into `out`. `at` is a whole-number state of its place, set as the item
/// moves: live as long as the row, so its views and handlers may take it.
pub type KeyedRowFn = unsafe extern "C" fn(
    data: *mut c_void,
    user: *mut c_void,
    key: u64,
    index: u64,
    at: *const c_void,
    out: *mut RawTree,
);

/// A handler.
pub type Callback = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void);

/// Text by place and length (UTF-8), as a C array holds it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawStr {
    pub at: *const u8,
    pub len: usize,
}
impl RawStr {
    /// `text`, lent: live as long as it is.
    #[doc(hidden)]
    pub fn of(text: &str) -> Self {
        Self {
            at: text.as_ptr(),
            len: text.len(),
        }
    }
    /// Its text (empty if none, or not UTF-8).
    ///
    /// # Safety
    /// `at` points at `len` bytes, live as long as what it gives.
    pub(crate) unsafe fn text<'a>(&self) -> &'a str {
        if self.at.is_null() || self.len == 0 {
            return "";
        }
        // SAFETY: the caller's.
        let bytes = unsafe { std::slice::from_raw_parts(self.at, self.len) };
        utf8(bytes)
    }
}
/// An input's submit: its text, UTF-8, `len` long, live for the call.
pub type SubmitFn =
    unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, text: *const u8, len: usize);
/// A followed style ([`extra::FOLLOW`]): writes a style's property and its
/// value to `out` as a literal one is given (its text lent until it is
/// asked again), or leaves `out.prop` past the styles for none.
pub type StyleFn = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void, out: *mut RawProp);

/// One layer of a recipe: its base (`axis` [`BASE`]), an axis's option, or
/// a compound rule ([`COMPOUND`]) applying where each axis's option is in
/// `when[axis]` (a mask of options; 0, any). Its styles are the recipe's
/// properties `props..props + props_len`, interaction slots and all.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawLayer {
    pub axis: u16,
    pub option: u16,
    pub props: u32,
    pub props_len: u32,
    pub when: [u32; 4],
}
/// A recipe's base layer.
pub const BASE: u16 = 0xFFFF;
/// A compound rule.
pub const COMPOUND: u16 = 0xFFFE;
/// A recipe: `options[axis]` options on each of up to four axes (0, no
/// such axis), and its layers. Read once, by [`recipe_new`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawRecipe {
    pub layers: *const RawLayer,
    pub layers_len: usize,
    pub props: *const RawProp,
    pub props_len: usize,
    pub options: [u16; 4],
}

/// The recipe `raw` describes, as `ui.variants` makes one from a script's
/// tables: a handle the caller holds until [`recipe_release`], and every
/// element using it holds too.
///
/// # Safety
/// `raw`'s arrays are as long as it says, each layer's properties in them.
pub unsafe fn recipe_new(raw: &RawRecipe) -> *const c_void {
    // SAFETY: the caller's.
    let (layers, props) = unsafe {
        (
            slice(raw.layers, raw.layers_len),
            slice(raw.props, raw.props_len),
        )
    };
    let axes_len = raw.options.iter().take_while(|n| **n > 0).count();
    let mut base = Layer::default();
    let mut axes: Vec<Vec<Layer>> = raw.options[..axes_len]
        .iter()
        .map(|n| vec![Layer::default(); usize::from(*n)])
        .collect();
    let mut compound = Vec::new();
    for l in layers {
        let own = props
            .get(l.props as usize..(l.props as usize).saturating_add(l.props_len as usize))
            .unwrap_or(&[]);
        let mut layer = Layer::default();
        for p in own {
            if let (Some(prop), Some(lit)) = (Prop::ALL.get(usize::from(p.prop)), lit(p)) {
                match p.slot {
                    slot::OWN => layer.props.push((*prop, lit)),
                    s @ slot::HOVER..=slot::DISABLED => {
                        layer.interaction[usize::from(s - 1)].push((*prop, lit));
                    }
                    _ => {}
                }
            }
        }
        match l.axis {
            BASE => base = layer,
            COMPOUND => {
                let when: Vec<(usize, Vec<u16>)> = (0..axes_len)
                    .filter(|axis| l.when[*axis] != 0)
                    .map(|axis| {
                        let options = (0..raw.options[axis].min(32))
                            .filter(|o| l.when[axis] & (1 << o) != 0)
                            .collect();
                        (axis, options)
                    })
                    .collect();
                if !when.is_empty() {
                    compound.push((when, layer));
                }
            }
            axis => {
                if let Some(slot) = axes
                    .get_mut(usize::from(axis))
                    .and_then(|options| options.get_mut(usize::from(l.option)))
                {
                    *slot = layer;
                }
            }
        }
    }
    Rc::into_raw(Rc::new(crate::variants::native(base, axes, compound))).cast()
}

/// Lets go of the caller's handle to a recipe.
///
/// # Safety
/// `recipe` came from [`recipe_new`], let go once.
pub unsafe fn recipe_release(recipe: *const c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(recipe.cast::<Recipe>()) });
}

/// Every style property's name, in the order of their indices.
pub fn prop_names() -> impl Iterator<Item = &'static str> {
    Prop::ALL.iter().map(|p| p.name())
}

/// The token numbered `id` (`TokenId::raw`), or none for one never named.
/// Tokens are only ever added, so a number below the count last read is
/// one: the registry is read again only past it.
fn token(id: u32) -> Option<TokenId> {
    thread_local! {
        static NAMED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    NAMED.with(|named| {
        if id >= named.get() {
            named.set(TokenId::named());
        }
        (id < named.get()).then(|| TokenId::from_raw_unchecked(id))
    })
}

/// A signal a caller holds by its raw handle, lent without counting it.
///
/// # Safety
/// `raw` is a live `Signal<T>`'s handle (`Signal::into_raw`).
pub unsafe fn lent<T: 'static>(raw: *const c_void) -> ManuallyDrop<Signal<T>> {
    // SAFETY: the caller's; not dropped, so the caller's count stays.
    ManuallyDrop::new(unsafe { Signal::from_raw(raw.cast()) })
}
/// A counted handle to the signal `raw` holds.
///
/// # Safety
/// As [`lent`].
unsafe fn held<T: 'static>(raw: u64) -> Signal<T> {
    // SAFETY: the caller's.
    Signal::clone(&*unsafe { lent::<T>(raw as usize as *const c_void) })
}

unsafe fn slice<'a, T>(at: *const T, len: usize) -> &'a [T] {
    if at.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(at, len) }
    }
}

/// The view a [`RawTree`] describes: its last node, with what it holds (an
/// empty view for no nodes). Nodes nothing holds are never made.
///
/// Made from the root down, each child straight into its parent: a view is
/// large, and keeping each made one until its parent took it cost two copies
/// a node (a quarter of the build).
///
/// # Safety
/// The tree's arrays are as long as it says; every node's properties and
/// children are in them, each child an earlier node; every pointer in a
/// property is live for this call, and every state's and function's for as
/// long as the view.
pub unsafe fn build(raw: &RawTree) -> View {
    if plain() {
        // SAFETY: the caller's.
        let tree = unsafe { Plain::of(raw, Keeps::IfNamed(std::cell::OnceCell::new())) };
        // SAFETY: the caller's.
        let view = unsafe { tree.view() };
        // Named elements: built again once, if an owner or the app's
        // first animation comes (`keep`).
        if tree.named.get() == Some(true) {
            let keeping = match tree.keeping {
                Keeps::IfNamed(keeping) => keeping.into_inner().unwrap_or_default(),
                _ => Rc::default(),
            };
            // SAFETY: the caller's.
            return keep(
                view,
                unsafe { Copied::of(raw) },
                (false, false),
                keeping,
                None,
            );
        }
        return view;
    }
    let composed = composed();
    if composed.is_none() || !animates() {
        // SAFETY: the caller's.
        let nodes = unsafe { slice(raw.nodes, raw.nodes_len) };
        // Named elements: built again once, if an owner or the app's
        // first animation comes (`kept`).
        if nodes.iter().any(|n| n.flags & flag::NAMED != 0) {
            // SAFETY: the caller's.
            return unsafe { kept(raw, composed) };
        }
    }
    // SAFETY: the caller's.
    unsafe { tree_view(raw, composed, None) }
}

/// `wrapper`, a wrap's view, holding `element` where its tree has a
/// [`kind::ORIGINAL`] (the first only; any other is empty).
#[doc(hidden)]
pub fn around(element: View, wrapper: View) -> View {
    let element = std::cell::RefCell::new(Some(element));
    zgx::compose::provide(
        crate::host_views::Original(Rc::new(move || {
            element.borrow_mut().take().unwrap_or_else(div)
        })),
        wrapper,
    )
}

/// A list's row, as [`build`] makes a tree, never kept: a tree holding
/// the list is if it names an element (the list, say), and builds it
/// again with the list.
///
/// # Safety
/// As [`build`]'s.
#[inline(always)]
unsafe fn build_row(raw: &RawTree) -> View {
    if plain() {
        // SAFETY: the caller's.
        return unsafe { Plain::of(raw, Keeps::No).view() };
    }
    // SAFETY: the caller's.
    unsafe { tree_view(raw, composed(), None) }
}

/// A list's row, its tree written by `write`: built plain (`Plain`), as
/// before anything could be given or hooked, while nothing has switched
/// either on (`HOOKED`, one read a row); else given what the nodes above
/// provided, and built as [`build_row`] builds.
///
/// # Safety
/// As [`build`]'s, for the tree `write` writes.
#[inline(always)]
unsafe fn row_view(cx: &Context, write: impl FnOnce(&mut RawTree)) -> View {
    if !HOOKED.with(std::cell::Cell::get) {
        let mut out = RawTree::EMPTY;
        write(&mut out);
        // SAFETY: the caller's.
        return unsafe { Plain::of(&out, Keeps::No).view() };
    }
    // SAFETY: the caller's.
    unsafe { hooked_row(cx, write) }
}
/// [`row_view`]'s row once something is given or hooked.
///
/// # Safety
/// As [`row_view`]'s.
#[cold]
#[inline(never)]
unsafe fn hooked_row(cx: &Context, write: impl FnOnce(&mut RawTree)) -> View {
    areas::reactive::given(cx, || {
        let mut out = RawTree::EMPTY;
        write(&mut out);
        // SAFETY: the caller's.
        unsafe { build_row(&out) }
    })
}

/// Whether no hook makes the elements of a tree built now (`Plain`): none
/// has been switched on (`HOOKED`, one read), or none of those switched on
/// is (a registry since dropped).
#[inline(always)]
fn plain() -> bool {
    !HOOKED.with(std::cell::Cell::get) || (composed().is_none() && animating().is_none() && !ids())
}

/// `raw`'s view, its elements selectors can name mount points if
/// `composed`; its components recording what they build in `keeping`, if
/// the tree is kept (`Keeping`).
///
/// # Safety
/// As [`build`]'s.
unsafe fn tree_view(
    raw: &RawTree,
    composed: Option<&'static Composed>,
    keeping: Option<Rc<Keeping>>,
) -> View {
    // SAFETY: the caller's.
    let tree = unsafe {
        Tree {
            nodes: slice(raw.nodes, raw.nodes_len),
            props: slice(raw.props, raw.props_len),
            kids: slice(raw.kids, raw.kids_len),
            composed,
            animating: animating(),
            ids: ids(),
            keeping,
        }
    };
    match tree.nodes.len() {
        0 => div(),
        // Built apart, so a tree without owners or animations runs none of
        // their checks.
        // SAFETY: the caller's.
        len if tree.hooked() => unsafe { made::<true>(&tree, len - 1) },
        // SAFETY: the caller's.
        len => unsafe { made::<false>(&tree, len - 1) },
    }
}

/// A tree built while the thread had no owner, or before the app's first
/// animation: built as it is, costing its names nothing (no node or effect
/// more than without them), and kept (its texts copied) to be built once
/// more as its runtime's registry is made, its named elements then mount
/// points, or as anime's engine is, its named elements then anime's, in its
/// place: what an owner made later adds applies, and `animate("#id")`
/// finds it, without the app building again. One binding, on its root,
/// follows them until then.
///
/// # Safety
/// As [`build`]'s.
#[cold]
#[inline(never)]
unsafe fn kept(raw: &RawTree, composed: Option<&'static Composed>) -> View {
    // SAFETY: the caller's.
    let copy = unsafe { Copied::of(raw) };
    let keeping = Rc::<Keeping>::default();
    // SAFETY: the caller's.
    let view = unsafe { tree_view(raw, composed, Some(keeping.clone())) };
    let animated = animates();
    // The runtime its named elements are on: the interface shown's.
    let on = animated
        .then(crate::native::areas::reactive::shown)
        .flatten()
        .map(|shown| crate::registry::made_signal(&shown.runtime));
    keep(view, copy, (composed.is_some(), animated), keeping, on)
}

/// `view`, built from `copy` with `built` (owners' mount points, anime's
/// elements), built again in its place as its runtime gains what it was
/// built without: an owner's registry, or an app's first animation. Or
/// at once, if its named elements are on a runtime other than the one it
/// mounts on (`on`'s, its `made_signal`): built as another interface
/// showed (an app's tree for an interface over it), they are its own's.
/// Its components are built again from what they recorded in `keeping`,
/// not by their builds, so what those made (`use_state`…) is the same.
fn keep(
    view: View,
    copy: Copied,
    built: (bool, bool),
    keeping: Rc<Keeping>,
    on: Option<Signal<u32>>,
) -> View {
    if built == (true, true) && on.is_none() {
        return view;
    }
    view.on_mount(move |handle| {
        let Some(mut ui) = handle.ui() else {
            return;
        };
        let made = crate::registry::made_signal(&ui.runtime);
        let mut elsewhere = on.is_some_and(|on| !on.ptr_eq(&made));
        let node = handle.node();
        let mut copy = Some(copy);
        ui.bind(node, move || {
            // Bumped as its runtime's registry is made, or anime's engine.
            if made.get() == 0 && !elsewhere {
                return;
            }
            let Some(mut ui) = handle.ui() else {
                return;
            };
            let composed = composed();
            let now = (composed.is_some(), animates());
            let gained = std::mem::take(&mut elsewhere) || now.0 && !built.0 || now.1 && !built.1;
            if !gained {
                return;
            }
            let Some(copy) = copy.take() else {
                return;
            };
            // The tree's own cleanups, and its components' trees': the
            // build in its place calls them as it goes, not this one (what
            // they let go of, it holds).
            let mut carried = copy.cleanups();
            keeping.cleanups(&mut carried);
            let was = BUILDING.replace(Some(ui.runtime.clone()));
            // SAFETY: the copy's texts, and the caller's states and
            // functions, live as long as the view.
            let again = unsafe { tree_view(&copy.raw(), composed, Some(keeping.pass())) };
            BUILDING.set(was);
            let again = keep(
                again,
                copy,
                (now.0 || built.0, now.1 || built.1),
                keeping.clone(),
                None,
            );
            let runtime = ui.runtime.clone();
            runtime.untracked(|| {
                let mounted = ui.mount(again).node();
                // In the old tree's place among the document's.
                let mut scene = ui.scene.borrow_mut();
                if let Some(parent) = scene.parent(node) {
                    let order: Vec<_> = scene
                        .children(parent)
                        .iter()
                        .filter(|&&child| child != mounted)
                        .map(|&child| if child == node { mounted } else { child })
                        .collect();
                    scene.reorder_children(parent, &order);
                }
                drop(scene);
                let was = CARRIED.replace(carried);
                ui.remove(node);
                CARRIED.set(was);
            });
        });
    })
}

thread_local! {
    /// The runtime a kept tree is built again for, its interface's, while it
    /// is (`building`).
    static BUILDING: std::cell::Cell<Option<zgx::reactive::Runtime>> = const { std::cell::Cell::new(None) };
}
/// The runtime a tree is built for, when not the interface shown's: a kept
/// tree built again for its own (`keep`).
pub(crate) fn building() -> Option<zgx::reactive::Runtime> {
    BUILDING.with(|b| {
        let runtime = b.take();
        b.set(runtime.clone());
        runtime
    })
}

thread_local! {
    /// While a kept tree's first build goes for the one in its place: the
    /// tree's own `on_cleanup` calls and its components' frees, which that
    /// build makes again and calls as it goes (`carried`).
    static CARRIED: std::cell::Cell<Vec<(u64, u64, u64)>> = const { std::cell::Cell::new(Vec::new()) };
}
/// Whether cleanup `call` (function, data, user) goes with a kept tree's
/// build that another took the place of: the data it lets go of is that
/// one's now.
pub(crate) fn carried(call: (u64, u64, u64)) -> bool {
    CARRIED.with(|c| {
        let calls = c.take();
        let found = calls.contains(&call);
        c.set(calls);
        found
    })
}

/// A tree's arrays, its texts copied (what else it points at lives as long
/// as its view).
struct Copied {
    nodes: Box<[RawNode]>,
    props: Box<[RawProp]>,
    kids: Box<[u32]>,
    _text: Box<[u8]>,
}
impl Copied {
    /// # Safety
    /// As [`build`]'s.
    unsafe fn of(raw: &RawTree) -> Self {
        // SAFETY: the caller's.
        let (nodes, props, kids) = unsafe {
            (
                slice(raw.nodes, raw.nodes_len),
                slice(raw.props, raw.props_len),
                slice(raw.kids, raw.kids_len),
            )
        };
        let mut text = Vec::new();
        let mut at = Vec::new();
        for p in props.iter().filter(|p| p.tag == tag::STR) {
            at.push(text.len());
            if p.b != 0 {
                // SAFETY: the caller's: `b` bytes at `a`, copied as they
                // are (what isn't UTF-8 reads as nothing, as before).
                text.extend_from_slice(unsafe {
                    std::slice::from_raw_parts(p.a as usize as *const u8, p.b as usize)
                });
            }
        }
        let text = text.into_boxed_slice();
        let mut props: Box<[RawProp]> = props.into();
        let mut at = at.into_iter();
        for p in props.iter_mut().filter(|p| p.tag == tag::STR) {
            let start = at.next().unwrap_or(0);
            p.a = text[start..].as_ptr() as u64;
        }
        Copied {
            nodes: nodes.into(),
            props,
            kids: kids.into(),
            _text: text,
        }
    }
    /// Its `on_cleanup` calls and what its components free (function,
    /// data, user).
    fn cleanups(&self) -> Vec<(u64, u64, u64)> {
        use areas::reactive::extra::{BUILD_FREE, ON_CLEANUP};
        self.props
            .iter()
            .filter(|p| matches!(p.prop, ON_CLEANUP | BUILD_FREE) && p.tag == tag::FN)
            .map(|p| (p.a, p.b, p.c))
            .collect()
    }
    fn raw(&self) -> RawTree {
        RawTree {
            nodes: self.nodes.as_ptr(),
            nodes_len: self.nodes.len(),
            props: self.props.as_ptr(),
            props_len: self.props.len(),
            kids: self.kids.as_ptr(),
            kids_len: self.kids.len(),
        }
    }
}

/// A tree no hook makes elements of (the thread has no registry, no
/// animation and no ids on): most trees, and every tree of an app that
/// composes nothing. Its nodes of the core's first kinds, without an
/// area's properties, are made as they were before any of those existed
/// (`Plain::made`), each a node's test from `made::<false>`'s path, named
/// or not (a name makes nothing without a hook); any other, with what it
/// holds, goes through `made::<false>` (`Plain::rare`). A C app's build and
/// its lists' rows take only this.
struct Plain<'a> {
    nodes: &'a [RawNode],
    props: &'a [RawProp],
    kids: &'a [u32],
    /// Whether it names an element (`flag::NAMED`), once a named node was
    /// made or a rare node asked (`build` keeps a tree that does): a tree
    /// whose nodes are all plain and unnamed names none.
    named: std::cell::Cell<Option<bool>>,
    /// Where its components record what they build (`Keeping`).
    keeping: Keeps,
}
/// Whether a tree's components record what they build (`Keeping`): a row's
/// never; one [`build`] makes, if it names an element (it is kept); one a
/// recorded component's build wrote, always (its tree is built again with
/// the kept tree holding it).
enum Keeps {
    No,
    IfNamed(std::cell::OnceCell<Rc<Keeping>>),
    Yes(Rc<Keeping>),
}
impl Plain<'_> {
    /// # Safety
    /// As [`build`]'s.
    unsafe fn of(raw: &RawTree, keeping: Keeps) -> Self {
        // SAFETY: the caller's.
        unsafe {
            Plain {
                nodes: slice(raw.nodes, raw.nodes_len),
                props: slice(raw.props, raw.props_len),
                kids: slice(raw.kids, raw.kids_len),
                named: std::cell::Cell::new(None),
                keeping,
            }
        }
    }
    /// # Safety
    /// As [`build`]'s.
    unsafe fn view(&self) -> View {
        match self.nodes.len() {
            0 => div(),
            // SAFETY: the caller's.
            len => unsafe { self.made(len - 1) },
        }
    }
    /// Node `at`'s view, with its children's, as [`made`] makes it.
    ///
    /// # Safety
    /// As [`build`]'s.
    unsafe fn made(&self, at: usize) -> View {
        // SAFETY: the caller's.
        unsafe { self.node(at) }
    }
    /// Node `at`'s view, with its children's, pushed onto `out`: made where
    /// it is pushed, where a view returned and then pushed would move
    /// (hundreds of bytes) twice.
    ///
    /// # Safety
    /// As [`build`]'s.
    #[inline(never)]
    unsafe fn made_into(&self, at: usize, out: &mut Vec<View>) {
        // SAFETY: the caller's.
        out.push(unsafe { self.node(at) });
    }
    /// What [`made`](Self::made) and [`made_into`](Self::made_into) make.
    ///
    /// # Safety
    /// As [`build`]'s.
    #[inline(always)]
    unsafe fn node(&self, at: usize) -> View {
        let (raw, props, kids) = (&self.nodes[at], self.props, self.kids);
        if raw.flags & (flag::AREA | flag::NAMED) != 0 {
            if raw.flags & flag::AREA != 0 {
                // SAFETY: the caller's.
                return unsafe { self.rare(at) };
            }
            // A name, with no hook to give it to, makes nothing more
            // (`made::<false>`'s), but its tree is kept (`build`).
            self.named.set(Some(true));
        }
        let own = props
            .get(raw.props as usize..(raw.props as usize).saturating_add(raw.props_len as usize))
            .unwrap_or(&[]);
        let mut view = match raw.kind {
            kind::ROW => row(),
            kind::DIV => div(),
            // SAFETY: the caller's.
            kind::TEXT => unsafe { text_of(own) },
            kind::BUTTON => button(),
            // SAFETY: the caller's.
            kind::LIST => unsafe { list_of(own) },
            kind::COLUMN => column(),
            // SAFETY: the caller's.
            _ => return unsafe { self.rare(at) },
        };
        if raw.flags & flag::STYLED != 0 {
            // SAFETY: the caller's.
            view = unsafe { styled(view, own) };
        } else {
            // Every style applies as it is read, as `apply_in` applies them,
            // but a transform's parts, which combine, and what single
            // corners refine (the radius or corners) are kept for the end
            // (`apply_whole`).
            let mut whole: smallvec::SmallVec<[(Prop, Lit); 4]> = smallvec::SmallVec::new();
            let mut shaped = false;
            for p in own {
                match p.prop {
                    extra::ON_CLICK if p.tag == tag::FN && p.a != 0 => {
                        // SAFETY: a function of this type, the caller's.
                        let f: Callback =
                            unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
                        let (data, user) =
                            (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                        // SAFETY: the caller's: live as long as the view.
                        view = view.on_click(move || unsafe { f(data, user) });
                    }
                    // Texts, lists' settings and what selectors match: read apart.
                    0xF000.. => {}
                    prop => {
                        if let (Some(&prop), Some(lit)) = (Prop::ALL.get(prop as usize), lit(p)) {
                            if is_transform(prop) {
                                shaped = true;
                                whole.push((prop, lit));
                                continue;
                            }
                            apply(view.styles_mut(), prop, &lit);
                            if is_corner(prop) || matches!(prop, Prop::Rounded | Prop::Corners) {
                                shaped |= is_corner(prop);
                                whole.push((prop, lit));
                            }
                        }
                    }
                }
            }
            if shaped {
                apply_whole(view.styles_mut(), &whole);
            }
        }
        let range = raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize);
        let kids = kids.get(range).unwrap_or(&[]);
        if !kids.is_empty() {
            // Each child made in place in the view's own children: through
            // `child`, the view (hundreds of bytes) would move in and out
            // for each, and a child returned would move again as it's added.
            let into = view.children_mut();
            into.reserve_exact(kids.len());
            for &kid in kids {
                if (kid as usize) < at {
                    // SAFETY: the caller's.
                    unsafe { self.made_into(kid as usize, into) };
                }
            }
        }
        view
    }
    /// Node `at`, of a later kind or with an area's properties, made whole
    /// by `made::<false>`.
    ///
    /// # Safety
    /// As [`build`]'s.
    #[cold]
    #[inline(never)]
    unsafe fn rare(&self, at: usize) -> View {
        if self.named.get().is_none() {
            let named = self.nodes.iter().any(|n| n.flags & flag::NAMED != 0);
            self.named.set(Some(named));
        }
        let keeping = match &self.keeping {
            Keeps::No => None,
            Keeps::IfNamed(keeping) => {
                (self.named.get() == Some(true)).then(|| keeping.get_or_init(Rc::default).clone())
            }
            Keeps::Yes(keeping) => Some(keeping.clone()),
        };
        let tree = Tree {
            nodes: self.nodes,
            props: self.props,
            kids: self.kids,
            composed: None,
            animating: None,
            ids: false,
            keeping,
        };
        // SAFETY: the caller's.
        unsafe { made::<false>(&tree, at) }
    }
}

struct Tree<'a> {
    nodes: &'a [RawNode],
    props: &'a [RawProp],
    kids: &'a [u32],
    /// Whether the thread has a composition registry as it builds (or a
    /// kept tree builds again once its runtime has one): then every element
    /// selectors can name is a mount point (`mount_point`), made through
    /// these.
    composed: Option<&'static Composed>,
    /// What makes its named elements anime's, if the thread animates: read
    /// once a tree, not a node.
    animating: Option<&'static crate::native::areas::anim::anime::Animating>,
    /// Whether an element's `ID` becomes its `View::id` ([`ids_on`]), read
    /// once a tree.
    ids: bool,
    /// Where its components record what they build, if it is kept
    /// (`Keeping`).
    pub(crate) keeping: Option<Rc<Keeping>>,
}

/// What the components of a kept tree (`keep`) built, by node (and by time
/// made in one build, for a node given twice): the tree a component's build
/// wrote the first time, copied, so the tree built again in its place makes
/// that component from it rather than by its build. What the build made
/// (`use_state`, `use_new`, its effects) is then the same, not made anew,
/// and let go of once, as the last build goes.
#[derive(Default)]
pub(crate) struct Keeping {
    slots: std::cell::RefCell<std::collections::BTreeMap<(usize, u32), Rc<Recorded>>>,
    /// How many times each node was made in the build now (`pass`).
    made: std::cell::RefCell<std::collections::BTreeMap<usize, u32>>,
}
/// What one component built (`Keeping`): the tree its build wrote, and what
/// that tree's components built, once it has built.
#[derive(Default)]
pub(crate) struct Recorded(std::cell::RefCell<Option<(Rc<Copied>, Rc<Keeping>)>>);
impl Keeping {
    /// What the component at node `at` built, or will: the one made as
    /// many times before it in the build now as this one was.
    pub(crate) fn slot(&self, at: usize) -> Rc<Recorded> {
        let mut made = self.made.borrow_mut();
        let times = made.entry(at).or_default();
        let key = (at, *times);
        *times += 1;
        self.slots.borrow_mut().entry(key).or_default().clone()
    }
    /// A build of its tree starts (`slot`).
    fn pass(self: &Rc<Self>) -> Rc<Self> {
        self.made.borrow_mut().clear();
        self.clone()
    }
    /// The cleanups of every tree its components built (`Copied::cleanups`).
    fn cleanups(&self, out: &mut Vec<(u64, u64, u64)>) {
        for recorded in self.slots.borrow().values() {
            if let Some((copy, keeping)) = &*recorded.0.borrow() {
                out.extend(copy.cleanups());
                keeping.cleanups(out);
            }
        }
    }
}

/// A kept tree's component's view (`Keeping`): from the tree it recorded,
/// once it has built; else from the tree `write` writes, recorded now.
///
/// # Safety
/// As [`build`]'s, for the tree `write` writes; `recorded`'s states and
/// functions live as long as the view.
pub(crate) unsafe fn recorded(recorded: &Recorded, write: impl FnOnce(&mut RawTree)) -> View {
    let made = recorded.0.borrow().clone();
    let (copy, keeping) = match made {
        Some(made) => made,
        None => {
            let mut out = RawTree::EMPTY;
            write(&mut out);
            // SAFETY: the caller's.
            let made = (
                Rc::new(unsafe { Copied::of(&out) }),
                Rc::<Keeping>::default(),
            );
            *recorded.0.borrow_mut() = Some(made.clone());
            made
        }
    };
    let raw = copy.raw();
    let keeping = keeping.pass();
    if plain() {
        // SAFETY: the copy's texts live as long as `recorded`; the rest, the
        // caller's.
        return unsafe { Plain::of(&raw, Keeps::Yes(keeping)).view() };
    }
    // SAFETY: as above.
    unsafe { tree_view(&raw, composed(), Some(keeping)) }
}
impl Tree<'_> {
    /// Whether a hook makes its elements (owners', anime's, or ids an app
    /// reads): built with `made::<true>`, and without any with
    /// `made::<false>`, which checks for none.
    pub(crate) fn hooked(&self) -> bool {
        self.composed.is_some() || self.animating.is_some() || self.ids
    }
}

thread_local! {
    static IDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether [`ids_on`], [`compose_on`] or [`animate_on`] has been called
    /// on this thread, or a node has provided a value: until then, a tree
    /// builds without asking each (`plain`), and a row without asking what
    /// it was given (`row_view`).
    static HOOKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// From now on, on this thread, an element's `ID` becomes its `View::id`,
/// what a menu's `open_over` finds its item by: called as an app first asks
/// for one (Odin's `open_over`), before the tree holding it builds. Until
/// then a named element pays nothing for it.
#[doc(hidden)]
pub fn ids_on() {
    IDS.with(|ids| ids.set(true));
    hooked_on();
}
/// Trees and rows built on this thread from now on ask how they are
/// built (`HOOKED`).
pub(crate) fn hooked_on() {
    HOOKED.with(|hooked| hooked.set(true));
}
/// Whether [`ids_on`] has been called on this thread.
pub(crate) fn ids() -> bool {
    IDS.with(std::cell::Cell::get)
}

/// Node `at`'s view, with its children's: each an earlier node (a later one,
/// or itself, is left out, so no tree is made without end; one given twice
/// is made twice). `COMPOSED`: whether a hook makes its elements
/// (`Tree::hooked`: owners' mount points, anime's elements, ids an app
/// reads), made apart so a tree without any runs none of it.
unsafe fn made<const COMPOSED: bool>(tree: &Tree, at: usize) -> View {
    let (raw, props, kids) = (&tree.nodes[at], tree.props, tree.kids);
    let own = props
        .get(raw.props as usize..(raw.props as usize).saturating_add(raw.props_len as usize))
        .unwrap_or(&[]);
    // One selectors can name: a mount point; a text's passes through
    // native owners' filters (`mount_point`).
    let filtering = match COMPOSED && tree.composed.is_some() {
        true if raw.kind == kind::TEXT => filtering(own),
        true if raw.kind == areas::containers::kind::EACH => list_filtering(own),
        _ => None,
    };
    let mut kids_made = false;
    let mut view = match raw.kind {
        kind::ROW => row(),
        kind::DIV => div(),
        // SAFETY: the caller's.
        kind::TEXT => match (tree.composed, &filtering) {
            // SAFETY: the caller's.
            (Some(composed), Some(filtering)) if COMPOSED => unsafe {
                (composed.text)(own, filtering)
            },
            // SAFETY: the caller's.
            _ => unsafe { text_of(own) },
        },
        kind::BUTTON => button(),
        // SAFETY: the caller's.
        kind::LIST => unsafe { list_of(own) },
        // SAFETY: the caller's.
        kind::INPUT => unsafe { input_of(own) },
        kind::ORIGINAL => return crate::host_views::view(crate::host_views::ORIGINAL),
        // A list selectors can name: its items pass through native
        // owners' filters.
        k if COMPOSED && k == areas::containers::kind::EACH && filtering.is_some() => {
            match (tree.composed, &filtering) {
                // SAFETY: the caller's.
                (Some(composed), Some(filtering)) => unsafe { (composed.each)(own, filtering) },
                _ => column(),
            }
        }
        // SAFETY: the caller's.
        k if k >= kind::AREA => match unsafe { areas::made::<COMPOSED>(tree, at, raw, own) } {
            Some(made) => {
                kids_made = made.kids_made;
                made.view
            }
            None => column(),
        },
        _ => column(),
    };
    if raw.flags & flag::STYLED != 0 {
        // SAFETY: the caller's.
        view = unsafe { styled(view, own) };
    } else {
        // A transform's parts and single corners combine (`apply_in`);
        // every other style applies alone, as it is read.
        let combined = own.iter().any(|p| {
            Prop::ALL
                .get(p.prop as usize)
                .is_some_and(|prop| is_transform(*prop) || is_corner(*prop))
        });
        let mut lits: smallvec::SmallVec<[(Prop, Lit); 8]> = smallvec::SmallVec::new();
        for p in own {
            match p.prop {
                extra::ON_CLICK if p.tag == tag::FN && p.a != 0 => {
                    // SAFETY: a function of this type, the caller's.
                    let f: Callback =
                        unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
                    let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
                    // SAFETY: the caller's: live as long as the view.
                    view = view.on_click(move || unsafe { f(data, user) });
                }
                // Texts, lists' settings and what selectors match: read apart.
                0xF000.. => {}
                prop => {
                    if let (Some(prop), Some(lit)) = (Prop::ALL.get(prop as usize), lit(p)) {
                        if combined {
                            lits.push((*prop, lit));
                        } else {
                            apply(view.styles_mut(), *prop, &lit);
                        }
                    }
                }
            }
        }
        if !lits.is_empty() {
            apply_in(view.styles_mut(), &lits);
        }
    }
    let range = match kids_made {
        true => 0..0,
        false => raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize),
    };
    let kids_given = kids.get(range).unwrap_or(&[]);
    if !kids_given.is_empty() {
        // Added in place: through `child`, the view would move in and out
        // for each.
        let into = view.children_mut();
        into.reserve_exact(kids_given.len());
        for &kid in kids_given {
            if (kid as usize) < at {
                // SAFETY: the caller's.
                into.push(unsafe { made::<COMPOSED>(tree, kid as usize) });
            }
        }
    }
    // After its children: what wraps it (a tooltip) wraps it whole.
    if raw.flags & flag::AREA != 0 {
        // SAFETY: the caller's.
        view = unsafe { areas::apply(view, own, raw.kind) };
    }
    // What `View::id` finds (a menu's `open_over` item), as a script's `id`.
    if COMPOSED && raw.flags & flag::NAMED != 0 && tree.ids {
        // SAFETY: the caller's.
        view = unsafe { with_id(view, own) };
    }
    // What animations find by its ID and classes.
    if COMPOSED
        && raw.flags & flag::NAMED != 0
        && let Some(animating) = tree.animating
    {
        // SAFETY: the caller's.
        view = unsafe { (animating.element)(view, raw, own) };
    }
    if COMPOSED && let Some(composed) = tree.composed {
        // Its children's ids, for what orders them.
        let ids = match raw.flags & flag::NAMED != 0 {
            true => {
                let range = match kids_made {
                    true => 0..0,
                    false => {
                        raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize)
                    }
                };
                let kids = kids
                    .get(range)
                    .unwrap_or(&[])
                    .iter()
                    .filter(|&&kid| (kid as usize) < at);
                // SAFETY: the caller's.
                kids.map(|&kid| unsafe { id_of(tree, kid as usize) })
                    .collect()
            }
            false => Vec::new(),
        };
        // SAFETY: the caller's.
        return unsafe { (composed.selectable)(view, raw, own, filtering, ids) };
    }
    view
}
/// The id of a tree's node `at`, if it has one.
///
/// # Safety
/// As [`build`]'s.
unsafe fn id_of(tree: &Tree, at: usize) -> Option<String> {
    let raw = tree.nodes.get(at)?;
    let own = tree
        .props
        .get(raw.props as usize..(raw.props as usize).saturating_add(raw.props_len as usize))?;
    let id = own
        .iter()
        .find(|p| p.prop == extra::ID && p.tag == tag::STR)?;
    // SAFETY: the caller's.
    Some(unsafe { str_of(id) }.to_owned())
}

/// `view` with its `ID`, if it has one (`View::id`).
///
/// # Safety
/// As [`build`]'s.
#[cold]
#[inline(never)]
unsafe fn with_id(view: View, own: &[RawProp]) -> View {
    match own
        .iter()
        .find(|p| p.prop == extra::ID && p.tag == tag::STR)
    {
        // SAFETY: the caller's.
        Some(p) => view.id(unsafe { str_of(p) }).untargeted(),
        None => view,
    }
}

/// What makes a native tree's named elements mount points: reached through
/// these pointers, which the thread's first registry sets (`compose_on`),
/// so a native app with no owner doesn't link what owners' entries hold
/// (the script engine, which a registry's entries may hold functions of).
pub(crate) struct Composed {
    text: unsafe fn(&[RawProp], &Filtering) -> View,
    each: unsafe fn(&[RawProp], &Filtering) -> View,
    selectable: unsafe fn(View, &RawNode, &[RawProp], Option<Filtering>, KidIds) -> View,
}
static COMPOSED: Composed = Composed {
    text: filtered_text,
    each: areas::containers::each_filtered,
    selectable,
};
thread_local! {
    static COMPOSING: std::cell::Cell<Option<&'static Composed>> =
        const { std::cell::Cell::new(None) };
}
thread_local! {
    static ANIMATING: std::cell::Cell<Option<&'static crate::native::areas::anim::anime::Animating>> =
        const { std::cell::Cell::new(None) };
}
/// Native trees built on this thread from now on make named elements
/// anime's (`areas::anim::anime`): set by an app's first animation, so an
/// app that never animates links none of it.
pub(crate) fn animate_on(animating: &'static crate::native::areas::anim::anime::Animating) {
    ANIMATING.with(|on| on.set(Some(animating)));
    hooked_on();
}
pub(crate) fn animating() -> Option<&'static crate::native::areas::anim::anime::Animating> {
    ANIMATING.with(std::cell::Cell::get)
}
/// Whether trees built now make named elements an engine's: built
/// without one, a tree is built again as it is made (`keep`).
fn animates() -> bool {
    animating().is_some_and(|a| (a.engine)())
}

/// Native trees built on this thread from now on, while it has a registry,
/// make named elements mount points.
pub(crate) fn compose_on() {
    COMPOSING.with(|on| on.set(Some(&COMPOSED)));
    hooked_on();
}
/// How named elements are made, while the thread has a registry.
fn composed() -> Option<&'static Composed> {
    match crate::registry::any() {
        true => COMPOSING.with(std::cell::Cell::get),
        false => None,
    }
}

/// For a text of one literal that selectors can name: where its mount
/// point puts its entries.
#[cold]
#[inline(never)]
fn filtering(own: &[RawProp]) -> Option<Filtering> {
    let named = own
        .iter()
        .any(|p| (extra::ID..=extra::LABEL).contains(&p.prop) && p.tag == tag::STR);
    let mut texts = own.iter().filter(|p| p.prop == extra::TEXT);
    let literal =
        matches!((texts.next(), texts.next()), (Some(only), None) if only.tag == tag::STR);
    (named && literal).then(Filtering::default)
}

/// For a list selectors can name: where its mount point puts its entries,
/// which its items pass through.
#[cold]
#[inline(never)]
fn list_filtering(own: &[RawProp]) -> Option<Filtering> {
    own.iter()
        .any(|p| (extra::ID..=extra::LABEL).contains(&p.prop) && p.tag == tag::STR)
        .then(Filtering::default)
}

/// A text of one literal, passed through the `text` filters native owners
/// add at it, live.
///
/// # Safety
/// As [`text_of`]'s.
#[cold]
#[inline(never)]
unsafe fn filtered_text(own: &[RawProp], filtering: &Filtering) -> View {
    let Some(p) = own.iter().find(|p| p.prop == extra::TEXT) else {
        return text(String::new());
    };
    // SAFETY: the caller's.
    let literal: Rc<str> = unsafe { str_of(p) }.into();
    let filtering = filtering.clone();
    text_signal(move || {
        let value = crate::Value::Str(literal.clone().into());
        let entries = filtering.borrow().clone();
        match entries {
            Some(entries) => filtered(&entries(), crate::node::Filtered::Text, value).to_string(),
            None => literal.to_string(),
        }
    })
}

/// `view`, node `raw`'s, built while the thread has a registry: a mount
/// point if selectors can name it, else as it is.
///
/// # Safety
/// As [`made`]'s.
#[cold]
#[inline(never)]
unsafe fn selectable(
    view: View,
    raw: &RawNode,
    own: &[RawProp],
    filtering: Option<Filtering>,
    kids: KidIds,
) -> View {
    let mut at = Selectable {
        kids,
        ..Selectable::default()
    };
    let mut named = false;
    for p in own.iter().filter(|p| p.tag == tag::STR) {
        // SAFETY: the caller's.
        let text = || unsafe { str_of(p) }.to_owned();
        match p.prop {
            extra::ID => at.id = Some(text()),
            extra::HOOK => at.hook = Some(text()),
            extra::ROLE => at.role = Some(text()),
            extra::LABEL => at.name = Some(text()),
            extra::CLASS => at.classes.push(text()),
            _ => continue,
        }
        named = true;
    }
    if !named {
        return view;
    }
    if at.role.is_none() {
        at.role = match raw.kind {
            kind::BUTTON => Some("button".into()),
            kind::TEXT => Some("text".into()),
            kind::INPUT => Some("textbox".into()),
            _ => None,
        };
    }
    if at.name.is_none() && raw.kind == kind::TEXT {
        let mut texts = own.iter().filter(|p| p.prop == extra::TEXT);
        if let (Some(only), None) = (texts.next(), texts.next())
            && only.tag == tag::STR
        {
            // SAFETY: the caller's.
            at.name = Some(unsafe { str_of(only) }.to_owned());
        }
    }
    use areas::events::extra::{ON_AUX_CLICK, ON_KEY};
    at.gated = own
        .iter()
        .any(|p| (ON_KEY..=ON_AUX_CLICK).contains(&p.prop) && p.tag == tag::FN);
    // What owners add as its first or last child goes in a container's.
    let inside = !matches!(raw.kind, kind::TEXT | kind::LIST | kind::INPUT);
    mount_point(view, Rc::new(at), filtering, inside)
}

/// `view`, calling `p`'s function (an `extra::ON_CLICK`) as it's clicked:
/// `made`'s own arm, for a styled node.
///
/// # Safety
/// As [`made`]'s.
unsafe fn clicked(view: View, p: &RawProp) -> View {
    if p.tag != tag::FN || p.a == 0 {
        return view;
    }
    // SAFETY: a function of this type, the caller's.
    let f: Callback = unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
    let (data, user) = (p.b as usize as *mut c_void, p.c as usize as *mut c_void);
    // SAFETY: the caller's: live as long as the view.
    view.on_click(move || unsafe { f(data, user) })
}

/// How a variant's axis is chosen.
enum Pick {
    Fixed(u16),
    State(Signal<i64>),
}
/// A node's styles where it has interaction styles or a recipe's: its own
/// over the recipe's, chosen once or as states change, as `ui.variants`
/// does for a script's element (`variants::apply`, `lower`'s
/// `reactive_interaction`).
///
/// # Safety
/// As [`made`]'s.
#[cold]
#[inline(never)]
unsafe fn styled(mut view: View, own: &[RawProp]) -> View {
    let mut lits: Vec<(Prop, Lit)> = Vec::new();
    let mut followed: Vec<Followed> = Vec::new();
    let mut slots: [Vec<(Prop, Lit)>; 4] = Default::default();
    let mut menu: Vec<(Prop, Lit)> = Vec::new();
    let mut recipe: Option<Rc<Recipe>> = None;
    let mut picks: smallvec::SmallVec<[(usize, Pick); 4]> = smallvec::SmallVec::new();
    for p in own {
        match p.prop {
            // SAFETY: the caller's.
            extra::ON_CLICK => view = unsafe { clicked(view, p) },
            extra::VARIANT if p.a != 0 => {
                let raw = p.a as usize as *const Recipe;
                // SAFETY: the caller's live handle, counted once more here.
                recipe = Some(unsafe {
                    Rc::increment_strong_count(raw);
                    Rc::from_raw(raw)
                });
            }
            extra::PICK => match p.tag {
                tag::INDEX => picks.push((p.word as usize, Pick::Fixed(p.a as u16))),
                // SAFETY: the caller's.
                tag::STATE_INT => picks.push((p.word as usize, Pick::State(unsafe { held(p.a) }))),
                _ => {}
            },
            extra::FOLLOW if p.tag == tag::FN && p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f = unsafe { std::mem::transmute::<usize, StyleFn>(p.a as usize) };
                followed.push(Followed::Given(called(f, p)));
            }
            0xF000.. => {}
            prop => {
                let Some(prop) = Prop::ALL.get(prop as usize) else {
                    continue;
                };
                // SAFETY: the caller's.
                if p.slot == slot::OWN
                    && let Some(state) = unsafe { Followed::of(*prop, p) }
                {
                    followed.push(state);
                } else if let Some(lit) = lit(p) {
                    match p.slot {
                        slot::OWN => lits.push((*prop, lit)),
                        s @ slot::HOVER..=slot::DISABLED => {
                            slots[usize::from(s - 1)].push((*prop, lit));
                        }
                        slot::CONTEXT_MENU => menu.push((*prop, lit)),
                        _ => {}
                    }
                }
            }
        }
    }
    if !menu.is_empty() {
        view = view.context_menu_style(apply_all(zgx::style::Styles::new(), &menu));
    }
    let following = (!followed.is_empty()).then(|| Following::new(followed, &lits));
    let Some(recipe) = recipe else {
        apply_in(view.styles_mut(), &lits);
        return following_in(interactions(view, slots), following);
    };
    let axes = recipe.axes_len();
    let key = move |picks: &[(usize, Pick)]| -> Box<[u16]> {
        let mut key = vec![0u16; axes];
        for (axis, pick) in picks {
            if let Some(at) = key.get_mut(*axis) {
                *at = match pick {
                    Pick::Fixed(option) => *option,
                    // Read, so what reads the choice follows it.
                    Pick::State(state) => u16::try_from(state.get()).unwrap_or(0),
                };
            }
        }
        key.into()
    };
    if picks.iter().all(|(_, p)| matches!(p, Pick::Fixed(_))) {
        // Chosen once: the recipe's styles under the element's own, as if
        // written out.
        let layer = recipe.resolve(&key(&picks));
        let mut merged = layer.props.clone();
        over(&mut merged, &lits);
        apply_in(view.styles_mut(), &merged);
        let slots = std::array::from_fn(|slot| {
            let mut merged = layer.interaction[slot].clone();
            over(&mut merged, &slots[slot]);
            merged
        });
        return following_in(interactions(view, slots), following);
    }
    // Chosen by states: restyled in place as they change.
    apply_in(view.styles_mut(), &lits);
    let (styles_of, picks) = (recipe.clone(), Rc::new(picks));
    let (own_lits, picks_now) = (lits, picks.clone());
    view = view.reactive_style(move || {
        let layer = styles_of.resolve(&key(&picks_now));
        let mut merged: Vec<(Prop, Lit)> = layer
            .props
            .iter()
            .filter(|(p, _)| !own_lits.iter().any(|(q, _)| covers(*q, *p)))
            .cloned()
            .collect();
        over(&mut merged, &own_lits);
        if let Some(following) = &following {
            over(&mut merged, &following.now());
        }
        apply_all(zgx::style::Styles::new(), &merged)
    });
    let mut last: Option<Box<[u16]>> = None;
    view.reactive_interaction(move || {
        let chosen = key(&picks);
        if last.as_ref() == Some(&chosen) {
            return None;
        }
        let layer = recipe.resolve(&chosen);
        last = Some(chosen);
        Some(std::array::from_fn(|slot| {
            let mut lits = layer.interaction[slot].clone();
            over(&mut lits, &slots[slot]);
            (!lits.is_empty()).then(|| apply_all(zgx::style::Styles::new(), &lits))
        }))
    })
}

/// A style that follows a state: its property's value read as it changes
/// (a number, a colour as `0xRRGGBBAA` or below 0 for none, a switch, a
/// text), or a [`StyleFn`]'s property and value.
enum Followed {
    Num(Prop, Signal<f64>),
    F32(Prop, Signal<f32>),
    Int(Prop, Signal<i64>),
    Bool(Prop, Signal<bool>),
    Str(Prop, Signal<String>),
    Given(Called<StyleFn>),
}
impl Followed {
    /// `p`, a style `prop`'s, if it gives a state.
    ///
    /// # Safety
    /// As [`made`]'s.
    unsafe fn of(prop: Prop, p: &RawProp) -> Option<Self> {
        if p.a == 0 {
            return None;
        }
        // SAFETY (each): the caller's.
        Some(match p.tag {
            tag::STATE_NUM => Self::Num(prop, unsafe { held(p.a) }),
            tag::STATE_F32 => Self::F32(prop, unsafe { held(p.a) }),
            tag::STATE_INT => Self::Int(prop, unsafe { held(p.a) }),
            tag::STATE_BOOL => Self::Bool(prop, unsafe { held(p.a) }),
            tag::STATE_STR => Self::Str(prop, unsafe { held(p.a) }),
            _ => return None,
        })
    }
    /// Its property and value now, followed (none: unset).
    fn now(&self) -> Option<(Prop, Lit)> {
        Some(match self {
            Self::Num(prop, s) => (*prop, Lit::Num(s.get() as f32)),
            Self::F32(prop, s) => (*prop, Lit::Num(s.get())),
            Self::Int(prop, s) => {
                let n = s.get();
                match prop.ty() {
                    crate::node::Ty::Color if n < 0 => return None,
                    crate::node::Ty::Color => {
                        let [r, g, b, a] = (n as u32).to_be_bytes();
                        (*prop, Lit::Color(Color(r, g, b, a)))
                    }
                    _ => (*prop, Lit::Num(n as f32)),
                }
            }
            Self::Bool(prop, s) => (*prop, Lit::Bool(s.get())),
            Self::Str(prop, s) => (*prop, s.with(|text| Lit::Str(text.as_str().into()))),
            Self::Given((f, data, user)) => {
                let mut out = RawProp {
                    prop: u16::MAX,
                    tag: 0,
                    slot: 0,
                    word: 0,
                    a: 0,
                    b: 0,
                    c: 0,
                };
                // SAFETY: the caller's: live as long as the view; its text
                // lent until it is asked again, read here.
                unsafe { (*f)(*data, *user, &mut out) };
                (*Prop::ALL.get(usize::from(out.prop))?, lit(&out)?)
            }
        })
    }
}
/// A node's followed styles, and the literal ones they set together with
/// (a transform's parts, corners: each set whole).
struct Following {
    fixed: Vec<(Prop, Lit)>,
    followed: Vec<Followed>,
}
impl Following {
    fn new(followed: Vec<Followed>, lits: &[(Prop, Lit)]) -> Rc<Self> {
        let whole = |prop: Prop| is_transform(prop) || is_corner(prop);
        let joined = followed.iter().any(|f| match f {
            Followed::Num(p, _)
            | Followed::F32(p, _)
            | Followed::Int(p, _)
            | Followed::Bool(p, _)
            | Followed::Str(p, _) => whole(*p),
            Followed::Given(_) => true,
        });
        let fixed = match joined {
            true => lits.iter().filter(|(p, _)| whole(*p)).cloned().collect(),
            false => Vec::new(),
        };
        Rc::new(Self { fixed, followed })
    }
    /// Its styles now, read as they change.
    fn now(&self) -> Vec<(Prop, Lit)> {
        let mut lits = self.fixed.clone();
        let now: Vec<(Prop, Lit)> = self.followed.iter().filter_map(Followed::now).collect();
        over(&mut lits, &now);
        lits
    }
}
/// `view` restyled in place as its followed styles' states change.
fn following_in(view: View, following: Option<Rc<Following>>) -> View {
    match following {
        Some(following) => {
            view.reactive_style(move || apply_all(zgx::style::Styles::new(), &following.now()))
        }
        None => view,
    }
}

/// The hover, press, focus and disabled styles, each where it sets any.
fn interactions(mut view: View, slots: [Vec<(Prop, Lit)>; 4]) -> View {
    for (at, lits) in slots.into_iter().enumerate() {
        if lits.is_empty() {
            continue;
        }
        let style = move |s: zgx::style::Styles| apply_all(s, &lits);
        view = match at {
            0 => view.hover(style),
            1 => view.active(style),
            2 => view.focus(style),
            _ => view.disabled_style(style),
        };
    }
    view
}

pub(crate) fn lit(p: &RawProp) -> Option<Lit> {
    Some(match p.tag {
        tag::NUM => Lit::Num(f64::from_bits(p.a) as f32),
        tag::PERCENT => Lit::Len(Length::Percent(f64::from_bits(p.a) as f32)),
        tag::COLOR => {
            let [r, g, b, a] = p.word.to_be_bytes();
            Lit::Color(Color(r, g, b, a))
        }
        tag::TOKEN => Lit::Token(token(p.word)?),
        tag::BOOL => Lit::Bool(p.word != 0),
        tag::WORD => {
            thread_local! {
                static MADE: Vec<Lit> = WORDS.iter().map(|w| Lit::Str((*w).into())).collect();
            }
            return MADE.with(|made| made.get(p.word as usize).cloned());
        }
        tag::STR | tag::PAIR..=tag::SHADOWS | tag::LAYERS => return rare_lit(p),
        _ => return None,
    })
}
/// A style's text (`cursor = "pointer"`, `cols = "1fr 2fr"`), checked as
/// it lowers as a script's is, a pair, or four numbers. Out of line: a
/// tree's numbers and words never come this way.
#[cold]
#[inline(never)]
fn rare_lit(p: &RawProp) -> Option<Lit> {
    let half = |w: u64, high: bool| f32::from_bits(if high { (w >> 32) as u32 } else { w as u32 });
    Some(match p.tag {
        // SAFETY: the caller's: a tree's text, live while it builds.
        tag::STR => match unsafe { str_of(p) } {
            // A length's `"auto"` (`m("auto")`), as a script's lowers.
            "auto"
                if Prop::ALL
                    .get(usize::from(p.prop))
                    .is_some_and(|prop| prop.ty() == Ty::Len) =>
            {
                Lit::Len(Length::Auto)
            }
            text => Lit::Str(text.into()),
        },
        tag::PAIR => Lit::Pair(f64::from_bits(p.a) as f32, f64::from_bits(p.b) as f32),
        tag::CORNERS => Lit::Corners(zgx::decoration::Corners {
            top_left: half(p.a, false),
            top_right: half(p.a, true),
            bottom_right: half(p.b, false),
            bottom_left: half(p.b, true),
        }),
        // SAFETY: the caller's: the tree's arrays, live while it builds.
        tag::GRADIENT | tag::RADIAL => return unsafe { gradient_lit(p) },
        // SAFETY: as the gradients'.
        tag::LAYERS => return unsafe { layers_lit(p) },
        tag::SHADOWS if p.a != 0 => {
            // SAFETY: as the gradients'.
            let raw = unsafe {
                std::slice::from_raw_parts(p.a as usize as *const RawShadow, p.b as usize)
            };
            Lit::Shadows(
                raw.iter()
                    .map(|s| zgx::scene::BoxShadow {
                        color: rgba(s.rgba),
                        offset: zgx::scene::Transform { x: s.x, y: s.y },
                        // CSS's blur radius is twice the Gaussian sigma zgx
                        // takes, as a script's.
                        blur_radius: s.blur / 2.,
                        spread: s.spread,
                    })
                    .collect::<Vec<_>>()
                    .into(),
            )
        }
        _ => return None,
    })
}
fn rgba(word: u32) -> Color {
    let [r, g, b, a] = word.to_be_bytes();
    Color(r, g, b, a)
}
/// Background layers as a script's (`bg_layers`): a layer neither a
/// gradient nor an image left out, a property CSS wouldn't take unset.
///
/// # Safety
/// `p`'s layers, and their stops and texts, are live.
unsafe fn layers_lit(p: &RawProp) -> Option<Lit> {
    use crate::node::{LayerLit, LayerSource};
    use zgx::decoration::{
        BackgroundAttachment, BackgroundBox, BackgroundPosition, BackgroundRepeat, BackgroundSize,
        CssBackground,
    };
    if p.a == 0 {
        return None;
    }
    // SAFETY: the caller's.
    let raw = unsafe {
        std::slice::from_raw_parts(p.a as usize as *const RawBackgroundLayer, p.b as usize)
    };
    // SAFETY: the caller's.
    let text = |s: RawStr| Some(unsafe { s.text() }).filter(|t| !t.is_empty());
    let layers: Vec<LayerLit> = raw
        .iter()
        .filter_map(|layer| {
            let paint = match (layer.stop_count, text(layer.bg_image)) {
                (2.., _) if !layer.stops.is_null() => {
                    // SAFETY: the caller's.
                    let stops =
                        unsafe { std::slice::from_raw_parts(layer.stops, layer.stop_count) };
                    LayerSource::Linear(
                        // CSS angles (0 points up, clockwise); zgx's are
                        // clockwise from +x.
                        (layer.angle - 90.).to_radians(),
                        stops
                            .iter()
                            .map(|s| zgx::canvas::GradientStop {
                                offset: s.offset,
                                color: rgba(s.rgba),
                            })
                            .collect::<Vec<_>>()
                            .into(),
                    )
                }
                (_, Some(path)) => LayerSource::Path(path.into()),
                _ => return None,
            };
            Some(LayerLit {
                paint,
                css: CssBackground {
                    clip: text(layer.bg_clip).and_then(BackgroundBox::parse),
                    origin: text(layer.bg_origin).and_then(BackgroundBox::parse),
                    size: text(layer.bg_size).and_then(BackgroundSize::parse),
                    position: text(layer.bg_position).and_then(BackgroundPosition::parse),
                    repeat: text(layer.bg_repeat).and_then(BackgroundRepeat::parse),
                    attachment: text(layer.bg_attachment).and_then(BackgroundAttachment::parse),
                },
            })
        })
        .collect();
    Some(Lit::Gradient(std::sync::Arc::new(
        crate::node::GradientLit::Layers(layers.into()),
    )))
}
/// A linear or radial gradient as a script's (`node::lit`): two stops at
/// least, a radial's two or three.
///
/// # Safety
/// `p`'s stops (and a radial's centre) are live.
unsafe fn gradient_lit(p: &RawProp) -> Option<Lit> {
    use crate::node::{GradientLit, RadialLit};
    use zgx::canvas::GradientStop;
    if p.a == 0 || p.b < 2 {
        return None;
    }
    // SAFETY: the caller's.
    let raw = unsafe { std::slice::from_raw_parts(p.a as usize as *const RawStop, p.b as usize) };
    let stops: Vec<GradientStop> = raw
        .iter()
        .map(|s| GradientStop {
            offset: s.offset,
            color: rgba(s.rgba),
        })
        .collect();
    let gradient = match p.tag {
        // CSS angles (0 points up, clockwise); zgx's are clockwise from +x.
        tag::GRADIENT => {
            GradientLit::Linear((f32::from_bits(p.word) - 90.).to_radians(), stops.into())
        }
        _ => {
            let [cx, cy, radius] = match p.c {
                0 => [0.5, 0.5, 1.],
                // SAFETY: the caller's.
                c => unsafe { *(c as usize as *const [f32; 3]) },
            };
            let stops = match <[GradientStop; 2]>::try_from(stops) {
                Ok(two) => two.into(),
                Err(three) => <[GradientStop; 3]>::try_from(three).ok()?.into(),
            };
            GradientLit::Radial(RadialLit {
                center: (cx, cy),
                radius,
                stops,
            })
        }
    };
    Some(Lit::Gradient(std::sync::Arc::new(gradient)))
}

/// What a text node shows: its literal, or its parts with the states among
/// them followed. Inlined into both builds of [`made`], as it was into
/// the one before owners (out of line, it cost a no-owner tree's texts
/// ~60 instructions each).
#[inline(always)]
unsafe fn text_of(own: &[RawProp]) -> View {
    enum Part {
        Str(Box<str>),
        Int(Signal<i64>),
        Num(Signal<f64>),
        Text(Signal<String>),
    }
    let mut texts = own.iter().filter(|p| p.prop == extra::TEXT);
    // Most texts are one literal: copied once, as a Rust app's `text` is.
    if let (Some(only), None) = (texts.clone().next(), texts.clone().nth(1))
        && only.tag == tag::STR
    {
        // SAFETY: the caller's.
        return zgx::compose::text_str(unsafe { str_of(only) });
    }
    let mut parts = Vec::new();
    for p in texts.by_ref() {
        parts.push(match p.tag {
            // SAFETY: the caller's: UTF-8 at `a`, `b` long, live for the call.
            tag::STR => Part::Str(unsafe { str_of(p) }.into()),
            // SAFETY: the caller's.
            tag::STATE_INT => Part::Int(unsafe { held(p.a) }),
            // SAFETY: the caller's.
            tag::STATE_NUM => Part::Num(unsafe { held(p.a) }),
            // SAFETY: the caller's.
            tag::STATE_STR => Part::Text(unsafe { held(p.a) }),
            _ => continue,
        });
    }
    match parts.as_slice() {
        [] => text(String::new()),
        _ => {
            // Room for the literals and a number or two: one allocation an
            // update, as `format!` makes.
            let room = parts
                .iter()
                .map(|p| match p {
                    Part::Str(s) => s.len(),
                    _ => 20,
                })
                .sum();
            text_signal(move || {
                use std::fmt::Write;
                let mut out = String::with_capacity(room);
                for part in &parts {
                    match part {
                        Part::Str(s) => out.push_str(s),
                        Part::Int(n) => {
                            let _ = write!(out, "{}", n.get());
                        }
                        // As a script's number shows.
                        Part::Num(n) => {
                            let _ = write!(out, "{}", crate::Value::Num(n.get()));
                        }
                        Part::Text(t) => pushed(&mut out, t),
                    }
                }
                out
            })
        }
    }
}

/// `t`'s text pushed onto `out`: a text's string state, out of the
/// closure joining its parts, which costs a text of numbers what it did.
#[inline(never)]
fn pushed(out: &mut String, t: &Signal<String>) {
    t.with(|t| out.push_str(t));
}

unsafe fn str_of<'a>(p: &RawProp) -> &'a str {
    if p.b == 0 {
        return "";
    }
    // SAFETY: the caller's.
    let bytes = unsafe { std::slice::from_raw_parts(p.a as usize as *const u8, p.b as usize) };
    utf8(bytes)
}

/// `bytes` as text, empty if they are not UTF-8. Checked: a tree's strings
/// are the caller's bytes (Odin's `string` promises none). ASCII, as most
/// are, is told by its words' high bits, eight bytes at a time and a
/// vector's worth when longer: core's check, a byte's work per byte on
/// these lengths, costs a list's row of texts ~2.5 times as much.
#[inline]
pub(crate) fn utf8(bytes: &[u8]) -> &str {
    if ascii(bytes) {
        // SAFETY: ASCII is UTF-8.
        unsafe { std::str::from_utf8_unchecked(bytes) }
    } else {
        std::str::from_utf8(bytes).unwrap_or("")
    }
}

/// Whether every byte is ASCII: the high bits of all its words, the last
/// read from its end (overlapping the one before), together.
#[inline]
fn ascii(bytes: &[u8]) -> bool {
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let n = bytes.len();
    if n < 8 {
        let word = |at: usize| {
            u32::from_ne_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        return match n {
            4.. => (word(0) | word(n - 4)) & HIGH as u32 == 0,
            _ => bytes.iter().fold(0, |all, b| all | b) < 0x80,
        };
    }
    let (words, _) = bytes.as_chunks::<8>();
    let last = u64::from_ne_bytes(bytes[n - 8..].try_into().expect("eight bytes"));
    words
        .iter()
        .fold(last, |all, w| all | u64::from_ne_bytes(*w))
        & HIGH
        == 0
}

/// An input's view, from its `INPUT_VALUE`, `PLACEHOLDER`, `MULTILINE`,
/// `LABEL` and `ON_SUBMIT` properties: zgx's editor, as a script's
/// `ui.input` lowers to, so selection, undo, the clipboard and input
/// methods are its. Without a value, its text is a state of its own.
///
/// # Safety
/// As [`made`]'s.
#[cold]
#[inline(never)]
unsafe fn input_of(own: &[RawProp]) -> View {
    enum Placeholder {
        Fixed(String),
        State(Signal<String>),
    }
    let (mut value, mut label, mut multiline) = (None, String::new(), false);
    let (mut placeholder, mut submit) = (None, None);
    let (mut field_value, mut contain) = (None, false);
    // SAFETY: the caller's.
    let editor = unsafe { areas::editor(own) };
    for p in own {
        match (p.prop, p.tag) {
            // SAFETY: the caller's.
            (extra::INPUT_VALUE, tag::STATE_STR) => {
                value = Some(EditorValue::String(unsafe { held(p.a) }))
            }
            // SAFETY: the caller's.
            (extra::INPUT_VALUE, tag::STATE_TEXT) => {
                value = Some(EditorValue::Text(unsafe { held(p.a) }))
            }
            // SAFETY: the caller's.
            (extra::LABEL, tag::STR) => label = unsafe { str_of(p) }.to_owned(),
            (extra::MULTILINE, tag::BOOL) => multiline = p.word != 0,
            (extra::PLACEHOLDER, tag::STR) => {
                // SAFETY: the caller's.
                placeholder = Some(Placeholder::Fixed(unsafe { str_of(p) }.to_owned()));
            }
            (extra::PLACEHOLDER, tag::STATE_STR) => {
                // SAFETY: the caller's.
                placeholder = Some(Placeholder::State(unsafe { held(p.a) }));
            }
            // A form's field, its value a text state: bound unless a value
            // is given (`areas::controls` hears the rest).
            (areas::controls::extra::FIELD, tag::INDEX) if p.a != 0 => {
                // SAFETY: the caller's: a field, live as long as the view.
                let field = unsafe { &*(p.a as usize as *const areas::controls::RawFormField) };
                if field.value_tag == tag::STATE_STR && !field.value.is_null() {
                    // SAFETY: the caller's.
                    let value = unsafe { held::<String>(field.value as usize as u64) };
                    field_value = Some(EditorValue::String(value));
                }
            }
            (extra::ON_SUBMIT, tag::FN) if p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: SubmitFn = unsafe { std::mem::transmute::<usize, SubmitFn>(p.a as usize) };
                submit = Some(called(f, p));
            }
            // A scroll's `overscroll_contain`: a text area keeps its
            // gesture as one does.
            (areas::containers::extra::SCROLL_CONTAIN, tag::BOOL) => contain = p.word != 0,
            _ => {}
        }
    }
    let value = value.or(field_value);
    let made = move |value: EditorValue| {
        let mut view = zgx::compose::editor_view(label, value.clone(), multiline);
        match placeholder {
            Some(Placeholder::Fixed(text)) => view = view.placeholder(text),
            Some(Placeholder::State(text)) => view = view.placeholder_when(move || text.get()),
            None => {}
        }
        if let Some((f, data, user)) = submit {
            view = crate::lower::on_submit(view, multiline, value, move |text| {
                // SAFETY: the caller's: live as long as the view.
                unsafe { f(data, user, text.as_ptr(), text.len()) }
            });
        }
        if contain {
            view = view.overscroll_contain();
        }
        view
    };
    match (value, editor) {
        (value, Some(editor)) => component(move |cx| {
            let value = value.unwrap_or_else(|| cx.state(String::new()).into());
            editor.build(cx, value, Box::new(made))
        }),
        (Some(value), None) => made(value),
        (None, None) => component(move |cx| made(cx.state(String::new()).into())),
    }
}

/// A virtual list's view, from its `LIST_*` properties.
unsafe fn list_of(own: &[RawProp]) -> View {
    let (mut count, mut height, mut overscan, mut offset, mut row) = (None, 20., 2, None, None);
    let mut count_state = None;
    let (mut measured, mut follow, mut keys, mut keyed) = (false, false, None, None);
    for p in own {
        match (p.prop, p.tag) {
            (extra::LIST_COUNT, tag::NUM) => count = Some(f64::from_bits(p.a) as usize),
            // SAFETY: the caller's.
            (extra::LIST_COUNT, tag::STATE_INT) => count_state = Some(unsafe { held::<i64>(p.a) }),
            (extra::LIST_ROW_HEIGHT, tag::NUM) => height = f64::from_bits(p.a) as f32,
            (extra::LIST_OVERSCAN, tag::NUM) => overscan = f64::from_bits(p.a) as usize,
            // SAFETY: the caller's.
            (extra::LIST_OFFSET, tag::STATE_F32) => offset = Some(unsafe { held::<f32>(p.a) }),
            (extra::LIST_ROW, tag::FN) if p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: RowFn = unsafe { std::mem::transmute::<usize, RowFn>(p.a as usize) };
                row = Some(called(f, p));
            }
            (extra::LIST_MEASURED, tag::BOOL) => measured = p.word != 0,
            (extra::LIST_FOLLOW, tag::BOOL) => follow = p.word != 0,
            (extra::LIST_KEYS, tag::FN) if p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: KeysFn = unsafe { std::mem::transmute::<usize, KeysFn>(p.a as usize) };
                keys = Some(called(f, p));
            }
            (extra::LIST_KEYED_ROW, tag::FN) if p.a != 0 => {
                // SAFETY: a function of this type, the caller's.
                let f: KeyedRowFn =
                    unsafe { std::mem::transmute::<usize, KeyedRowFn>(p.a as usize) };
                keyed = Some(called(f, p));
            }
            _ => {}
        }
    }
    let Some(offset) = offset else {
        return column();
    };
    if !(height.is_finite() && height > 0.) {
        return column();
    }
    let fixed = count.unwrap_or(0);
    let count = move || match &count_state {
        Some(state) => state.get().max(0) as usize,
        None => fixed,
    };
    if measured || keys.is_some() {
        let rows = Rows {
            measured,
            follow,
            keys,
            keyed,
            row,
        };
        // SAFETY: the caller's.
        return unsafe { rows.list(offset, height, overscan, count) };
    }
    let Some((f, data, user)) = row else {
        return column();
    };
    virtual_list(
        offset,
        height,
        overscan,
        count,
        |index| index,
        move |_, index, cx| {
            // SAFETY: the caller's: a whole tree written, or none.
            unsafe { row_view(cx, |out| f(data, user, index as u64, out)) }
        },
    )
}

/// A function the interface calls, and the words it calls it with.
type Called<F> = (F, *mut c_void, *mut c_void);
fn called<F>(f: F, p: &RawProp) -> Called<F> {
    (f, p.b as usize as *mut c_void, p.c as usize as *mut c_void)
}

/// A measured list by place: its heights as many as its rows (`count`).
fn by_place(
    heights: impl FnOnce(&mut Context) -> VariableHeights + 'static,
    count: impl Fn() -> usize + 'static,
    offset: Signal<f32>,
    overscan: usize,
    row: impl FnMut(Signal<usize>, usize, &mut Context) -> View + 'static,
) -> View {
    component(move |cx| {
        let rows = heights(cx);
        let resized = rows.clone();
        cx.retain(cx.runtime().effect(move || {
            let _ = resized.resize(count());
        }));
        measured_virtual_list(offset, rows, overscan, |i| i, row)
    })
}

/// A list's rows where they are measured or keyed.
struct Rows {
    measured: bool,
    follow: bool,
    keys: Option<Called<KeysFn>>,
    keyed: Option<Called<KeyedRowFn>>,
    row: Option<Called<RowFn>>,
}
impl Rows {
    /// The list: keyed rows (`keys`, made by `keyed`) or rows by place
    /// (`row`), of fixed height or measured (`height` their estimate), as
    /// lower.rs makes a script's `ui.list`.
    ///
    /// # Safety
    /// As [`list_of`]'s: the functions and their data live as long as the
    /// view.
    #[cold]
    #[inline(never)]
    unsafe fn list(
        self,
        offset: Signal<f32>,
        height: f32,
        overscan: usize,
        count: impl Fn() -> usize + Clone + 'static,
    ) -> View {
        let Rows {
            measured,
            follow,
            keys,
            keyed,
            row,
        } = self;
        let heights = move |cx: &mut Context| {
            // `height` is the estimate of a row not yet mounted.
            let heights = VariableHeights::new(&cx.runtime(), 0, height);
            if follow {
                heights.anchor_end()
            } else {
                heights
            }
        };
        let Some((keys, data, user)) = keys else {
            let (Some((f, row_data, row_user)), true) = (row, measured) else {
                return column();
            };
            // Without a second word (the bindings' rows with no data) the
            // row's closure is the two words it was: a third moved what it
            // is boxed in across one of glibc's size classes, and every
            // later allocation with it (+0.09% in micro-vscroll-variable-c).
            if row_user.is_null() {
                let plain = move |_, index: usize, cx: &mut Context| {
                    // SAFETY: the caller's: a whole tree written, or none.
                    unsafe {
                        row_view(cx, |out| {
                            f(row_data, std::ptr::null_mut(), index as u64, out)
                        })
                    }
                };
                return by_place(heights, count, offset, overscan, plain);
            }
            let plain = move |_, index: usize, cx: &mut Context| {
                // SAFETY: the caller's: a whole tree written, or none.
                unsafe { row_view(cx, |out| f(row_data, row_user, index as u64, out)) }
            };
            return by_place(heights, count, offset, overscan, plain);
        };
        let Some((f, row_data, row_user)) = keyed else {
            return column();
        };
        // Every row's key, in one call as the count (or what the keys
        // read) changes.
        let known = Rc::new(std::cell::RefCell::new(Vec::<u64>::new()));
        let written = known.clone();
        let fill = move || {
            let n = count();
            let mut keys_now = written.borrow_mut();
            keys_now.clear();
            keys_now.resize(n, 0);
            // SAFETY: the caller's; `n` keys' room.
            unsafe { keys(data, user, n as u64, keys_now.as_mut_ptr()) };
            n
        };
        let made = move |index: Signal<usize>, key: u64, cx: &mut Context| {
            // Its place, as a state the row reads like any other, kept by
            // the effect setting it as long as the row.
            let now = index.with_untracked(|i| *i);
            let shown = cx.runtime().signal(now as i64);
            let set = shown.clone();
            cx.retain(cx.runtime().effect(move || {
                set.set(index.get() as i64);
            }));
            let raw = shown.into_raw();
            // SAFETY: the caller's: a whole tree written, or none; the
            // handle taken back once (the effect's keeps the state).
            let view = unsafe {
                row_view(cx, |out| {
                    f(row_data, row_user, key, now as u64, raw.cast(), out)
                })
            };
            // SAFETY: the handle taken back once.
            drop(unsafe { Signal::<i64>::from_raw(raw) });
            view
        };
        if !measured {
            let at = known.clone();
            return virtual_list(
                offset,
                height,
                overscan,
                fill,
                move |index| {
                    at.borrow()
                        .get(index)
                        .copied()
                        .unwrap_or(u64::MAX - index as u64)
                },
                made,
            );
        }
        // Heights by key, kept as rows move.
        component(move |cx| {
            let rows = heights(cx);
            let keys = move || {
                fill();
                known.borrow().clone()
            };
            // Nothing better than `height` for the rows not yet mounted.
            measured_rows(offset, rows, overscan, keys, |_: &[u64], _| f32::NAN, made)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::utf8;

    /// Every length a word read handles apart (under four, under eight,
    /// a vector's worth and its remainder), with a non-ASCII byte at each
    /// place: valid UTF-8 kept, anything else empty, as core's check says.
    #[test]
    fn text_is_checked_as_cores_check_at_every_length_and_place() {
        for n in 0..70 {
            let ascii: Vec<u8> = (0..n).map(|i| b'a' + (i % 26) as u8).collect();
            assert_eq!(utf8(&ascii).as_bytes(), &ascii[..]);
            for at in 0..n {
                let mut bad = ascii.clone();
                bad[at] = 0xff;
                assert_eq!(utf8(&bad), "", "0xff at {at} of {n}");
                if at + 1 < n {
                    let mut good = ascii.clone();
                    good[at..at + 2].copy_from_slice("é".as_bytes());
                    assert_eq!(utf8(&good), std::str::from_utf8(&good).unwrap());
                }
            }
        }
    }
}
