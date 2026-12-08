//! State past whole numbers, numbers and booleans (text, tables, lists), effects, batches, refs, context, timers and tasks.
//!
//! Kinds `5 * kind::AREA..`, properties `0xF000 + 5 * 0x100..`: this
//! area's own, so it grows without touching another's.
#![allow(unused_imports, unused_variables)]
use super::{Area, Made};
use crate::native::{RawNode, RawProp, Tree};
use zgx::compose::View;

/// This area's number.
pub const AREA_NUMBER: u16 = 5;

pub(super) const AREA: Area = Area {
    name: "reactive",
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

/// `view` given this area's properties among its node's (`own`).
///
/// # Safety
/// As [`crate::native::build`]'s.
pub(super) unsafe fn apply(view: View, own: &[RawProp]) -> View {
    view
}
