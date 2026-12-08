//! Containers past column, row and div (`ui.overlay`, `ui.grid`, `ui.scroll`, `ui.scroll_x`, `ui.split`, `ui.section`, `ui.separator`) and what shows its children as state changes (`ui.show`, `ui.switch`, `ui.each`, `ui.presence`, `ui.slot`).
//!
//! Kinds `1 * kind::AREA..`, properties `0xF000 + 1 * 0x100..`: this
//! area's own, so it grows without touching another's.
#![allow(unused_imports, unused_variables)]
use super::{Area, Made};
use crate::native::{RawNode, RawProp, Tree};
use zgx::compose::View;

/// This area's number.
pub const AREA_NUMBER: u16 = 1;

pub(super) const AREA: Area = Area {
    name: "containers",
    number: AREA_NUMBER,
    kinds: &[],
    extras: &[],
};

/// This area's kinds.
pub mod kind {}
/// This area's properties.
pub mod extra {}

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
    None
}

/// `view` given one of this area's properties.
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(view: View, p: &RawProp) -> View {
    view
}
