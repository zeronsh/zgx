//! Skia's analytic anti-aliased path fill (`SkScan_AAAPath`), ported: a path
//! and a fill rule in, an A8 coverage mask out, each pixel's coverage worked
//! out from the area of the path over it rather than counted from samples
//! (tiny-skia's 4×4 supersampling quantizes an edge's coverage to quarters).
//! `no_std`; with `std`, a thread keeps its edge lists from fill to fill.
#![no_std]
#![doc(hidden)]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

mod msaa;
mod raster;

use alloc::vec::Vec;

/// A path's verbs, each taking the next of its points: a move and a line
/// one, a quadratic two (control, end), a cubic three, a close none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verb {
    Move,
    Line,
    Quad,
    Cubic,
    Close,
}

/// Which parts of a path are inside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FillRule {
    /// Where its contours wind around a point other than zero times.
    #[default]
    NonZero,
    /// Where they wind around it an odd number of times.
    EvenOdd,
}

/// Coverage: `width` × `height` bytes, rows top down, its first pixel at
/// (`left`, `top`) in the path's device pixels (y down). Empty for a path
/// covering nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mask {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// `points` and `verbs` (device pixels, y down) filled by `rule`, anti-aliased
/// as Skia fills a path: the coverage over its bounds, rounded out to whole
/// pixels. A contour opens with a move; a verb after a close opens a new one
/// where the last began; verbs past the last point are left off.
pub fn fill(points: &[[f32; 2]], verbs: &[Verb], rule: FillRule) -> Mask {
    raster::fill(points, verbs, rule)
}

/// `points` and `verbs` filled by `rule` as a GPU draws them with 4×
/// multisampling, as Chrome's GPU raster draws an SVG path: each pixel's
/// coverage is the share of its four samples (at the standard positions)
/// inside, in quarters.
pub fn fill_msaa4(points: &[[f32; 2]], verbs: &[Verb], rule: FillRule) -> Mask {
    msaa::fill(points, verbs, rule)
}
