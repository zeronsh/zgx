//! A convex path as Ganesh covers it on a target that isn't multisampled:
//! analytically, each pixel by its centre's distance to the outline. A fill
//! (`AAConvexPathRenderer`) covers `saturate(d + 0.5)`; a stroke of a closed
//! one (`AALinearizingConvexPathRenderer`), its outline offset half its
//! width either way with mitred corners, `saturate(h − |d| + 0.5)`. The
//! distance is to the nearest edge's line, so corners are mitred.

use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{Mask, Verb};

/// `points` and `verbs` (device pixels) filled, or stroked `half` a width
/// either side with mitred corners no longer than `miter_limit` widths,
/// within `clip`. None where Ganesh wouldn't cover it so: a path that isn't
/// convex, a stroke of one that isn't a single closed contour, or a corner
/// past the miter limit (bevelled).
pub(crate) fn convex(
    points: &[[f32; 2]],
    verbs: &[Verb],
    half: Option<f32>,
    miter_limit: f32,
    clip: Option<[i32; 4]>,
) -> Option<Mask> {
    if !crate::raster::is_convex_path(points, verbs) {
        return None;
    }
    if half.is_some() {
        // A single closed contour (`SkPathPriv::IsClosedSingleContour`).
        let moves = verbs.iter().filter(|&&v| v == Verb::Move).count();
        if moves != 1 || verbs.first() != Some(&Verb::Move) || verbs.last() != Some(&Verb::Close) {
            return None;
        }
    }
    let lines = crate::msaa::flatten(points, verbs);
    if lines.is_empty() {
        return Some(Mask::default());
    }
    // Each edge's normal faces in, by which way the outline winds. One
    // with no area covers nothing filled, and strokes as a path.
    let twice_area: f32 = lines.iter().map(|l| l[0] * l[3] - l[2] * l[1]).sum();
    if twice_area.abs() < 1e-3 || twice_area.is_nan() {
        return half.is_none().then(Mask::default);
    }
    let wind = twice_area.signum();
    let mut edges: Vec<[f32; 3]> = Vec::with_capacity(lines.len());
    let mut directions: Vec<[f32; 2]> = Vec::with_capacity(lines.len());
    for &[x0, y0, x1, y1] in &lines {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length = dx.hypot(dy);
        if length.is_nan() || length <= 0. {
            continue;
        }
        let (nx, ny) = (-wind * dy / length, wind * dx / length);
        // e(p) = n·p − n·a: the distance in from the edge.
        edges.push([nx, ny, nx * x0 + ny * y0]);
        directions.push([dx / length, dy / length]);
    }
    if edges.is_empty() {
        return Some(Mask::default());
    }
    if half.is_some() {
        // Each corner's miter, 1 / sin(θ/2) widths for an interior angle θ.
        for i in 0..directions.len() {
            let (a, b) = (directions[i], directions[(i + 1) % directions.len()]);
            let cos_turn = (a[0] * b[0] + a[1] * b[1]).clamp(-1., 1.);
            // The interior angle is π less the turn: sin(θ/2) = cos(turn/2).
            let sin_half = ((1. + cos_turn) * 0.5).sqrt();
            if sin_half * miter_limit < 1. {
                return None;
            }
        }
    }
    let reach = half.unwrap_or(0.) + 1.;
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &[x0, y0, x1, y1] in &lines {
        (l, t) = (l.min(x0).min(x1), t.min(y0).min(y1));
        (r, b) = (r.max(x0).max(x1), b.max(y0).max(y1));
    }
    let [cl, ct, cr, cb] = clip.unwrap_or([i32::MIN, i32::MIN, i32::MAX, i32::MAX]);
    let (x0, y0) = (
        (l - reach).floor().max(cl as f32),
        (t - reach).floor().max(ct as f32),
    );
    let (x1, y1) = (
        (r + reach).ceil().min(cr as f32),
        (b + reach).ceil().min(cb as f32),
    );
    if x0 >= x1 || y0 >= y1 || !(x1 - x0).is_finite() || x1 - x0 > 65535. || y1 - y0 > 65535. {
        return Some(Mask::default());
    }
    let (left, top) = (x0 as i32, y0 as i32);
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut data = Vec::with_capacity(w * h);
    for row in 0..h {
        let py = (top + row as i32) as f32 + 0.5;
        for col in 0..w {
            let px = (left + col as i32) as f32 + 0.5;
            let m = edges
                .iter()
                .fold(f32::MAX, |m, e| m.min(e[0] * px + e[1] * py - e[2]));
            let c = match half {
                None => m + 0.5,
                Some(half) => half - m.abs() + 0.5,
            };
            data.push((c.clamp(0., 1.) * 255. + 0.5) as u8);
        }
    }
    Some(Mask {
        left,
        top,
        width: w as u32,
        height: h as u32,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(mask: &Mask, x: i32, y: i32) -> u8 {
        let (col, row) = (x - mask.left, y - mask.top);
        if col < 0 || row < 0 || col >= mask.width as i32 || row >= mask.height as i32 {
            return 0;
        }
        mask.data[(row * mask.width as i32 + col) as usize]
    }

    /// A diamond about (20, 20), its corners 10 out along the axes.
    const DIAMOND: [[f32; 2]; 4] = [[20., 10.], [30., 20.], [20., 30.], [10., 20.]];
    const CLOSED: [Verb; 5] = [Verb::Move, Verb::Line, Verb::Line, Verb::Line, Verb::Close];

    #[test]
    fn a_convex_fill_covers_by_the_distance_to_its_nearest_edge() {
        let mask = convex(&DIAMOND, &CLOSED, None, 4., None).unwrap();
        assert_eq!(at(&mask, 20, 20), 255);
        // (29.5, 20.5) is on the edge from (30, 20) to (20, 30): half.
        assert_eq!(at(&mask, 29, 20), 128);
        // (28.5, 20.5) is 1/√2 in from it.
        assert_eq!(at(&mask, 28, 20), 255);
        // Outside, nothing.
        assert_eq!(at(&mask, 32, 20), 0);
    }

    #[test]
    fn a_convex_stroke_rings_its_outline_with_mitred_corners() {
        let mask = convex(&DIAMOND, &CLOSED, Some(1.), 4., None).unwrap();
        // On the outline's edge from (20, 10) to (30, 20), at its middle.
        assert_eq!(at(&mask, 24, 14), 255);
        assert_eq!(at(&mask, 20, 20), 0);
        // The mitred corner reaches √2 out past (30, 20).
        assert!(at(&mask, 30, 19) > 0);
        // Open, or past its miter limit, it is a path.
        let open = [Verb::Move, Verb::Line, Verb::Line, Verb::Line];
        assert!(convex(&DIAMOND, &open, Some(1.), 4., None).is_none());
        assert!(convex(&DIAMOND, &CLOSED, Some(1.), 1.2, None).is_none());
        // Not convex, it is a path.
        let dart = [[20., 10.], [30., 30.], [20., 22.], [10., 30.]];
        assert!(convex(&dart, &CLOSED, None, 4., None).is_none());
        // A line has no inside: filled, it covers nothing.
        let line = convex(
            &[[0., 0.], [40., 20.]],
            &[Verb::Move, Verb::Line],
            None,
            4.,
            None,
        );
        assert!(line.unwrap().data.iter().all(|&c| c == 0));
        // Wound the other way, the diamond covers the same.
        let back: Vec<[f32; 2]> = DIAMOND.iter().rev().copied().collect();
        let other = convex(&back, &CLOSED, None, 4., None).unwrap();
        let mask = convex(&DIAMOND, &CLOSED, None, 4., None).unwrap();
        assert_eq!(other, mask);
    }
}
