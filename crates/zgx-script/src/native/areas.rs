//! zgx's interface past the core's kinds, by area: each area a module of
//! its own, with its kinds, properties and how they're made, so the areas
//! grow apart (the bindings' parity with Luau's API, `bindings/odin/parity`).
//!
//! Area `n`'s kinds are `n * kind::AREA..(n + 1) * kind::AREA`, its
//! properties `0xF000 + n * 0x100..`; a node holding one of its properties
//! has `flag::AREA`. The core's (area 0) stay in `native`.
use super::{RawNode, RawProp, Tree, kind};
use std::sync::atomic::{AtomicPtr, Ordering};
use zgx::compose::View;

pub mod anim;
pub mod components;
pub mod containers;
pub mod controls;
pub mod editing;
pub mod embed;
pub mod events;
pub mod media;
pub mod overlays;
pub mod platform;
pub mod reactive;
pub mod text;
pub mod windows;

/// An area's names, for the bindings' generated numbers.
#[doc(hidden)]
pub struct Area {
    pub name: &'static str,
    pub number: u16,
    /// Its kinds, by name (`"SCROLL"`).
    pub kinds: &'static [(&'static str, u16)],
    /// Its properties, by name (`"ON_KEY"`).
    pub extras: &'static [(&'static str, u16)],
}

/// Every area, in order.
#[doc(hidden)]
pub const AREAS: &[Area] = &[
    containers::AREA,
    events::AREA,
    controls::AREA,
    overlays::AREA,
    reactive::AREA,
    platform::AREA,
    media::AREA,
    text::AREA,
    anim::AREA,
    windows::AREA,
    components::AREA,
    embed::AREA,
    editing::AREA,
];

/// What an area made of a node: its view, its children to be added after
/// (`kids_made` false) or already in it.
pub(crate) struct Made {
    pub view: View,
    pub kids_made: bool,
}

/// The first kind of area `n`.
#[doc(hidden)]
pub const fn first_kind(n: u16) -> u16 {
    n * kind::AREA
}
/// The first property of area `n`.
#[doc(hidden)]
pub const fn first_extra(n: u16) -> u16 {
    0xF000 + n * 0x100
}

/// An area's entry points, registered as an app first uses the area
/// ([`enable`]): `made` and `apply` reach only areas enabled, so an app
/// links (and its loader relocates) only the areas it uses, not every
/// area's views, closures and state types. zgx-c's `zgx_area_*` enable
/// them; the Odin bindings call those as an area's procs are first used.
struct Entry {
    made: unsafe fn(&Tree, usize, &RawNode, &[RawProp]) -> Option<Made>,
    composed: unsafe fn(&Tree, usize, &RawNode, &[RawProp]) -> Option<Made>,
    apply: unsafe fn(&mut View, &[RawProp], u16),
    /// What an input's properties of this area make of it, read as its
    /// node is (`editing`'s alone).
    editor: unsafe fn(&[RawProp]) -> Option<Box<dyn Editor>>,
}

/// An input's own options past its value, label and placeholder (the
/// `editing` area's): built around the editor its input makes, given the
/// text it edits.
pub(crate) trait Editor {
    /// The input's view: `base` given the text it shows, the options on it.
    fn build(
        self: Box<Self>,
        cx: &mut zgx::compose::Context,
        value: zgx::widgets::EditorValue,
        base: Box<dyn FnOnce(zgx::widgets::EditorValue) -> View>,
    ) -> View;
}

/// An area's `editor`: it has none.
unsafe fn no_editor(_: &[RawProp]) -> Option<Box<dyn Editor>> {
    None
}

impl Entry {
    /// An area's entry points: its views (`made`, both ways) and its
    /// properties (`apply`).
    const fn new(
        made: unsafe fn(&Tree, usize, &RawNode, &[RawProp]) -> Option<Made>,
        composed: unsafe fn(&Tree, usize, &RawNode, &[RawProp]) -> Option<Made>,
        apply: unsafe fn(&mut View, &[RawProp], u16),
    ) -> Self {
        Self {
            made,
            composed,
            apply,
            editor: no_editor,
        }
    }
    /// With what it makes of an input's properties.
    const fn with_editor(
        mut self,
        editor: unsafe fn(&[RawProp]) -> Option<Box<dyn Editor>>,
    ) -> Self {
        self.editor = editor;
        self
    }
}

/// The areas enabled, by number.
static ENABLED: [AtomicPtr<Entry>; 16] = [const { AtomicPtr::new(std::ptr::null_mut()) }; 16];

/// Enables area `n`: its kinds and properties work from now on.
fn enable(n: u16, entry: &'static Entry) {
    ENABLED[usize::from(n)].store(std::ptr::from_ref(entry).cast_mut(), Ordering::Release);
}

/// Area `n`'s entry points, if it is enabled. One not enabled is a
/// binding's mistake (an area's proc that doesn't enable it): loud in a
/// debug build, nothing made in a release one.
fn enabled(n: u16) -> Option<&'static Entry> {
    let entry = ENABLED[usize::from(n)].load(Ordering::Acquire);
    // SAFETY: null, or an `&'static Entry` (`enable`).
    let entry = unsafe { entry.as_ref() };
    debug_assert!(
        entry.is_some(),
        "zgx area {n} used before it was enabled (zgx-c's zgx_area_*)"
    );
    entry
}

/// Enables every area: for hosts and tests that build any kind.
#[doc(hidden)]
pub fn enable_all() {
    containers::enable();
    events::enable();
    controls::enable();
    overlays::enable();
    editing::enable();
    text::enable_markdown();
}

/// What an input's `editing` properties make of it: none when it has none.
/// Its `on_change` (`controls::extra::ON_CHANGE`) is one: it makes the
/// input controlled.
///
/// # Safety
/// As [`super::build`]'s.
#[cold]
#[inline(never)]
pub(super) unsafe fn editor(own: &[RawProp]) -> Option<Box<dyn Editor>> {
    let own_range = first_extra(editing::AREA_NUMBER)..first_extra(editing::AREA_NUMBER + 1);
    if !own
        .iter()
        .any(|p| own_range.contains(&p.prop) || p.prop == controls::extra::ON_CHANGE)
    {
        return None;
    }
    // SAFETY: the caller's.
    unsafe { (enabled(editing::AREA_NUMBER)?.editor)(own) }
}

/// The view of a node whose kind is an area's (`None`: no area's).
///
/// # Safety
/// As [`super::build`]'s.
#[cold]
#[inline(never)]
pub(super) unsafe fn made<const COMPOSED: bool>(
    tree: &Tree,
    at: usize,
    raw: &RawNode,
    own: &[RawProp],
) -> Option<Made> {
    // SAFETY (each): the caller's.
    match raw.kind / kind::AREA {
        n @ (containers::AREA_NUMBER
        | events::AREA_NUMBER
        | controls::AREA_NUMBER
        | overlays::AREA_NUMBER
        | editing::AREA_NUMBER) => {
            let entry = enabled(n)?;
            let made = if COMPOSED { entry.composed } else { entry.made };
            unsafe { made(tree, at, raw, own) }
        }
        reactive::AREA_NUMBER => unsafe { reactive::made::<COMPOSED>(tree, at, raw, own) },
        platform::AREA_NUMBER => unsafe { platform::made::<COMPOSED>(tree, at, raw, own) },
        media::AREA_NUMBER => unsafe { media::made::<COMPOSED>(tree, at, raw, own) },
        text::AREA_NUMBER => unsafe { text::made::<COMPOSED>(tree, at, raw, own) },
        anim::AREA_NUMBER => unsafe { anim::made::<COMPOSED>(tree, at, raw, own) },
        windows::AREA_NUMBER => unsafe { windows::made::<COMPOSED>(tree, at, raw, own) },
        components::AREA_NUMBER => unsafe { components::made::<COMPOSED>(tree, at, raw, own) },
        embed::AREA_NUMBER => unsafe { embed::made::<COMPOSED>(tree, at, raw, own) },
        _ => None,
    }
}

/// `view` given its node's area properties (a node with `flag::AREA`):
/// each area present reads its own, all at once (`own`, the node's
/// properties), so one can join several into one listener.
///
/// # Safety
/// As [`super::build`]'s.
#[cold]
#[inline(never)]
pub(super) unsafe fn apply(view: &mut View, own: &[RawProp], kind: u16) {
    // A sized list gave its list its own properties as it made it
    // (`containers::list_option`): the rest are what wraps it.
    if kind == containers::kind::SIZED_LIST {
        let rest: Vec<RawProp> = own
            .iter()
            .filter(|p| !containers::list_option(p.prop))
            .copied()
            .collect();
        // SAFETY: the caller's.
        return unsafe { apply_props(view, &rest, kind) };
    }
    // SAFETY: the caller's.
    unsafe { apply_props(view, own, kind) }
}

/// Whether making the node (of an area's `kind`) read all its area
/// properties, so [`apply`] would add nothing: asked before a view (hundreds
/// of bytes) is moved through it.
#[inline(always)]
pub(super) fn made_whole(kind: u16, own: &[RawProp]) -> bool {
    kind / super::kind::AREA == containers::AREA_NUMBER && containers::made_whole(kind, own)
}

/// The view passed through a builder in its place
/// ([`crate::lower::moved_through`]): `view.edit(|v| v.focusable(true))`.
/// An area's functions take the view by reference, so a node's few builders
/// cost a copy each, not a move in and out of every call on the way.
pub(super) trait Edit {
    fn edit(&mut self, f: impl FnOnce(View) -> View);
}
impl Edit for View {
    #[inline(always)]
    fn edit(&mut self, f: impl FnOnce(View) -> View) {
        crate::lower::moved_through(self, f);
    }
}

/// Whether a node of `kind` made `view` a virtual list: one itself, or
/// (a measured or keyed list's) the component that builds it, which gives
/// it what is set on it. A list's options reach only these.
pub(super) fn is_list(view: &View, of: u16) -> bool {
    view.is_virtual_list()
        || (matches!(of, kind::LIST | containers::kind::SIZED_LIST) && view.is_component())
}

/// [`apply`], every property of `own` read.
///
/// # Safety
/// As [`super::build`]'s.
pub(super) unsafe fn apply_props(view: &mut View, own: &[RawProp], kind: u16) {
    let mut present = 0u32;
    for p in own {
        if p.prop >= first_extra(1) {
            present |= 1 << ((p.prop - 0xF000) >> 8).min(31);
        }
    }
    for area in 1..32u16 {
        if present & (1 << area) == 0 {
            continue;
        }
        // SAFETY (each): the caller's.
        match area {
            anim::AREA_NUMBER => view.edit(|v| unsafe { anim::apply(v, own) }),
            components::AREA_NUMBER => view.edit(|v| unsafe { components::apply(v, own) }),
            n @ (containers::AREA_NUMBER
            | controls::AREA_NUMBER
            | events::AREA_NUMBER
            | overlays::AREA_NUMBER
            | editing::AREA_NUMBER) => {
                if let Some(entry) = enabled(n) {
                    unsafe { (entry.apply)(view, own, kind) }
                }
            }
            embed::AREA_NUMBER => view.edit(|v| unsafe { embed::apply(v, own) }),
            media::AREA_NUMBER => view.edit(|v| unsafe { media::apply(v, own) }),
            platform::AREA_NUMBER => view.edit(|v| unsafe { platform::apply(v, own) }),
            reactive::AREA_NUMBER => unsafe { reactive::apply(view, own) },
            text::AREA_NUMBER => view.edit(|v| unsafe { text::apply(v, own, kind) }),
            windows::AREA_NUMBER => view.edit(|v| unsafe { windows::apply(v, own) }),
            _ => {}
        }
    }
}
