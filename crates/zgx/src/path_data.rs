//! SVG path data (`d`, CSS `path()`) read into a [`Path`]: every command,
//! absolute and relative, arcs made cubic curves.
use crate::canvas::{Path, PathBuilder, Point};

/// `d` as a path, or why it isn't one.
pub(crate) fn parse(d: &str) -> Result<Path, String> {
    let mut read = Reader { d, at: 0 };
    let mut path = Path::builder();
    let (mut cur, mut start) = ((0f32, 0f32), (0f32, 0f32));
    // A smooth curve's control reflects the last one's, of its kind.
    let mut cubic: Option<(f32, f32)> = None;
    let mut quadratic: Option<(f32, f32)> = None;
    let mut command = None;
    let mut drawn = false;
    loop {
        read.space();
        let Some(next) = read.peek() else { break };
        let letter = if next.is_ascii_alphabetic() {
            read.at += 1;
            next
        } else {
            // Numbers again: the command again, after a move a line.
            match command {
                Some('M') => 'L',
                Some('m') => 'l',
                Some(c) if !matches!(c, 'Z' | 'z') => c,
                _ => return Err(format!("path data needs a command at {}", read.at)),
            }
        };
        if !drawn && !matches!(letter, 'M' | 'm') {
            return Err("path data starts with a move (M)".into());
        }
        drawn = true;
        command = Some(letter);
        let relative = letter.is_ascii_lowercase();
        let base = if relative { cur } else { (0., 0.) };
        let point = |read: &mut Reader| -> Result<(f32, f32), String> {
            Ok((read.number()? + base.0, read.number()? + base.1))
        };
        let (was_cubic, was_quadratic) = (cubic.take(), quadratic.take());
        match letter.to_ascii_uppercase() {
            'M' => {
                cur = point(&mut read)?;
                start = cur;
                path.move_to(cur.0, cur.1);
            }
            'L' => {
                cur = point(&mut read)?;
                path.line_to(cur.0, cur.1);
            }
            'H' => {
                cur.0 = read.number()? + base.0;
                path.line_to(cur.0, cur.1);
            }
            'V' => {
                cur.1 = read.number()? + base.1;
                path.line_to(cur.0, cur.1);
            }
            'C' | 'S' => {
                let c1 = match letter.to_ascii_uppercase() {
                    'C' => point(&mut read)?,
                    _ => was_cubic.map_or(cur, |c| (2. * cur.0 - c.0, 2. * cur.1 - c.1)),
                };
                let (c2, end) = (point(&mut read)?, point(&mut read)?);
                path.cubic_to(at(c1), at(c2), at(end));
                cubic = Some(c2);
                cur = end;
            }
            'Q' | 'T' => {
                let c = match letter.to_ascii_uppercase() {
                    'Q' => point(&mut read)?,
                    _ => was_quadratic.map_or(cur, |c| (2. * cur.0 - c.0, 2. * cur.1 - c.1)),
                };
                let end = point(&mut read)?;
                path.quadratic_to(c.0, c.1, end.0, end.1);
                quadratic = Some(c);
                cur = end;
            }
            'A' => {
                let radii = (read.number()?, read.number()?);
                let rotation = read.number()?;
                let (large, sweep) = (read.flag()?, read.flag()?);
                let end = point(&mut read)?;
                arc(&mut path, cur, radii, rotation, (large, sweep), end);
                cur = end;
            }
            'Z' => {
                path.close();
                cur = start;
            }
            _ => return Err(format!("unknown path command `{letter}`")),
        }
    }
    if !drawn {
        return Err("empty path data".into());
    }
    path.build().map_err(str::to_owned)
}

fn at((x, y): (f32, f32)) -> Point {
    Point::new(x, y)
}

/// An SVG elliptical arc from `from` to `to` (the specification's
/// endpoint-to-centre conversion), as a cubic curve a quarter turn at most.
fn arc(
    path: &mut PathBuilder,
    from: (f32, f32),
    radii: (f32, f32),
    rotation: f32,
    (large, sweep): (bool, bool),
    to: (f32, f32),
) {
    let (mut rx, mut ry) = (radii.0.abs(), radii.1.abs());
    if rx == 0. || ry == 0. || from == to {
        path.line_to(to.0, to.1);
        return;
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (dx, dy) = ((from.0 - to.0) / 2., (from.1 - to.1) / 2.);
    let (x1, y1) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    // Radii too small to reach are scaled up until they do.
    let reach = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if reach > 1. {
        rx *= reach.sqrt();
        ry *= reach.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut k = (num / den).max(0.).sqrt();
    if large == sweep {
        k = -k;
    }
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let centre = (
        cos * cx1 - sin * cy1 + (from.0 + to.0) / 2.,
        sin * cx1 + cos * cy1 + (from.1 + to.1) / 2.,
    );
    let angle = |u: (f32, f32), v: (f32, f32)| (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1);
    let first = ((x1 - cx1) / rx, (y1 - cy1) / ry);
    let theta = angle((1., 0.), first);
    let mut delta = angle(first, ((-x1 - cx1) / rx, (-y1 - cy1) / ry));
    let tau = std::f32::consts::TAU;
    if !sweep && delta > 0. {
        delta -= tau;
    } else if sweep && delta < 0. {
        delta += tau;
    }
    // A point at `a` on the unit circle, `d` along its tangent, placed.
    let place = |a: f32, d: f32| {
        let (s, c) = a.sin_cos();
        let (ux, uy) = ((c - d * s) * rx, (s + d * c) * ry);
        Point::new(
            centre.0 + cos * ux - sin * uy,
            centre.1 + sin * ux + cos * uy,
        )
    };
    let steps = (delta.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.);
    let step = delta / steps;
    let k = 4. / 3. * (step / 4.).tan();
    for i in 0..steps as usize {
        let a = theta + step * i as f32;
        let b = a + step;
        let end = if i + 1 == steps as usize {
            at(to)
        } else {
            place(b, 0.)
        };
        path.cubic_to(place(a, k), place(b, -k), end);
    }
}

/// Where `parse` is in `d`.
struct Reader<'a> {
    d: &'a str,
    at: usize,
}
impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.d[self.at..].chars().next()
    }
    /// Past whitespace and a comma.
    fn space(&mut self) {
        let rest = &self.d[self.at..];
        let trimmed = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        self.at += rest.len() - trimmed.len();
    }
    /// A number: a sign, digits with a point, an exponent (`-.5e-2`); `1.5.5`
    /// is two.
    fn number(&mut self) -> Result<f32, String> {
        self.space();
        let bytes = self.d.as_bytes();
        let start = self.at;
        let mut end = start;
        if matches!(bytes.get(end), Some(b'+' | b'-')) {
            end += 1;
        }
        let digits = |end: &mut usize| {
            let from = *end;
            while bytes.get(*end).is_some_and(u8::is_ascii_digit) {
                *end += 1;
            }
            *end > from
        };
        let mut any = digits(&mut end);
        if bytes.get(end) == Some(&b'.') {
            end += 1;
            any |= digits(&mut end);
        }
        if any && matches!(bytes.get(end), Some(b'e' | b'E')) {
            let mut exponent = end + 1;
            if matches!(bytes.get(exponent), Some(b'+' | b'-')) {
                exponent += 1;
            }
            if digits(&mut exponent) {
                end = exponent;
            }
        }
        let value = (any)
            .then(|| self.d[start..end].parse::<f32>().ok())
            .flatten()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("path data needs a number at {start}"))?;
        self.at = end;
        Ok(value)
    }
    /// An arc's flag: one `0` or `1`, which needs nothing after it (`a1 1 0 01 2 3`).
    fn flag(&mut self) -> Result<bool, String> {
        self.space();
        let flag = match self.peek() {
            Some('0') => false,
            Some('1') => true,
            _ => return Err(format!("an arc needs a flag (0 or 1) at {}", self.at)),
        };
        self.at += 1;
        Ok(flag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Segment;

    fn p(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn every_command_absolute_and_relative() {
        let path = parse("M10 20 l5-5H30v10 h-5 V40 L10,40 z m0-10 1.5.5Z").unwrap();
        assert_eq!(
            path.segments(),
            [
                Segment::Move(p(10., 20.)),
                Segment::Line(p(15., 15.)),
                Segment::Line(p(30., 15.)),
                Segment::Line(p(30., 25.)),
                Segment::Line(p(25., 25.)),
                Segment::Line(p(25., 40.)),
                Segment::Line(p(10., 40.)),
                Segment::Close,
                Segment::Move(p(10., 10.)),
                Segment::Line(p(11.5, 10.5)),
                Segment::Close,
            ]
        );
        let curves = parse("M0 0C1 2 3 4 5 6s1 1 2 2Q1 1 2 0t2 0").unwrap();
        assert_eq!(
            curves.segments(),
            [
                Segment::Move(p(0., 0.)),
                Segment::Cubic(p(1., 2.), p(3., 4.), p(5., 6.)),
                // Reflected about (5, 6): (7, 8).
                Segment::Cubic(p(7., 8.), p(6., 7.), p(7., 8.)),
                Segment::Quadratic(p(1., 1.), p(2., 0.)),
                Segment::Quadratic(p(3., -1.), p(4., 0.)),
            ]
        );
    }

    #[test]
    fn arcs_are_cubic_quarter_turns_through_their_ends() {
        // A half circle of radius 10 from (0, 10) to (20, 10), over the top.
        let path = parse("M0 10 A10 10 0 0 1 20 10").unwrap();
        let segments = path.segments();
        assert_eq!(segments.len(), 3);
        let Segment::Cubic(_, _, middle) = segments[1] else {
            panic!("{segments:?}")
        };
        assert!(
            (middle.x - 10.).abs() < 1e-4 && middle.y.abs() < 1e-4,
            "{middle:?}"
        );
        assert!(matches!(segments[2], Segment::Cubic(_, _, end) if end == p(20., 10.)));
        // Flags need nothing after them; radii too small grow to reach.
        let packed = parse("M0 0a1 1 0 0120 0").unwrap();
        let Some(Segment::Cubic(_, _, end)) = packed.segments().last() else {
            panic!()
        };
        assert_eq!(*end, p(20., 0.));
    }

    #[test]
    fn what_is_not_path_data_is_refused() {
        for d in [
            "",
            "L1 1",
            "M1",
            "M0 0 X",
            "M0 0 A1 1 0 2 0 3 3",
            "M0 0 L1 e",
        ] {
            assert!(parse(d).is_err(), "{d}");
        }
    }
}
