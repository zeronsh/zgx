//! zgx's interface past the core's kinds, by area: each area a module of
//! its own, with its kinds, properties and how they're made, so the areas
//! grow apart (the bindings' parity with Luau's API, `bindings/odin/parity`).
//!
//! Area `n`'s kinds are `n * kind::AREA..(n + 1) * kind::AREA`, its
//! properties `0xF000 + n * 0x100..`; a node holding one of its properties
//! has `flag::AREA`. The core's (area 0) stay in `native`.
use super::{RawNode, RawProp, Tree, kind};
use zgx::compose::View;

pub mod anim;
pub mod components;
pub mod containers;
pub mod controls;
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
        containers::AREA_NUMBER => unsafe { containers::made::<COMPOSED>(tree, at, raw, own) },
        events::AREA_NUMBER => unsafe { events::made::<COMPOSED>(tree, at, raw, own) },
        controls::AREA_NUMBER => unsafe { controls::made::<COMPOSED>(tree, at, raw, own) },
        overlays::AREA_NUMBER => unsafe { overlays::made::<COMPOSED>(tree, at, raw, own) },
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
pub(super) unsafe fn apply(mut view: View, own: &[RawProp], kind: u16) -> View {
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
        view = match area {
            anim::AREA_NUMBER => unsafe { anim::apply(view, own) },
            components::AREA_NUMBER => unsafe { components::apply(view, own) },
            containers::AREA_NUMBER => unsafe { containers::apply(view, own) },
            controls::AREA_NUMBER => unsafe { controls::apply(view, own, kind) },
            embed::AREA_NUMBER => unsafe { embed::apply(view, own) },
            events::AREA_NUMBER => unsafe { events::apply(view, own) },
            media::AREA_NUMBER => unsafe { media::apply(view, own) },
            overlays::AREA_NUMBER => unsafe { overlays::apply(view, own) },
            platform::AREA_NUMBER => unsafe { platform::apply(view, own) },
            reactive::AREA_NUMBER => unsafe { reactive::apply(view, own) },
            text::AREA_NUMBER => unsafe { text::apply(view, own) },
            windows::AREA_NUMBER => unsafe { windows::apply(view, own) },
            _ => view,
        };
    }
    view
}
