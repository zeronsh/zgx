//! Internal to zgx: its API is unstable and hidden, for zgx-gpu alone.
//!
//! A path's coverage as Chrome rasters it. `fill` is Skia's analytic
//! anti-aliased fill (`SkScan_AAAPath`), ported: each pixel's coverage worked
//! out from the area of the path over it. `fill_msaa4` and `stroke_msaa4` are
//! Chrome's GPU raster: 4x multisampled (8x in Ganesh's atlas on Windows),
//! each curve flattened and each stroke tessellated as Skia's GPU backends
//! do. `shape_coverage`, `dashed_circle_coverage` and `hairline` are the
//! shapes and thin strokes it covers analytically instead. `no_std`; with
//! `std`, a thread keeps its edge lists from fill to fill.
#![no_std]
#![doc(hidden)]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

mod circle;
mod convex;
mod dash;
mod hairline;
mod msaa;
mod raster;
mod shape;
mod stroke;

use alloc::vec::Vec;

pub use shape::{Shape, Style};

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
/// pixels. A contour opens with a move; a verb after a close opens a new one
/// where the last began; verbs past the last point are left off.
#[doc(hidden)]
pub fn fill(points: &[[f32; 2]], verbs: &[Verb], rule: FillRule) -> Mask {
    raster::fill(points, verbs, rule)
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
    /// Samples a pixel: 4 (Metal, SwiftShader), or 8 (Chrome's Ganesh on
    /// Direct3D 11), at the standard positions.
    pub samples: u8,
    /// Whether the target itself isn't multisampled, only the atlas
    /// (Chrome's Ganesh on Direct3D 11): with no multisampled target to fall
    /// back on, the atlas takes paths of up to 256² pixels rather than 128²,
    /// strokes too (as their outlines' fills), and Ganesh covers a dashed
    /// circle analytically (`dashed_circle_coverage`).
    pub coverage_target: bool,
}

impl Msaa4 {
    /// Chrome on macOS (Metal), as on-screen Chrome on an M5 draws.
    pub const METAL: Self = Self {
        atlas: false,
        subpixel_bits: 0,
        samples: 4,
        coverage_target: false,
    };
    /// Chrome's Ganesh on a GPU (Windows, Linux): the atlas, no snapping.
    pub const GANESH: Self = Self {
        atlas: true,
        subpixel_bits: 0,
        samples: 4,
        coverage_target: false,
    };
    /// Chrome's Ganesh on Direct3D 11 (Windows): 8 samples a pixel.
    pub const D3D11: Self = Self {
        atlas: true,
        subpixel_bits: 0,
        samples: 8,
        coverage_target: true,
    };
    /// Chrome's Ganesh on SwiftShader, as Linux CI's parity baselines draw.
    pub const SWIFTSHADER: Self = Self {
        atlas: true,
        subpixel_bits: 4,
        samples: 4,
        coverage_target: false,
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
        true => msaa::fill_samples(points, verbs, gpu),
        false => msaa::standard(gpu.samples),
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
/// the target's own samples, within `clip` as `fill_msaa4`. `dash` (its
/// intervals, on then off, and its offset) dashes the path first, as Skia's
/// dash path effect does.
#[doc(hidden)]
pub fn stroke_msaa4(
    points: &[[f32; 2]],
    verbs: &[Verb],
    stroke: &Stroke,
    dash: Option<(&[f32], f32)>,
    transform: [f32; 6],
    gpu: Msaa4,
    clip: Option<[i32; 4]>,
) -> Mask {
    stroke::stroke(points, verbs, stroke, dash, transform, gpu, clip)
}

/// `shape` drawn as `style`, mapped by `transform` into device pixels and
/// covered as Chrome covers the shapes it takes as such (a rect, a rounded
/// rect, an oval, a stroked line): by each pixel centre's distance to the
/// edge (a stroked rect, where `gpu`'s target isn't multisampled, as
/// Ganesh's stroked rect op covers it). None where Chrome would draw it as a
/// path.
#[doc(hidden)]
pub fn shape_coverage(
    shape: Shape,
    style: Style,
    transform: [f32; 6],
    gpu: Msaa4,
    clip: Option<[i32; 4]>,
) -> Option<Mask> {
    shape::coverage(shape, style, transform, gpu.coverage_target, clip)
}

/// A circle about `centre`, `radius` in its own units, stroked `width` wide
/// with butt caps and dashed `on` then `off` from `phase` in (its dash of
/// one interval each), mapped by `transform` into device pixels, covered as
/// Chrome's Ganesh covers it: analytically (`ButtCapDashedCircleOp`), each
/// pixel by its distance to the ring's edges and the chord to each dash's
/// end. None where Ganesh would draw it as a path (a transform that isn't a
/// similarity, a stroke as wide as the circle, an empty interval).
#[doc(hidden)]
pub fn dashed_circle_coverage(
    centre: [f32; 2],
    radius: f32,
    width: f32,
    on_off_phase: [f32; 3],
    transform: [f32; 6],
    clip: Option<[i32; 4]>,
) -> Option<Mask> {
    circle::dashed(centre, radius, width, on_off_phase, transform, clip)
}

/// The coverage a stroke `width` wide (its own units) takes under
/// `transform` (sx, ky, kx, sy, tx, ty) as Ganesh's hairline, where it
/// draws one a pixel wide in its place (`SkDrawTreatAsHairline`): None a
/// pixel or wider.
#[doc(hidden)]
pub fn hairline_coverage_of(width: f32, transform: [f32; 6]) -> Option<f32> {
    let [sx, ky, kx, sy, ..] = transform;
    hairline::treat_as_hairline(width, [sx, ky, kx, sy])
}

/// `points` and `verbs` (their own units) stroked as Chrome's Ganesh draws a
/// stroke under a pixel wide on a target that isn't multisampled
/// (`AAHairLinePathRenderer`): a pixel-wide line of `coverage` (as
/// `hairline_coverage_of` gives it), mapped by `transform` into device
/// pixels, within `clip`.
#[doc(hidden)]
pub fn hairline(
    points: &[[f32; 2]],
    verbs: &[Verb],
    transform: [f32; 6],
    coverage: f32,
    clip: Option<[i32; 4]>,
) -> Mask {
    hairline::hairline(points, verbs, transform, coverage, clip)
}

/// `points` and `verbs` (device pixels), convex, filled (`half` None) or
/// stroked `half` a width either side with mitred corners, covered as
/// Chrome's Ganesh covers a convex path on a target that isn't multisampled
/// (`AAConvexPathRenderer`, `AALinearizingConvexPathRenderer`): by each
/// pixel's distance to the outline, within `clip`. None where it would draw
/// it otherwise (not convex; a stroke of more than one closed contour, or
/// with a corner past `miter_limit`).
#[doc(hidden)]
pub fn convex_coverage(
    points: &[[f32; 2]],
    verbs: &[Verb],
    half: Option<f32>,
    miter_limit: f32,
    clip: Option<[i32; 4]>,
) -> Option<Mask> {
    convex::convex(points, verbs, half, miter_limit, clip)
}
