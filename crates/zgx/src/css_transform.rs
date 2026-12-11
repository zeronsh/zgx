//! CSS's `transform` (a list of functions), `transform-origin`, and the
//! individual `translate`, `rotate` and `scale` properties, as one string
//! each, parsed as Chrome parses them: what Chrome drops as invalid, none of
//! it applies here either.
//!
//! They compose as CSS composes them, about the origin: `translate`, then
//! `rotate`, then `scale`, then each function of `transform` from the left
//! (the rightmost applied to the box first). A transform the box's size
//! doesn't change (no percentage, its origin of keywords and percentages)
//! that keeps the box flat is the box's own scale, rotation, skew and
//! translation (`CssTransform::flat_parts`); any other is a 4×4 map, made
//! at the box's size as it is laid out (`CssTransform::solid`).
//!
//! Two of them interpolate as CSS's transitions and animations interpolate
//! them (`CssTransform::interpolate`, in `blend`).
use std::sync::Arc;

mod blend;
pub use blend::{TransformBlend, interpolate_property};

use crate::affine::{Affine, Solid};

/// A length as CSS's transforms take it: points (`px`), a percentage of the
/// box's own size along its axis, or both (`calc(10px + 50%)`, as one
/// interpolates to the other).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CssLength {
    /// Points (CSS's `px`).
    Px(f32),
    /// A percentage of the box's width or height.
    Percent(f32),
    /// Points and a percentage.
    Sum(f32, f32),
}
impl CssLength {
    fn resolve(self, of: f32) -> f64 {
        let (px, percent) = self.parts();
        px as f64 + (percent / 100. * of) as f64
    }
    fn sized(self) -> bool {
        self.parts().1 != 0.
    }
    /// Its points and its percentage.
    fn parts(self) -> (f32, f32) {
        match self {
            Self::Px(px) => (px, 0.),
            Self::Percent(percent) => (0., percent),
            Self::Sum(px, percent) => (px, percent),
        }
    }
}

/// One of `transform`'s functions, its angles in radians.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformFunction {
    /// `matrix(a, b, c, d, e, f)`.
    Matrix([f32; 6]),
    /// `matrix3d(…)`: sixteen values, a column at a time.
    Matrix3d([f32; 16]),
    /// `translate`, `translateX`, `translateY`, `translateZ`, `translate3d`.
    Translate(CssLength, CssLength, f32),
    /// `scale`, `scaleX`, `scaleY`, `scaleZ`, `scale3d`.
    Scale(f32, f32, f32),
    /// `rotate` and `rotateZ`: in the plane, clockwise.
    Rotate(f32),
    /// `rotateX`, `rotateY`, `rotate3d`: about an axis.
    Rotate3d(f32, f32, f32, f32),
    /// `skew`, `skewX`, `skewY`.
    Skew(f32, f32),
    /// `perspective(d)`; `perspective(none)` is none.
    Perspective(Option<f32>),
}
impl TransformFunction {
    fn solid(self, (width, height): (f32, f32)) -> Solid {
        let f = |v: f32| v as f64;
        match self {
            Self::Matrix([a, b, c, d, e, f_]) => Solid::flat(Affine {
                a,
                b,
                c,
                d,
                tx: e,
                ty: f_,
            }),
            Self::Matrix3d(values) => Solid::columns(values.map(f)),
            Self::Translate(x, y, z) => {
                Solid::translation_3d(x.resolve(width), y.resolve(height), f(z))
            }
            Self::Scale(x, y, z) => Solid::scale_3d(f(x), f(y), f(z)),
            Self::Rotate(angle) => Solid::flat(Affine::rotation(angle)),
            Self::Rotate3d(x, y, z, angle) => Solid::rotate_3d(f(x), f(y), f(z), f(angle)),
            Self::Skew(x, y) => Solid::skew(f(x), f(y)),
            Self::Perspective(None) => Solid::IDENTITY,
            // Chrome takes a depth under a point as a point.
            Self::Perspective(Some(depth)) => Solid::perspective(depth.max(1.)),
        }
    }
    fn sized(self) -> bool {
        matches!(self, Self::Translate(x, y, _) if x.sized() || y.sized())
    }
}

/// A box's CSS transform as its styles give it: each property `None` where
/// unset (`transform: none` is an empty list, set).
#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CssTransform {
    /// `transform`'s functions, left to right.
    pub transform: Option<Arc<[TransformFunction]>>,
    /// What follows them in an interpolated list that depends on the box's
    /// size (`TransformBlend`).
    pub rest: Option<Arc<TransformBlend>>,
    /// `translate` (x, y, and z in points); `none` is no move.
    pub translate: Option<(CssLength, CssLength, f32)>,
    /// `rotate`: an axis and an angle (the z axis in the plane).
    pub rotate: Option<(f32, f32, f32, f32)>,
    /// `scale`: x, y and z.
    pub scale: Option<(f32, f32, f32)>,
    /// `transform-origin`: x and y, and z in points.
    pub origin: Option<(CssLength, CssLength, f32)>,
}
/// What a flat transform is as zgx's own (`LocalTransform`, `Transform`):
/// its scale, rotation and skew along x (radians) about the origin, and its
/// move.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatParts {
    /// Across and down.
    pub scale: (f32, f32),
    /// Radians, clockwise.
    pub rotate: f32,
    /// Radians, along x.
    pub skew_x: f32,
    /// Across and down, in points.
    pub translate: (f32, f32),
}
impl Default for FlatParts {
    fn default() -> Self {
        Self {
            scale: (1., 1.),
            rotate: 0.,
            skew_x: 0.,
            translate: (0., 0.),
        }
    }
}
impl CssTransform {
    /// `other`'s properties laid over these.
    pub(crate) fn merge(&mut self, other: &Self) {
        if other.transform.is_some() {
            self.transform = other.transform.clone();
            self.rest = other.rest.clone();
        }
        if other.translate.is_some() {
            self.translate = other.translate;
        }
        if other.rotate.is_some() {
            self.rotate = other.rotate;
        }
        if other.scale.is_some() {
            self.scale = other.scale;
        }
        if other.origin.is_some() {
            self.origin = other.origin;
        }
    }
    /// Whether it moves nothing at all.
    pub fn is_empty(&self) -> bool {
        self.transform.as_ref().is_none_or(|list| list.is_empty())
            && self.rest.is_none()
            && self.translate.is_none()
            && self.rotate.is_none()
            && self.scale.is_none()
    }
    /// Whether the box's size changes what it does: a percentage moves by
    /// it, and an origin in points is a fraction of it.
    pub fn sized(&self) -> bool {
        self.transform
            .as_ref()
            .is_some_and(|list| list.iter().any(|f| f.sized()))
            || self.rest.as_ref().is_some_and(|rest| rest.sized())
            || self
                .translate
                .is_some_and(|(x, y, _)| x.sized() || y.sized())
            || self.origin.is_some_and(|(x, y, z)| {
                !matches!(x, CssLength::Percent(_))
                    || !matches!(y, CssLength::Percent(_))
                    || z != 0.
            })
    }
    /// Its origin as fractions of the box (its centre unset), where it is
    /// given in percentages and keywords.
    pub fn origin_fraction(&self) -> Option<(f32, f32)> {
        match self.origin {
            None => Some((0.5, 0.5)),
            Some((CssLength::Percent(x), CssLength::Percent(y), 0.)) => Some((x / 100., y / 100.)),
            Some(_) => None,
        }
    }
    /// Translate, rotate, scale, then the list, without the origin: a map
    /// about the point it moves about.
    fn about_origin(&self, size: (f32, f32)) -> Solid {
        let mut map = match &self.transform {
            Some(list) => blend::list_solid(list, self.rest.as_deref(), size),
            None => Solid::IDENTITY,
        };
        if let Some((x, y, z)) = self.scale {
            map = map.then(TransformFunction::Scale(x, y, z).solid(size));
        }
        if let Some((x, y, z, angle)) = self.rotate {
            let rotate = match (x, y) {
                (0., 0.) if z > 0. => TransformFunction::Rotate(angle),
                _ => TransformFunction::Rotate3d(x, y, z, angle),
            };
            map = map.then(rotate.solid(size));
        }
        if let Some((x, y, z)) = self.translate {
            map = map.then(TransformFunction::Translate(x, y, z).solid(size));
        }
        map
    }
    /// Its map for a box `size` large, in the box's own space (its top
    /// left at 0, 0).
    pub(crate) fn solid(&self, (width, height): (f32, f32)) -> Solid {
        let (ox, oy, oz) = match self.origin {
            Some((x, y, z)) => (x.resolve(width), y.resolve(height), z as f64),
            None => (width as f64 / 2., height as f64 / 2., 0.),
        };
        Solid::translation_3d(-ox, -oy, -oz)
            .then(self.about_origin((width, height)))
            .then(Solid::translation_3d(ox, oy, oz))
    }
    /// What it is as zgx's own scale, rotation, skew and move, where it is
    /// the same at any size and keeps the box flat; `None` otherwise (`solid`
    /// makes it at the box's size).
    pub fn flat_parts(&self) -> Option<FlatParts> {
        if self.sized() {
            return None;
        }
        let affine = self.about_origin((0., 0.)).flat_affine()?;
        decompose(affine)
    }
}

/// `m`'s linear part as rotate · skew along x · scale (zgx's order,
/// `LocalTransform::matrix`), and its move; none where it flattens the
/// plane to a line.
pub(crate) fn decompose(m: Affine) -> Option<FlatParts> {
    if !m.is_finite() {
        return None;
    }
    let sx = m.a.hypot(m.b);
    if sx == 0. {
        return None;
    }
    let rotate = m.b.atan2(m.a);
    let (sin, cos) = rotate.sin_cos();
    // The rotation taken out: an upper triangle, its corner the skew.
    let shear = cos * m.c + sin * m.d;
    let sy = cos * m.d - sin * m.c;
    if sy == 0. {
        return None;
    }
    Some(FlatParts {
        scale: (sx, sy),
        rotate,
        skew_x: (shear / sy).atan(),
        translate: (m.tx, m.ty),
    })
}

/// A value of a function's: a number and its unit (as written), if any.
fn value(token: &str) -> Option<(f32, &str)> {
    let bytes = token.as_bytes();
    let digits = |mut i: usize| {
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    // CSS's number: a sign, digits, a fraction, an exponent.
    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(end);
    end = whole;
    if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
        end = digits(end + 1);
    } else if whole == usize::from(matches!(bytes.first(), Some(b'+' | b'-'))) {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        if bytes.get(end + 1 + sign).is_some_and(u8::is_ascii_digit) {
            end = digits(end + 1 + sign);
        }
    }
    let number: f32 = token[..end].parse().ok()?;
    number.is_finite().then_some((number, &token[end..]))
}
fn number(token: &str) -> Option<f32> {
    match value(token)? {
        (n, "") => Some(n),
        _ => None,
    }
}
/// A number, or a percentage of one (`scale(50%)`).
fn factor(token: &str) -> Option<f32> {
    match value(token)? {
        (n, "") => Some(n),
        (n, "%") => Some(n / 100.),
        _ => None,
    }
}
/// An angle in radians: `deg`, `rad`, `grad`, `turn`, or a unitless 0.
fn angle(token: &str) -> Option<f32> {
    let (n, unit) = value(token)?;
    match unit.to_ascii_lowercase().as_str() {
        "deg" => Some(n.to_radians()),
        "rad" => Some(n),
        "grad" => Some(n * std::f32::consts::PI / 200.),
        "turn" => Some(n * std::f32::consts::TAU),
        "" if n == 0. => Some(0.),
        _ => None,
    }
}
/// Points (`px`), or a unitless 0.
fn px(token: &str) -> Option<f32> {
    match value(token)? {
        (n, unit) if unit.eq_ignore_ascii_case("px") => Some(n),
        (0., "") => Some(0.),
        _ => None,
    }
}
/// Points, or a percentage.
fn length(token: &str) -> Option<CssLength> {
    match value(token)? {
        (n, "%") => Some(CssLength::Percent(n)),
        _ => px(token).map(CssLength::Px),
    }
}

/// `transform`'s value: its functions, none for `none`; `None` where Chrome
/// would drop it.
#[doc(hidden)]
pub fn parse_transform(css: &str) -> Option<Arc<[TransformFunction]>> {
    let css = css.trim();
    if css.eq_ignore_ascii_case("none") {
        return Some(Arc::from([]));
    }
    let mut functions = Vec::new();
    let mut rest = css;
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let close = rest.find(')')?;
        if close < open {
            return None;
        }
        let name = rest[..open].to_ascii_lowercase();
        let args: Vec<&str> = rest[open + 1..close].split(',').map(str::trim).collect();
        if name.is_empty()
            || name.contains(char::is_whitespace)
            || args
                .iter()
                .any(|a| a.is_empty() || a.contains(char::is_whitespace))
        {
            return None;
        }
        functions.push(function(&name, &args)?);
        rest = rest[close + 1..].trim_start();
    }
    (!functions.is_empty()).then(|| Arc::from(functions))
}
fn function(name: &str, args: &[&str]) -> Option<TransformFunction> {
    use TransformFunction as F;
    let zero = CssLength::Px(0.);
    let numbers = |count: usize| -> Option<Vec<f32>> {
        (args.len() == count).then(|| args.iter().map(|a| number(a)).collect::<Option<Vec<_>>>())?
    };
    Some(match (name, args.len()) {
        ("matrix", 6) => F::Matrix(numbers(6)?.try_into().ok()?),
        ("matrix3d", 16) => F::Matrix3d(numbers(16)?.try_into().ok()?),
        ("translate", 1) => F::Translate(length(args[0])?, zero, 0.),
        ("translate", 2) => F::Translate(length(args[0])?, length(args[1])?, 0.),
        ("translatex", 1) => F::Translate(length(args[0])?, zero, 0.),
        ("translatey", 1) => F::Translate(zero, length(args[0])?, 0.),
        ("translatez", 1) => F::Translate(zero, zero, px(args[0])?),
        ("translate3d", 3) => F::Translate(length(args[0])?, length(args[1])?, px(args[2])?),
        ("scale", 1) => {
            let s = factor(args[0])?;
            F::Scale(s, s, 1.)
        }
        ("scale", 2) => F::Scale(factor(args[0])?, factor(args[1])?, 1.),
        ("scalex", 1) => F::Scale(factor(args[0])?, 1., 1.),
        ("scaley", 1) => F::Scale(1., factor(args[0])?, 1.),
        ("scalez", 1) => F::Scale(1., 1., factor(args[0])?),
        ("scale3d", 3) => F::Scale(factor(args[0])?, factor(args[1])?, factor(args[2])?),
        ("rotate" | "rotatez", 1) => F::Rotate(angle(args[0])?),
        ("rotatex", 1) => F::Rotate3d(1., 0., 0., angle(args[0])?),
        ("rotatey", 1) => F::Rotate3d(0., 1., 0., angle(args[0])?),
        ("rotate3d", 4) => F::Rotate3d(
            number(args[0])?,
            number(args[1])?,
            number(args[2])?,
            angle(args[3])?,
        ),
        ("skew", 1) => F::Skew(angle(args[0])?, 0.),
        ("skew", 2) => F::Skew(angle(args[0])?, angle(args[1])?),
        ("skewx", 1) => F::Skew(angle(args[0])?, 0.),
        ("skewy", 1) => F::Skew(0., angle(args[0])?),
        ("perspective", 1) if args[0].eq_ignore_ascii_case("none") => F::Perspective(None),
        ("perspective", 1) => F::Perspective(Some(px(args[0]).filter(|d| *d >= 0.)?)),
        _ => return None,
    })
}

/// The individual `translate`'s value: x, then y and z (0); `none` none.
#[doc(hidden)]
pub fn parse_translate(css: &str) -> Option<Option<(CssLength, CssLength, f32)>> {
    let css = css.trim();
    if css.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    let parts: Vec<&str> = css.split_whitespace().collect();
    let zero = CssLength::Px(0.);
    Some(Some(match parts.as_slice() {
        [x] => (length(x)?, zero, 0.),
        [x, y] => (length(x)?, length(y)?, 0.),
        [x, y, z] => (length(x)?, length(y)?, px(z)?),
        _ => return None,
    }))
}

/// The individual `rotate`'s value: an angle (in the plane), or an axis (`x`,
/// `y`, `z` or three numbers) with one, either first; `none` none.
#[doc(hidden)]
pub fn parse_rotate(css: &str) -> Option<Option<(f32, f32, f32, f32)>> {
    let css = css.trim();
    if css.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    let parts: Vec<&str> = css.split_whitespace().collect();
    let axis = |axis: &[&str]| -> Option<(f32, f32, f32)> {
        match axis {
            [] => Some((0., 0., 1.)),
            [name] => match name.to_ascii_lowercase().as_str() {
                "x" => Some((1., 0., 0.)),
                "y" => Some((0., 1., 0.)),
                "z" => Some((0., 0., 1.)),
                _ => None,
            },
            [x, y, z] => Some((number(x)?, number(y)?, number(z)?)),
            _ => None,
        }
    };
    // The angle last, or first.
    let (turn, axis) = match parts.as_slice() {
        [rest @ .., last] if angle(last).is_some() && axis(rest).is_some() => {
            (angle(last)?, axis(rest)?)
        }
        [first, rest @ ..] => (angle(first)?, axis(rest)?),
        [] => return None,
    };
    Some(Some((axis.0, axis.1, axis.2, turn)))
}

/// The individual `scale`'s value: one factor for x and y, or x and y, or
/// x, y and z; `none` none.
#[doc(hidden)]
pub fn parse_scale(css: &str) -> Option<Option<(f32, f32, f32)>> {
    let css = css.trim();
    if css.eq_ignore_ascii_case("none") {
        return Some(None);
    }
    let parts: Vec<&str> = css.split_whitespace().collect();
    Some(Some(match parts.as_slice() {
        [s] => {
            let s = factor(s)?;
            (s, s, 1.)
        }
        [x, y] => (factor(x)?, factor(y)?, 1.),
        [x, y, z] => (factor(x)?, factor(y)?, factor(z)?),
        _ => return None,
    }))
}

/// `transform-origin`'s value: x and y (keywords, points or percentages, in
/// either order where keywords say which), and z in points.
#[doc(hidden)]
pub fn parse_origin(css: &str) -> Option<(CssLength, CssLength, f32)> {
    #[derive(Clone, Copy)]
    enum Part {
        X(CssLength),
        Y(CssLength),
        Center,
        Length(CssLength),
    }
    let part = |token: &str| -> Option<Part> {
        Some(match token.to_ascii_lowercase().as_str() {
            "left" => Part::X(CssLength::Percent(0.)),
            "right" => Part::X(CssLength::Percent(100.)),
            "top" => Part::Y(CssLength::Percent(0.)),
            "bottom" => Part::Y(CssLength::Percent(100.)),
            "center" => Part::Center,
            _ => Part::Length(length(token)?),
        })
    };
    let half = CssLength::Percent(50.);
    let parts: Vec<&str> = css.split_whitespace().collect();
    let (pair, z) = match parts.as_slice() {
        [a] => {
            return Some(match part(a)? {
                Part::X(x) | Part::Length(x) => (x, half, 0.),
                Part::Y(y) => (half, y, 0.),
                Part::Center => (half, half, 0.),
            });
        }
        [a, b] => ((part(a)?, part(b)?), 0.),
        [a, b, z] => ((part(a)?, part(b)?), px(z)?),
        _ => return None,
    };
    let x_first = |(a, b): (Part, Part)| {
        let x = match a {
            Part::X(x) | Part::Length(x) => x,
            Part::Center => half,
            Part::Y(_) => return None,
        };
        let y = match b {
            Part::Y(y) | Part::Length(y) => y,
            Part::Center => half,
            Part::X(_) => return None,
        };
        Some((x, y))
    };
    // Keywords alone may come y first.
    let (x, y) = x_first(pair).or(match pair {
        (Part::Y(y), Part::X(x)) => Some((x, y)),
        (Part::Y(y), Part::Center) => Some((half, y)),
        (Part::Center, Part::X(x)) => Some((x, half)),
        _ => None,
    })?;
    Some((x, y, z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use TransformFunction as F;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn functions_parse_as_chrome_takes_them() {
        let list =
            parse_transform("translate(10px, 20%) rotate(90deg) skewX(0.5rad) scale(2)").unwrap();
        assert_eq!(
            list[0],
            F::Translate(CssLength::Px(10.), CssLength::Percent(20.), 0.)
        );
        assert!(matches!(list[1], F::Rotate(a) if close(a, std::f32::consts::FRAC_PI_2)));
        assert_eq!(list[2], F::Skew(0.5, 0.));
        assert_eq!(list[3], F::Scale(2., 2., 1.));
        assert_eq!(parse_transform("none").unwrap().len(), 0);
        assert!(
            matches!(parse_transform("rotate(0.25turn)").unwrap()[0], F::Rotate(a) if close(a, std::f32::consts::FRAC_PI_2))
        );
        assert!(
            matches!(parse_transform("rotate(100grad)").unwrap()[0], F::Rotate(a) if close(a, std::f32::consts::FRAC_PI_2))
        );
        assert_eq!(parse_transform("rotate(0)").unwrap()[0], F::Rotate(0.));
        assert_eq!(
            parse_transform("matrix(1, 2, 3, 4, 5, 6)").unwrap()[0],
            F::Matrix([1., 2., 3., 4., 5., 6.])
        );
        assert_eq!(
            parse_transform("scale(50%)").unwrap()[0],
            F::Scale(0.5, 0.5, 1.)
        );
        assert_eq!(
            parse_transform("perspective(none)").unwrap()[0],
            F::Perspective(None)
        );
        // What Chrome drops: units missing or wrong, arguments without
        // commas, unknown functions, nothing between.
        for bad in [
            "translate(10, 20)",
            "translate(10px 20px)",
            "rotate(45)",
            "rotate(45px)",
            "spin(1turn)",
            "translateZ(10%)",
            "scale()",
            "matrix(1, 2, 3)",
            "translate(1em)",
            "rotate(10deg",
            "",
        ] {
            assert!(parse_transform(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn individual_properties_parse() {
        assert_eq!(
            parse_translate("10px 50%").unwrap(),
            Some((CssLength::Px(10.), CssLength::Percent(50.), 0.))
        );
        assert_eq!(parse_translate("none").unwrap(), None);
        let rotate = parse_rotate("45deg").unwrap().unwrap();
        assert!(close(rotate.3, std::f32::consts::FRAC_PI_4) && rotate.2 == 1.);
        let rotate = parse_rotate("x 90deg").unwrap().unwrap();
        assert_eq!((rotate.0, rotate.1, rotate.2), (1., 0., 0.));
        let rotate = parse_rotate("90deg y").unwrap().unwrap();
        assert_eq!((rotate.0, rotate.1, rotate.2), (0., 1., 0.));
        let rotate = parse_rotate("1 1 0 30deg").unwrap().unwrap();
        assert_eq!((rotate.0, rotate.1, rotate.2), (1., 1., 0.));
        assert_eq!(parse_scale("1.5").unwrap(), Some((1.5, 1.5, 1.)));
        assert_eq!(parse_scale("1 2 3").unwrap(), Some((1., 2., 3.)));
        assert!(parse_scale("1px").is_none());
        assert!(parse_rotate("45").is_none());
    }

    #[test]
    fn origins_take_keywords_either_way_round() {
        let pct = CssLength::Percent;
        assert_eq!(parse_origin("left top"), Some((pct(0.), pct(0.), 0.)));
        assert_eq!(parse_origin("top left"), Some((pct(0.), pct(0.), 0.)));
        assert_eq!(parse_origin("bottom"), Some((pct(50.), pct(100.), 0.)));
        assert_eq!(
            parse_origin("right center"),
            Some((pct(100.), pct(50.), 0.))
        );
        assert_eq!(
            parse_origin("center right"),
            Some((pct(100.), pct(50.), 0.))
        );
        assert_eq!(
            parse_origin("10px 30%"),
            Some((CssLength::Px(10.), pct(30.), 0.))
        );
        assert_eq!(
            parse_origin("10px"),
            Some((CssLength::Px(10.), pct(50.), 0.))
        );
        assert_eq!(parse_origin("left 20% 5px"), Some((pct(0.), pct(20.), 5.)));
        assert!(parse_origin("top 10px").is_none());
        assert!(parse_origin("left right").is_none());
        assert!(parse_origin("10px left").is_none());
    }

    #[test]
    fn a_flat_transform_is_zgx_own_parts() {
        // CSS's rotate · skewX · scale, and a move, come back as they went.
        let css = CssTransform {
            transform: parse_transform(
                "translate(12px, -4px) rotate(30deg) skewX(10deg) scale(2, 0.5)",
            ),
            ..Default::default()
        };
        let parts = css.flat_parts().unwrap();
        assert!(close(parts.rotate, 30f32.to_radians()));
        assert!(close(parts.skew_x, 10f32.to_radians()));
        assert!(close(parts.scale.0, 2.) && close(parts.scale.1, 0.5));
        assert_eq!(parts.translate, (12., -4.));
        // In another order, the same map as the list's, at any point.
        let css = CssTransform {
            transform: parse_transform(
                "scale(2, 1) rotate(40deg) translate(5px, 7px) skewY(15deg)",
            ),
            ..Default::default()
        };
        let parts = css.flat_parts().unwrap();
        let ours = Affine::scale(parts.scale.0, parts.scale.1)
            .then(Affine {
                c: parts.skew_x.tan(),
                ..Affine::IDENTITY
            })
            .then(Affine::rotation(parts.rotate))
            .then(Affine::translation(parts.translate.0, parts.translate.1));
        let theirs = css.about_origin((0., 0.)).flat_affine().unwrap();
        for (x, y) in [(0., 0.), (10., 0.), (0., 10.), (-7., 3.)] {
            let (a, b) = (ours.point(x, y), theirs.point(x, y));
            assert!(close(a.0, b.0) && close(a.1, b.1), "{a:?} {b:?}");
        }
        // A percentage, an origin in points or a tilt: made at its size.
        for sized in [
            CssTransform {
                transform: parse_transform("translate(50%)"),
                ..Default::default()
            },
            CssTransform {
                transform: parse_transform("rotate(10deg)"),
                origin: parse_origin("10px 10px"),
                ..Default::default()
            },
        ] {
            assert!(sized.flat_parts().is_none());
        }
        let tilted = CssTransform {
            transform: parse_transform("rotateY(30deg)"),
            ..Default::default()
        };
        assert!(tilted.flat_parts().is_none());
    }

    #[test]
    fn individual_properties_come_before_the_list() {
        // CSS: translate, then rotate, then scale, then `transform`, each
        // applied after what follows it.
        let css = CssTransform {
            transform: parse_transform("translate(10px, 0)"),
            rotate: parse_rotate("90deg").unwrap(),
            translate: parse_translate("0 5px").unwrap(),
            ..Default::default()
        };
        let map = css.about_origin((0., 0.)).flat_affine().unwrap();
        // (0, 0) → list (10, 0) → rotate (0, 10) → translate (0, 15).
        let (x, y) = map.point(0., 0.);
        assert!(close(x, 0.) && close(y, 15.), "{x} {y}");
    }

    #[test]
    fn percentages_and_origins_resolve_at_the_size() {
        let css = CssTransform {
            transform: parse_transform("translate(50%, 25%)"),
            ..Default::default()
        };
        let map = css.solid((200., 40.)).flattened();
        let (x, y) = map.point(0., 0.);
        assert!(close(x, 100.) && close(y, 10.));
        let css = CssTransform {
            transform: parse_transform("rotate(180deg)"),
            origin: parse_origin("0 0"),
            ..Default::default()
        };
        let (x, y) = css.solid((200., 40.)).flattened().point(10., 0.);
        assert!(close(x, -10.) && close(y, 0.), "{x} {y}");
    }
}
