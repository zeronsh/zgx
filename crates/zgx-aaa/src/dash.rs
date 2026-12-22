//! Skia's dash path effect (`SkDashPath::InternalFilter`), measuring each
//! contour as `SkContourMeasure` does, conics too: Chrome dashes a stroke
//! this way before stroking it (a circle's quarter turns as conics, so its
//! dashes fall where Chrome's do). Ported with tiny-skia's port of the same
//! (BSD-3-Clause, Copyright 2006 The Android Open Source Project, 2020 Yevhenii
//! Reizner) for quads and cubics.

use alloc::vec::Vec;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::stroke::{Contour, P, Seg};

/// `SkContourMeasure`'s t steps.
const MAX_T: u32 = 0x3FFF_FFFF;

/// `contours` dashed by `intervals` (on, off, ...) from `phase`, measured to
/// within half a pixel of a device `res_scale` units a unit
/// (`ComputeResScaleForStroking`). None when the intervals dash nothing
/// (Skia makes no path effect of them): the stroke is solid.
pub(crate) fn dash(
    contours: &[Contour],
    intervals: &[f32],
    phase: f32,
    res_scale: f32,
) -> Option<Vec<Contour>> {
    if intervals.len() < 2
        || !intervals.len().is_multiple_of(2)
        || intervals
            .iter()
            .any(|i| i.is_nan() || *i < 0. || !i.is_finite())
        || !phase.is_finite()
    {
        return None;
    }
    let length: f32 = intervals.iter().sum();
    if length <= 0. || !length.is_finite() {
        return None;
    }
    // `CalcDashParameters`: the phase within the intervals, a negative one
    // flipped.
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
    let (initial_length, initial_index) = first_interval(intervals, phase);
    let tolerance = 0.5 / res_scale;
    let mut out = Vec::new();
    for contour in contours {
        let Some(measure) = Measure::new(contour, tolerance) else {
            continue;
        };
        let length_of = measure.length();
        // Skia gives up on a contour of a million dashes.
        if length_of * (intervals.len() / 2) as f32 / length > 1_000_000. {
            return Some(Vec::new());
        }
        let mut skip_first = measure.closed;
        let mut added = false;
        let mut index = initial_index;
        let (mut distance, mut dash) = (0f64, initial_length as f64);
        while distance < length_of as f64 {
            added = false;
            if index % 2 == 0 && !skip_first {
                added = true;
                measure.segment(distance as f32, (distance + dash) as f32, &mut out, true);
            }
            distance += dash;
            skip_first = false;
            index = (index + 1) % intervals.len();
            dash = intervals[index] as f64;
        }
        // A closed contour's last dash goes on into its (skipped) first.
        if measure.closed && initial_index % 2 == 0 && initial_length >= 0. {
            measure.segment(0., initial_length, &mut out, !added);
        }
    }
    Some(out)
}

/// `find_first_interval`: the length left of the interval `phase` falls in,
/// and its index.
fn first_interval(intervals: &[f32], mut phase: f32) -> (f32, usize) {
    for (i, &gap) in intervals.iter().enumerate() {
        if phase > gap || (phase == gap && gap != 0.) {
            phase -= gap;
        } else {
            return (gap - phase, i);
        }
    }
    (intervals[0], 0)
}

/// A measured contour: its pieces (a closed one's line back included) and
/// the distance along it at each step of each.
struct Measure {
    pieces: Vec<Seg>,
    /// (distance at its end, its piece, its t step).
    steps: Vec<(f32, usize, u32)>,
    closed: bool,
}

impl Measure {
    fn new(contour: &Contour, tolerance: f32) -> Option<Self> {
        let mut pieces: Vec<Seg> = contour.segs.clone();
        if contour.closed
            && let (Some(first), Some(last)) = (pieces.first(), pieces.last())
            && last.end() != first.start()
        {
            pieces.push(Seg::Line(last.end(), first.start()));
        }
        let mut measure = Measure {
            pieces: Vec::new(),
            steps: Vec::new(),
            closed: contour.closed,
        };
        let mut distance = 0f32;
        for piece in pieces {
            let index = measure.pieces.len();
            let before = measure.steps.len();
            distance = match piece {
                Seg::Line(a, b) => {
                    let next = distance + dist(a, b);
                    if next > distance {
                        measure.steps.push((next, index, MAX_T));
                    }
                    next
                }
                Seg::Quad(q) => measure.quad(q, distance, 0, MAX_T, index, tolerance),
                Seg::Conic(q, w) => {
                    measure.conic(q, w, distance, 0, q[0], MAX_T, q[2], index, tolerance)
                }
                Seg::Cubic(c) => measure.cubic(c, distance, 0, MAX_T, index, tolerance),
            };
            // A piece adding no length keeps no index.
            if measure.steps.len() > before {
                measure.pieces.push(piece);
            }
        }
        (!measure.steps.is_empty()).then_some(measure)
    }

    fn length(&self) -> f32 {
        self.steps.last().map_or(0., |s| s.0)
    }

    fn quad(&mut self, q: [P; 3], d: f32, min: u32, max: u32, index: usize, tol: f32) -> f32 {
        // (a/4 + b/2 + c/4) − (a/2 + c/2)
        let dx = q[1][0] * 0.5 - (q[0][0] + q[2][0]) * 0.5 * 0.5;
        let dy = q[1][1] * 0.5 - (q[0][1] + q[2][1]) * 0.5 * 0.5;
        if (max - min) >> 10 != 0 && dx.abs().max(dy.abs()) > tol {
            let half = (min + max) >> 1;
            let (a, b) = chop_quad(q, 0.5);
            let d = self.quad(a, d, min, half, index, tol);
            return self.quad(b, d, half, max, index, tol);
        }
        self.step(d, dist(q[0], q[2]), index, max)
    }

    #[allow(clippy::too_many_arguments)]
    fn conic(
        &mut self,
        q: [P; 3],
        w: f32,
        d: f32,
        min: u32,
        min_p: P,
        max: u32,
        max_p: P,
        index: usize,
        tol: f32,
    ) -> f32 {
        let half = (min + max) >> 1;
        let half_p = conic_at(q, w, half as f32 * (1. / MAX_T as f32));
        if !(half_p[0].is_finite() && half_p[1].is_finite()) {
            return d;
        }
        let mid = [(min_p[0] + max_p[0]) * 0.5, (min_p[1] + max_p[1]) * 0.5];
        let off = (half_p[0] - mid[0]).abs().max((half_p[1] - mid[1]).abs());
        if (max - min) >> 10 != 0 && off > tol {
            let d = self.conic(q, w, d, min, min_p, half, half_p, index, tol);
            return self.conic(q, w, d, half, half_p, max, max_p, index, tol);
        }
        self.step(d, dist(min_p, max_p), index, max)
    }

    fn cubic(&mut self, c: [P; 4], d: f32, min: u32, max: u32, index: usize, tol: f32) -> f32 {
        let exceeds = |p: P, t: f32| {
            let x = c[0][0] + (c[3][0] - c[0][0]) * t;
            let y = c[0][1] + (c[3][1] - c[0][1]) * t;
            (x - p[0]).abs().max((y - p[1]).abs()) > tol
        };
        if (max - min) >> 10 != 0 && (exceeds(c[1], 1. / 3.) || exceeds(c[2], 2. / 3.)) {
            let half = (min + max) >> 1;
            let (a, b) = chop_cubic(c, 0.5);
            let d = self.cubic(a, d, min, half, index, tol);
            return self.cubic(b, d, half, max, index, tol);
        }
        self.step(d, dist(c[0], c[3]), index, max)
    }

    fn step(&mut self, d: f32, by: f32, index: usize, t: u32) -> f32 {
        let next = d + by;
        if next > d {
            self.steps.push((next, index, t));
        }
        next
    }

    /// `distanceToSegment`: the step `distance` falls in, and its t there.
    fn at(&self, distance: f32) -> (usize, f32) {
        // `SkTSearch`: the first step reaching it.
        let index = self
            .steps
            .partition_point(|s| s.0 < distance)
            .min(self.steps.len() - 1);
        let step = self.steps[index];
        let (mut start_t, mut start_d) = (0., 0.);
        if index > 0 {
            let before = self.steps[index - 1];
            start_d = before.0;
            if before.1 == step.1 {
                start_t = before.2 as f32 * (1. / MAX_T as f32);
            }
        }
        let t = start_t
            + (step.2 as f32 * (1. / MAX_T as f32) - start_t) * (distance - start_d)
                / (step.0 - start_d);
        (index, t)
    }

    /// `getSegment`: the contour from `start` to `stop` along it, begun anew
    /// (`move_to`) or going on from the last of `out`.
    fn segment(&self, start: f32, stop: f32, out: &mut Vec<Contour>, move_to: bool) {
        let (start, stop) = (start.max(0.), stop.min(self.length()));
        if start.is_nan() || stop.is_nan() || start > stop {
            return;
        }
        let (mut step, mut start_t) = self.at(start);
        let (stop_step, stop_t) = self.at(stop);
        if !(start_t.is_finite() && stop_t.is_finite()) {
            return;
        }
        if move_to || out.is_empty() {
            let at = point_at(&self.pieces[self.steps[step].1], start_t);
            out.push(Contour {
                segs: Vec::new(),
                closed: false,
                dot: Some(at),
            });
        }
        let contour = out.last_mut().unwrap();
        let mut last = contour
            .segs
            .last()
            .map_or_else(|| contour.dot.unwrap(), |s| s.end());
        let mut add = |piece: &Seg, from: f32, to: f32| {
            if let Some(seg) = piece_between(piece, from, to, last) {
                last = seg.end();
                if seg.is_point() {
                    // A dash of no length: the stroke caps it (a point).
                    return;
                }
                contour.segs.push(seg);
            }
        };
        let (piece, stop_piece) = (self.steps[step].1, self.steps[stop_step].1);
        if piece == stop_piece {
            add(&self.pieces[piece], start_t, stop_t);
        } else {
            let mut piece = piece;
            loop {
                add(&self.pieces[piece], start_t, 1.);
                // The next step on another piece.
                while self.steps[step].1 == piece {
                    step += 1;
                }
                piece = self.steps[step].1;
                start_t = 0.;
                if piece >= stop_piece {
                    break;
                }
            }
            add(&self.pieces[piece], 0., stop_t);
        }
        if !contour.segs.is_empty() {
            contour.dot = None;
        }
    }
}

/// `SkContourMeasure_segTo`: `piece` from `from` to `to`, starting at `last`.
fn piece_between(piece: &Seg, from: f32, to: f32, last: P) -> Option<Seg> {
    if from == to {
        // A dash of no length: a line of none, capped by the stroke.
        return Some(Seg::Line(last, last));
    }
    Some(match *piece {
        Seg::Line(a, b) => Seg::Line(
            last,
            match to == 1. {
                true => b,
                false => [a[0] + (b[0] - a[0]) * to, a[1] + (b[1] - a[1]) * to],
            },
        ),
        Seg::Quad(q) => {
            let q = match (from == 0., to == 1.) {
                (true, true) => q,
                (true, false) => chop_quad(q, to).0,
                (false, true) => chop_quad(q, from).1,
                (false, false) => chop_quad(chop_quad(q, from).1, (to - from) / (1. - from)).0,
            };
            Seg::Quad([last, q[1], q[2]])
        }
        Seg::Cubic(c) => {
            let c = match (from == 0., to == 1.) {
                (true, true) => c,
                (true, false) => chop_cubic(c, to).0,
                (false, true) => chop_cubic(c, from).1,
                (false, false) => chop_cubic(chop_cubic(c, from).1, (to - from) / (1. - from)).0,
            };
            Seg::Cubic([last, c[1], c[2], c[3]])
        }
        Seg::Conic(q, w) => {
            let (q, w) = match (from == 0., to == 1.) {
                (true, true) => (q, w),
                (true, false) => chop_conic(q, w, to)?.0,
                (false, true) => chop_conic(q, w, from)?.1,
                (false, false) => conic_between(q, w, from, to),
            };
            Seg::Conic([last, q[1], q[2]], w)
        }
    })
}

/// `compute_pos_tan`'s position.
fn point_at(piece: &Seg, t: f32) -> P {
    match *piece {
        Seg::Line(a, b) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
        Seg::Quad(q) => chop_quad(q, t).0[2],
        Seg::Cubic(c) => chop_cubic(c, t).0[3],
        Seg::Conic(q, w) => conic_at(q, w, t),
    }
}

fn dist(a: P, b: P) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    (dx * dx + dy * dy).sqrt()
}

fn lerp(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// `SkChopQuadAt`.
fn chop_quad(q: [P; 3], t: f32) -> ([P; 3], [P; 3]) {
    let (ab, bc) = (lerp(q[0], q[1], t), lerp(q[1], q[2], t));
    let abc = lerp(ab, bc, t);
    ([q[0], ab, abc], [abc, bc, q[2]])
}

/// `SkChopCubicAt`.
fn chop_cubic(c: [P; 4], t: f32) -> ([P; 4], [P; 4]) {
    let (ab, bc, cd) = (
        lerp(c[0], c[1], t),
        lerp(c[1], c[2], t),
        lerp(c[2], c[3], t),
    );
    let (abc, bcd) = (lerp(ab, bc, t), lerp(bc, cd, t));
    let abcd = lerp(abc, bcd, t);
    ([c[0], ab, abc, abcd], [abcd, bcd, cd, c[3]])
}

/// `SkConicCoeff`: the numerator's (x, y) and the denominator's quadratic
/// coefficients (a, b, c), each evaluated as (a·t + b)·t + c.
fn conic_coeff(q: [P; 3], w: f32) -> ([[f32; 3]; 2], [f32; 3]) {
    let numer = [0, 1].map(|k| {
        let (p0, p1w, p2) = (q[0][k], q[1][k] * w, q[2][k]);
        [p2 - p1w * 2. + p0, (p1w - p0) * 2., p0]
    });
    let b = (w - 1.) * 2.;
    (numer, [-b, b, 1.])
}

fn eval(c: [f32; 3], t: f32) -> f32 {
    (c[0] * t + c[1]) * t + c[2]
}

/// `SkConic::evalAt`.
fn conic_at(q: [P; 3], w: f32, t: f32) -> P {
    let (numer, denom) = conic_coeff(q, w);
    let z = eval(denom, t);
    [eval(numer[0], t) / z, eval(numer[1], t) / z]
}

type Conic = ([P; 3], f32);

/// `SkConic::chopAt(t, dst[2])`, in homogeneous space, each half in standard
/// form.
fn chop_conic(q: [P; 3], w: f32, t: f32) -> Option<(Conic, Conic)> {
    let h = [
        [q[0][0], q[0][1], 1.],
        [q[1][0] * w, q[1][1] * w, w],
        [q[2][0], q[2][1], 1.],
    ];
    let interp = |k: usize| {
        let ab = h[0][k] + (h[1][k] - h[0][k]) * t;
        let bc = h[1][k] + (h[2][k] - h[1][k]) * t;
        [ab, ab + (bc - ab) * t, bc]
    };
    let (x, y, z) = (interp(0), interp(1), interp(2));
    let down = |i: usize| [x[i] / z[i], y[i] / z[i]];
    let root = z[1].sqrt();
    let (w0, w1) = (z[0] / root, z[2] / root);
    let mid = down(1);
    let halves = (([q[0], down(0), mid], w0), ([mid, down(2), q[2]], w1));
    let finite =
        |c: &Conic| c.0.iter().all(|p| p[0].is_finite() && p[1].is_finite()) && c.1.is_finite();
    (finite(&halves.0) && finite(&halves.1)).then_some(halves)
}

/// `SkConic::chopAt(t1, t2, dst)`: the conic from `t1` to `t2`.
fn conic_between(q: [P; 3], w: f32, t1: f32, t2: f32) -> Conic {
    let (numer, denom) = conic_coeff(q, w);
    let at = |t: f32| [eval(numer[0], t), eval(numer[1], t), eval(denom, t)];
    let (a, d, c) = (at(t1), at((t1 + t2) * 0.5), at(t2));
    let b = [0, 1, 2].map(|k| d[k] * 2. - (a[k] + c[k]) * 0.5);
    (
        [
            [a[0] / a[2], a[1] / a[2]],
            [b[0] / b[2], b[1] / b[2]],
            [c[0] / c[2], c[1] / c[2]],
        ],
        b[2] / (a[2] * c[2]).sqrt(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A circle of radius 10 as four quarter conics, as Skia's `addOval`.
    fn circle() -> Contour {
        let w = core::f32::consts::FRAC_1_SQRT_2;
        let q = |a: P, b: P, c: P| Seg::Conic([a, b, c], w);
        Contour {
            segs: alloc::vec![
                q([10., 0.], [10., 10.], [0., 10.]),
                q([0., 10.], [-10., 10.], [-10., 0.]),
                q([-10., 0.], [-10., -10.], [0., -10.]),
                q([0., -10.], [10., -10.], [10., 0.]),
            ],
            closed: true,
            dot: None,
        }
    }

    #[test]
    fn a_circle_measures_its_circumference() {
        let measure = Measure::new(&circle(), 0.5).unwrap();
        let length = measure.length();
        // Chords a little short of 2πr, as Skia's measure is.
        assert!(
            length < 2. * core::f32::consts::PI * 10. && length > 62.,
            "{length}"
        );
    }

    #[test]
    fn dashes_go_round_a_closed_contour_and_join_at_its_start() {
        // On 10, off 5, from 3 in: the last dash runs into the first.
        let dashed = dash(&[circle()], &[10., 5.], 3., 1.).unwrap();
        let length = Measure::new(&circle(), 0.5).unwrap().length();
        let whole = (length / 15.) as usize;
        assert!(
            dashed.len() == whole || dashed.len() == whole + 1,
            "{}",
            dashed.len()
        );
        for contour in &dashed {
            assert!(!contour.closed);
            for pair in contour.segs.windows(2) {
                assert_eq!(pair[0].end(), pair[1].start());
            }
            // Every point on the circle.
            for seg in &contour.segs {
                let r = (seg.end()[0].powi(2) + seg.end()[1].powi(2)).sqrt();
                assert!((r - 10.).abs() < 1e-3, "{r}");
            }
        }
    }

    #[test]
    fn a_dash_of_no_length_is_a_point_and_bad_intervals_dash_nothing() {
        let line = Contour {
            segs: alloc::vec![Seg::Line([0., 0.], [20., 0.])],
            closed: false,
            dot: None,
        };
        let dots = dash(core::slice::from_ref(&line), &[0., 5.], 0., 1.).unwrap();
        assert_eq!(dots.len(), 4);
        assert!(dots.iter().all(|c| c.segs.is_empty() && c.dot.is_some()));
        assert_eq!(dots[1].dot, Some([5., 0.]));
        assert!(dash(core::slice::from_ref(&line), &[0., 0.], 0., 1.).is_none());
        assert!(dash(core::slice::from_ref(&line), &[1., -1.], 0., 1.).is_none());
        assert!(dash(core::slice::from_ref(&line), &[1.], 0., 1.).is_none());
    }
}
