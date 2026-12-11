//! A path's coverage as a GPU draws it with 4× multisampling, as Chrome's GPU
//! raster draws an SVG path (Ganesh with MSAA, on Metal, Direct3D or
//! SwiftShader alike): a pixel covers as many quarters as its four samples,
//! at the standard positions, fall inside the path. A first cut for the
//! corpus: curves flattened finely, each sample row scanned over every line.
use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{FillRule, Mask, Verb};

/// The standard 4× sample positions (Direct3D's, Metal's, Vulkan's), from a
/// pixel's top-left: one per quarter row, each at its own x. (Chrome lands
/// a self-intersecting contour, a pentagram, on them upside down instead:
/// (0.625, 0.125), (0.125, 0.375), (0.875, 0.625), (0.375, 0.875) match all
/// 447 of its edge pixels, these a sixth fewer; a simple contour on these.
/// Which Ganesh path renderer takes which path is still to be pinned down.)
const SAMPLES: [(f32, f32); 4] = [
    (0.375, 0.125),
    (0.875, 0.375),
    (0.125, 0.625),
    (0.625, 0.875),
];
/// How far a flattened curve may stray from the curve, in pixels.
const TOLERANCE: f32 = 0.02;

pub(crate) fn fill(points: &[[f32; 2]], verbs: &[Verb], rule: FillRule) -> Mask {
    let lines = flatten(points, verbs);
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
        for (sx, sy) in SAMPLES {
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
                let (a, c, e) = (last, p[0], p[1]);
                let d = ((a[0] - 2. * c[0] + e[0]).abs()).max((a[1] - 2. * c[1] + e[1]).abs());
                let steps = ((d / (4. * TOLERANCE)).sqrt().ceil() as usize).clamp(1, 256);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let u = 1. - t;
                    let q = [
                        u * u * a[0] + 2. * u * t * c[0] + t * t * e[0],
                        u * u * a[1] + 2. * u * t * c[1] + t * t * e[1],
                    ];
                    line(&mut lines, last, q);
                    last = q;
                }
            }
            Verb::Cubic => {
                let (a, c1, c2, e) = (last, p[0], p[1], p[2]);
                let dd = |i: usize| {
                    (a[i] - 2. * c1[i] + c2[i])
                        .abs()
                        .max((c1[i] - 2. * c2[i] + e[i]).abs())
                };
                let d = dd(0).max(dd(1));
                let steps = ((3. * d / (4. * TOLERANCE)).sqrt().ceil() as usize).clamp(1, 512);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let u = 1. - t;
                    let (b0, b1, b2, b3) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
                    let q = [
                        b0 * a[0] + b1 * c1[0] + b2 * c2[0] + b3 * e[0],
                        b0 * a[1] + b1 * c1[1] + b2 * c2[1] + b3 * e[1],
                    ];
                    line(&mut lines, last, q);
                    last = q;
                }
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
