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
//! onCanDrawPath`, `addPathToAtlas`). Where the target isn't multisampled
//! (Chrome on Windows), a stroke goes there too, as its outline's fill, and
//! the atlas's samples are 8 a pixel.
use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{FillRule, Mask, Msaa4, Verb};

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
/// The standard 8× sample positions (Direct3D's), from a pixel's top-left:
/// its offsets in sixteenths from the centre, (1, −3), (−1, 3), (5, 1),
/// (−3, −5), (−5, 5), (−7, −1), (3, 7), (7, −7).
const STANDARD_SAMPLES_8: [(f32, f32); 8] = [
    (0.5625, 0.3125),
    (0.4375, 0.6875),
    (0.8125, 0.5625),
    (0.3125, 0.1875),
    (0.1875, 0.8125),
    (0.0625, 0.4375),
    (0.6875, 0.9375),
    (0.9375, 0.0625),
];
/// `STANDARD_SAMPLES_8` with x and y swapped.
const TRANSPOSED_8: [(f32, f32); 8] = [
    (0.3125, 0.5625),
    (0.6875, 0.4375),
    (0.5625, 0.8125),
    (0.1875, 0.3125),
    (0.8125, 0.1875),
    (0.4375, 0.0625),
    (0.9375, 0.6875),
    (0.0625, 0.9375),
];

/// The standard positions of `count` samples (4 or 8).
pub(crate) fn standard(count: u8) -> &'static [(f32, f32)] {
    match count {
        8 => &STANDARD_SAMPLES_8,
        _ => &STANDARD_SAMPLES,
    }
}

/// The atlas's limits: a side of at most 1024 pixels, an area of at most
/// 128² with a multisampled target to fall back on, 256² without
/// (`kAtlasMaxPathWidth`, `kAtlasMaxPathHeight[WithMSAAFallback]`).
const ATLAS_SIDE: f32 = 1024.;
const ATLAS_AREA: f32 = 128. * 128.;
const ATLAS_AREA_ALONE: f32 = 256. * 256.;

/// Which samples a fill of `points` takes: the atlas's, transposed or not,
/// for a fill that isn't convex and fits; the target's otherwise.
pub(crate) fn fill_samples(
    points: &[[f32; 2]],
    verbs: &[Verb],
    gpu: Msaa4,
) -> &'static [(f32, f32)] {
    if crate::raster::is_convex_path(points, verbs) {
        return standard(gpu.samples);
    }
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in points {
        (l, t, r, b) = (l.min(p[0]), t.min(p[1]), r.max(p[0]), b.max(p[1]));
    }
    atlas_samples([l, t, r, b], gpu)
}

/// The samples of a path over `bounds` (device pixels) in the atlas:
/// transposed when that packs it better, the target's where it doesn't fit.
pub(crate) fn atlas_samples([l, t, r, b]: [f32; 4], gpu: Msaa4) -> &'static [(f32, f32)] {
    let area = match gpu.coverage_target {
        true => ATLAS_AREA_ALONE,
        false => ATLAS_AREA,
    };
    let (w, h) = (r.ceil() - l.floor(), b.ceil() - t.floor());
    if !(w > 0. && h > 0. && w <= ATLAS_SIDE && h <= ATLAS_SIDE && w * h <= area) {
        return standard(gpu.samples);
    }
    let (w, h) = (w as u32, h as u32);
    let transposed = match w.next_power_of_two() == h.next_power_of_two() {
        true => w > h,
        false => h > w,
    };
    match (transposed, gpu.samples) {
        (true, 8) => &TRANSPOSED_8,
        (true, _) => &TRANSPOSED,
        (false, n) => standard(n),
    }
}

/// `points` and `verbs` filled by `rule`, sampled at `samples`, vertices
/// snapped to 1/2^`subpixel_bits` of a pixel (none at 0), within `clip`.
pub(crate) fn fill(
    points: &[[f32; 2]],
    verbs: &[Verb],
    rule: FillRule,
    samples: &[(f32, f32)],
    subpixel_bits: u8,
    clip: Option<[i32; 4]>,
) -> Mask {
    fill_lines(flatten(points, verbs), rule, samples, subpixel_bits, clip)
}

/// `lines` (each x0, y0, x1, y1, in closed contours) filled by `rule`, as
/// `fill` fills a path's, within `clip` (left, top, right, bottom).
pub(crate) fn fill_lines(
    mut lines: Vec<[f32; 4]>,
    rule: FillRule,
    samples: &[(f32, f32)],
    subpixel_bits: u8,
    clip: Option<[i32; 4]>,
) -> Mask {
    if subpixel_bits > 0 {
        // The rasterizer's fixed point: each vertex to the nearest step.
        let steps = (1u32 << subpixel_bits) as f32;
        for line in &mut lines {
            for v in line {
                *v = round_even(*v * steps) / steps;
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
    // Bounds rounded out, kept within the clip (in f32: a path may reach
    // past i32).
    let [cl, ct, cr, cb] = clip.unwrap_or([i32::MIN, i32::MIN, i32::MAX, i32::MAX]);
    let (l, t) = (l.floor().max(cl as f32), t.floor().max(ct as f32));
    let (r, b) = (r.ceil().min(cr as f32), b.ceil().min(cb as f32));
    if !(l < r && t < b) {
        return Mask::default();
    }
    let (left, top) = (l as i32, t as i32);
    let (width, height) = (r as i32 - left, b as i32 - top);
    if width <= 0 || height <= 0 || width > u16::MAX as i32 || height > u16::MAX as i32 {
        return Mask::default();
    }
    // The edges that cross a sample row, by where they start: each sample
    // row, in order down the mask, takes on those starting at or above it
    // and lets go of those ending at or above it.
    let mut edges: Vec<Edge> = lines
        .iter()
        .filter(|l| l[1] != l[3])
        .map(|&[x0, y0, x1, y1]| Edge {
            x0,
            y0,
            dx: x1 - x0,
            dy: y1 - y0,
            lo: y0.min(y1),
            hi: y0.max(y1),
            winding: if y1 > y0 { 1 } else { -1 },
        })
        .collect();
    edges.sort_unstable_by(|a, b| a.lo.total_cmp(&b.lo));
    let mut order = [(0f32, 0f32); 8];
    let order = &mut order[..samples.len().min(8)];
    order.copy_from_slice(&samples[..order.len()]);
    order.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
    // A pixel's coverage, its samples' share inside, as the resolve rounds it.
    let n = order.len() as u32;
    let level: [u8; 9] = core::array::from_fn(|c| ((c as u32).min(n) * 510 / n).div_ceil(2) as u8);
    let mut data = alloc::vec![0u8; (width * height) as usize];
    // Each row's sample counts as differences: +1 where a span starts, −1
    // past where it ends.
    let mut deltas = alloc::vec![0i16; width as usize + 1];
    let (mut active, mut crossings): (Vec<usize>, Vec<(f32, i32)>) = (Vec::new(), Vec::new());
    let mut next = 0;
    for row in 0..height {
        let mut any = false;
        for &(sx, sy) in order.iter() {
            let y = (top + row) as f32 + sy;
            while next < edges.len() && edges[next].lo <= y {
                active.push(next);
                next += 1;
            }
            // Half-open in y, so a vertex on the sample row counts once.
            active.retain(|&e| edges[e].hi > y);
            crossings.clear();
            for &e in &active {
                let e = &edges[e];
                if y >= e.lo {
                    crossings.push((e.x0 + (y - e.y0) * e.dx / e.dy, e.winding));
                }
            }
            if crossings.len() < 2 {
                continue;
            }
            crossings.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut w = 0;
            for pair in 0..crossings.len() - 1 {
                let (x, dw) = crossings[pair];
                w += dw;
                let inside = match rule {
                    FillRule::NonZero => w != 0,
                    FillRule::EvenOdd => w & 1 != 0,
                };
                if !inside {
                    continue;
                }
                // Pixels whose sample lies in [x, next).
                let next = crossings[pair + 1].0;
                let first = ((x - sx).ceil() as i32 - left).clamp(0, width);
                let end = ((next - sx).ceil() as i32 - left).clamp(0, width);
                if first < end {
                    deltas[first as usize] += 1;
                    deltas[end as usize] -= 1;
                    any = true;
                }
            }
        }
        if any {
            let out = &mut data[(row * width) as usize..][..width as usize];
            let mut count = 0i16;
            for (px, delta) in out.iter_mut().zip(&mut deltas) {
                count += *delta;
                *delta = 0;
                *px = level[count as usize];
            }
            deltas[width as usize] = 0;
        }
    }
    Mask {
        left,
        top,
        width: width as u32,
        height: height as u32,
        data,
    }
}

/// A line that crosses sample rows, from (x0, y0) by (dx, dy), over y in
/// [lo, hi), adding `winding` where it crosses.
struct Edge {
    x0: f32,
    y0: f32,
    dx: f32,
    dy: f32,
    lo: f32,
    hi: f32,
    winding: i32,
}

/// The path as lines (x0, y0, x1, y1), each contour closed.
pub(crate) fn flatten(points: &[[f32; 2]], verbs: &[Verb]) -> Vec<[f32; 4]> {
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
                let c = [last, p[0], p[1], p[2]];
                match arc(&c) {
                    Some((corner, w)) => conic(&mut lines, [c[0], corner, c[3]], w),
                    None => cubic(&mut lines, c),
                }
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

/// The conic `c` with weight `w` as Ganesh's tessellation draws it: chopped
/// into equal parts where Wang's formula wants more than 32 segments
/// (`PatchWriter::writeConic`), each in 2^level segments equal in t
/// (`wangs_formula_conic_log2`), lines to `lines`.
fn conic(lines: &mut Vec<[f32; 4]>, c: [[f32; 2]; 3], w: f32) {
    // n² (`wangs_formula_conic_p2`), about the centre of the bounds.
    let n2 = |c: &[[f32; 2]; 3], w: f32| {
        let mid = |i: usize| {
            (c[0][i].min(c[1][i]).min(c[2][i]) + c[0][i].max(c[1][i]).max(c[2][i])) * 0.5
        };
        let (cx, cy) = (mid(0), mid(1));
        let p = c.map(|p| [p[0] - cx, p[1] - cy]);
        let dot = |p: [f32; 2]| p[0] * p[0] + p[1] * p[1];
        let m = dot(p[0]).max(dot(p[1])).max(dot(p[2])).sqrt();
        let dp = [
            -2. * w * p[1][0] + p[0][0] + p[2][0],
            -2. * w * p[1][1] + p[0][1] + p[2][1],
        ];
        let dw = (-2. * w + 2.).abs();
        let numer = dot(dp).sqrt() * PRECISION + (m * PRECISION - 1.).max(0.) * dw;
        numer / (4. * w.min(1.))
    };
    let most = (1u32 << MAX_LEVEL) as f32;
    let whole = n2(&c, w);
    let mut parts = match whole * whole <= most * most * most * most {
        true => 1,
        false => (whole.min(1024. * 1024.) / (most * most)).sqrt().ceil() as usize,
    };
    // Chopped in homogeneous space, each first part off what's left.
    let (mut h0, mut h1, h2) = (
        [c[0][0], c[0][1], 1.],
        [c[1][0] * w, c[1][1] * w, w],
        [c[2][0], c[2][1], 1.],
    );
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    let mut from = c[0];
    while parts >= 1 {
        let (piece, weight) = match parts {
            1 => (
                [
                    [h0[0] / h0[2], h0[1] / h0[2]],
                    [h1[0] / h1[2], h1[1] / h1[2]],
                    [h2[0], h2[1]],
                ],
                h1[2] / h0[2].sqrt(),
            ),
            _ => {
                let t = 1. / parts as f32;
                let (ab, bc) = (mix(h0, h1, t), mix(h1, h2, t));
                let abc = mix(ab, bc, t);
                let piece = [
                    [h0[0] / h0[2], h0[1] / h0[2]],
                    [ab[0] / ab[2], ab[1] / ab[2]],
                    [abc[0] / abc[2], abc[1] / abc[2]],
                ];
                let weight = ab[2] / (h0[2] * abc[2]).sqrt();
                (h0, h1) = (abc, bc);
                (piece, weight)
            }
        };
        parts -= 1;
        // ceil(log2(max(n², 1)) / 2), as the shader works it out.
        let level = ((n2(&piece, weight).max(1.).log2() * 0.5).ceil() as i32).clamp(0, MAX_LEVEL);
        let steps = 1u32 << level;
        let (p0, p1, p2) = (
            piece[0],
            [piece[1][0] * weight, piece[1][1] * weight],
            piece[2],
        );
        for k in 1..=steps {
            let to = match k == steps {
                true => p2,
                false => {
                    let t = k as f32 / steps as f32;
                    let lerp = |a: f32, b: f32| a + (b - a) * t;
                    let (ab, bc) = (
                        [lerp(p0[0], p1[0]), lerp(p0[1], p1[1])],
                        [lerp(p1[0], p2[0]), lerp(p1[1], p2[1])],
                    );
                    let (u, v) = (lerp(1., weight), lerp(weight, 1.));
                    let uv = lerp(u, v);
                    [lerp(ab[0], bc[0]) / uv, lerp(ab[1], bc[1]) / uv]
                }
            };
            if from != to {
                lines.push([from[0], from[1], to[0], to[1]]);
            }
            from = to;
        }
    }
}

/// Whether `c` is an elliptical arc's cubic, as usvg makes an SVG arc (kurbo:
/// handles 4/3·tan(θ/4) of the radius along each end's tangent, θ at most a
/// quarter turn), and if so, the corner its tangents meet at and the weight
/// of the conic Chrome draws the arc as (Skia keeps arcs as conics). Both
/// handles reach the same share k of the way to the corner, k = 2/3·(1 −
/// tan²(θ/4)), and the conic's weight is cos(θ/2) = 1.5k / (2 − 1.5k);
/// what an affine map does to the arc it does to both alike.
pub(crate) fn arc(c: &[[f32; 2]; 4]) -> Option<([f32; 2], f32)> {
    let (d0, d3) = (
        [c[1][0] - c[0][0], c[1][1] - c[0][1]],
        [c[2][0] - c[3][0], c[2][1] - c[3][1]],
    );
    let cross = d0[0] * d3[1] - d0[1] * d3[0];
    let span = [c[3][0] - c[0][0], c[3][1] - c[0][1]];
    let len = |v: [f32; 2]| (v[0] * v[0] + v[1] * v[1]).sqrt();
    if cross.abs() <= 1e-3 * len(d0) * len(d3) {
        return None;
    }
    // The corner: c0 + s·d0 = c3 + t·d3; the handles' shares are 1/s, 1/t.
    let s = (span[0] * d3[1] - span[1] * d3[0]) / cross;
    let t = (span[0] * d0[1] - span[1] * d0[0]) / cross;
    let (k0, k3) = (1. / s, 1. / t);
    // A quarter turn's k is 0.5523; a vanishing arc's, 2/3.
    if !(0.55..0.6667).contains(&k0) || (k0 - k3).abs() > 1e-3 {
        return None;
    }
    let k = (k0 + k3) * 0.5;
    let corner = [c[0][0] + s * d0[0], c[0][1] + s * d0[1]];
    Some((corner, 1.5 * k / (2. - 1.5 * k)))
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

/// `x` to the nearest whole number, ties to the even one, as a GPU's float
/// to fixed point conversion rounds (Rust's `round` takes ties away from 0).
fn round_even(x: f32) -> f32 {
    // Past 2^23 every f32 is whole; adding and taking away 1.5·2^23 leaves
    // the sum rounded to a whole number by the hardware's own rounding.
    const MAGIC: f32 = 12_582_912.;
    match x.abs() < 4_194_304. {
        true => (x + MAGIC) - MAGIC,
        false => x,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The coverage of the pixel at x = 10 (row 5) under a rect from x = 2
    /// to `right`, sampled at `samples`.
    fn edge(right: f32, samples: &[(f32, f32)]) -> u8 {
        let points = [[2., 2.], [right, 2.], [right, 12.], [2., 12.]];
        let verbs = [Verb::Move, Verb::Line, Verb::Line, Verb::Line, Verb::Close];
        let mask = fill(&points, &verbs, FillRule::NonZero, samples, 0, None);
        mask.data[((5 - mask.top) * mask.width as i32 + 10 - mask.left) as usize]
    }

    #[test]
    fn eight_samples_cover_a_pixel_in_eighths() {
        let eight = standard(8);
        // Samples left of 0.125, 0.25 and 0.5 into the pixel: 1, 2 and 4.
        assert_eq!(edge(10.125, eight), 32);
        assert_eq!(edge(10.25, eight), 64);
        assert_eq!(edge(10.5, eight), 128);
        assert_eq!(edge(10.95, eight), 255);
        // Four samples step in quarters.
        assert_eq!(edge(10.125, standard(4)), 0);
        assert_eq!(edge(10.25, standard(4)), 64);
        assert_eq!(edge(10.5, standard(4)), 128);
    }

    #[test]
    fn the_atlas_takes_larger_paths_with_no_multisampled_target_behind_it() {
        // A 200 × 100 path: over 128², under 256².
        let bounds = [0., 0., 200., 100.];
        assert_eq!(atlas_samples(bounds, Msaa4::GANESH), standard(4));
        // Wider than tall in the same power of two: transposed.
        let tall = [0., 0., 200., 150.];
        assert_eq!(atlas_samples(tall, Msaa4::D3D11), &TRANSPOSED_8);
        assert_eq!(atlas_samples(bounds, Msaa4::D3D11), standard(8));
    }
}
