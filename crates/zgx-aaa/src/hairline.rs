//! A stroke under a pixel wide as Ganesh draws it on a target that isn't
//! multisampled (`AAHairLinePathRenderer`): a pixel-wide line, its coverage
//! scaled by the stroke's width. A line's coverage falls from the line to
//! nothing a pixel out to either side, and over the pixel about each end;
//! a curve's falls with the distance to it, cut square at its ends. Where
//! two pieces overlap, each blends over the other.

use alloc::vec;
use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{Mask, Verb};

type P = [f32; 2];

/// The coverage a stroke `width` wide under `transform` (sx, ky, kx, sy)
/// takes as a hairline, as Skia's `SkDrawTreatAsHairline` finds it: None
/// when either axis maps it a pixel or wider.
pub(crate) fn treat_as_hairline(width: f32, [sx, ky, kx, sy]: [f32; 4]) -> Option<f32> {
    // Skia's `fast_len`: the longer side and half the shorter.
    let fast_len = |x: f32, y: f32| {
        let (x, y) = (x.abs(), y.abs());
        x.max(y) + 0.5 * x.min(y)
    };
    let a = fast_len(sx * width, ky * width);
    let b = fast_len(kx * width, sy * width);
    (a <= 1. && b <= 1.).then_some((a + b) * 0.5)
}

/// `points` and `verbs` (their own units) drawn as a hairline of
/// `coverage`, mapped by `transform` (sx, ky, kx, sy, tx, ty) into device
/// pixels, within `clip`.
pub(crate) fn hairline(
    points: &[P],
    verbs: &[Verb],
    transform: [f32; 6],
    coverage: f32,
    clip: Option<[i32; 4]>,
) -> Mask {
    let [sx, ky, kx, sy, tx, ty] = transform;
    let map = |p: P| [sx * p[0] + kx * p[1] + tx, ky * p[0] + sy * p[1] + ty];
    // Skia rounds the coverage to a byte.
    let c = (coverage * 255.).round() / 255.;
    let mut pieces: Vec<Piece> = Vec::new();
    let (mut start, mut last) = (None, [0.; 2]);
    let mut k = 0;
    for &verb in verbs {
        let take = match verb {
            Verb::Move | Verb::Line => 1,
            Verb::Quad => 2,
            Verb::Cubic => 3,
            Verb::Close => 0,
        };
        if k + take > points.len() {
            break;
        }
        let at = |i: usize| map(points[k + i]);
        match verb {
            Verb::Move => {
                last = at(0);
                start = Some(last);
            }
            Verb::Line => {
                let p = at(0);
                pieces.push(Piece::Line(last, p));
                last = p;
            }
            Verb::Quad => {
                let (b, p) = (at(0), at(1));
                pieces.push(Piece::curve(&[last, b, p]));
                last = p;
            }
            Verb::Cubic => {
                let (b, d, p) = (at(0), at(1), at(2));
                pieces.push(Piece::curve(&[last, b, d, p]));
                last = p;
            }
            Verb::Close => {
                if let Some(s) = start {
                    if s != last {
                        pieces.push(Piece::Line(last, s));
                    }
                    last = s;
                }
            }
        }
        k += take;
    }
    // Device bounds, a pixel and a half out.
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for piece in &pieces {
        let [pl, pt, pr, pb] = piece.bounds();
        (l, t, r, b) = (l.min(pl), t.min(pt), r.max(pr), b.max(pb));
    }
    let [cl, ct, cr, cb] = clip.unwrap_or([i32::MIN, i32::MIN, i32::MAX, i32::MAX]);
    let (x0, y0) = (
        (l - 1.5).floor().max(cl as f32),
        (t - 1.5).floor().max(ct as f32),
    );
    let (x1, y1) = (
        (r + 1.5).ceil().min(cr as f32),
        (b + 1.5).ceil().min(cb as f32),
    );
    if x0 >= x1 || y0 >= y1 || !(x1 - x0).is_finite() || x1 - x0 > 65535. || y1 - y0 > 65535. {
        return Mask::default();
    }
    let (left, top) = (x0 as i32, y0 as i32);
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    // What each pixel leaves uncovered, each piece blended over the last.
    let mut clear = vec![1f32; w * h];
    for piece in &pieces {
        let [pl, pt, pr, pb] = piece.bounds();
        let cols = ((pl - 1.5).floor() as i32 - left).max(0)
            ..((pr + 1.5).ceil() as i32 - left).min(w as i32);
        let rows = ((pt - 1.5).floor() as i32 - top).max(0)
            ..((pb + 1.5).ceil() as i32 - top).min(h as i32);
        for row in rows {
            let py = (top + row) as f32 + 0.5;
            for col in cols.clone() {
                let px = (left + col) as f32 + 0.5;
                let f = c * piece.cover([px, py]);
                if f > 0. {
                    clear[row as usize * w + col as usize] *= 1. - f;
                }
            }
        }
    }
    Mask {
        left,
        top,
        width: w as u32,
        height: h as u32,
        data: clear
            .iter()
            .map(|&u| ((1. - u) * 255. + 0.5) as u8)
            .collect(),
    }
}

enum Piece {
    Line(P, P),
    /// A curve flattened finely: its points, first to last.
    Curve(Vec<P>),
}

impl Piece {
    fn curve(control: &[P]) -> Piece {
        // Fine enough to stay within a fiftieth of a pixel of the curve.
        let deviation = |a: P, b: P, c: P| (a[0] - 2. * b[0] + c[0]).hypot(a[1] - 2. * b[1] + c[1]);
        let n = match control {
            [a, b, c] => (deviation(*a, *b, *c) / (8. * 0.02)).sqrt(),
            [a, b, c, d] => (deviation(*a, *b, *c).max(deviation(*b, *c, *d)) * 0.75 / 0.02).sqrt(),
            _ => 1.,
        };
        let n = (n.ceil() as usize).clamp(1, 100);
        let at = |t: f32| match control {
            [a, b, c] => {
                let u = 1. - t;
                [0, 1].map(|i| u * u * a[i] + 2. * u * t * b[i] + t * t * c[i])
            }
            [a, b, c, d] => {
                let u = 1. - t;
                [0, 1].map(|i| {
                    u * u * u * a[i]
                        + 3. * u * u * t * b[i]
                        + 3. * u * t * t * c[i]
                        + t * t * t * d[i]
                })
            }
            _ => control[0],
        };
        Piece::Curve((0..=n).map(|i| at(i as f32 / n as f32)).collect())
    }

    fn bounds(&self) -> [f32; 4] {
        let points: &[P] = match self {
            Piece::Line(a, b) => &[*a, *b],
            Piece::Curve(points) => points,
        };
        let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in points {
            (l, t, r, b) = (l.min(p[0]), t.min(p[1]), r.max(p[0]), b.max(p[1]));
        }
        [l, t, r, b]
    }

    /// Its coverage at `p`, before the hairline's own.
    fn cover(&self, p: P) -> f32 {
        match self {
            // Skia's six vertices: the line inset half a pixel at full
            // coverage (scaled by its length under a pixel), none a pixel to
            // either side and half a pixel past each end.
            Piece::Line(a, b) => {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = dx.hypot(dy);
                if length.is_nan() || length <= 0. {
                    return 0.;
                }
                let (ux, uy) = (dx / length, dy / length);
                let (qx, qy) = (p[0] - a[0], p[1] - a[1]);
                let (u, v) = (qx * ux + qy * uy, qx * uy - qy * ux);
                (length.min(1.) * (1. - v.abs()))
                    .min(u + 0.5)
                    .min(length + 0.5 - u)
                    .max(0.)
            }
            // A pixel-wide band about the curve, cut square at its ends.
            Piece::Curve(points) => {
                let last = points.len() - 2;
                let mut d = f32::MAX;
                for (i, s) in points.windows(2).enumerate() {
                    let (a, b) = (s[0], s[1]);
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let len2 = dx * dx + dy * dy;
                    let t = match len2 > 0. {
                        true => ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2,
                        false => 0.,
                    };
                    if (i == 0 && t < 0.) || (i == last && t > 1.) {
                        continue;
                    }
                    let t = t.clamp(0., 1.);
                    d = d.min((p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy));
                }
                (1. - d).max(0.)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [f32; 6] = [1., 0., 0., 1., 0., 0.];

    fn at(mask: &Mask, x: i32, y: i32) -> u8 {
        let (col, row) = (x - mask.left, y - mask.top);
        if col < 0 || row < 0 || col >= mask.width as i32 || row >= mask.height as i32 {
            return 0;
        }
        mask.data[(row * mask.width as i32 + col) as usize]
    }

    #[test]
    fn a_stroke_under_a_pixel_wide_is_a_hairline_of_its_width() {
        assert_eq!(treat_as_hairline(0.25, [1., 0., 0., 1.]), Some(0.25));
        assert_eq!(treat_as_hairline(0.5, [2., 0., 0., 2.]), Some(1.));
        assert_eq!(treat_as_hairline(0.75, [2., 0., 0., 2.]), None);
        // Turned 45°, Skia's fast length makes it longer than it is.
        let turn = core::f32::consts::FRAC_1_SQRT_2;
        let c = treat_as_hairline(0.5, [turn, turn, -turn, turn]).unwrap();
        assert!((c - 0.5 * 1.5 * turn).abs() < 1e-6, "{c}");
    }

    #[test]
    fn a_hairline_falls_off_over_a_pixel_to_either_side_and_about_its_ends() {
        // A line along y = 10.25 from x = 2 to 18, a quarter covered.
        let mask = hairline(
            &[[2., 10.25], [18., 10.25]],
            &[Verb::Move, Verb::Line],
            ID,
            0.25,
            None,
        );
        // Rows 10 and 9: their centres a quarter and three quarters off.
        assert_eq!(at(&mask, 10, 10), (0.25 * 0.75 * 255f32 + 0.5) as u8);
        assert_eq!(at(&mask, 10, 9), (0.25 * 0.25 * 255f32 + 0.5) as u8);
        assert_eq!(at(&mask, 10, 11), 0);
        // The end at x = 2 ramps over [1.5, 2.5]: pixel 1's centre is 0.
        assert_eq!(at(&mask, 1, 10), 0);
        assert_eq!(at(&mask, 2, 10), at(&mask, 10, 10));
    }

    #[test]
    fn hairline_pieces_blend_where_they_meet() {
        // Two lines meeting at a right angle: the corner covers more than
        // either alone.
        let mask = hairline(
            &[[2.5, 2.5], [10.5, 2.5], [10.5, 10.5]],
            &[Verb::Move, Verb::Line, Verb::Line],
            ID,
            1.,
            None,
        );
        assert_eq!(at(&mask, 6, 2), 255);
        assert_eq!(at(&mask, 10, 6), 255);
        // The corner pixel: each line at half coverage there, 0.75 blended.
        assert_eq!(at(&mask, 10, 2), 191);
        let alone = hairline(
            &[[2.5, 2.5], [10.5, 2.5]],
            &[Verb::Move, Verb::Line],
            ID,
            1.,
            None,
        );
        assert!(at(&mask, 10, 3) > at(&alone, 10, 3));
    }

    #[test]
    fn a_curved_hairline_covers_by_its_distance_and_stops_square_at_its_ends() {
        // A quarter circle's quad from (0, 10) round to (10, 0), about (0, 0).
        let mask = hairline(
            &[[0.5, 10.5], [10.5, 10.5], [10.5, 0.5]],
            &[Verb::Move, Verb::Quad],
            ID,
            1.,
            None,
        );
        // On the curve at its start, whole.
        assert_eq!(at(&mask, 0, 10), 255);
        // Before its start along its tangent, nothing.
        assert_eq!(at(&mask, -1, 10), 0);
    }
}
