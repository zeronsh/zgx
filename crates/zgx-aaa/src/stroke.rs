//! A stroke as Chrome's GPU raster draws one: Skia's stroke tessellation
//! (Ganesh's `StrokeTessellator`, and Graphite's alike). The path is cut into
//! patches, each a curve that turns at most half a turn plus the join before
//! it; each patch is drawn as a triangle strip whose edges cross the stroke
//! where the curve's parameter or its tangent's angle steps on (parametric
//! and radial segments, `GrStrokeTessellationShader`). Round caps are whole
//! circles drawn as half-turn strokes of a point. The strip is worked out
//! here as the vertex shader works it out, and its triangles are filled.
use alloc::vec::Vec;
use core::f32::consts::PI;
#[allow(unused_imports)]
use core_maths::CoreFloat;

use crate::{Cap, FillRule, Join, Mask, Msaa4, Stroke, Verb, msaa};

pub(crate) type P = [f32; 2];

/// Ganesh's precision: a quarter pixel (`skgpu::tess::kPrecision`).
const PRECISION: f32 = 4.;
/// The most parametric segments a patch takes before it is chopped
/// (`kMaxParametricSegments`), and the most a curve is chopped to.
const MOST: f32 = 32.;
const MOST_PER_CURVE: f32 = 1024.;
/// Chops nearer an end than this are dropped (`FindCubicConvex180Chops`).
const EPSILON: f32 = 1. / 2048.;

/// `points` and `verbs` (user units) stroked by `stroke` and mapped by
/// `transform` (sx, ky, kx, sy, tx, ty: x' = sx·x + kx·y + tx, y' = ky·x +
/// sy·y + ty) into device pixels, within `clip`.
pub(crate) fn stroke(
    points: &[[f32; 2]],
    verbs: &[Verb],
    stroke: &Stroke,
    dash: Option<(&[f32], f32)>,
    transform: [f32; 6],
    gpu: Msaa4,
    clip: Option<[i32; 4]>,
) -> Mask {
    if stroke.width.is_nan() || stroke.width <= 0. {
        return Mask::default();
    }
    let [sx, ky, kx, sy, tx, ty] = transform;
    let mut writer = Writer {
        m: [sx, ky, kx, sy],
        patches: Vec::new(),
        join: [0.; 2],
    };
    let mut contours = contours(points, verbs);
    if let Some((intervals, phase)) = dash {
        // Dashed in the path's space, measured to the device's half pixel
        // (`ComputeResScaleForStroking`), then stroked.
        let res_scale = match (sx * sx + ky * ky).sqrt().max((kx * kx + sy * sy).sqrt()) {
            s if s.is_finite() && s > 0. => s,
            _ => 1.,
        };
        if let Some(dashed) = crate::dash::dash(&contours, intervals, phase, res_scale) {
            contours = dashed;
        }
    }
    for contour in &contours {
        writer.contour(contour, stroke);
    }
    // `SkMatrix::getMaxScale`: the larger singular value.
    let (a, b) = (sx * sx + ky * ky, kx * kx + sy * sy);
    let c = sx * kx + ky * sy;
    let max_scale = ((a + b) * 0.5 + (((a - b) * 0.5) * ((a - b) * 0.5) + c * c).sqrt()).sqrt();
    let radius = stroke.width * 0.5;
    let shader = Shader {
        radius,
        join: match stroke.join {
            Join::Round => -1.,
            Join::Bevel => 0.,
            Join::Miter => stroke.miter_limit,
        },
        m: writer.m,
        radial_per_radian: 0.5
            / (1. - (1. / PRECISION) / (radius * max_scale))
                .max(-1.)
                .acos(),
    };
    let mut lines = Vec::new();
    let mut strip = Vec::new();
    for patch in &writer.patches {
        strip.clear();
        shader.strip(patch, &mut strip);
        for v in &mut strip {
            *v = [sx * v[0] + kx * v[1] + tx, ky * v[0] + sy * v[1] + ty];
        }
        let area = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        // A strip's triangles alternate in winding; when none folds back
        // against the rest, they cover what the strip's outline does.
        let mut sign = 0f32;
        let folded = strip.windows(3).enumerate().any(|(i, v)| {
            let a = area(v[0], v[1], v[2]) * if i % 2 == 0 { 1. } else { -1. };
            match (a == 0., sign == 0.) {
                (true, _) => false,
                (false, true) => {
                    sign = a.signum();
                    false
                }
                (false, false) => a.signum() != sign,
            }
        });
        if sign == 0. {
            continue;
        }
        if !folded {
            // One side up the strip, the other back down, wound as the
            // others are (positive).
            let ring = strip
                .iter()
                .step_by(2)
                .chain(strip.iter().skip(1).step_by(2).rev());
            let ring: Vec<P> = ring.copied().collect();
            let twice: f32 = (0..ring.len())
                .map(|i| {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    a[0] * b[1] - a[1] * b[0]
                })
                .sum();
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                if a != b {
                    lines.push(match twice > 0. {
                        true => [a[0], a[1], b[0], b[1]],
                        false => [b[0], b[1], a[0], a[1]],
                    });
                }
            }
            continue;
        }
        for v in strip.windows(3) {
            let (a, b, c) = (v[0], v[1], v[2]);
            // Each triangle wound the same way: where any covers, the
            // stroke does.
            let (b, c) = match area(a, b, c) {
                area if area > 0. => (b, c),
                area if area < 0. => (c, b),
                _ => continue,
            };
            lines.extend([
                [a[0], a[1], b[0], b[1]],
                [b[0], b[1], c[0], c[1]],
                [c[0], c[1], a[0], a[1]],
            ]);
        }
    }
    // Without a multisampled target, Ganesh fills the stroke's outline
    // through its atlas, placed by the outline's bounds: its points' and
    // its round caps' conic control points' (`SkStroke`'s `RoundCapper`,
    // `SkPath::getBounds`), which reach past the cap.
    let samples = match gpu.coverage_target {
        true => {
            let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for &[x0, y0, x1, y1] in &lines {
                (l, t) = (l.min(x0).min(x1), t.min(y0).min(y1));
                (r, b) = (r.max(x0).max(x1), b.max(y0).max(y1));
            }
            if stroke.cap == Cap::Round {
                for p in round_cap_controls(&contours, radius) {
                    let [x, y] = [sx * p[0] + kx * p[1] + tx, ky * p[0] + sy * p[1] + ty];
                    (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
                }
            }
            msaa::atlas_samples([l, t, r, b], gpu)
        }
        false => msaa::standard(gpu.samples),
    };
    msaa::fill_lines(lines, FillRule::NonZero, samples, gpu.subpixel_bits, clip)
}

/// A piece of a contour, as Skia keeps it (an arc as its conic).
#[derive(Clone, Copy)]
pub(crate) enum Seg {
    Line(P, P),
    Quad([P; 3]),
    Conic([P; 3], f32),
    Cubic([P; 4]),
}

impl Seg {
    /// Whether all its points are one.
    pub(crate) fn is_point(&self) -> bool {
        match self {
            Seg::Line(a, b) => a == b,
            Seg::Quad(q) | Seg::Conic(q, _) => q.iter().all(|p| *p == q[0]),
            Seg::Cubic(c) => c.iter().all(|p| *p == c[0]),
        }
    }

    pub(crate) fn start(&self) -> P {
        match self {
            Seg::Line(a, _) => *a,
            Seg::Quad(q) | Seg::Conic(q, _) => q[0],
            Seg::Cubic(c) => c[0],
        }
    }

    pub(crate) fn end(&self) -> P {
        match self {
            Seg::Line(_, b) => *b,
            Seg::Quad(q) | Seg::Conic(q, _) => q[2],
            Seg::Cubic(c) => c[3],
        }
    }

    /// The direction it leaves its start in (`fillSquareCapPoints`).
    fn first_tangent(&self) -> P {
        let pts: &[P] = match self {
            Seg::Line(a, b) => &[*a, *b],
            Seg::Quad(q) | Seg::Conic(q, _) => q,
            Seg::Cubic(c) => c,
        };
        let start = pts[0];
        pts[1..]
            .iter()
            .map(|p| sub(*p, start))
            .find(|d| *d != [0.; 2])
            .unwrap_or([0.; 2])
    }

    /// The direction it arrives at its end in.
    fn last_tangent(&self) -> P {
        let pts: &[P] = match self {
            Seg::Line(a, b) => &[*a, *b],
            Seg::Quad(q) | Seg::Conic(q, _) => q,
            Seg::Cubic(c) => c,
        };
        pts.windows(2)
            .rev()
            .map(|w| sub(w[1], w[0]))
            .find(|d| *d != [0.; 2])
            .unwrap_or([0.; 2])
    }
}

/// A contour's pieces (degenerate ones left out), whether it closes, and the
/// point of a degenerate piece, for a contour that is nothing else.
pub(crate) struct Contour {
    pub(crate) segs: Vec<Seg>,
    pub(crate) closed: bool,
    pub(crate) dot: Option<P>,
}

fn contours(points: &[[f32; 2]], verbs: &[Verb]) -> Vec<Contour> {
    let mut out = Vec::new();
    let mut current = Contour {
        segs: Vec::new(),
        closed: false,
        dot: None,
    };
    let (mut at, mut start, mut last) = (0usize, [0f32; 2], [0f32; 2]);
    let mut open = false;
    let finish = |out: &mut Vec<Contour>, current: &mut Contour| {
        let done = core::mem::replace(
            current,
            Contour {
                segs: Vec::new(),
                closed: false,
                dot: None,
            },
        );
        if !done.segs.is_empty() || done.dot.is_some() {
            out.push(done);
        }
    };
    for &verb in verbs {
        let need = match verb {
            Verb::Move | Verb::Line => 1,
            Verb::Quad => 2,
            Verb::Cubic => 3,
            Verb::Close => 0,
        };
        let Some(p) = points.get(at..at + need) else {
            break;
        };
        at += need;
        if verb != Verb::Move && verb != Verb::Close && !open {
            // A verb after a close goes on from where the contour began.
            last = start;
            open = true;
        }
        let seg = match verb {
            Verb::Move => {
                finish(&mut out, &mut current);
                (start, last, open) = (p[0], p[0], true);
                continue;
            }
            Verb::Close => {
                if open {
                    current.closed = !current.segs.is_empty();
                    if current.segs.is_empty() {
                        current.dot = Some(last);
                    }
                    finish(&mut out, &mut current);
                    (last, open) = (start, false);
                }
                continue;
            }
            Verb::Line => Seg::Line(last, p[0]),
            Verb::Quad => Seg::Quad([last, p[0], p[1]]),
            Verb::Cubic => {
                let c = [last, p[0], p[1], p[2]];
                match msaa::arc(&c) {
                    Some((corner, w)) => Seg::Conic([c[0], corner, c[3]], w),
                    None => Seg::Cubic(c),
                }
            }
        };
        let pts: &[P] = match &seg {
            Seg::Line(a, b) => &[*a, *b],
            Seg::Quad(q) | Seg::Conic(q, _) => q,
            Seg::Cubic(c) => c,
        };
        if pts.iter().all(|q| *q == pts[0]) {
            current.dot = Some(pts[0]);
        } else {
            current.segs.push(seg);
        }
        last = seg.end();
    }
    finish(&mut out, &mut current);
    out
}

/// A patch the tessellator draws: a cubic, or a conic (weight `w` ≥ 0, its
/// last point doubled), and the control point its join comes from.
struct Patch {
    p: [P; 4],
    w: f32,
    join: P,
}

/// `StrokeIterator` and `PatchWriter`: contours into patches.
struct Writer {
    /// The transform's linear part (sx, ky, kx, sy).
    m: [f32; 4],
    patches: Vec<Patch>,
    /// The control point the next patch joins from.
    join: P,
}

impl Writer {
    fn contour(&mut self, contour: &Contour, stroke: &Stroke) {
        let r = stroke.width * 0.5;
        let segs = &contour.segs;
        let (Some(first), Some(last)) = (segs.first(), segs.last()) else {
            // A contour of one point: a stroke-width circle or square there.
            let Some(dot) = contour.dot else { return };
            match stroke.cap {
                Cap::Butt => {}
                Cap::Round => self.circle(dot),
                Cap::Square => {
                    let (a, b) = ([dot[0] - r, dot[1]], [dot[0] + r, dot[1]]);
                    self.join = a;
                    self.line(a, b);
                }
            }
            return;
        };
        if contour.closed {
            // Each piece joins the one before; the first, the last (or the
            // line back to the start).
            let back = (last.end() != first.start()).then(|| Seg::Line(last.end(), first.start()));
            self.join = tangent_point(&back.unwrap_or(*last));
            for seg in segs.iter().chain(back.iter()) {
                self.seg(seg);
            }
            return;
        }
        match stroke.cap {
            Cap::Butt => {
                self.join = first.start();
                segs.iter().for_each(|seg| self.seg(seg));
            }
            Cap::Round => {
                self.circle(last.end());
                self.circle(first.start());
                self.join = first.start();
                segs.iter().for_each(|seg| self.seg(seg));
            }
            Cap::Square => {
                let out = |d: P, by: f32| {
                    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
                    [d[0] * by / len, d[1] * by / len]
                };
                let back = out(first.first_tangent(), -r);
                let begin = [first.start()[0] + back[0], first.start()[1] + back[1]];
                self.join = begin;
                self.line(begin, first.start());
                segs.iter().for_each(|seg| self.seg(seg));
                let on = out(last.last_tangent(), r);
                self.line(last.end(), [last.end()[0] + on[0], last.end()[1] + on[1]]);
            }
        }
    }

    fn seg(&mut self, seg: &Seg) {
        match *seg {
            Seg::Line(a, b) => self.line(a, b),
            Seg::Quad(q) => {
                let (a, b) = (sub(q[1], q[0]), sub(q[2], q[1]));
                if cross(a, b) == 0. && dot(a, b) < 0. {
                    // A flat quad turning back: its cusp is where it stops.
                    let d = [
                        q[0][0] - 2. * q[1][0] + q[2][0],
                        q[0][1] - 2. * q[1][1] + q[2][1],
                    ];
                    let t = dot(sub(q[0], q[1]), d) / dot(d, d);
                    let cusp = at_quad(&q, t);
                    self.circle(cusp);
                    self.join = cusp;
                    self.line(q[0], cusp);
                    self.line(cusp, q[2]);
                } else {
                    let c = [
                        q[0],
                        lerp(q[0], q[1], 2. / 3.),
                        lerp(q[2], q[1], 2. / 3.),
                        q[2],
                    ];
                    self.cubic(c);
                }
            }
            Seg::Conic(c, w) => self.conic(c, w),
            Seg::Cubic(c) => match convex_180_chops(&c) {
                (0, _, _) => self.cubic(c),
                (1, t, cusps) => {
                    let (mut a, mut b) = (sub_cubic(&c, 0., t[0]), sub_cubic(&c, t[0], 1.));
                    if cusps {
                        let cusp = a[3];
                        self.circle(cusp);
                        (a[2], b[1]) = (cusp, cusp);
                    }
                    self.cubic(a);
                    self.cubic(b);
                }
                (_, t, cusps) => {
                    let pieces = [
                        sub_cubic(&c, 0., t[0]),
                        sub_cubic(&c, t[0], t[1]),
                        sub_cubic(&c, t[1], 1.),
                    ];
                    if cusps {
                        let (c1, c2) = (pieces[0][3], pieces[1][3]);
                        self.circle(c1);
                        self.circle(c2);
                        self.line(c[0], c1);
                        self.line(c1, c2);
                        self.line(c2, c[3]);
                    } else {
                        pieces.into_iter().for_each(|piece| self.cubic(piece));
                    }
                }
            },
        }
    }

    /// `writeCircle`: a round cap, a point stroked through half a turn,
    /// joining nothing; the next patch joins from the point.
    fn circle(&mut self, p: P) {
        self.patches.push(Patch {
            p: [p; 4],
            w: -1.,
            join: p,
        });
        self.join = p;
    }

    fn line(&mut self, a: P, b: P) {
        self.patch([a, a, b, b], -1.);
    }

    fn cubic(&mut self, c: [P; 4]) {
        let m = self.m;
        let n4 = wangs_cubic_p4(&c, m);
        let most4 = MOST * MOST * MOST * MOST;
        if n4 <= most4 {
            return self.patch(c, -1.);
        }
        let cap = MOST_PER_CURVE * MOST_PER_CURVE * MOST_PER_CURVE * MOST_PER_CURVE;
        let parts = (n4.min(cap) / most4).sqrt().sqrt().ceil() as usize;
        for i in 0..parts {
            let piece = sub_cubic(&c, i as f32 / parts as f32, (i + 1) as f32 / parts as f32);
            self.patch(piece, -1.);
        }
    }

    fn conic(&mut self, c: [P; 3], w: f32) {
        let mapped = c.map(|p| apply(self.m, p));
        let n2 = wangs_conic_p2(&mapped, w);
        let mut parts = match n2 * n2 <= MOST * MOST * MOST * MOST {
            true => 1,
            false => (n2.min(MOST_PER_CURVE * MOST_PER_CURVE) / (MOST * MOST))
                .sqrt()
                .ceil() as usize,
        };
        // Chopped in homogeneous space, each first part off what's left
        // (`chopAndWriteConics`).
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
        while parts >= 2 {
            let t = 1. / parts as f32;
            let (ab, bc) = (mix(h0, h1, t), mix(h1, h2, t));
            let abc = mix(ab, bc, t);
            let mid = [abc[0] / abc[2], abc[1] / abc[2]];
            let piece = [
                [h0[0] / h0[2], h0[1] / h0[2]],
                [ab[0] / ab[2], ab[1] / ab[2]],
                mid,
            ];
            self.patch(
                [piece[0], piece[1], mid, mid],
                ab[2] / (h0[2] * abc[2]).sqrt(),
            );
            (h0, h1) = (abc, bc);
            parts -= 1;
        }
        let end = [h2[0], h2[1]];
        let piece = [
            [h0[0] / h0[2], h0[1] / h0[2]],
            [h1[0] / h1[2], h1[1] / h1[2]],
            end,
        ];
        self.patch([piece[0], piece[1], end, end], h1[2] / h0[2].sqrt());
    }

    /// `writePatch`: a degenerate patch is left out; the next joins from
    /// this one's last control point off its end.
    fn patch(&mut self, p: [P; 4], w: f32) {
        if p.iter().all(|q| *q == p[0]) {
            return;
        }
        self.patches.push(Patch {
            p,
            w,
            join: self.join,
        });
        // `TangentPoint(last, p2, p1, p0)`.
        let last = p[3];
        self.join = [p[2], p[1], p[0]]
            .into_iter()
            .find(|q| *q != last)
            .unwrap_or(p[0]);
    }
}

/// The control points of each open contour's round caps, `radius` out
/// (user units): a cap's two conics bend through the corners of the square
/// on its end, `pivot + (d ± n)·radius` for its outward direction `d`.
fn round_cap_controls(contours: &[Contour], radius: f32) -> Vec<P> {
    let mut out = Vec::new();
    for contour in contours.iter().filter(|c| !c.closed) {
        let (Some(first), Some(last)) = (contour.segs.first(), contour.segs.last()) else {
            continue;
        };
        let ends = [
            (first.start(), first.first_tangent(), -1.),
            (last.end(), last.last_tangent(), 1.),
        ];
        for (pivot, tangent, sign) in ends {
            let length = tangent[0].hypot(tangent[1]);
            if length.is_nan() || length <= 0. {
                continue;
            }
            let d = [sign * tangent[0] / length, sign * tangent[1] / length];
            let n = [-d[1], d[0]];
            for side in [1., -1.] {
                out.push([
                    pivot[0] + (d[0] + side * n[0]) * radius,
                    pivot[1] + (d[1] + side * n[1]) * radius,
                ]);
            }
        }
    }
    out
}

/// The control point the piece after `seg` joins from.
fn tangent_point(seg: &Seg) -> P {
    let (pts, end): (&[P], P) = match seg {
        Seg::Line(a, b) => (&[*a], *b),
        Seg::Quad(q) | Seg::Conic(q, _) => (&q[..2], q[2]),
        Seg::Cubic(c) => (&c[..3], c[3]),
    };
    pts.iter()
        .rev()
        .copied()
        .find(|q| *q != end)
        .unwrap_or(pts[0])
}

/// The stroke shader's uniforms.
struct Shader {
    radius: f32,
    /// `JOIN_TYPE`: the miter limit for miters, 0 for bevels, −1 for round.
    join: f32,
    m: [f32; 4],
    radial_per_radian: f32,
}

impl Shader {
    /// `patch`'s triangle strip, in user units, as the vertex shader places
    /// its vertices (`GrStrokeTessellationShader`).
    fn strip(&self, patch: &Patch, out: &mut Vec<P>) {
        let [p0, p1, p2, mut p3] = patch.p;
        let w = patch.w;
        if w >= 0. {
            p3 = p2;
        }
        let params = match w < 0. {
            true if p0 == p1 && p2 == p3 => 1.,
            true => wangs_cubic_p4(&[p0, p1, p2, p3], self.m)
                .sqrt()
                .sqrt()
                .ceil()
                .max(1.),
            false => {
                let mapped = [p0, p1, p2].map(|p| apply(self.m, p));
                wangs_conic_p2(&mapped, w).sqrt().ceil().max(1.)
            }
        };
        let mut tan0 = normalize_diff(
            match (p0 == p1, p1 == p2) {
                (false, _) => p1,
                (true, false) => p2,
                (true, true) => p3,
            },
            p0,
        );
        let mut tan1 = normalize_diff(
            p3,
            match (p3 == p2, p2 == p1) {
                (false, _) => p2,
                (true, false) => p1,
                (true, true) => p0,
            },
        );
        if tan0 == [0.; 2] {
            // A point: a stroke-width circle, a half turn about it.
            (tan0, tan1) = ([1., 0.], [-1., 0.]);
        }
        let join_edges = match self.join {
            j if j < 0. => {
                let prev = normalize_diff(p0, patch.join);
                let rads = dot(prev, tan0).clamp(-1., 1.).acos();
                (rads * self.radial_per_radian).ceil().max(1.) + 2.
            }
            j if j > 0. => 4.,
            _ => 3.,
        };
        let radial = dot(tan0, tan1).clamp(-1., 1.).acos() * self.radial_per_radian;
        let edges = join_edges + params + radial.ceil().max(1.);
        let curve = Curve {
            p: [p0, p1, p2, p3],
            w,
            tan0,
            tan1,
            join: patch.join,
            params,
            join_edges,
        };
        for vertex in 0..2 * edges as u32 {
            let edge = (vertex >> 1) as f32;
            let side = match (vertex & 1, edge == 0.) {
                (_, true) => 0.,
                (0, false) => 1.,
                _ => -1.,
            };
            out.push(self.vertex(&curve, edge, side));
        }
    }

    /// The vertex at `edge` of the strip, on `side` (+1, −1, 0 at edge 0).
    fn vertex(&self, curve: &Curve, edge: f32, side: f32) -> P {
        let [p0, mut p1, mut p2, mut p3] = curve.p;
        let w = curve.w;
        let (mut tan0, mut tan1) = (curve.tan0, curve.tan1);
        let mut params = curve.params;
        let mut turn = cross(sub(p2, p0), sub(p3, p1));
        let mut combined = edge - curve.join_edges;
        if combined < 0. {
            tan1 = tan0;
            if curve.join != p0 {
                tan0 = normalize_diff(p0, curve.join);
            }
            turn = cross(tan0, tan1);
        }
        let cos_theta = dot(tan0, tan1).clamp(-1., 1.);
        let mut rotation = cos_theta.acos();
        if turn < 0. {
            rotation = -rotation;
        }
        let radials;
        let mut outset = side;
        if combined < 0. {
            // The join before the curve, all at its first point.
            radials = curve.join_edges - 2.;
            params = 1.;
            (p1, p2, p3) = (p0, p0, p0);
            combined += radials + 1.;
            let parallel = turn.abs() / (dot(tan0, tan0) * dot(tan1, tan1)).sqrt() < 1e-2;
            if (!parallel || dot(tan0, tan1) < 0.) && combined >= 0. {
                outset = match turn < 0. {
                    true => outset.min(0.),
                    false => outset.max(0.),
                };
            }
            combined = combined.max(0.);
        } else {
            radials = (rotation.abs() * self.radial_per_radian).ceil().max(1.);
        }
        let rads_per_segment = rotation / radials;
        let segments = params + radials - 1.;
        let last = combined >= segments;
        if combined > segments {
            outset = 0.;
        }
        if self.join > 0. && edge == 2. {
            // The miter's point, or the bevel past the limit.
            let x = cos_theta * 0.5 + 0.5;
            outset *= match x * self.join * self.join >= 1. {
                true => 1. / x.sqrt(),
                false => x.sqrt(),
            };
        }
        let (tangent, at) = match combined != 0. && !last {
            true => {
                let d = sub(p3, p0);
                let (a, b, c);
                if w >= 0. {
                    c = scale(sub(p1, p0), w);
                    b = sub(scale(d, 0.5), c);
                    a = scale(d, w - 1.);
                    p1 = scale(p1, w);
                } else {
                    let e = sub(p2, p1);
                    c = sub(p1, p0);
                    b = sub(e, c);
                    a = add(scale(e, -3.), d);
                }
                let b_ = scale(b, params * 2.);
                let c_ = scale(c, params * params);
                // The last parametric edge at or before this one.
                let mut last_param = 0f32;
                let max_param = (params - 1.).min(combined);
                let neg_abs_rads = -rads_per_segment.abs();
                let max_rotation0 = (1. + combined) * rads_per_segment.abs();
                for exp in (0..5).rev() {
                    let test = last_param + (1u32 << exp) as f32;
                    if test <= max_param {
                        let tan = add(scale(add(scale(a, test), b_), test), c_);
                        let cos_rotation = dot(normalize(tan), tan0);
                        let max_rotation = (test * neg_abs_rads + max_rotation0).min(PI);
                        if cos_rotation >= max_rotation.cos() {
                            last_param = test;
                        }
                    }
                }
                let param_t = last_param / params;
                let last_radial = combined - last_param;
                let mut angle0 = tan0[0].clamp(-1., 1.).acos();
                if tan0[1] < 0. {
                    angle0 = -angle0;
                }
                let radial_angle = last_radial * rads_per_segment + angle0;
                let mut tangent = [radial_angle.cos(), radial_angle.sin()];
                let norm = [-tangent[1], tangent[0]];
                let (qa, half_b, qc) = (dot(norm, a), dot(norm, b), dot(norm, c));
                let mut q = (half_b * half_b - qa * qc).max(0.).sqrt();
                if half_b > 0. {
                    q = -q;
                }
                q -= half_b;
                let half_qa = -0.5 * q * qa;
                let root = match (q * q + half_qa).abs() < (qa * qc + half_qa).abs() {
                    true => (q, qa),
                    false => (qc, q),
                };
                let mut radial_t = match root.1 != 0. {
                    true => (root.0 / root.1).clamp(0., 1.),
                    false => 0.,
                };
                if last_radial == 0. {
                    radial_t = 0.;
                }
                let t = param_t.max(radial_t);
                let (ab, bc, cd) = (lerp(p0, p1, t), lerp(p1, p2, t), lerp(p2, p3, t));
                let (abc, bcd) = (lerp(ab, bc, t), lerp(bc, cd, t));
                let abcd = lerp(abc, bcd, t);
                let u = 1. + (w - 1.) * t;
                let v = w + 1. - u;
                let uv = u + (v - u) * t;
                if t != radial_t {
                    tangent = match w >= 0. {
                        true => normalize_diff(scale(bc, u), scale(ab, v)),
                        false => normalize_diff(bcd, abc),
                    };
                }
                let at = match w >= 0. {
                    true => scale(abc, 1. / uv),
                    false => abcd,
                };
                (tangent, at)
            }
            false => match combined == 0. {
                true => (tan0, p0),
                false => (tan1, p3),
            },
        };
        let ortho = [tangent[1], -tangent[0]];
        add(at, scale(ortho, self.radius * outset))
    }
}

/// A patch as the shader sees it.
struct Curve {
    p: [P; 4],
    w: f32,
    tan0: P,
    tan1: P,
    join: P,
    params: f32,
    join_edges: f32,
}

/// Wang's formula for a cubic, to the fourth power, its second differences
/// mapped by `m` (`wangs_formula::cubic_p4`).
fn wangs_cubic_p4(c: &[P; 4], m: [f32; 4]) -> f32 {
    let d = |a: P, b: P, e: P| apply(m, [a[0] - 2. * b[0] + e[0], a[1] - 2. * b[1] + e[1]]);
    let (d0, d1) = (d(c[0], c[1], c[2]), d(c[1], c[2], c[3]));
    dot(d0, d0).max(dot(d1, d1)) * 0.5625 * PRECISION * PRECISION
}

/// Wang's formula for a conic (device points), squared
/// (`wangs_formula::conic_p2`).
fn wangs_conic_p2(c: &[P; 3], w: f32) -> f32 {
    let mid =
        |i: usize| (c[0][i].min(c[1][i]).min(c[2][i]) + c[0][i].max(c[1][i]).max(c[2][i])) * 0.5;
    let centre = [mid(0), mid(1)];
    let p = c.map(|p| sub(p, centre));
    let m = dot(p[0], p[0])
        .max(dot(p[1], p[1]))
        .max(dot(p[2], p[2]))
        .sqrt();
    let dp = add(add(scale(p[1], -2. * w), p[0]), p[2]);
    let dw = (-2. * w + 2.).abs();
    let numer = dot(dp, dp).sqrt() * PRECISION + (m * PRECISION - 1.).max(0.) * dw;
    numer / (4. * w.min(1.))
}

/// Where a cubic turns through an inflection or half a turn, to chop it so
/// no piece does (`FindCubicConvex180Chops`): how many chops (0 to 2), at
/// which t, and whether they are cusps.
fn convex_180_chops(p: &[P; 4]) -> (usize, [f32; 2], bool) {
    let inside = |t: f32| t > EPSILON && t < 1. - EPSILON;
    let c = sub(p[1], p[0]);
    let d = sub(p[2], p[1]);
    let e = sub(p[3], p[0]);
    let b = sub(d, c);
    let a = add(scale(d, -3.), e);
    let (mut qa, qb, mut qc) = (cross(a, b), cross(a, c), cross(b, c));
    let mut half_b = -0.5 * qb;
    let mut discr = half_b * half_b - qa * qc;
    let threshold = {
        let t = qa * (EPSILON / 2.);
        t * t
    };
    if discr < -threshold {
        // No inflection: chop where it has turned half way round.
        let root = qc / half_b;
        return match inside(root) {
            true => (1, [root, 0.], false),
            false => (0, [0.; 2], false),
        };
    }
    let cusps = discr <= threshold;
    if cusps {
        if qa != 0. || half_b != 0. || qc != 0. {
            let root = half_b / qa;
            return match inside(root) {
                true => (1, [root, 0.], true),
                false => (0, [0.; 2], true),
            };
        }
        // Flat: cusps where the tangent turns square to the first.
        let tan0 = [
            if c[0] != 0. { c[0] } else { p[2][0] - p[0][0] },
            if c[1] != 0. { c[1] } else { p[2][1] - p[0][1] },
        ];
        qa = dot(tan0, a);
        half_b = -dot(tan0, b);
        qc = dot(tan0, c);
        discr = half_b * half_b - qa * qc;
        if discr < -threshold {
            return (0, [0.; 2], true);
        }
        discr = discr.max(0.);
    }
    let mut q = discr.sqrt();
    q = q.copysign(half_b) + half_b;
    let roots = [q / qa, qc / q];
    match (inside(roots[0]), inside(roots[1])) {
        (true, true) if roots[0] != roots[1] => {
            let (lo, hi) = (roots[0].min(roots[1]), roots[0].max(roots[1]));
            (2, [lo, hi], cusps)
        }
        (true, _) => (1, [roots[0], 0.], cusps),
        (false, true) => (1, [roots[1], 0.], cusps),
        _ => (0, [0.; 2], cusps),
    }
}

fn sub_cubic(c: &[P; 4], t0: f32, t1: f32) -> [P; 4] {
    let blossom = |u: f32, v: f32, w: f32| {
        let (a, b, d) = (
            lerp(c[0], c[1], u),
            lerp(c[1], c[2], u),
            lerp(c[2], c[3], u),
        );
        lerp(lerp(a, b, v), lerp(b, d, v), w)
    };
    [
        blossom(t0, t0, t0),
        blossom(t0, t0, t1),
        blossom(t0, t1, t1),
        blossom(t1, t1, t1),
    ]
}

fn at_quad(q: &[P; 3], t: f32) -> P {
    lerp(lerp(q[0], q[1], t), lerp(q[1], q[2], t), t)
}

/// `robust_normalize_diff`: a − b, normalized, zero for equal points.
fn normalize_diff(a: P, b: P) -> P {
    let d = sub(a, b);
    if d == [0.; 2] {
        return d;
    }
    normalize(scale(d, 1. / d[0].abs().max(d[1].abs())))
}

fn normalize(v: P) -> P {
    scale(v, 1. / dot(v, v).sqrt())
}

fn apply(m: [f32; 4], p: P) -> P {
    [m[0] * p[0] + m[2] * p[1], m[1] * p[0] + m[3] * p[1]]
}

fn lerp(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

fn scale(a: P, s: f32) -> P {
    [a[0] * s, a[1] * s]
}

fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: P, b: P) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_cap_bends_through_the_corners_of_the_square_on_its_end() {
        // A line from (0, 0) to (10, 0), a unit out: its caps' control
        // points a unit past each end and a unit to either side.
        let line = contours(&[[0., 0.], [10., 0.]], &[Verb::Move, Verb::Line]);
        let mut controls = round_cap_controls(&line, 1.);
        controls.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        assert_eq!(controls, [[-1., -1.], [-1., 1.], [11., -1.], [11., 1.]]);
        // Turned 45°, they reach √2 out along the axes, past the cap.
        let turned = contours(&[[0., 0.], [10., 10.]], &[Verb::Move, Verb::Line]);
        let reach = round_cap_controls(&turned, 1.)
            .iter()
            .fold(f32::MIN, |m, p| m.max(p[0]));
        assert!((reach - (10. + 2f32.sqrt())).abs() < 1e-5, "{reach}");
        // A closed contour has none.
        let closed = contours(
            &[[0., 0.], [10., 0.], [10., 10.]],
            &[Verb::Move, Verb::Line, Verb::Line, Verb::Close],
        );
        assert!(round_cap_controls(&closed, 1.).is_empty());
    }
}
