//! A circle stroked with butt caps and a dash of one on and one off interval,
//! as Ganesh covers it (`ButtCapDashedCircleOp`): analytically, not as a
//! path. Each pixel is covered by its distance to the ring's two edges,
//! `saturate(d + 0.5)` each, times its cover by the dashes, each dash's end
//! taken as the chord to the pixel's angle on the circle through it.

use core::f32::consts::TAU;

use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::Mask;

/// GLSL's `mod`: `x − y·floor(x / y)`, signed as `y`.
fn glsl_mod(x: f32, y: f32) -> f32 {
    x - y * (x / y).floor()
}

/// A dash end `angle` away (radians, positive inside the dash) covers a
/// pixel `diameter` from the centre (twice its distance) by the chord.
fn dash_edge(angle: f32, diameter: f32) -> f32 {
    // Skia's own bound, a little short of π.
    #[allow(clippy::approx_constant)]
    let angle = angle.clamp(-3.1415, 3.1415);
    (diameter * (angle / 2.).sin() + 0.5).clamp(0., 1.)
}

/// A circle about `centre`, `radius` in its own units, stroked `width` wide
/// with butt caps, dashed `on` then `off` from `phase` in, mapped by
/// `transform` (sx, ky, kx, sy, tx, ty) into device pixels, within `clip`.
/// None where Ganesh wouldn't draw it so: a transform that isn't a
/// similarity, a stroke as wide as the circle, an interval that is empty.
pub(crate) fn dashed(
    centre: [f32; 2],
    radius: f32,
    width: f32,
    [on, off, phase]: [f32; 3],
    transform: [f32; 6],
    clip: Option<[i32; 4]>,
) -> Option<Mask> {
    let [sx, ky, kx, sy, tx, ty] = transform;
    // A similarity: its columns as long as each other and square to it.
    let (a, b) = (sx.hypot(ky), kx.hypot(sy));
    let det = sx * sy - kx * ky;
    if !(radius > 0. && on > 0. && off > 0. && width < 2. * radius)
        || a.is_nan()
        || a <= 0.
        || (a - b).abs() > a * 1e-5
        || (sx * kx + ky * sy).abs() > a * b * 1e-5
    {
        return None;
    }
    let length = on + off;
    // Skia's dash phase, into [0, length).
    let mut phase = phase;
    if phase < 0. {
        phase = -phase;
        if phase > length {
            phase %= length;
        }
        phase = length - phase;
        if phase == length {
            phase = 0.;
        }
    } else if phase >= length {
        phase %= length;
    }
    let (on_angle, total) = (on / radius, length / radius);
    let phase = (phase / radius + total / 2.) % total - total / 2.;
    // Device space: the start's angle (the local +x), and whether the
    // transform turns the circle over.
    let scale = det.abs().sqrt();
    let reflect = det < 0.;
    let start = ky.atan2(sx);
    let start = if reflect { -start } else { start };
    let (cx, cy) = (
        sx * centre[0] + kx * centre[1] + tx,
        ky * centre[0] + sy * centre[1] + ty,
    );
    let device_width = width * scale;
    let half = match device_width.abs() <= 1. / 4096. {
        true => 0.5,
        false => device_width / 2.,
    };
    let outer = radius * scale + half + 0.5;
    let inner = radius * scale - half - 0.5;
    let norm_inner = inner / outer;

    // The vertex shader's dashes either side of where 2π meets 0.
    let mut last = glsl_mod(TAU, total);
    if last == 0. {
        last = total;
    }
    let mut offset = 0.;
    if -phase >= last {
        offset = -total;
    } else if phase > total - last {
        offset = total;
    }
    let wrap_x = -last + offset - phase;
    let wrap_y = (wrap_x + on_angle).min(0.);
    let mut offset = 0.;
    if phase >= on_angle {
        offset = total;
    } else if -phase > total - on_angle {
        offset = -total;
    }
    let wrap_z = last + offset - phase;
    let wrap_w = wrap_z + on_angle;
    let wrap_z = wrap_z.max(last);

    let [cl, ct, cr, cb] = clip.unwrap_or([i32::MIN, i32::MIN, i32::MAX, i32::MAX]);
    let x0 = (cx - outer).floor().max(cl as f32);
    let y0 = (cy - outer).floor().max(ct as f32);
    let x1 = (cx + outer).ceil().min(cr as f32);
    let y1 = (cy + outer).ceil().min(cb as f32);
    if x0 >= x1 || y0 >= y1 || !(x1 - x0).is_finite() || x1 - x0 > 65535. || y1 - y0 > 65535. {
        return Some(Mask::default());
    }
    let (left, top) = (x0 as i32, y0 as i32);
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut data = Vec::with_capacity(w * h);
    const EPSILON: f32 = 0.01;
    for row in 0..h {
        let ey = ((top + row as i32) as f32 + 0.5 - cy) / outer;
        let ey = if reflect { -ey } else { ey };
        for col in 0..w {
            let ex = ((left + col as i32) as f32 + 0.5 - cx) / outer;
            let d = ex.hypot(ey) * outer;
            let mut alpha = (outer - d).clamp(0., 1.) * (d - outer * norm_inner).clamp(0., 1.);
            if alpha > 0. {
                let from_start = glsl_mod(ey.atan2(ex) - start, TAU);
                let x = glsl_mod(from_start, total);
                let diameter = 2. * d;
                let mut curr = [-phase, on_angle - phase];
                let mut next = [total - phase, total + on_angle - phase];
                let mut prev = [-total - phase, -total + on_angle - phase];
                let cover = |dash: [f32; 2]| {
                    dash_edge(x - dash[0], diameter) * dash_edge(dash[1] - x, diameter)
                };
                let mut dash = 0.;
                if from_start - x + total >= TAU + EPSILON {
                    dash += cover([wrap_z, wrap_w]);
                    curr[1] = curr[1].min(last);
                    if next[0] >= last {
                        next = [1000.; 2];
                    } else {
                        next[1] = next[1].min(last);
                    }
                }
                if from_start - x - total < -EPSILON {
                    dash += cover([wrap_x, wrap_y]);
                    curr[0] = curr[0].max(0.);
                    if prev[1] <= 0. {
                        prev = [1000.; 2];
                    } else {
                        prev[0] = prev[0].max(0.);
                    }
                }
                dash += cover(curr) + cover(next) + cover(prev);
                alpha *= dash.min(1.);
            }
            data.push((alpha * 255. + 0.5) as u8);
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

    const ID: [f32; 6] = [1., 0., 0., 1., 0., 0.];

    fn at(mask: &Mask, x: i32, y: i32) -> u8 {
        let (col, row) = (x - mask.left, y - mask.top);
        if col < 0 || row < 0 || col >= mask.width as i32 || row >= mask.height as i32 {
            return 0;
        }
        mask.data[(row * mask.width as i32 + col) as usize]
    }

    #[test]
    fn a_dashed_circle_starts_its_first_dash_at_three_o_clock_and_turns_clockwise() {
        // r = 20, on and off a tenth of a turn each: the first dash from 0
        // to 36° (y down), the first gap from 36° to 72°.
        let quarter = core::f32::consts::FRAC_PI_2 * 20. / 2.5;
        let mask = dashed([30., 30.], 20., 3., [quarter, quarter, 0.], ID, None).unwrap();
        let polar = |deg: f32| {
            let t = deg.to_radians();
            at(
                &mask,
                (30. + 20. * t.cos()) as i32,
                (30. + 20. * t.sin()) as i32,
            )
        };
        assert_eq!(polar(18.), 255);
        assert_eq!(polar(54.), 0);
        assert_eq!(polar(90.), 255);
        assert_eq!(polar(-18.), 0);
        // Off the ring, nothing.
        assert_eq!(at(&mask, 30, 30), 0);
        // A phase of one interval swaps dashes and gaps.
        let swapped = dashed([30., 30.], 20., 3., [quarter, quarter, quarter], ID, None).unwrap();
        let t = 54f32.to_radians();
        assert_eq!(
            at(
                &swapped,
                (30. + 20. * t.cos()) as i32,
                (30. + 20. * t.sin()) as i32
            ),
            255
        );
    }

    #[test]
    fn a_dashed_circle_is_a_path_where_ganesh_wouldnt_take_it_as_one() {
        // Skewed, as wide as the circle, or an interval empty.
        assert!(
            dashed(
                [0.; 2],
                10.,
                2.,
                [3., 3., 0.],
                [1., 0., 0.5, 1., 0., 0.],
                None
            )
            .is_none()
        );
        assert!(dashed([0.; 2], 10., 20., [3., 3., 0.], ID, None).is_none());
        assert!(dashed([0.; 2], 10., 2., [0., 3., 0.], ID, None).is_none());
        assert!(dashed([0.; 2], 10., 2., [3., 0., 0.], ID, None).is_none());
        // Turned and scaled, it is one.
        assert!(
            dashed(
                [0.; 2],
                10.,
                2.,
                [3., 3., 0.],
                [0., 2., -2., 0., 0., 0.],
                None
            )
            .is_some()
        );
    }
}
