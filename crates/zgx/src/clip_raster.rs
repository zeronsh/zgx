//! Clip shapes' coverage (`scene::ClipShape` past a circle): an outline's
//! exact area in each pixel, as a mask's alpha, made on the CPU at a flush
//! and again only as the box or the pixel scale changes; drawn as any
//! mask, so nothing unclipped pays for it.

/// Each pixel's covered area (0 to 1) of the closed outline `points`
/// (pixels, inside `width` × `height`), filled by the nonzero rule: the
/// signed area every edge sweeps, accumulated along each row.
pub(crate) fn coverage(points: &[(f32, f32)], width: usize, height: usize) -> Vec<f32> {
    // Two more a row: what an edge leaves past its last pixel stays in it.
    let stride = width + 2;
    let mut area = vec![0f32; stride * height];
    let held = |(x, y): (f32, f32)| (x.clamp(0., width as f32 - 1e-3), y.clamp(0., height as f32));
    for (i, from) in points.iter().enumerate() {
        let to = points[(i + 1) % points.len()];
        line(&mut area, stride, height, held(*from), held(to));
    }
    let mut out = Vec::with_capacity(width * height);
    for row in area.chunks_exact(stride) {
        // A pixel's area is what its row swept to it.
        let mut sum = 0f32;
        for value in &row[..width] {
            sum += value;
            out.push(sum.abs().min(1.));
        }
    }
    out
}

/// The signed area the edge `from` → `to` leaves in each pixel it crosses
/// (positive going down), and the rest of its row's (`coverage` sums them).
fn line(area: &mut [f32], stride: usize, height: usize, from: (f32, f32), to: (f32, f32)) {
    if (from.1 - to.1).abs() <= f32::EPSILON {
        return;
    }
    let (sign, top, bottom) = match from.1 < to.1 {
        true => (1., from, to),
        false => (-1., to, from),
    };
    let slope = (bottom.0 - top.0) / (bottom.1 - top.1);
    let mut x = top.0;
    let first = top.1.max(0.) as usize;
    let last = (bottom.1.ceil() as usize).min(height);
    for row in first..last {
        let start = row * stride;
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
        let a = coverage(&square, 5, 4);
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
        let a = coverage(&triangle, 4, 4);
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
        let a = coverage(&outline, 40, 20);
        let area: f32 = a.iter().sum();
        let exact = std::f32::consts::PI * 16. * 6.;
        assert!((area - exact).abs() / exact < 1e-3, "{area} for {exact}");
        // Either way round, the same.
        let reversed: Vec<_> = outline.iter().rev().copied().collect();
        assert_eq!(coverage(&reversed, 40, 20), a);
    }
}
