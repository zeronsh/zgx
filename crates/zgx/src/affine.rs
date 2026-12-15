//! Two-dimensional paint transformations, and the projective ones a tilt in
//! perspective makes. Layout allocations remain unchanged.
use crate::scene::Rect;

/// Column-vector affine matrix: `(a*x + c*y + tx, b*x + d*y + ty)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// The new x's factor of x.
    pub a: f32,
    /// The new y's factor of x.
    pub b: f32,
    /// The new x's factor of y.
    pub c: f32,
    /// The new y's factor of y.
    pub d: f32,
    /// Added to the new x.
    pub tx: f32,
    /// Added to the new y.
    pub ty: f32,
}
impl Default for Affine {
    fn default() -> Self {
        Self::IDENTITY
    }
}
impl Affine {
    /// Leaves every point where it is.
    pub const IDENTITY: Self = Self {
        a: 1.,
        b: 0.,
        c: 0.,
        d: 1.,
        tx: 0.,
        ty: 0.,
    };
    /// Moves points `x` across and `y` down.
    pub fn translation(x: f32, y: f32) -> Self {
        Self {
            tx: x,
            ty: y,
            ..Self::IDENTITY
        }
    }
    /// Scales by `x` across and `y` down, about the origin.
    pub fn scale(x: f32, y: f32) -> Self {
        Self {
            a: x,
            d: y,
            ..Self::IDENTITY
        }
    }
    /// Rotation in radians, clockwise in screen coordinates (positive Y down).
    pub fn rotation(radians: f32) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            tx: 0.,
            ty: 0.,
        }
    }
    /// Apply `self`, then `next`.
    pub fn then(self, next: Self) -> Self {
        Self {
            a: next.a * self.a + next.c * self.b,
            b: next.b * self.a + next.d * self.b,
            c: next.a * self.c + next.c * self.d,
            d: next.b * self.c + next.d * self.d,
            tx: next.a * self.tx + next.c * self.ty + next.tx,
            ty: next.b * self.tx + next.d * self.ty + next.ty,
        }
    }
    /// `self` about the point `x`, `y` instead of the origin.
    pub fn around(self, x: f32, y: f32) -> Self {
        Self::translation(-x, -y)
            .then(self)
            .then(Self::translation(x, y))
    }
    /// Whether every component is finite.
    pub fn is_finite(self) -> bool {
        [self.a, self.b, self.c, self.d, self.tx, self.ty]
            .iter()
            .all(|n| n.is_finite())
    }
    /// Where it moves the point `x`, `y`.
    pub fn point(self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.tx,
            self.b * x + self.d * y + self.ty,
        )
    }
    /// Singular or non-finite matrices have no usable inverse.
    pub fn inverse(self) -> Option<Self> {
        if !self.is_finite() {
            return None;
        }
        let determinant = self.a as f64 * self.d as f64 - self.b as f64 * self.c as f64;
        if determinant == 0. {
            return None;
        }
        let inverse = Self {
            a: (self.d as f64 / determinant) as f32,
            b: (-self.b as f64 / determinant) as f32,
            c: (-self.c as f64 / determinant) as f32,
            d: (self.a as f64 / determinant) as f32,
            tx: ((self.c as f64 * self.ty as f64 - self.d as f64 * self.tx as f64) / determinant)
                as f32,
            ty: ((self.b as f64 * self.tx as f64 - self.a as f64 * self.ty as f64) / determinant)
                as f32,
        };
        inverse.is_finite().then_some(inverse)
    }
    /// Axis-aligned coverage of all four transformed corners. Unrepresentable
    /// geometry is empty rather than introducing NaN into damage tracking.
    pub fn bounds(self, bounds: Rect) -> Rect {
        let corners = [
            (bounds.x, bounds.y),
            (bounds.x + bounds.width, bounds.y),
            (bounds.x, bounds.y + bounds.height),
            (bounds.x + bounds.width, bounds.y + bounds.height),
        ];
        let mut left = f32::INFINITY;
        let mut top = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        for (x, y) in corners {
            let (x, y) = self.point(x, y);
            if !x.is_finite() || !y.is_finite() {
                return Rect::default();
            }
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
        let (width, height) = (right - left, bottom - top);
        if !width.is_finite() || !height.is_finite() {
            return Rect::default();
        }
        Rect::new(left, top, width, height)
    }
}

/// A projective map of the plane (a homography): `Affine`'s terms, then
/// divided by `w = px*x + py*y + pw`, as a plane tilted in perspective
/// projects onto the screen. Affine when `px` and `py` are 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projective {
    /// The new x's factor of x.
    pub a: f32,
    /// The new y's factor of x.
    pub b: f32,
    /// The new x's factor of y.
    pub c: f32,
    /// The new y's factor of y.
    pub d: f32,
    /// Added to the new x.
    pub tx: f32,
    /// Added to the new y.
    pub ty: f32,
    /// The divisor's factor of x.
    pub px: f32,
    /// The divisor's factor of y.
    pub py: f32,
    /// Added to the divisor.
    pub pw: f32,
}
impl Default for Projective {
    fn default() -> Self {
        Self::IDENTITY
    }
}
impl From<Affine> for Projective {
    fn from(m: Affine) -> Self {
        Self {
            a: m.a,
            b: m.b,
            c: m.c,
            d: m.d,
            tx: m.tx,
            ty: m.ty,
            px: 0.,
            py: 0.,
            pw: 1.,
        }
    }
}
/// Below this a point's divisor is behind the eye (or at it): where a
/// projection maps it is no place on screen.
const MIN_W: f32 = 1e-4;
impl Projective {
    /// Leaves every point where it is.
    pub const IDENTITY: Self = Self {
        a: 1.,
        b: 0.,
        c: 0.,
        d: 1.,
        tx: 0.,
        ty: 0.,
        px: 0.,
        py: 0.,
        pw: 1.,
    };
    /// Rows of the 3×3 matrix.
    fn rows(self) -> [[f64; 3]; 3] {
        let f = |v: f32| v as f64;
        [
            [f(self.a), f(self.c), f(self.tx)],
            [f(self.b), f(self.d), f(self.ty)],
            [f(self.px), f(self.py), f(self.pw)],
        ]
    }
    fn from_rows(m: [[f64; 3]; 3]) -> Self {
        // Scaled so the divisor's constant is 1 where it can be: equal maps
        // then compare equal, and affine ones are `Affine`'s. By a positive
        // factor only (-1 then): a point is in front of the eye where the
        // divisor is positive, as it was.
        let k = if m[2][2].abs() > 1e-12 {
            m[2][2].abs()
        } else {
            1.
        };
        let f = |v: f64| (v / k) as f32;
        Self {
            a: f(m[0][0]),
            c: f(m[0][1]),
            tx: f(m[0][2]),
            b: f(m[1][0]),
            d: f(m[1][1]),
            ty: f(m[1][2]),
            px: f(m[2][0]),
            py: f(m[2][1]),
            pw: f(m[2][2]),
        }
    }
    /// Apply `self`, then `next`.
    pub fn then(self, next: Self) -> Self {
        // Affine maps compose as `Affine` does: in f32, rounded the same,
        // and at its cost (every layout transform takes this path).
        if let (Some(first), Some(second)) = (self.affine(), next.affine()) {
            return first.then(second).into();
        }
        let (a, b) = (next.rows(), self.rows());
        let mut m = [[0.; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, value) in row.iter_mut().enumerate() {
                *value = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        Self::from_rows(m)
    }
    /// Its affine map, if it has no perspective.
    pub fn affine(self) -> Option<Affine> {
        (self.px == 0. && self.py == 0. && self.pw == 1.).then_some(Affine {
            a: self.a,
            b: self.b,
            c: self.c,
            d: self.d,
            tx: self.tx,
            ty: self.ty,
        })
    }
    /// Whether every component is finite.
    pub fn is_finite(self) -> bool {
        [
            self.a, self.b, self.c, self.d, self.tx, self.ty, self.px, self.py, self.pw,
        ]
        .iter()
        .all(|n| n.is_finite())
    }
    /// The divisor at the point `x`, `y`: at or below 0 it is behind the eye.
    pub fn w(self, x: f32, y: f32) -> f32 {
        self.px * x + self.py * y + self.pw
    }
    /// Where it moves the point `x`, `y` (non-finite behind the eye).
    pub fn point(self, x: f32, y: f32) -> (f32, f32) {
        if let Some(affine) = self.affine() {
            return affine.point(x, y);
        }
        let w = self.w(x, y);
        if w < MIN_W {
            return (f32::NAN, f32::NAN);
        }
        (
            (self.a * x + self.c * y + self.tx) / w,
            (self.b * x + self.d * y + self.ty) / w,
        )
    }
    /// Singular or non-finite maps have no usable inverse.
    pub fn inverse(self) -> Option<Self> {
        if let Some(affine) = self.affine() {
            return affine.inverse().map(Self::from);
        }
        if !self.is_finite() {
            return None;
        }
        let m = self.rows();
        let cofactor = |r0: usize, r1: usize, c0: usize, c1: usize| {
            m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
        };
        let determinant = m[0][0] * cofactor(1, 2, 1, 2) - m[0][1] * cofactor(1, 2, 0, 2)
            + m[0][2] * cofactor(1, 2, 0, 1);
        if determinant.abs() < 1e-12 {
            return None;
        }
        let adjugate = [
            [
                cofactor(1, 2, 1, 2),
                -cofactor(0, 2, 1, 2),
                cofactor(0, 1, 1, 2),
            ],
            [
                -cofactor(1, 2, 0, 2),
                cofactor(0, 2, 0, 2),
                -cofactor(0, 1, 0, 2),
            ],
            [
                cofactor(1, 2, 0, 1),
                -cofactor(0, 2, 0, 1),
                cofactor(0, 1, 0, 1),
            ],
        ];
        let inverse = Self::from_rows(adjugate.map(|row| row.map(|v| v / determinant)));
        inverse.is_finite().then_some(inverse)
    }
    /// Axis-aligned coverage of the mapped rectangle. What lies behind the
    /// eye shows nowhere, so the rectangle is cut where it reaches `MIN_W`
    /// (what remains can still be vast, close to the eye); wholly behind it,
    /// empty. A non-finite map has no place: the bounds are then everything,
    /// never too little.
    pub fn bounds(self, bounds: Rect) -> Rect {
        if let Some(affine) = self.affine() {
            return affine.bounds(bounds);
        }
        let everything = Rect::new(-f32::MAX / 4., -f32::MAX / 4., f32::MAX / 2., f32::MAX / 2.);
        if !self.is_finite() {
            return everything;
        }
        let (right, bottom) = (bounds.x + bounds.width, bounds.y + bounds.height);
        let corners = [
            (bounds.x, bounds.y),
            (right, bounds.y),
            (right, bottom),
            (bounds.x, bottom),
        ];
        let mut mapped = Rect::default();
        let mut any = false;
        let mut add = |x: f32, y: f32, w: f32| {
            let (x, y) = (
                (self.a * x + self.c * y + self.tx) / w,
                (self.b * x + self.d * y + self.ty) / w,
            );
            let point = Rect::new(x, y, 0., 0.);
            mapped = if any { mapped.union(point) } else { point };
            any = true;
        };
        for (index, &(x, y)) in corners.iter().enumerate() {
            let (next_x, next_y) = corners[(index + 1) % 4];
            let (w, next_w) = (self.w(x, y), self.w(next_x, next_y));
            if w >= MIN_W {
                add(x, y, w);
            }
            if (w < MIN_W) != (next_w < MIN_W) {
                let t = (MIN_W - w) / (next_w - w);
                add(x + (next_x - x) * t, y + (next_y - y) * t, MIN_W);
            }
        }
        mapped
    }
}

/// A 3D map, as CSS's `transform`s compose before a box is drawn flat
/// (`flattened`): rows of a 4×4 matrix, a point a column (x, y, z, w).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Solid(pub(crate) [[f64; 4]; 4]);
impl Solid {
    pub(crate) const IDENTITY: Self = Self([
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 1.],
    ]);
    /// Apply `self`, then `next`.
    pub(crate) fn then(self, next: Self) -> Self {
        let (a, b) = (next.0, self.0);
        let mut m = [[0.; 4]; 4];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, value) in row.iter_mut().enumerate() {
                *value = (0..4).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        Self(m)
    }
    pub(crate) fn translation(x: f32, y: f32) -> Self {
        let mut m = Self::IDENTITY;
        (m.0[0][3], m.0[1][3]) = (x as f64, y as f64);
        m
    }
    /// A flat map in the plane, z kept.
    pub(crate) fn flat(m: Affine) -> Self {
        let f = |v: f32| v as f64;
        Self([
            [f(m.a), f(m.c), 0., f(m.tx)],
            [f(m.b), f(m.d), 0., f(m.ty)],
            [0., 0., 1., 0.],
            [0., 0., 0., 1.],
        ])
    }
    /// Whether it keeps the plane in itself, as CSS's 2D transforms do:
    /// nothing in or out of depth, no perspective.
    pub(crate) fn is_planar(self) -> bool {
        let m = self.0;
        m[2] == [0., 0., 1., 0.] && m[0][2] == 0. && m[1][2] == 0. && m[3] == [0., 0., 0., 1.]
    }
    /// CSS's `translate3d(x, y, z)`.
    pub(crate) fn translation_3d(x: f64, y: f64, z: f64) -> Self {
        let mut m = Self::IDENTITY;
        (m.0[0][3], m.0[1][3], m.0[2][3]) = (x, y, z);
        m
    }
    /// CSS's `scale3d(x, y, z)`.
    pub(crate) fn scale_3d(x: f64, y: f64, z: f64) -> Self {
        let mut m = Self::IDENTITY;
        (m.0[0][0], m.0[1][1], m.0[2][2]) = (x, y, z);
        m
    }
    /// CSS's `rotate3d(x, y, z, radians)`: about the axis (`x`, `y`, `z`),
    /// clockwise looking along it toward its origin; none for an axis of no
    /// length.
    pub(crate) fn rotate_3d(x: f64, y: f64, z: f64, radians: f64) -> Self {
        let length = (x * x + y * y + z * z).sqrt();
        if length == 0. || !length.is_finite() {
            return Self::IDENTITY;
        }
        let (x, y, z) = (x / length, y / length, z / length);
        let (s, c) = (radians / 2.).sin_cos();
        let (sc, sq) = (s * c, s * s);
        Self([
            [
                1. - 2. * (y * y + z * z) * sq,
                2. * (x * y * sq - z * sc),
                2. * (x * z * sq + y * sc),
                0.,
            ],
            [
                2. * (x * y * sq + z * sc),
                1. - 2. * (x * x + z * z) * sq,
                2. * (y * z * sq - x * sc),
                0.,
            ],
            [
                2. * (x * z * sq - y * sc),
                2. * (y * z * sq + x * sc),
                1. - 2. * (x * x + y * y) * sq,
                0.,
            ],
            [0., 0., 0., 1.],
        ])
    }
    /// CSS's `skew(x, y)` (radians): x moves along by y's tangent, y down
    /// by x's.
    pub(crate) fn skew(x: f64, y: f64) -> Self {
        let mut m = Self::IDENTITY;
        (m.0[0][1], m.0[1][0]) = (x.tan(), y.tan());
        m
    }
    /// CSS's `matrix3d(…)`: its sixteen values, a column at a time.
    pub(crate) fn columns(values: [f64; 16]) -> Self {
        let mut m = [[0.; 4]; 4];
        for (i, value) in values.into_iter().enumerate() {
            m[i % 4][i / 4] = value;
        }
        Self(m)
    }
    /// The affine map it is where it keeps the plane in place (no depth in
    /// or out, no perspective); none otherwise.
    pub(crate) fn flat_affine(self) -> Option<Affine> {
        let m = self.0;
        let flat =
            m[2] == [0., 0., 1., 0.] && m[0][2] == 0. && m[1][2] == 0. && m[3] == [0., 0., 0., 1.];
        flat.then(|| Affine {
            a: m[0][0] as f32,
            b: m[1][0] as f32,
            c: m[0][1] as f32,
            d: m[1][1] as f32,
            tx: m[0][3] as f32,
            ty: m[1][3] as f32,
        })
    }
    /// CSS's `rotateX(radians)`: positive tips the top away.
    pub(crate) fn rotate_x(radians: f32) -> Self {
        let (s, c) = (radians as f64).sin_cos();
        Self([
            [1., 0., 0., 0.],
            [0., c, -s, 0.],
            [0., s, c, 0.],
            [0., 0., 0., 1.],
        ])
    }
    /// CSS's `rotateY(radians)`: positive turns the right side away.
    pub(crate) fn rotate_y(radians: f32) -> Self {
        let (s, c) = (radians as f64).sin_cos();
        Self([
            [c, 0., s, 0.],
            [0., 1., 0., 0.],
            [-s, 0., c, 0.],
            [0., 0., 0., 1.],
        ])
    }
    /// CSS's `perspective(distance)`: depth z divides as w = 1 - z /
    /// distance; none (0) leaves depth out.
    pub(crate) fn perspective(distance: f32) -> Self {
        let mut m = Self::IDENTITY;
        if distance > 0. {
            m.0[3][2] = -1. / distance as f64;
        }
        m
    }
    /// What it does to the plane z = 0, seen flat: its rows and columns of
    /// x, y and w.
    pub(crate) fn flattened(self) -> Projective {
        let m = self.0;
        // Scaled as `Projective`s are, its divisor's constant 1 or -1.
        Projective::from_rows([
            [m[0][0], m[0][1], m[0][3]],
            [m[1][0], m[1][1], m[1][3]],
            [m[3][0], m[3][1], m[3][3]],
        ])
    }
    /// How near the eye it takes the plane's point (`x`, `y`): its depth,
    /// larger nearer (CSS's z, toward the viewer), before any perspective
    /// divides.
    pub(crate) fn depth_at(self, x: f32, y: f32) -> f64 {
        let m = self.0;
        m[2][0] * x as f64 + m[2][1] * y as f64 + m[2][3]
    }
    /// Where it takes the plane's point (`x`, `y`): x, y, z and w, not yet
    /// divided.
    pub(crate) fn apply(self, x: f64, y: f64) -> [f64; 4] {
        let m = self.0;
        std::array::from_fn(|row| m[row][0] * x + m[row][1] * y + m[row][3])
    }
    /// Whether it turns the plane's back to the eye, as Chrome tells
    /// (`gfx::Transform::IsBackFaceVisible`): the inverse's depth-to-depth
    /// factor is negative. A mirror in the plane (a negative scale) is not.
    pub(crate) fn back_facing(self) -> bool {
        let m = self.0;
        let minor = |skip_row: usize, skip_col: usize| {
            let rows: Vec<usize> = (0..4).filter(|r| *r != skip_row).collect();
            let cols: Vec<usize> = (0..4).filter(|c| *c != skip_col).collect();
            let e = |r: usize, c: usize| m[rows[r]][cols[c]];
            e(0, 0) * (e(1, 1) * e(2, 2) - e(1, 2) * e(2, 1))
                - e(0, 1) * (e(1, 0) * e(2, 2) - e(1, 2) * e(2, 0))
                + e(0, 2) * (e(1, 0) * e(2, 1) - e(1, 1) * e(2, 0))
        };
        let determinant: f64 = (0..4)
            .map(|c| {
                let sign = if c % 2 == 0 { 1. } else { -1. };
                sign * m[0][c] * minor(0, c)
            })
            .sum();
        // The inverse's [2][2]: its cofactor over the determinant.
        determinant != 0. && minor(2, 2) / determinant < 0.
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composition_inverse_and_reflection() {
        let matrix = Affine::scale(-2., 3.)
            .then(Affine::rotation(0.7))
            .then(Affine::translation(50., 80.));
        let (x, y) = matrix.point(7., -9.);
        let (x, y) = matrix.inverse().unwrap().point(x, y);
        assert!((x - 7.).abs() < 0.0001 && (y + 9.).abs() < 0.0001);
        assert!(Affine::scale(0., 1.).inverse().is_none());
        assert!(Affine::translation(f32::NAN, 0.).inverse().is_none());
    }
    #[test]
    fn rotated_bounds_use_all_corners_and_preserve_pivot() {
        let transform = Affine::rotation(std::f32::consts::FRAC_PI_2).around(30., 25.);
        let (x, y) = transform.point(30., 25.);
        assert!((x - 30.).abs() < 0.0001 && (y - 25.).abs() < 0.0001);
        let result = transform.bounds(Rect::new(10., 15., 40., 20.));
        assert!((result.x - 20.).abs() < 0.0001 && (result.y - 5.).abs() < 0.0001);
        assert!((result.width - 20.).abs() < 0.0001 && (result.height - 40.).abs() < 0.0001);
    }
    #[test]
    fn projective_maps_compose_invert_and_bound_their_corners() {
        // A plane tilted in perspective: points nearer the eye spread.
        let tilt = Projective {
            px: 0.002,
            ..Projective::IDENTITY
        };
        let m = Projective::from(Affine::translation(-50., -50.))
            .then(tilt)
            .then(Projective::from(Affine::translation(50., 50.)));
        let (x, y) = m.point(80., 20.);
        let (x, y) = m.inverse().unwrap().point(x, y);
        assert!((x - 80.).abs() < 0.001 && (y - 20.).abs() < 0.001);
        let b = m.bounds(Rect::new(0., 0., 100., 100.));
        let (_, near) = m.point(0., 0.);
        let (_, far) = m.point(100., 0.);
        assert!(near < far, "the side nearer the eye is taller");
        assert!((b.y - near).abs() < 0.001);
        assert_eq!(
            Projective::from(Affine::scale(2., 3.)).affine(),
            Some(Affine::scale(2., 3.))
        );
        // Behind the eye: no place, and bounds of what shows alone.
        let behind = Projective {
            px: -1.,
            ..Projective::IDENTITY
        };
        assert!(behind.point(5., 0.).0.is_nan());
        let cut = behind.bounds(Rect::new(0.5, 0., 9.5, 10.));
        assert_eq!(cut.x, 1., "its near side, at w = 0.5");
        assert!(cut.width.is_finite() && cut.width < 1e5, "{cut:?}");
        assert_eq!(
            behind.bounds(Rect::new(5., 0., 10., 10.)),
            Rect::default(),
            "wholly behind: nothing shows"
        );
        let broken = Projective {
            px: f32::NAN,
            ..Projective::IDENTITY
        };
        assert!(broken.bounds(Rect::new(0., 0., 10., 10.)).width > 1e30);
    }
    #[test]
    fn a_turned_back_faces_the_eye_and_a_mirror_does_not() {
        assert!(!Solid::IDENTITY.back_facing());
        assert!(Solid::rotate_y(std::f32::consts::PI).back_facing());
        assert!(Solid::rotate_x(2.).back_facing());
        assert!(!Solid::rotate_y(1.).back_facing());
        assert!(!Solid::flat(Affine::scale(-1., 1.)).back_facing());
        // Seen in perspective from beside it, a plane turned a little less
        // than a quarter away from the eye shows its back.
        let beside = Solid::rotate_y(-80_f32.to_radians())
            .then(Solid::translation(-150., 0.))
            .then(Solid::perspective(100.))
            .then(Solid::translation(150., 0.));
        assert!(beside.back_facing());
    }
    #[test]
    fn a_flattened_map_keeps_points_in_front_of_the_eye_in_front() {
        // Turned past a quarter and seen from beside it: its divisor's
        // constant (at the origin, behind the eye) is negative.
        let solid = Solid::translation(-130., 0.)
            .then(Solid::rotate_y(100_f32.to_radians()))
            .then(Solid::translation(130., 0.))
            .then(Solid::translation(-200., 0.))
            .then(Solid::perspective(100.))
            .then(Solid::translation(200., 0.));
        let map = solid.flattened();
        assert_eq!(map.pw, -1.);
        assert!(map.w(0., 0.) < 0. && map.w(130., 0.) > 0.);
        let (x, _) = map.point(130., 0.);
        assert!((x - 130.).abs() < 1e-3, "{x}");
        // Composed further, it keeps its sign.
        let moved = map.then(Projective::from(Affine::translation(5., 0.)));
        assert_eq!(moved.pw, -1.);
        let (x, _) = moved.point(130., 0.);
        assert!((x - 135.).abs() < 1e-3, "{x}");
    }
}
