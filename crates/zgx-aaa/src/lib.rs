//! Internal to zgx: its API is unstable and hidden, for zgx-gpu alone.
//!
//! A path's coverage as Chrome rasters it. `fill` is Skia's analytic
//! anti-aliased fill (`SkScan_AAAPath`), ported: each pixel's coverage worked
//! out from the area of the path over it. `fill_area` covers each pixel by
//! the path's exact area over it, as Chrome's GPU raster covers a rounded box
//! or an oval (font-rs's accumulation, edges where they are, not on quarter
//! pixels). `fill_msaa4` and `stroke_msaa4` are Chrome's GPU raster: 4x
//! multisampled, each curve flattened and each stroke tessellated as Skia's
//! GPU backends do. `no_std`; with `std`, a thread keeps its edge lists and
//! cells from fill to fill.
#![no_std]
#![doc(hidden)]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

mod area;
mod msaa;
mod raster;
mod stroke;

use alloc::vec::Vec;

/// A path's verbs, each taking the next of its points: a move and a line
/// one, a quadratic two (control, end), a cubic three, a close none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub enum Verb {
    Move,
    Line,
    Quad,
    Cubic,
    Close,
}

/// Which parts of a path are inside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[doc(hidden)]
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
#[doc(hidden)]
pub struct Mask {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// `points` and `verbs` (device pixels, y down) filled by `rule`, anti-aliased
/// as Skia fills a path: the coverage over its bounds, rounded out to whole
/// pixels, and cut to `clip` (left, top, right, bottom) if given, only the
/// pixels within it worked out (a clipped mask is the unclipped one's
/// window). A contour opens with a move; a verb after a close opens a new
/// one where the last began; verbs past the last point are left off.
#[doc(hidden)]
pub fn fill(points: &[[f32; 2]], verbs: &[Verb], rule: FillRule, clip: Option<[i32; 4]>) -> Mask {
    raster::fill(points, verbs, rule, clip)
}

/// `points` and `verbs` (device pixels, y down) filled by `rule`, each
/// pixel's coverage the area of the path over it (its curves flattened to
/// within a 400th of a pixel): as Chrome's GPU raster covers a rounded
/// box or a circle analytically, where `fill` (Skia's CPU fill) puts edges
/// on quarter pixels. Over the path's bounds rounded out, cut to `clip`
/// (left, top, right, bottom) if given, only the pixels within it worked
/// out. Where contours cross within a pixel, its winding is their areas
/// summed, folded by `rule`.
#[doc(hidden)]
pub fn fill_area(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    clip: Option<[i32; 4]>,
) -> Mask {
    area::fill_area(points, verbs, rule, clip)
}

/// Which GPU raster `fill_msaa4` and `stroke_msaa4` follow: Chrome's on
/// each, as its 4× multisampled draws of SVG paths were measured
/// (tests/corpus).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[doc(hidden)]
pub struct Msaa4 {
    /// Whether a small fill that isn't convex is drawn through Ganesh's path
    /// atlas, transposed there when that packs it better, so its samples
    /// fall with x and y swapped (Chrome's Ganesh). Chrome on macOS draws
    /// every path on the target.
    pub atlas: bool,
    /// The rasterizer's sub-pixel precision: vertices snap to 1/2^bits of a
    /// pixel, 0 for none. SwiftShader has 4 bits; a GPU's 8 move no sample.
    pub subpixel_bits: u8,
}

impl Msaa4 {
    /// Chrome on macOS (Metal), as on-screen Chrome on an M5 draws.
    pub const METAL: Self = Self {
        atlas: false,
        subpixel_bits: 0,
    };
    /// Chrome's Ganesh on a GPU (Windows, Linux): the atlas, no snapping.
    pub const GANESH: Self = Self {
        atlas: true,
        subpixel_bits: 0,
    };
    /// Chrome's Ganesh on SwiftShader, as Linux CI's parity baselines draw.
    pub const SWIFTSHADER: Self = Self {
        atlas: true,
        subpixel_bits: 4,
    };
}

/// `points` and `verbs` filled by `rule` as Chrome's GPU raster `gpu` fills
/// an SVG path: 4× multisampled, each pixel's coverage the share of its four
/// samples inside (in quarters), its curves flattened as Ganesh flattens
/// them, its samples where the path renderer Chrome picks for it puts them.
/// Only pixels within `clip` (left, top, right, bottom) are worked out.
#[doc(hidden)]
pub fn fill_msaa4(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    gpu: Msaa4,
    clip: Option<[i32; 4]>,
) -> Mask {
    let samples = match gpu.atlas {
        true => msaa::fill_samples(points, verbs),
        false => &msaa::STANDARD_SAMPLES,
    };
    msaa::fill(points, verbs, rule, samples, gpu.subpixel_bits, clip)
}

/// How a stroke ends an open contour.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[doc(hidden)]
pub enum Cap {
    #[default]
    Butt,
    Round,
    Square,
}

/// How a stroke turns a corner.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[doc(hidden)]
pub enum Join {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// A stroke's look, in the path's own units.
#[derive(Clone, Copy, PartialEq, Debug)]
#[doc(hidden)]
pub struct Stroke {
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    /// How far a miter may reach, in widths, before it is beveled.
    pub miter_limit: f32,
}

/// `points` and `verbs` (the path's own units) stroked by `stroke` as
/// Chrome's GPU raster `gpu` strokes an SVG path: tessellated as Skia
/// tessellates a stroke (its curve's parameter and its tangent's angle
/// stepped to a quarter pixel, round caps as whole circles), in the path's
/// units, then mapped by `transform` (sx, ky, kx, sy, tx, ty: x' = sx·x +
/// kx·y + tx, y' = ky·x + sy·y + ty) into device pixels, 4× multisampled on
/// the target's own samples, within `clip` as `fill_msaa4`. Dashes are the
/// caller's: a dashed path in.
#[doc(hidden)]
pub fn stroke_msaa4(
    points: &[[f32; 2]],
    verbs: &[Verb],
    stroke: &Stroke,
    transform: [f32; 6],
    gpu: Msaa4,
    clip: Option<[i32; 4]>,
) -> Mask {
    stroke::stroke(points, verbs, stroke, transform, gpu, clip)
}
