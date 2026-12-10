//! Clip shapes' coverage (`scene::ClipShape` past a circle): an outline's
//! exact area in each pixel, as a mask's alpha, made on the CPU at a flush
//! and again only as the box or the pixel scale changes; drawn as any
//! mask, so nothing unclipped pays for it.

/// Each pixel's covered area (0 to 1) of the closed outlines `loops`
/// (pixels, inside `width` × `height`), filled by the nonzero rule or the
/// even-odd one: the signed area every edge sweeps, accumulated along each
/// row. Where edges cross inside a pixel, its parts wound differently
/// can't be told apart by their summed area, so an outline that may cross
/// itself (`rows` above 1) is filled that many rows a pixel, each by the
/// rule, and they are averaged.
pub(crate) fn coverage(
    loops: &[Vec<(f32, f32)>],
    width: usize,
    height: usize,
    even_odd: bool,
    rows: usize,
) -> Vec<f32> {
    // Two more a row: what an edge leaves past its last pixel stays in it.
    let stride = width + 2;
    let rows = rows.max(1);
    let held = |(x, y): (f32, f32)| {
        (
            x.clamp(0., width as f32 - 1e-3),
            y.clamp(0., height as f32) * rows as f32,
        )
    };
    let loops: Vec<Vec<(f32, f32)>> = loops
        .iter()
        .map(|points| points.iter().map(|&point| held(point)).collect())
        .collect();
    let mut out = vec![0f32; width * height];
    // In bands of pixel rows, so a fine fill takes no more room than this.
    let band = (STRIP / rows).max(1);
    let mut area = vec![0f32; stride * band * rows];
    for first in (0..height).step_by(band) {
        let count = band.min(height - first);
        let span = (first * rows, (first + count) * rows);
        area.fill(0.);
        for points in &loops {
            for (i, from) in points.iter().enumerate() {
                let to = points[(i + 1) % points.len()];
                line(&mut area, stride, span, *from, to);
            }
        }
        for (at, row) in area[..stride * count * rows]
            .chunks_exact(stride)
            .enumerate()
        {
            let pixels = &mut out[(first + at / rows) * width..][..width];
            // A pixel's area is what its row swept to it.
            let mut sum = 0f32;
            for (pixel, value) in pixels.iter_mut().zip(&row[..width]) {
                sum += value;
                *pixel += match even_odd {
                    // Twice wound is out; an edge pixel between is part way.
                    true => 1. - (sum.abs() % 2. - 1.).abs(),
                    false => sum.abs().min(1.),
                } / rows as f32;
            }
        }
    }
    out
}

/// The most rows `coverage` fills at once.
const STRIP: usize = 256;

/// The signed area the edge `from` → `to` leaves in each pixel it crosses
/// (positive going down), and the rest of its row's (`coverage` sums them).
/// `area` holds the rows `span` covers.
fn line(area: &mut [f32], stride: usize, span: (usize, usize), from: (f32, f32), to: (f32, f32)) {
    if (from.1 - to.1).abs() <= f32::EPSILON {
        return;
    }
    let (sign, top, bottom) = match from.1 < to.1 {
        true => (1., from, to),
        false => (-1., to, from),
    };
    let slope = (bottom.0 - top.0) / (bottom.1 - top.1);
    let first = (top.1.max(0.) as usize).max(span.0);
    let last = (bottom.1.ceil() as usize).min(span.1);
    if first >= last {
        return;
    }
    let mut x = top.0 + slope * ((first as f32).max(top.1) - top.1);
    for row in first..last {
        let start = (row - span.0) * stride;
        let dy = ((row + 1) as f32).min(bottom.1) - (row as f32).max(top.1);
        let next = x + slope * dy;
        let d = dy * sign;
        let (x0, x1) = if x < next { (x, next) } else { (next, x) };
        let (floor, ceil) = (x0.floor(), x1.ceil());
        let (i0, i1) = (floor as usize, ceil as usize);
        if i1 <= i0 + 1 {
            // Within one pixel: split by where the edge's middle crosses it.
            let middle = 0.5 * (x + next) - floor;
            area[start + i0] += d - d * middle;
            area[start + i0 + 1] += d * middle;
        } else {
            // Across several: a ramp, its two ends triangles.
            let per = (x1 - x0).recip();
            let f0 = x0 - floor;
            let a0 = 0.5 * per * (1. - f0) * (1. - f0);
            let f1 = x1 - ceil + 1.;
            let am = 0.5 * per * f1 * f1;
            area[start + i0] += d * a0;
            if i1 == i0 + 2 {
                area[start + i0 + 1] += d * (1. - a0 - am);
            } else {
                let a1 = per * (1.5 - f0);
                area[start + i0 + 1] += d * (a1 - a0);
                for i in i0 + 2..i1 - 1 {
                    area[start + i] += d * per;
                }
                let a2 = a1 + (i1 - i0 - 3) as f32 * per;
                area[start + i1 - 1] += d * (1. - a2 - am);
            }
            area[start + i1] += d * am;
        }
        x = next;
    }
}

/// `path`'s subpaths as closed outlines, its curves cut into lines close
/// enough at `scale` pixels a point (a twentieth of a pixel at most from
/// them, by Wang's formula), each point moved by `by`.
pub(crate) fn flatten(
    path: &crate::canvas::Path,
    scale: f32,
    by: (f32, f32),
) -> Vec<Vec<(f32, f32)>> {
    use crate::canvas::Segment;
    let mut loops: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut outline: Vec<(f32, f32)> = Vec::new();
    let mut cur = (0f32, 0f32);
    let at = |p: crate::canvas::Point| (p.x + by.0, p.y + by.1);
    // Lines a curve of degree `degree` with second differences `most`
    // apart at most needs.
    let pieces = |degree: f32, most: f32| {
        let tolerance = 0.05 / scale.max(1e-3);
        (degree * (degree - 1.) / 8. * most / tolerance)
            .sqrt()
            .ceil()
            .clamp(1., 1024.) as usize
    };
    let second = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        (a.0 - 2. * b.0 + c.0).hypot(a.1 - 2. * b.1 + c.1)
    };
    for segment in path.segments() {
        match *segment {
            Segment::Move(p) => {
                if outline.len() > 1 {
                    loops.push(std::mem::take(&mut outline));
                }
                outline.clear();
                cur = at(p);
                outline.push(cur);
            }
            Segment::Line(p) => {
                cur = at(p);
                outline.push(cur);
            }
            Segment::Quadratic(c, p) => {
                let (c, p) = (at(c), at(p));
                let n = pieces(2., second(cur, c, p));
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let u = 1. - t;
                    outline.push((
                        u * u * cur.0 + 2. * u * t * c.0 + t * t * p.0,
                        u * u * cur.1 + 2. * u * t * c.1 + t * t * p.1,
                    ));
                }
                cur = p;
            }
            Segment::Cubic(c1, c2, p) => {
                let (c1, c2, p) = (at(c1), at(c2), at(p));
                let n = pieces(3., second(cur, c1, c2).max(second(c1, c2, p)));
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    let u = 1. - t;
                    let w = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
                    outline.push((
                        w[0] * cur.0 + w[1] * c1.0 + w[2] * c2.0 + w[3] * p.0,
                        w[0] * cur.1 + w[1] * c1.1 + w[2] * c2.1 + w[3] * p.1,
                    ));
                }
                cur = p;
            }
            Segment::Close => {
                // What follows starts where this subpath did.
                if let Some(&first) = outline.first() {
                    if outline.len() > 1 {
                        loops.push(std::mem::take(&mut outline));
                    }
                    outline.clear();
                    cur = first;
                    outline.push(cur);
                }
            }
        }
    }
    if outline.len() > 1 {
        loops.push(outline);
    }
    loops
}

/// An ellipse centred at `centre` with radii `radii`, as an outline close
/// enough at `scale` pixels a point: its sides a twentieth of a pixel at
/// most inside it, its corners pushed out to give it the ellipse's area.
pub(crate) fn ellipse(centre: (f32, f32), radii: (f32, f32), scale: f32) -> Vec<(f32, f32)> {
    let reach = radii.0.max(radii.1) * scale;
    // A side's middle is r(1 − cos(π/n)) ≈ rπ²/2n² inside.
    let sides = (std::f32::consts::PI * (reach * 10.).sqrt())
        .ceil()
        .clamp(16., 4096.);
    let step = std::f32::consts::TAU / sides;
    // An n-gon on the ellipse has n/2·sin(2π/n) of its π: out by the root.
    let out = (step / step.sin()).sqrt();
    (0..sides as usize)
        .map(|i| {
            let angle = step * i as f32;
            (
                centre.0 + radii.0 * out * angle.cos(),
                centre.1 + radii.1 * out * angle.sin(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_covers_its_pixels_and_half_of_those_it_halves() {
        let square = [(1., 1.), (3.5, 1.), (3.5, 3.), (1., 3.)];
        let a = coverage(&[square.to_vec()], 5, 4, false, 1);
        let at = |x: usize, y: usize| a[y * 5 + x];
        assert_eq!(at(1, 1), 1.);
        assert_eq!(at(2, 2), 1.);
        assert!((at(3, 1) - 0.5).abs() < 1e-5);
        assert_eq!(at(4, 1), 0.);
        assert_eq!(at(0, 1), 0.);
        assert_eq!(at(1, 0), 0.);
        assert_eq!(at(1, 3), 0.);
    }

    #[test]
    fn a_diagonal_halves_the_pixels_it_crosses() {
        let triangle = [(0., 0.), (4., 4.), (0., 4.)];
        let a = coverage(&[triangle.to_vec()], 4, 4, false, 1);
        for i in 0..4 {
            // (Held a hair inside the last column.)
            assert!((a[i * 4 + i] - 0.5).abs() < 1e-3, "{i}: {}", a[i * 4 + i]);
        }
        assert_eq!(a[3 * 4], 1.);
        assert_eq!(a[3], 0.);
    }

    #[test]
    fn an_ellipses_area_is_its_coverages_sum() {
        let outline = ellipse((20., 10.), (16., 6.), 1.);
        let a = coverage(&[outline.to_vec()], 40, 20, false, 1);
        let area: f32 = a.iter().sum();
        let exact = std::f32::consts::PI * 16. * 6.;
        assert!((area - exact).abs() / exact < 1e-3, "{area} for {exact}");
        // Either way round, the same.
        let reversed: Vec<_> = outline.iter().rev().copied().collect();
        assert_eq!(coverage(&[reversed.to_vec()], 40, 20, false, 1), a);
    }

    #[test]
    fn finer_rows_tell_what_is_wound_twice_from_what_is_out() {
        // A box traced twice, its bottom edge across the middle of a row.
        let twice = [(0., 0.), (3., 0.), (3., 1.5), (0., 1.5)].repeat(2);
        // Summed, the lower row's top half wound twice reads as covered.
        assert_eq!(coverage(&[twice.to_vec()], 3, 2, false, 1)[4], 1.);
        assert_eq!(coverage(&[twice.to_vec()], 3, 2, true, 1)[4], 1.);
        assert!((coverage(&[twice.to_vec()], 3, 2, false, 2)[4] - 0.5).abs() < 1e-5);
        assert_eq!(coverage(&[twice.to_vec()], 3, 2, true, 2)[4], 0.);
    }

    #[test]
    fn finer_rows_in_bands_keep_an_ellipses_area() {
        // Taller than a band: its seams lose nothing.
        let outline = ellipse((40., 150.), (36., 140.), 1.);
        let a = coverage(&[outline.to_vec()], 80, 300, false, 4);
        let area: f32 = a.iter().sum();
        let exact = std::f32::consts::PI * 36. * 140.;
        assert!((area - exact).abs() / exact < 1e-3, "{area} for {exact}");
        let once = coverage(&[outline.to_vec()], 80, 300, false, 1);
        let most = a
            .iter()
            .zip(&once)
            .map(|(a, b)| (a - b).abs())
            .fold(0., f32::max);
        assert!(most < 0.02, "{most}");
    }

    #[test]
    fn even_odd_leaves_out_what_is_wound_twice() {
        // A square, then one inside it the same way round, joined at a
        // corner by an edge there and back.
        let nested = [
            (0., 0.),
            (6., 0.),
            (6., 6.),
            (0., 6.),
            (0., 0.),
            (2., 2.),
            (4.5, 2.),
            (4.5, 4.),
            (2., 4.),
            (2., 2.),
        ];
        let nonzero = coverage(&[nested.to_vec()], 6, 6, false, 1);
        let even_odd = coverage(&[nested.to_vec()], 6, 6, true, 1);
        let at = |a: &[f32], x: usize, y: usize| a[y * 6 + x];
        assert_eq!((at(&nonzero, 1, 1), at(&even_odd, 1, 1)), (1., 1.));
        assert_eq!((at(&nonzero, 2, 2), at(&even_odd, 2, 2)), (1., 0.));
        assert_eq!(at(&nonzero, 4, 3), 1.);
        assert!((at(&even_odd, 4, 3) - 0.5).abs() < 1e-5);
    }
}
