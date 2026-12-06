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
    lower::{apply, apply_in, is_corner, is_transform},
    node::{Lit, Prop},
};
use std::{ffi::c_void, mem::ManuallyDrop};
use zgx::{
    compose::{View, prelude::*},
    layout::Length,
    reactive::Signal,
    scene::Color,
    style::Styled,
    theme::TokenId,
};

/// One node: its kind, where its properties are in the property array and
/// where its children's places (indices of earlier nodes) are in the
/// children array.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawNode {
    pub kind: u16,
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
    pub _pad: u8,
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
    /// What makes a row ([`super::RowFn`]), and its data.
    pub const LIST_ROW: u16 = 0xF006;
    /// What selectors match (`#id`, `.class`, `hook:name`, `role:… "name"`):
    /// carried for the targeting plugins use, read only once one registers.
    pub const ID: u16 = 0xF010;
    pub const CLASS: u16 = 0xF011;
    pub const HOOK: u16 = 0xF012;
    pub const ROLE: u16 = 0xF013;
    pub const LABEL: u16 = 0xF014;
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
/// A list's row `index` (from 0), written into `out`.
pub type RowFn = unsafe extern "C" fn(data: *mut c_void, index: u64, out: *mut RawTree);

/// A handler: called with the two words it was given (`b` and `c`: a
/// binding's own function and the app's data, say).
pub type Callback = unsafe extern "C" fn(data: *mut c_void, user: *mut c_void);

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
    // SAFETY: the caller's.
    let tree = unsafe {
        Tree {
            nodes: slice(raw.nodes, raw.nodes_len),
            props: slice(raw.props, raw.props_len),
            kids: slice(raw.kids, raw.kids_len),
        }
    };
    match tree.nodes.len() {
        0 => div(),
        // SAFETY: the caller's.
        len => unsafe { made(&tree, len - 1) },
    }
}

struct Tree<'a> {
    nodes: &'a [RawNode],
    props: &'a [RawProp],
    kids: &'a [u32],
}

/// Node `at`'s view, with its children's: each an earlier node (a later one,
/// or itself, is left out, so no tree is made without end; one given twice
/// is made twice).
unsafe fn made(tree: &Tree, at: usize) -> View {
    let (raw, props, kids) = (&tree.nodes[at], tree.props, tree.kids);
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
        _ => column(),
    };
    // A transform's parts and single corners combine (`apply_in`); every
    // other style applies alone, as it is read.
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
                let f: Callback = unsafe { std::mem::transmute::<usize, Callback>(p.a as usize) };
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
    let range = raw.kids as usize..(raw.kids as usize).saturating_add(raw.kids_len as usize);
    for &kid in kids.get(range).unwrap_or(&[]) {
        if (kid as usize) < at {
            // SAFETY: the caller's.
            view = view.child(unsafe { made(tree, kid as usize) });
        }
    }
    view
}

fn lit(p: &RawProp) -> Option<Lit> {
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
        _ => return None,
    })
}

/// What a text node shows: its literal, or its parts with the states among
/// them followed.
unsafe fn text_of(own: &[RawProp]) -> View {
    enum Part {
        Str(Box<str>),
        Int(Signal<i64>),
        Num(Signal<f64>),
    }
    let mut texts = own.iter().filter(|p| p.prop == extra::TEXT);
    // Most texts are one literal: copied once, as a Rust app's `text` is.
    if let (Some(only), None) = (texts.clone().next(), texts.clone().nth(1))
        && only.tag == tag::STR
    {
        // SAFETY: the caller's.
        return text(String::from(unsafe { str_of(only) }));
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
                    }
                }
                out
            })
        }
    }
}

unsafe fn str_of<'a>(p: &RawProp) -> &'a str {
    if p.b == 0 {
        return "";
    }
    // SAFETY: the caller's.
    let bytes = unsafe { std::slice::from_raw_parts(p.a as usize as *const u8, p.b as usize) };
    std::str::from_utf8(bytes).unwrap_or("")
}

/// A virtual list's view, from its `LIST_*` properties.
unsafe fn list_of(own: &[RawProp]) -> View {
    let (mut count, mut height, mut overscan, mut offset, mut row) = (None, 20., 2, None, None);
    let mut count_state = None;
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
                row = Some((f, p.b as usize as *mut c_void));
            }
            _ => {}
        }
    }
    let (Some(offset), Some((f, data))) = (offset, row) else {
        return column();
    };
    if !(height.is_finite() && height > 0.) {
        return column();
    }
    let fixed = count.unwrap_or(0);
    virtual_list(
        offset,
        height,
        overscan,
        move || match &count_state {
            Some(state) => state.get().max(0) as usize,
            None => fixed,
        },
        |index| index,
        move |_, index, _| {
            let mut out = RawTree::EMPTY;
            // SAFETY: the caller's: a whole tree written, or none.
            unsafe {
                f(data, index as u64, &mut out);
                build(&out)
            }
        },
    )
}
