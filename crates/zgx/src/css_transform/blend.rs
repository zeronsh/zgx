//! Interpolation of CSS transforms, as Chrome's transitions and animations
//! interpolate them (CSS Transforms 2, Blink's `TransformOperations::Blend`).
//!
//! Two `transform` lists interpolate function by function while their
//! functions are alike (translates with translates, rotations with
//! rotations, whichever of their names), a shorter list taking identities
//! for the functions it lacks; from the first that differs, the rest of each
//! list interpolates as one matrix, decomposed into its move, scale, skew,
//! perspective and turn (a quaternion). The individual `translate`,
//! `rotate` and `scale` interpolate as their own values, and the origin as
//! a point.
use std::sync::Arc;

use super::{CssLength, CssTransform, Solid, TransformFunction as F};

/// The rest of two `transform` lists from where their functions differ,
/// `t` of the way from one to the other as matrices, where that depends on
/// the box's size (a percentage in them): made at the size it is laid out
/// at (`CssTransform::solid`). Each list may end in a blend of its own (one
/// interpolated again before it settles).
///
/// Flat, not a tree of `Arc`s: its steps index one list of functions. A
/// recursive drop isn't one the compiler proves can't unwind, and every
/// style's drop kept a landing pad for it (4 instructions a style,
/// scroll-glass +0.015%).
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct TransformBlend {
    functions: Arc<[F]>,
    /// The first the whole blend.
    steps: Arc<[Step]>,
}
/// Two lists `t` of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    from: Side,
    to: Side,
    t: f32,
}
/// A list: `functions[start..end]`, then the step `rest` if any.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Side {
    start: u32,
    end: u32,
    rest: Option<u32>,
}
/// A `TransformBlend` as it's made.
#[derive(Default)]
struct Builder {
    functions: Vec<F>,
    steps: Vec<Step>,
}
impl Builder {
    /// `list`, ending in `rest`'s whole blend.
    fn side(&mut self, list: &[F], rest: Option<&TransformBlend>) -> Side {
        let start = self.functions.len() as u32;
        self.functions.extend_from_slice(list);
        let end = self.functions.len() as u32;
        let rest = rest.map(|blend| self.copy(blend, 0));
        Side { start, end, rest }
    }
    /// `blend`'s step `at` (and the steps it ends in), as one of these.
    fn copy(&mut self, blend: &TransformBlend, at: u32) -> u32 {
        let step = blend.steps[at as usize];
        let index = self.steps.len();
        self.steps.push(step);
        let side = |builder: &mut Self, side: Side| {
            let list = &blend.functions[side.start as usize..side.end as usize];
            let start = builder.functions.len() as u32;
            builder.functions.extend_from_slice(list);
            let end = builder.functions.len() as u32;
            let rest = side.rest.map(|rest| builder.copy(blend, rest));
            Side { start, end, rest }
        };
        let from = side(self, step.from);
        let to = side(self, step.to);
        self.steps[index] = Step {
            from,
            to,
            t: step.t,
        };
        index as u32
    }
}
impl TransformBlend {
    pub(super) fn sized(&self) -> bool {
        self.functions.iter().any(|f| f.sized())
    }
    fn solid(&self, size: (f32, f32)) -> Solid {
        self.step_solid(0, size)
    }
    fn step_solid(&self, at: u32, size: (f32, f32)) -> Solid {
        let step = self.steps[at as usize];
        let (from, to) = (
            self.side_solid(step.from, size),
            self.side_solid(step.to, size),
        );
        blend_matrices(from, to, step.t).unwrap_or(match step.t < 0.5 {
            true => from,
            false => to,
        })
    }
    fn side_solid(&self, side: Side, size: (f32, f32)) -> Solid {
        let mut map = side
            .rest
            .map_or(Solid::IDENTITY, |rest| self.step_solid(rest, size));
        for function in self.functions[side.start as usize..side.end as usize]
            .iter()
            .rev()
        {
            map = map.then(function.solid(size));
        }
        map
    }
    /// The functions of the lists it is nearer (CSS that can't say
    /// "between", as a page's style): at each step the first before
    /// halfway, else the second.
    #[doc(hidden)]
    pub fn nearer(&self) -> Vec<F> {
        let mut functions = Vec::new();
        let mut at = Some(0);
        while let Some(step) = at.map(|at: u32| self.steps[at as usize]) {
            let side = match step.t < 0.5 {
                true => step.from,
                false => step.to,
            };
            functions.extend_from_slice(&self.functions[side.start as usize..side.end as usize]);
            at = side.rest;
        }
        functions
    }
}

/// A list's map: `rest` first, then its functions from the right.
pub(super) fn list_solid(list: &[F], rest: Option<&TransformBlend>, size: (f32, f32)) -> Solid {
    let mut map = rest.map_or(Solid::IDENTITY, |rest| rest.solid(size));
    for function in list.iter().rev() {
        map = map.then(function.solid(size));
    }
    map
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix_length(a: CssLength, b: CssLength, t: f32) -> CssLength {
    match (a, b) {
        (CssLength::Px(a), CssLength::Px(b)) => CssLength::Px(mix(a, b, t)),
        (CssLength::Percent(a), CssLength::Percent(b)) => CssLength::Percent(mix(a, b, t)),
        _ => {
            let ((ap, aq), (bp, bq)) = (a.parts(), b.parts());
            CssLength::Sum(mix(ap, bp, t), mix(aq, bq, t))
        }
    }
}
/// No length, in `like`'s unit.
fn zero_like(like: CssLength) -> CssLength {
    match like {
        CssLength::Px(_) => CssLength::Px(0.),
        CssLength::Percent(_) => CssLength::Percent(0.),
        CssLength::Sum(..) => CssLength::Sum(0., 0.),
    }
}

impl CssTransform {
    /// `t` of the way from it to `to` (beyond 0 and 1 too, as a spring
    /// overshoots), as CSS interpolates transforms: `transform` function by
    /// function where the lists match and as matrices from where they
    /// don't, and `translate`, `rotate`, `scale` and the origin each as its
    /// own value; one unset is its identity, both unset stays unset.
    pub fn interpolate(&self, to: &Self, t: f32) -> Self {
        let none: Arc<[F]> = Arc::from([]);
        let (transform, rest) = match (&self.transform, &to.transform) {
            (None, None) => (None, None),
            (a, b) => {
                let (list, rest) = blend_lists(
                    (a.as_ref().unwrap_or(&none), self.rest.as_deref()),
                    (b.as_ref().unwrap_or(&none), to.rest.as_deref()),
                    t,
                );
                (Some(list), rest)
            }
        };
        let translate = match (self.translate, to.translate) {
            (None, None) => None,
            (a, b) => {
                let zero = (CssLength::Px(0.), CssLength::Px(0.), 0.);
                let (a, b) = (a.unwrap_or(zero), b.unwrap_or(zero));
                Some((
                    mix_length(a.0, b.0, t),
                    mix_length(a.1, b.1, t),
                    mix(a.2, b.2, t),
                ))
            }
        };
        let rotate = match (self.rotate, to.rotate) {
            (None, None) => None,
            (a, b) => {
                let none = |r: (f32, f32, f32, f32)| (r.0, r.1, r.2, 0.);
                let (a, b) = match (a, b) {
                    (Some(a), Some(b)) => (a, b),
                    (Some(a), None) => (a, none(a)),
                    (None, Some(b)) => (none(b), b),
                    (None, None) => unreachable!(),
                };
                Some(blend_rotations(a, b, t))
            }
        };
        let scale = match (self.scale, to.scale) {
            (None, None) => None,
            (a, b) => {
                let (a, b) = (a.unwrap_or((1., 1., 1.)), b.unwrap_or((1., 1., 1.)));
                Some((mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t)))
            }
        };
        let origin = match (self.origin, to.origin) {
            (None, None) => None,
            (a, b) => {
                let centre = (CssLength::Percent(50.), CssLength::Percent(50.), 0.);
                let (a, b) = (a.unwrap_or(centre), b.unwrap_or(centre));
                Some((
                    mix_length(a.0, b.0, t),
                    mix_length(a.1, b.1, t),
                    mix(a.2, b.2, t),
                ))
            }
        };
        Self {
            transform,
            rest,
            translate,
            rotate,
            scale,
            origin,
        }
    }
}

/// `property` (`transform`, `translate`, `rotate`, `scale`,
/// `transform-origin`) `t` of the way from the value `from` to `to`, as CSS
/// interpolates it (`CssTransform::interpolate`): the properties it sets
/// (`Styled::css_transform_parts`). None where either is a value Chrome
/// would drop, or the property is none of these.
#[doc(hidden)]
pub fn interpolate_property(property: &str, from: &str, to: &str, t: f32) -> Option<CssTransform> {
    use super::{parse_origin, parse_rotate, parse_scale, parse_transform, parse_translate};
    let value = |css: &str| -> Option<CssTransform> {
        let mut value = CssTransform::default();
        match property {
            "transform" => value.transform = Some(parse_transform(css)?),
            "translate" => value.translate = parse_translate(css)?,
            "rotate" => value.rotate = parse_rotate(css)?,
            "scale" => value.scale = parse_scale(css)?,
            "transform-origin" | "transform_origin" => value.origin = Some(parse_origin(css)?),
            _ => return None,
        }
        Some(value)
    };
    let (a, b) = (value(from)?, value(to)?);
    let mut mixed = a.interpolate(&b, t);
    // `none` both ends: none set, as the property was.
    match property {
        "translate" => {
            mixed.translate = Some(mixed.translate.unwrap_or((
                CssLength::Px(0.),
                CssLength::Px(0.),
                0.,
            )))
        }
        "rotate" => mixed.rotate = Some(mixed.rotate.unwrap_or((0., 0., 1., 0.))),
        "scale" => mixed.scale = Some(mixed.scale.unwrap_or((1., 1., 1.))),
        _ => {}
    }
    Some(mixed)
}

type List<'a> = (&'a Arc<[F]>, Option<&'a TransformBlend>);

/// Two lists `t` of the way: alike functions one by one, the rest as one
/// matrix (made now, or at the box's size where that depends on it).
fn blend_lists(a: List<'_>, b: List<'_>, t: f32) -> (Arc<[F]>, Option<Arc<TransformBlend>>) {
    let (fa, fb) = (&a.0[..], &b.0[..]);
    let shorter = fa.len().min(fb.len());
    let mut alike = (0..shorter)
        .find(|&i| !same_primitive(fa[i], fb[i]))
        .unwrap_or(shorter);
    // All alike as far as the shorter goes: it takes identities for the
    // rest (unless it ends in a blend of its own, unlike anything).
    if alike == shorter && a.1.is_none() && b.1.is_none() {
        alike = fa.len().max(fb.len());
    }
    let mut list: Vec<F> = (0..alike)
        .map(|i| match (fa.get(i), fb.get(i)) {
            (Some(&x), Some(&y)) => blend_function(x, y, t),
            (Some(&x), None) => blend_function(x, identity(x), t),
            (None, Some(&y)) => blend_function(identity(y), y, t),
            (None, None) => unreachable!(),
        })
        .collect();
    let mut rest = None;
    if alike < fa.len().max(fb.len()) || a.1.is_some() || b.1.is_some() {
        let mut builder = Builder::default();
        let empty = Side {
            start: 0,
            end: 0,
            rest: None,
        };
        builder.steps.push(Step {
            from: empty,
            to: empty,
            t,
        });
        let from = builder.side(&fa[alike.min(fa.len())..], a.1);
        let to = builder.side(&fb[alike.min(fb.len())..], b.1);
        builder.steps[0] = Step { from, to, t };
        let blend = TransformBlend {
            functions: Arc::from(builder.functions),
            steps: Arc::from(builder.steps),
        };
        if blend.sized() {
            rest = Some(Arc::new(blend));
        } else {
            list.push(matrix_function(blend.solid((0., 0.))));
        }
    }
    (Arc::from(list), rest)
}

/// Whether two functions interpolate one to the other as themselves (CSS's
/// common primitive): translates, scales, rotations, skews, perspectives,
/// and matrices of one kind.
fn same_primitive(a: F, b: F) -> bool {
    matches!(
        (a, b),
        (F::Translate(..), F::Translate(..))
            | (F::Scale(..), F::Scale(..))
            | (
                F::Rotate(_) | F::Rotate3d(..),
                F::Rotate(_) | F::Rotate3d(..)
            )
            | (F::Skew(..), F::Skew(..))
            | (F::Perspective(_), F::Perspective(_))
            | (F::Matrix(_), F::Matrix(_))
            | (F::Matrix3d(_), F::Matrix3d(_))
    )
}
/// The function of `like`'s kind that does nothing.
fn identity(like: F) -> F {
    match like {
        F::Translate(x, y, _) => F::Translate(zero_like(x), zero_like(y), 0.),
        F::Scale(..) => F::Scale(1., 1., 1.),
        F::Rotate(_) => F::Rotate(0.),
        F::Rotate3d(x, y, z, _) => F::Rotate3d(x, y, z, 0.),
        F::Skew(..) => F::Skew(0., 0.),
        F::Perspective(_) => F::Perspective(None),
        F::Matrix(_) => F::Matrix([1., 0., 0., 1., 0., 0.]),
        F::Matrix3d(_) => F::Matrix3d(std::array::from_fn(|i| f32::from(i % 5 == 0))),
    }
}
/// Two functions alike (`same_primitive`) `t` of the way.
fn blend_function(a: F, b: F, t: f32) -> F {
    match (a, b) {
        (F::Translate(x0, y0, z0), F::Translate(x1, y1, z1)) => {
            F::Translate(mix_length(x0, x1, t), mix_length(y0, y1, t), mix(z0, z1, t))
        }
        (F::Scale(x0, y0, z0), F::Scale(x1, y1, z1)) => {
            F::Scale(mix(x0, x1, t), mix(y0, y1, t), mix(z0, z1, t))
        }
        (F::Rotate(a), F::Rotate(b)) => F::Rotate(mix(a, b, t)),
        (F::Rotate(_) | F::Rotate3d(..), F::Rotate(_) | F::Rotate3d(..)) => {
            let axis_angle = |f: F| match f {
                F::Rotate(angle) => (0., 0., 1., angle),
                F::Rotate3d(x, y, z, angle) => (x, y, z, angle),
                _ => unreachable!(),
            };
            let (x, y, z, angle) = blend_rotations(axis_angle(a), axis_angle(b), t);
            F::Rotate3d(x, y, z, angle)
        }
        (F::Skew(x0, y0), F::Skew(x1, y1)) => F::Skew(mix(x0, x1, t), mix(y0, y1, t)),
        // As Chrome: the inverse of the depth, none none.
        (F::Perspective(a), F::Perspective(b)) => {
            let inverse = |d: Option<f32>| d.map_or(0., |d| 1. / d.max(1.));
            let p = mix(inverse(a), inverse(b), t);
            F::Perspective((p > 0.).then(|| 1. / p))
        }
        (a, b) => {
            let (from, to) = (a.solid((0., 0.)), b.solid((0., 0.)));
            match blend_matrices(from, to, t) {
                Some(m) => matrix_function(m),
                None if t < 0.5 => a,
                None => b,
            }
        }
    }
}
/// A map as `matrix` where it is flat (to rounding: two flat maps blend
/// flat), else `matrix3d`.
fn matrix_function(m: Solid) -> F {
    let near = |v: f64, to: f64| (v - to).abs() < 1e-9;
    let flat = [
        m.0[0][2], m.0[1][2], m.0[2][0], m.0[2][1], m.0[2][3], m.0[3][0], m.0[3][1], m.0[3][2],
    ]
    .iter()
    .all(|&v| near(v, 0.))
        && near(m.0[2][2], 1.)
        && near(m.0[3][3], 1.);
    let mut m = m;
    if flat {
        (m.0[0][2], m.0[1][2], m.0[2], m.0[3]) = (0., 0., [0., 0., 1., 0.], [0., 0., 0., 1.]);
    }
    match m.flat_affine() {
        Some(m) => F::Matrix([m.a, m.b, m.c, m.d, m.tx, m.ty]),
        None => F::Matrix3d(std::array::from_fn(|i| m.0[i % 4][i / 4] as f32)),
    }
}

/// Two rotations (an axis and an angle) `t` of the way: about their one
/// axis (either's, if the other turns not at all) by the angle between,
/// else along the shortest arc between the two (their quaternions'), as
/// Chrome turns them.
fn blend_rotations(
    a: (f32, f32, f32, f32),
    b: (f32, f32, f32, f32),
    t: f32,
) -> (f32, f32, f32, f32) {
    let unit = |(x, y, z): (f32, f32, f32)| {
        let length = (x * x + y * y + z * z).sqrt();
        (length > 0.).then(|| (x / length, y / length, z / length))
    };
    let (axis_a, axis_b) = (unit((a.0, a.1, a.2)), unit((b.0, b.1, b.2)));
    let common = match (axis_a, axis_b) {
        _ if a.3 == 0. => Some((b.0, b.1, b.2)),
        _ if b.3 == 0. => Some((a.0, a.1, a.2)),
        (Some(p), Some(q))
            if (p.0 - q.0).abs() < 1e-5 && (p.1 - q.1).abs() < 1e-5 && (p.2 - q.2).abs() < 1e-5 =>
        {
            Some((a.0, a.1, a.2))
        }
        _ => None,
    };
    if let Some((x, y, z)) = common {
        return (x, y, z, mix(a.3, b.3, t));
    }
    let quaternion = |axis: Option<(f32, f32, f32)>, angle: f32| -> [f64; 4] {
        let (x, y, z) = axis.unwrap_or((0., 0., 1.));
        let (s, c) = (angle as f64 / 2.).sin_cos();
        [x as f64 * s, y as f64 * s, z as f64 * s, c]
    };
    let q = slerp(quaternion(axis_a, a.3), quaternion(axis_b, b.3), t as f64);
    let angle = 2. * q[3].clamp(-1., 1.).acos();
    let s = (1. - q[3] * q[3]).max(0.).sqrt();
    match s > 1e-9 {
        true => (
            (q[0] / s) as f32,
            (q[1] / s) as f32,
            (q[2] / s) as f32,
            angle as f32,
        ),
        false => (0., 0., 1., 0.),
    }
}
/// `t` of the way along the shorter arc from `a` to `b` (Chromium's
/// `Quaternion::Slerp`).
fn slerp(a: [f64; 4], b: [f64; 4], t: f64) -> [f64; 4] {
    let mut a = a;
    let mut cos = (0..4).map(|i| a[i] * b[i]).sum::<f64>();
    if cos < 0. {
        a = a.map(|v| -v);
        cos = -cos;
    }
    let cos = cos.min(1.);
    let sin = (1. - cos * cos).sqrt();
    if sin < 1e-5 {
        return a;
    }
    let half = cos.acos();
    let (wa, wb) = (((1. - t) * half).sin() / sin, (t * half).sin() / sin);
    std::array::from_fn(|i| wa * a[i] + wb * b[i])
}

/// A map's parts as CSS decomposes a 4×4 matrix to interpolate it.
#[derive(Clone, Copy, Debug)]
struct Decomposed {
    translate: [f64; 3],
    scale: [f64; 3],
    skew: [f64; 3],
    perspective: [f64; 4],
    quaternion: [f64; 4],
}
/// `a` to `b`, `t` of the way, part by part; none where either can't be
/// decomposed (it flattens space), which CSS then shows as one or the other.
fn blend_matrices(a: Solid, b: Solid, t: f32) -> Option<Solid> {
    let (a, b, t) = (decompose(a)?, decompose(b)?, t as f64);
    let mix3 = |p: [f64; 3], q: [f64; 3]| std::array::from_fn(|i| p[i] + (q[i] - p[i]) * t);
    Some(recompose(Decomposed {
        translate: mix3(a.translate, b.translate),
        scale: mix3(a.scale, b.scale),
        skew: mix3(a.skew, b.skew),
        perspective: std::array::from_fn(|i| {
            a.perspective[i] + (b.perspective[i] - a.perspective[i]) * t
        }),
        quaternion: slerp(a.quaternion, b.quaternion, t),
    }))
}

/// CSS Transforms 2's "decomposing a 3D matrix", on its matrix (`m[i]` a
/// column of ours: points rows, multiplied on the left).
fn decompose(map: Solid) -> Option<Decomposed> {
    let mut m: [[f64; 4]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| map.0[j][i]));
    if m[3][3] == 0. || !m.iter().flatten().all(|v| v.is_finite()) {
        return None;
    }
    let w = m[3][3];
    for v in m.iter_mut().flatten() {
        *v /= w;
    }
    let mut perspective_matrix = m;
    for row in perspective_matrix.iter_mut().take(3) {
        row[3] = 0.;
    }
    perspective_matrix[3][3] = 1.;
    let inverse = invert(perspective_matrix)?;
    let perspective = match m[0][3] != 0. || m[1][3] != 0. || m[2][3] != 0. {
        // The right-hand side times the transposed inverse.
        true => {
            let rhs = [m[0][3], m[1][3], m[2][3], m[3][3]];
            std::array::from_fn(|i| (0..4).map(|j| rhs[j] * inverse[i][j]).sum())
        }
        false => [0., 0., 0., 1.],
    };
    let translate = [m[3][0], m[3][1], m[3][2]];
    let mut row: [[f64; 3]; 3] = std::array::from_fn(|i| [m[i][0], m[i][1], m[i][2]]);
    let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let combine = |a: [f64; 3], b: [f64; 3], sa: f64, sb: f64| -> [f64; 3] {
        std::array::from_fn(|i| a[i] * sa + b[i] * sb)
    };
    let normalize = |v: [f64; 3]| {
        let l = length(v);
        match l > 0. {
            true => v.map(|x| x / l),
            false => v,
        }
    };
    let mut scale = [0.; 3];
    let mut skew = [0.; 3];
    scale[0] = length(row[0]);
    row[0] = normalize(row[0]);
    skew[0] = dot(row[0], row[1]);
    row[1] = combine(row[1], row[0], 1., -skew[0]);
    scale[1] = length(row[1]);
    row[1] = normalize(row[1]);
    skew[0] /= scale[1];
    skew[1] = dot(row[0], row[2]);
    row[2] = combine(row[2], row[0], 1., -skew[1]);
    skew[2] = dot(row[1], row[2]);
    row[2] = combine(row[2], row[1], 1., -skew[2]);
    scale[2] = length(row[2]);
    row[2] = normalize(row[2]);
    skew[1] /= scale[2];
    skew[2] /= scale[2];
    if !scale.iter().chain(&skew).all(|v| v.is_finite()) {
        return None;
    }
    // A flipped system: everything negated.
    let cross = [
        row[1][1] * row[2][2] - row[1][2] * row[2][1],
        row[1][2] * row[2][0] - row[1][0] * row[2][2],
        row[1][0] * row[2][1] - row[1][1] * row[2][0],
    ];
    if dot(row[0], cross) < 0. {
        for i in 0..3 {
            scale[i] = -scale[i];
            row[i] = row[i].map(|v| -v);
        }
    }
    // The turn, as Chromium takes it out (`DecomposeTransform`: from the
    // largest of the diagonal, steady at a half turn, where the spec's
    // signs from the corners are lost), in the spec's orientation.
    let r = |i: usize, j: usize| row[j][i];
    let trace = r(0, 0) + r(1, 1) + r(2, 2);
    let quaternion = if trace > 1e-9 {
        let s = 0.5 / (trace + 1.).sqrt();
        [
            (r(2, 1) - r(1, 2)) * s,
            (r(0, 2) - r(2, 0)) * s,
            (r(1, 0) - r(0, 1)) * s,
            0.25 / s,
        ]
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let s = 2. * (1. + r(0, 0) - r(1, 1) - r(2, 2)).sqrt();
        [
            0.25 * s,
            (r(0, 1) + r(1, 0)) / s,
            (r(0, 2) + r(2, 0)) / s,
            (r(2, 1) - r(1, 2)) / s,
        ]
    } else if r(1, 1) > r(2, 2) {
        let s = 2. * (1. + r(1, 1) - r(0, 0) - r(2, 2)).sqrt();
        [
            (r(0, 1) + r(1, 0)) / s,
            0.25 * s,
            (r(1, 2) + r(2, 1)) / s,
            (r(0, 2) - r(2, 0)) / s,
        ]
    } else {
        let s = 2. * (1. + r(2, 2) - r(0, 0) - r(1, 1)).sqrt();
        [
            (r(0, 2) + r(2, 0)) / s,
            (r(1, 2) + r(2, 1)) / s,
            0.25 * s,
            (r(1, 0) - r(0, 1)) / s,
        ]
    };
    Some(Decomposed {
        translate,
        scale,
        skew,
        perspective,
        quaternion,
    })
}
/// CSS Transforms 2's "recomposing to a 3D matrix", back to ours.
fn recompose(d: Decomposed) -> Solid {
    let multiply = |a: [[f64; 4]; 4], b: [[f64; 4]; 4]| -> [[f64; 4]; 4] {
        std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
    };
    let mut m = Solid::IDENTITY.0;
    for (i, row) in m.iter_mut().enumerate() {
        row[3] = d.perspective[i];
    }
    for i in 0..4 {
        for j in 0..3 {
            m[3][i] += d.translate[j] * m[j][i];
        }
    }
    let [x, y, z, w] = d.quaternion;
    let mut rotation = Solid::IDENTITY.0;
    rotation[0][0] = 1. - 2. * (y * y + z * z);
    // The spec's rotation transposed, to turn as its decomposition's
    // quaternion does (Chromium's `ComposeTransform`).
    rotation[0][1] = 2. * (x * y + z * w);
    rotation[0][2] = 2. * (x * z - y * w);
    rotation[1][0] = 2. * (x * y - z * w);
    rotation[1][1] = 1. - 2. * (x * x + z * z);
    rotation[1][2] = 2. * (y * z + x * w);
    rotation[2][0] = 2. * (x * z + y * w);
    rotation[2][1] = 2. * (y * z - x * w);
    rotation[2][2] = 1. - 2. * (x * x + y * y);
    m = multiply(rotation, m);
    let mut shear = Solid::IDENTITY.0;
    if d.skew[2] != 0. {
        shear[2][1] = d.skew[2];
        m = multiply(shear, m);
    }
    if d.skew[1] != 0. {
        shear[2][1] = 0.;
        shear[2][0] = d.skew[1];
        m = multiply(shear, m);
    }
    if d.skew[0] != 0. {
        shear[2][0] = 0.;
        shear[1][0] = d.skew[0];
        m = multiply(shear, m);
    }
    for (i, row) in m.iter_mut().enumerate().take(3) {
        for v in row.iter_mut() {
            *v *= d.scale[i];
        }
    }
    Solid(std::array::from_fn(|i| std::array::from_fn(|j| m[j][i])))
}
/// `m`'s inverse; none where it has none.
fn invert(m: [[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut a = m;
    let mut inverse = Solid::IDENTITY.0;
    for column in 0..4 {
        let pivot =
            (column..4).max_by(|&i, &j| a[i][column].abs().total_cmp(&a[j][column].abs()))?;
        if a[pivot][column].abs() < 1e-12 {
            return None;
        }
        a.swap(column, pivot);
        inverse.swap(column, pivot);
        let p = a[column][column];
        for j in 0..4 {
            a[column][j] /= p;
            inverse[column][j] /= p;
        }
        for i in 0..4 {
            if i != column {
                let f = a[i][column];
                for j in 0..4 {
                    a[i][j] -= f * a[column][j];
                    inverse[i][j] -= f * inverse[column][j];
                }
            }
        }
    }
    Some(inverse)
}

#[cfg(test)]
mod tests {
    use super::super::{parse_origin, parse_rotate, parse_transform, parse_translate};
    use super::*;

    fn list(css: &str) -> CssTransform {
        CssTransform {
            transform: parse_transform(css),
            ..Default::default()
        }
    }
    /// Alike as maps: the same up to the scale of w (a point divides by it).
    fn close(a: Solid, b: Solid) -> bool {
        let (wa, wb) = (a.0[3][3], b.0[3][3]);
        a.0.iter()
            .flatten()
            .zip(b.0.iter().flatten())
            .all(|(a, b)| (a / wa - b / wb).abs() < 1e-4)
    }
    fn map(css: &CssTransform) -> Solid {
        css.solid((100., 50.))
    }

    #[test]
    fn a_map_decomposes_and_recomposes_as_it_was() {
        for css in [
            "translate3d(10px, -20px, 30px) rotate3d(1, 2, 3, 40deg) scale3d(2, 0.5, 1.5)",
            "skew(20deg, 10deg) rotate(-30deg) scale(-1, 2)",
            "perspective(400px) rotateY(30deg) translateZ(-50px)",
            "matrix(1, 0.2, 0.3, 1, 5, 6)",
        ] {
            let solid = map(&list(css));
            let again = recompose(decompose(solid).unwrap());
            assert!(close(solid, again), "{css}: {solid:?} {again:?}");
        }
        // Space flattened has no parts.
        assert!(decompose(map(&list("scale(0)"))).is_none());
    }

    #[test]
    fn alike_lists_interpolate_function_by_function() {
        let from = list("translate(10px, 20%) rotate(0deg) scale(1)");
        let to = list("translate(30px, 60%) rotate(360deg) scale(3)");
        let half = from.interpolate(&to, 0.5);
        let functions = half.transform.as_deref().unwrap();
        assert_eq!(
            functions[0],
            F::Translate(CssLength::Px(20.), CssLength::Percent(40.), 0.)
        );
        // A whole turn turns: not the matrices' shortest way, which is none.
        assert!(matches!(functions[1], F::Rotate(a) if (a - std::f32::consts::PI).abs() < 1e-5));
        assert_eq!(functions[2], F::Scale(2., 2., 1.));
        assert!(half.rest.is_none());
        // Names differ, kinds alike: translateX with translateY, rotate with
        // rotateZ.
        let half = list("translateX(10px) rotate(10deg)")
            .interpolate(&list("translateY(10px) rotateZ(30deg)"), 0.5);
        assert_eq!(
            half.transform.as_deref().unwrap()[0],
            F::Translate(CssLength::Px(5.), CssLength::Px(5.), 0.)
        );
        // Ends exactly where they go.
        assert!(close(map(&from.interpolate(&to, 1.)), map(&to)));
        assert!(close(map(&from.interpolate(&to, 0.)), map(&from)));
    }

    #[test]
    fn a_shorter_list_or_none_takes_identities() {
        let none = list("none");
        let to = list("translate(40px) scale(3) rotate(90deg)");
        let quarter = none.interpolate(&to, 0.25);
        assert_eq!(
            quarter.transform.as_deref().unwrap(),
            &[
                F::Translate(CssLength::Px(10.), CssLength::Px(0.), 0.),
                F::Scale(1.5, 1.5, 1.),
                F::Rotate(90f32.to_radians() / 4.),
            ]
        );
        // Unset as none.
        let unset = CssTransform::default();
        assert_eq!(unset.interpolate(&to, 0.25).transform, quarter.transform);
        let short = list("translate(40px)");
        let half = short.interpolate(&to, 0.5);
        assert_eq!(half.transform.as_deref().unwrap().len(), 3);
        assert_eq!(half.transform.as_deref().unwrap()[1], F::Scale(2., 2., 1.));
    }

    #[test]
    fn lists_that_differ_interpolate_as_matrices_from_there() {
        let from = list("translate(10px) rotate(0deg)");
        let to = list("translate(30px) scale(2)");
        let half = from.interpolate(&to, 0.5);
        let functions = half.transform.as_deref().unwrap();
        // The alike prefix as itself, the rest one matrix.
        assert_eq!(
            functions[0],
            F::Translate(CssLength::Px(20.), CssLength::Px(0.), 0.)
        );
        assert_eq!(functions[1], F::Matrix([1.5, 0., 0., 1.5, 0., 0.]));
        // Rotations decompose to their quaternions: 90° about z to the
        // same as a matrix, halfway is 45°.
        let half = list("rotate(0deg)").interpolate(&list("matrix(0, 1, -1, 0, 0, 0)"), 0.5);
        let expected = map(&list("rotate(45deg)"));
        assert!(close(map(&half), expected), "{:?}", half.transform);
    }

    #[test]
    fn a_percentage_in_the_matrix_part_waits_for_the_size() {
        let from = list("translate(50%) rotate(0deg)");
        let to = list("scale(2) translate(10%)");
        let half = from.interpolate(&to, 0.5);
        assert!(half.rest.is_some() && half.sized());
        // At its size, the matrices' halfway.
        for size in [(100., 50.), (300., 20.)] {
            let expected =
                blend_matrices(from.about_origin(size), to.about_origin(size), 0.5).unwrap();
            assert!(close(half.about_origin(size), expected), "{size:?}");
        }
        // Interpolated again before it settles (a tween turned back): its
        // blend ends a list that blends on, at the size too.
        let back = list("rotate(10deg)");
        let again = half.interpolate(&back, 0.25);
        assert!(again.rest.is_some());
        for size in [(100., 50.), (300., 20.)] {
            let expected =
                blend_matrices(half.about_origin(size), back.about_origin(size), 0.25).unwrap();
            assert!(close(again.about_origin(size), expected), "{size:?}");
        }
        // Nearer the first, whose blend is halfway: its second list.
        assert_eq!(again.rest.as_ref().unwrap().nearer().len(), 2);
        // Mixed units sum: calc(5px + 25%).
        let half = CssTransform {
            translate: parse_translate("10px").unwrap(),
            ..Default::default()
        }
        .interpolate(
            &CssTransform {
                translate: parse_translate("50%").unwrap(),
                ..Default::default()
            },
            0.5,
        );
        assert_eq!(half.translate.unwrap().0, CssLength::Sum(5., 25.));
    }

    #[test]
    fn rotations_about_other_axes_take_the_shorter_arc() {
        let x = CssTransform {
            rotate: parse_rotate("x 90deg").unwrap(),
            ..Default::default()
        };
        let y = CssTransform {
            rotate: parse_rotate("y 90deg").unwrap(),
            ..Default::default()
        };
        let half = x.interpolate(&y, 0.5);
        let about = |css: &CssTransform| css.about_origin((100., 50.));
        let expected = blend_matrices(about(&x), about(&y), 0.5).unwrap();
        assert!(close(about(&half), expected));
        // One turned not at all takes the other's axis.
        let none = CssTransform::default();
        let r = none.interpolate(&x, 0.5).rotate.unwrap();
        assert_eq!((r.0, r.1, r.2), (1., 0., 0.));
        assert!((r.3 - 45f32.to_radians()).abs() < 1e-6);
        // A perspective interpolates its inverse: 100 to none halfway is 200.
        let half = list("perspective(100px)").interpolate(&list("perspective(none)"), 0.5);
        assert_eq!(
            half.transform.as_deref().unwrap()[0],
            F::Perspective(Some(200.))
        );
        // The origin as a point.
        let o = CssTransform {
            origin: parse_origin("left top"),
            ..Default::default()
        }
        .interpolate(&CssTransform::default(), 0.5)
        .origin
        .unwrap();
        assert_eq!(o, (CssLength::Percent(25.), CssLength::Percent(25.), 0.));
    }
}
