//! A path's coverage as Chrome's GPU raster draws an SVG path: into a 4×
//! multisampled target, a pixel covering as many quarters as its four
//! samples fall inside the path, the path's curves flattened as Ganesh's
//! tessellation flattens them, its vertices snapped to the rasterizer's
//! sub-pixel steps.
//!
//! Where its samples fall depends on the path renderer Chrome picks. On
//! macOS every path is drawn on the target, at the standard positions. Ganesh
//! (Windows, Linux) draws a convex fill, a stroke, or a fill too large for
//! its atlas on the target too, but any other fill into the atlas first,
//! transposed there when that packs it better, so its samples fall at the
//! standard positions with x and y swapped (`AtlasPathRenderer::
//! onCanDrawPath`, `addPathToAtlas`).
use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{FillRule, Mask, Verb};

/// The standard 4× sample positions (Direct3D's, Metal's, Vulkan's), from a
/// pixel's top-left: one per quarter row, each at its own x.
pub(crate) const STANDARD_SAMPLES: [(f32, f32); 4] = [
    (0.375, 0.125),
    (0.875, 0.375),
    (0.125, 0.625),
    (0.625, 0.875),
];
/// `STANDARD_SAMPLES` with x and y swapped: a path transposed in Ganesh's atlas.
const TRANSPOSED: [(f32, f32); 4] = [
    (0.125, 0.375),
    (0.375, 0.875),
    (0.625, 0.125),
    (0.875, 0.625),
];
/// The atlas's limits with MSAA to fall back on: a side of at most 1024
/// pixels, an area of at most 128² (`kAtlasMaxPathWidth`,
/// `kAtlasMaxPathHeightWithMSAAFallback`).
const ATLAS_SIDE: f32 = 1024.;
const ATLAS_AREA: f32 = 128. * 128.;

/// Which samples a fill of `points` takes: the atlas's, transposed or not,
/// for a fill that isn't convex and fits; the target's otherwise.
pub(crate) fn fill_samples(points: &[[f32; 2]], verbs: &[Verb]) -> &'static [(f32, f32); 4] {
    if crate::raster::is_convex_path(points, verbs) {
        return &STANDARD_SAMPLES;
    }
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in points {
        (l, t, r, b) = (l.min(p[0]), t.min(p[1]), r.max(p[0]), b.max(p[1]));
    }
    let (w, h) = (r.ceil() - l.floor(), b.ceil() - t.floor());
    if !(w > 0. && h > 0. && w <= ATLAS_SIDE && h <= ATLAS_SIDE && w * h <= ATLAS_AREA) {
        return &STANDARD_SAMPLES;
    }
    let (w, h) = (w as u32, h as u32);
    let transposed = match w.next_power_of_two() == h.next_power_of_two() {
        true => w > h,
        false => h > w,
    };
    match transposed {
        true => &TRANSPOSED,
        false => &STANDARD_SAMPLES,
    }
}

/// `points` and `verbs` filled by `rule`, sampled at `samples`, vertices
/// snapped to 1/2^`subpixel_bits` of a pixel (none at 0).
pub(crate) fn fill(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    samples: &[(f32, f32); 4],
    subpixel_bits: u8,
) -> Mask {
    let mut lines = flatten(points, verbs);
    if subpixel_bits > 0 {
        // The rasterizer's fixed point: each vertex to the nearest step.
        let steps = (1u32 << subpixel_bits) as f32;
        for line in &mut lines {
            for v in line {
                *v = (*v * steps).round() / steps;
            }
        }
    }
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &[x0, y0, x1, y1] in &lines {
        l = l.min(x0).min(x1);
        r = r.max(x0).max(x1);
        t = t.min(y0).min(y1);
        b = b.max(y0).max(y1);
    }
    if lines.is_empty() || !(l.is_finite() && t.is_finite() && r.is_finite() && b.is_finite()) {
        return Mask::default();
    }
    let (left, top) = (l.floor() as i32, t.floor() as i32);
    let (width, height) = (r.ceil() as i32 - left, b.ceil() as i32 - top);
    if width <= 0 || height <= 0 || width > u16::MAX as i32 || height > u16::MAX as i32 {
        return Mask::default();
    }
    let mut counts = alloc::vec![0u8; (width * height) as usize];
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for row in 0..height {
        for &(sx, sy) in samples {
            let y = (top + row) as f32 + sy;
            crossings.clear();
            for &[x0, y0, x1, y1] in &lines {
                // Half-open in y, so a vertex on the sample row counts once.
                let (winding, lo, hi) = match y1 > y0 {
                    true => (1, y0, y1),
                    false => (-1, y1, y0),
                };
                if y0 == y1 || y < lo || y >= hi {
                    continue;
                }
                crossings.push((x0 + (y - y0) * (x1 - x0) / (y1 - y0), winding));
            }
            crossings.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut w = 0;
            for pair in 0..crossings.len() {
                let (x, dw) = crossings[pair];
                w += dw;
                let inside = match rule {
                    FillRule::NonZero => w != 0,
                    FillRule::EvenOdd => w & 1 != 0,
                };
                if !inside || pair + 1 == crossings.len() {
                    continue;
                }
                // Pixels whose sample lies in [x, next).
                let next = crossings[pair + 1].0;
                let first = ((x - sx).ceil() as i32 - left).max(0);
                let end = ((next - sx).ceil() as i32 - left).min(width);
                for px in first..end {
                    counts[(row * width + px) as usize] += 1;
                }
            }
        }
    }
    const LEVEL: [u8; 5] = [0, 64, 128, 191, 255];
    let data = counts.iter().map(|&n| LEVEL[n as usize]).collect();
    Mask {
        left,
        top,
        width: width as u32,
        height: height as u32,
        data,
    }
}

/// The path as lines (x0, y0, x1, y1), each contour closed.
fn flatten(points: &[[f32; 2]], verbs: &[Verb]) -> Vec<[f32; 4]> {
    let mut lines = Vec::new();
    let (mut at, mut start, mut last) = (0usize, [0f32; 2], [0f32; 2]);
    let mut open = false;
    let line = |lines: &mut Vec<[f32; 4]>, a: [f32; 2], b: [f32; 2]| {
        if a != b {
            lines.push([a[0], a[1], b[0], b[1]]);
        }
    };
    for verb in verbs {
        let n = match verb {
            Verb::Move | Verb::Line => 1,
            Verb::Quad => 2,
            Verb::Cubic => 3,
            Verb::Close => 0,
        };
        if at + n > points.len() {
            break;
        }
        let p = &points[at..at + n];
        match verb {
            Verb::Move => {
                if open {
                    line(&mut lines, last, start);
                }
                (start, last, open) = (p[0], p[0], true);
            }
            Verb::Line => {
                line(&mut lines, last, p[0]);
                last = p[0];
            }
            Verb::Quad => {
                // As Ganesh writes it: the cubic it is.
                let (a, c, e) = (last, p[0], p[1]);
                let c1 = [
                    a[0] + (c[0] - a[0]) * (2. / 3.),
                    a[1] + (c[1] - a[1]) * (2. / 3.),
                ];
                let c2 = [
                    e[0] + (c[0] - e[0]) * (2. / 3.),
                    e[1] + (c[1] - e[1]) * (2. / 3.),
                ];
                cubic(&mut lines, [a, c1, c2, e]);
                last = e;
            }
            Verb::Cubic => {
                cubic(&mut lines, [last, p[0], p[1], p[2]]);
                last = p[2];
            }
            Verb::Close => {
                if open {
                    line(&mut lines, last, start);
                    last = start;
                    open = false;
                }
            }
        }
        at += n;
    }
    if open {
        line(&mut lines, last, start);
    }
    lines
}

/// Ganesh's precision: lines within a quarter pixel of the curve
/// (`skgpu::tess::kPrecision`).
const PRECISION: f32 = 4.;
/// The most segments a curve is drawn in, as a power of two
/// (`kMaxResolveLevel`): one needing more is chopped first.
const MAX_LEVEL: i32 = 5;

/// `c` as Ganesh's tessellation draws it: chopped into equal parts where
/// Wang's formula wants more than 32 segments (`PatchWriter::writeCubic`),
/// each part in 2^level segments equal in t (the middle-out shader's
/// `wangs_formula_cubic_log2`), lines to `lines`.
fn cubic(lines: &mut Vec<[f32; 4]>, c: [[f32; 2]; 4]) {
    // n⁴ (`cubic_p4`): the larger second difference squared, by the
    // length term's square, (3·2/8)² · precision².
    let n4 = |c: &[[f32; 2]; 4]| {
        let d = |a: [f32; 2], b: [f32; 2], e: [f32; 2]| {
            let (x, y) = (a[0] - 2. * b[0] + e[0], a[1] - 2. * b[1] + e[1]);
            x * x + y * y
        };
        d(c[0], c[1], c[2]).max(d(c[1], c[2], c[3])) * 0.5625 * PRECISION * PRECISION
    };
    let most = (1u32 << MAX_LEVEL) as f32;
    let whole = n4(&c);
    let parts = match whole <= most * most * most * most {
        true => 1,
        false => {
            let cap = 1024f32 * 1024. * 1024. * 1024.;
            (whole.min(cap) / (most * most * most * most))
                .sqrt()
                .sqrt()
                .ceil() as usize
        }
    };
    let mut from = c[0];
    for part in 0..parts {
        let piece = match parts {
            1 => c,
            _ => sub_cubic(
                &c,
                part as f32 / parts as f32,
                (part + 1) as f32 / parts as f32,
            ),
        };
        // ceil(log2(max(n⁴, 1)) / 4), as the shader works it out.
        let level = ((n4(&piece).max(1.).log2() * 0.25).ceil() as i32).clamp(0, MAX_LEVEL);
        let steps = 1u32 << level;
        for k in 1..=steps {
            let to = match k == steps {
                true => piece[3],
                false => at(&piece, k as f32 / steps as f32),
            };
            if from != to {
                lines.push([from[0], from[1], to[0], to[1]]);
            }
            from = to;
        }
    }
}

/// The point at `t` on `c`, by De Casteljau's, as the shader evaluates it.
fn at(c: &[[f32; 2]; 4], t: f32) -> [f32; 2] {
    let mix = |a: [f32; 2], b: [f32; 2]| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let (ab, bc, cd) = (mix(c[0], c[1]), mix(c[1], c[2]), mix(c[2], c[3]));
    let (abc, bcd) = (mix(ab, bc), mix(bc, cd));
    mix(abc, bcd)
}

/// The part of `c` from `t0` to `t1`.
fn sub_cubic(c: &[[f32; 2]; 4], t0: f32, t1: f32) -> [[f32; 2]; 4] {
    // Blossoms: f(t0,t0,t0), f(t0,t0,t1), f(t0,t1,t1), f(t1,t1,t1).
    let blossom = |u: f32, v: f32, w: f32| {
        let mix =
            |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let (a, b, d) = (mix(c[0], c[1], u), mix(c[1], c[2], u), mix(c[2], c[3], u));
        let (e, f) = (mix(a, b, v), mix(b, d, v));
        mix(e, f, w)
    };
    [
        blossom(t0, t0, t0),
        blossom(t0, t0, t1),
        blossom(t0, t1, t1),
        blossom(t1, t1, t1),
    ]
}
