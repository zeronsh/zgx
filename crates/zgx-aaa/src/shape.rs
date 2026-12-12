//! The shapes Chrome covers analytically rather than as paths (Skia's rect,
//! rounded rect and oval ops; Graphite's `AnalyticRRectRenderStep`): each
//! pixel by its centre's distance to the shape's edge in device pixels,
//! `saturate(d + 0.5)`, an ellipse's distance taken to first order
//! (`f / |∇f|`). A stroke covers what its outer shape does and its inner
//! one doesn't: `saturate(min(d_outer, −d_inner) + 0.5)`. A shape thinner
//! than a pixel covers in proportion to its thickness.

use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{Cap, Join, Mask};

/// A shape, in its own units.
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    /// Left, top, right, bottom, and its corners' radii (x, y): none for a
    /// rect, half its size for an ellipse.
    RoundRect([f32; 4], [f32; 2]),
    /// A line, from and to: stroked, it is a rect along it.
    Line([f32; 2], [f32; 2]),
}

/// How a shape is drawn: filled, or stroked `width` wide (a rect's corners
/// by its join, a line's ends by its cap).
#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Fill,
    Stroke { width: f32, join: Join, cap: Cap },
}

/// A rounded rect about a centre: half its size and its corners' radii.
#[derive(Clone, Copy)]
struct Round {
    centre: [f32; 2],
    half: [f32; 2],
    radii: [f32; 2],
}

/// `shape` drawn as `style`, mapped by `transform` (sx, ky, kx, sy, tx, ty)
/// into device pixels, covered as Chrome covers it, within `clip`. None
/// where Chrome wouldn't take it as a shape (a degenerate transform, a
/// rect's bevelled or a line's round stroke): draw it as a path.
pub(crate) fn coverage(
    shape: Shape,
    style: Style,
    transform: [f32; 6],
    coverage_target: bool,
    clip: Option<[i32; 4]>,
) -> Option<Mask> {
    let [sx, ky, kx, sy, tx, ty] = transform;
    // A stroked line is a rect along it, filled, in a frame turned to it.
    let (shape, style, transform) = match shape {
        Shape::Line(a, b) => {
            let Style::Stroke { width, cap, .. } = style else {
                return None;
            };
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = (dx * dx + dy * dy).sqrt();
            if length <= 0. || length.is_nan() || cap == Cap::Round {
                return None;
            }
            let (ux, uy) = (dx / length, dy / length);
            let out = if cap == Cap::Square { width * 0.5 } else { 0. };
            // The frame: u along the line from `a`, v across it.
            let frame = [
                sx * ux + kx * uy,
                ky * ux + sy * uy,
                -sx * uy + kx * ux,
                -ky * uy + sy * ux,
                sx * a[0] + kx * a[1] + tx,
                ky * a[0] + sy * a[1] + ty,
            ];
            let h = width * 0.5;
            (
                Shape::RoundRect([-out, -h, length + out, h], [0.; 2]),
                Style::Fill,
                frame,
            )
        }
        shape => (shape, style, transform),
    };
    let Shape::RoundRect([l, t, r, b], radii) = shape else {
        return None;
    };
    let [sx, ky, kx, sy, tx, ty] = transform;
    let det = sx * sy - kx * ky;
    if det.abs() <= 1e-12 || det.is_nan() || r < l || b < t || r.is_nan() || b.is_nan() {
        return None;
    }
    // The device → shape map (q = inv · (p − t)) and each local axis's
    // device gradient length.
    let inv = [sy / det, -kx / det, -ky / det, sx / det];
    let grad = [inv[0].hypot(inv[1]), inv[2].hypot(inv[3])];
    let base = Round {
        centre: [(l + r) * 0.5, (t + b) * 0.5],
        half: [(r - l) * 0.5, (b - t) * 0.5],
        radii: [radii[0].min((r - l) * 0.5), radii[1].min((b - t) * 0.5)],
    };
    // A shape thinner than a pixel covers in proportion: its distance's ramp
    // narrowed to its thickness, `saturate(s · (d + 1 − s/2))` (Skia's
    // analytic rrect, `s` its device thickness up to 1).
    let thickness = match style {
        Style::Fill => (2. * base.half[0] / grad[0]).min(2. * base.half[1] / grad[1]),
        Style::Stroke { width, .. } => (width / grad[0]).min(width / grad[1]),
    };
    let scale = thickness.min(1.);
    // Ganesh's stroked rect on a target that isn't multisampled
    // (`AAStrokeRectOp`): its ramps a pixel wide, from `inset` (half the
    // stroke, at most half a pixel) inside its edges out, at `2·inset /
    // (inset + ½)` coverage within them.
    let stroke_rect = match style {
        Style::Stroke { width, .. } if coverage_target && radii == [0.; 2] => {
            let inset = (0.5 * width / grad[0]).min(0.5 * width / grad[1]).min(0.5);
            Some((inset, 2. * inset / (inset + 0.5)))
        }
        _ => None,
    };
    let (outer, inner) = match style {
        Style::Fill => (base, None),
        Style::Stroke { width, join, .. } => {
            let h = width * 0.5;
            let rounded = base.radii[0] > 0. && base.radii[1] > 0.;
            if !rounded && join == Join::Bevel {
                return None;
            }
            let outer_radii = match (rounded, join) {
                (true, _) => [base.radii[0] + h, base.radii[1] + h],
                (false, Join::Round) => [h, h],
                _ => [0.; 2],
            };
            let outer = Round {
                centre: base.centre,
                half: [base.half[0] + h, base.half[1] + h],
                radii: outer_radii,
            };
            let inner_half = [base.half[0] - h, base.half[1] - h];
            let inner = (inner_half[0] > 0. && inner_half[1] > 0.).then(|| Round {
                centre: base.centre,
                half: inner_half,
                radii: [(base.radii[0] - h).max(0.), (base.radii[1] - h).max(0.)],
            });
            (outer, inner)
        }
    };
    // The outer shape's device bounds, a pixel out.
    let corners = [
        [
            outer.centre[0] - outer.half[0],
            outer.centre[1] - outer.half[1],
        ],
        [
            outer.centre[0] + outer.half[0],
            outer.centre[1] - outer.half[1],
        ],
        [
            outer.centre[0] - outer.half[0],
            outer.centre[1] + outer.half[1],
        ],
        [
            outer.centre[0] + outer.half[0],
            outer.centre[1] + outer.half[1],
        ],
    ]
    .map(|[x, y]| [sx * x + kx * y + tx, ky * x + sy * y + ty]);
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for [x, y] in corners {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    let [cl, ct, cr, cb] = clip.unwrap_or([i32::MIN, i32::MIN, i32::MAX, i32::MAX]);
    let (x0, y0) = (
        (x0 - 1.).floor().max(cl as f32),
        (y0 - 1.).floor().max(ct as f32),
    );
    let (x1, y1) = (
        (x1 + 1.).ceil().min(cr as f32),
        (y1 + 1.).ceil().min(cb as f32),
    );
    if x0 >= x1 || y0 >= y1 || !(x1 - x0).is_finite() || x1 - x0 > 65535. || y1 - y0 > 65535. {
        return Some(Mask::default());
    }
    let (left, top) = (x0 as i32, y0 as i32);
    let (width, height) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut data = Vec::with_capacity(width * height);
    for row in 0..height {
        let py = (top + row as i32) as f32 + 0.5 - ty;
        for col in 0..width {
            let px = (left + col as i32) as f32 + 0.5 - tx;
            let q = [inv[0] * px + inv[1] * py, inv[2] * px + inv[3] * py];
            let mut d = distance(&outer, q, inv, grad);
            if let Some(inner) = &inner {
                d = d.min(-distance(inner, q, inv, grad));
            }
            let c = match stroke_rect {
                Some((inset, full)) => full * (d + 1. - inset).clamp(0., 1.),
                None => (scale * (d + 1. - 0.5 * scale)).clamp(0., 1.),
            };
            data.push((c * 255. + 0.5) as u8);
        }
    }
    Some(Mask {
        left,
        top,
        width: width as u32,
        height: height as u32,
        data,
    })
}

/// `q`'s distance in device pixels to `shape`'s edge, positive inside: to its
/// nearer side, or in a corner to its ellipse to first order.
fn distance(shape: &Round, q: [f32; 2], inv: [f32; 4], grad: [f32; 2]) -> f32 {
    let (ox, oy) = (q[0] - shape.centre[0], q[1] - shape.centre[1]);
    let (u, v) = (ox.abs(), oy.abs());
    let [rx, ry] = shape.radii;
    let (cx, cy) = (shape.half[0] - rx, shape.half[1] - ry);
    if rx > 0. && ry > 0. && u > cx && v > cy {
        let (x, y) = ((u - cx) * ox.signum(), (v - cy) * oy.signum());
        let f = (x / rx) * (x / rx) + (y / ry) * (y / ry) - 1.;
        let (gx, gy) = (2. * x / (rx * rx), 2. * y / (ry * ry));
        // ∇f in device space: invᵀ · ∇f.
        let g = (inv[0] * gx + inv[2] * gy).hypot(inv[1] * gx + inv[3] * gy);
        return match g > 0. {
            true => -f / g,
            false => f32::MAX,
        };
    }
    ((shape.half[0] - u) / grad[0]).min((shape.half[1] - v) / grad[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [f32; 6] = [1., 0., 0., 1., 0., 0.];

    /// Covered on a multisampled target (Chrome on macOS, Linux).
    fn coverage(
        shape: Shape,
        style: Style,
        transform: [f32; 6],
        clip: Option<[i32; 4]>,
    ) -> Option<Mask> {
        super::coverage(shape, style, transform, false, clip)
    }

    /// The coverage at (x, y), none outside the mask.
    fn at(mask: &Mask, x: i32, y: i32) -> u8 {
        let (col, row) = (x - mask.left, y - mask.top);
        if col < 0 || row < 0 || col >= mask.width as i32 || row >= mask.height as i32 {
            return 0;
        }
        mask.data[(row * mask.width as i32 + col) as usize]
    }

    #[test]
    fn a_rect_covers_its_edge_pixels_by_how_far_in_they_reach() {
        let mask = coverage(
            Shape::RoundRect([2.25, 3.5, 8.75, 9.], [0.; 2]),
            Style::Fill,
            ID,
            None,
        )
        .unwrap();
        // Left edge three quarters into pixel 2, top half into row 3.
        assert_eq!(at(&mask, 2, 5), 191);
        assert_eq!(at(&mask, 5, 3), 128);
        assert_eq!(at(&mask, 8, 5), 191);
        assert_eq!(at(&mask, 5, 5), 255);
        assert_eq!(at(&mask, 1, 5), 0);
        // A corner pixel by its nearer edge, as Chrome's rect op covers it.
        assert_eq!(at(&mask, 2, 3), 128);
    }

    #[test]
    fn a_circle_covers_by_distance_from_its_centre() {
        let mask = coverage(
            Shape::RoundRect([0., 0., 20., 20.], [10., 10.]),
            Style::Fill,
            ID,
            None,
        )
        .unwrap();
        for (x, y) in [(10, 0), (0, 10), (3, 3), (16, 2), (10, 10)] {
            let d = 10. - ((x as f32 + 0.5 - 10.).powi(2) + (y as f32 + 0.5 - 10.).powi(2)).sqrt();
            let want = ((d + 0.5).clamp(0., 1.) * 255.).round();
            assert!(
                (f32::from(at(&mask, x, y)) - want).abs() <= 3.,
                "{x},{y}: {} {want}",
                at(&mask, x, y)
            );
        }
    }

    #[test]
    fn a_stroke_covers_between_its_outer_and_inner_shapes() {
        let ring = Style::Stroke {
            width: 2.,
            join: Join::Miter,
            cap: Cap::Butt,
        };
        let mask = coverage(
            Shape::RoundRect([4., 4., 16., 16.], [0.; 2]),
            ring,
            ID,
            None,
        )
        .unwrap();
        assert_eq!(at(&mask, 3, 10), 255);
        assert_eq!(at(&mask, 4, 10), 255);
        assert_eq!(at(&mask, 5, 10), 0);
        assert_eq!(at(&mask, 2, 10), 0);
        // A mitred corner is square; a bevelled one is a path's.
        assert_eq!(at(&mask, 3, 3), 255);
        let bevel = Style::Stroke {
            width: 2.,
            join: Join::Bevel,
            cap: Cap::Butt,
        };
        assert!(
            coverage(
                Shape::RoundRect([4., 4., 16., 16.], [0.; 2]),
                bevel,
                ID,
                None
            )
            .is_none()
        );
    }

    #[test]
    fn a_stroked_line_is_its_rect_turned_and_mapped() {
        let stroke = Style::Stroke {
            width: 2.,
            join: Join::Miter,
            cap: Cap::Butt,
        };
        let line = coverage(Shape::Line([2., 10.], [18., 10.]), stroke, ID, None).unwrap();
        let rect = coverage(
            Shape::RoundRect([2., 9., 18., 11.], [0.; 2]),
            Style::Fill,
            ID,
            None,
        )
        .unwrap();
        for y in 8..13 {
            for x in 1..19 {
                assert!(at(&line, x, y).abs_diff(at(&rect, x, y)) <= 1, "{x},{y}");
            }
        }
        // Scaled 2x about the origin, it is twice as wide and long.
        let scaled = coverage(
            Shape::Line([2., 10.], [18., 10.]),
            stroke,
            [2., 0., 0., 2., 0., 0.],
            None,
        )
        .unwrap();
        assert_eq!(at(&scaled, 20, 18), 255);
        assert_eq!(at(&scaled, 20, 22), 0);
        assert!(
            coverage(
                Shape::Line([2., 10.], [18., 10.]),
                Style::Stroke {
                    width: 2.,
                    join: Join::Miter,
                    cap: Cap::Round
                },
                ID,
                None
            )
            .is_none()
        );
    }

    #[test]
    fn a_shape_thinner_than_a_pixel_covers_in_proportion() {
        // A quarter-pixel line over [20, 20.25]: Chrome's 24 and 40 (its
        // ramp narrowed to a quarter), where saturate(d + 0.5) gives 0 and 64.
        let stroke = Style::Stroke {
            width: 0.25,
            join: Join::Miter,
            cap: Cap::Butt,
        };
        let line = coverage(Shape::Line([20.125, 0.], [20.125, 10.]), stroke, ID, None).unwrap();
        assert_eq!([19, 20, 21].map(|x| at(&line, x, 5)), [24, 40, 0],);
        // A filled rect as thin covers the same.
        let rect = coverage(
            Shape::RoundRect([20., 0., 20.25, 10.], [0.; 2]),
            Style::Fill,
            ID,
            None,
        )
        .unwrap();
        assert_eq!([19, 20, 21].map(|x| at(&rect, x, 5)), [24, 40, 0]);
        // A pixel or more wide, the ramp is the whole pixel's.
        let wide = coverage(
            Shape::RoundRect([20., 0., 21.25, 10.], [0.; 2]),
            Style::Fill,
            ID,
            None,
        )
        .unwrap();
        assert_eq!([19, 20, 21].map(|x| at(&wide, x, 5)), [0, 255, 64]);
    }

    #[test]
    fn ganesh_strokes_a_rect_under_a_pixel_wide_with_its_coverage_scaled() {
        // Windows Chrome's stroked rects: a quarter-pixel stroke on a pixel
        // edge covers 0.2 either side, half a pixel one 0.333, and three
        // quarters centred on a pixel 0.857.
        let rect = |width: f32, x: f32| {
            let style = Style::Stroke {
                width,
                join: Join::Miter,
                cap: Cap::Butt,
            };
            super::coverage(
                Shape::RoundRect([x, 10., x + 16., 34.], [0.; 2]),
                style,
                ID,
                true,
                None,
            )
            .unwrap()
        };
        let quarter = rect(0.25, 18.);
        assert_eq!(
            [16, 17, 18, 19].map(|x| at(&quarter, x, 20)),
            [0, 51, 51, 0]
        );
        let half = rect(0.5, 18.);
        assert_eq!([17, 18].map(|x| at(&half, x, 20)), [85, 85]);
        let three = rect(0.75, 18.5);
        assert_eq!([17, 18, 19].map(|x| at(&three, x, 20)), [0, 219, 0]);
        // Two pixels wide, it is the rect's edge ramps as on any target.
        let wide = rect(2., 18.);
        assert_eq!([16, 17, 18, 19].map(|x| at(&wide, x, 20)), [0, 255, 255, 0]);
    }
}
