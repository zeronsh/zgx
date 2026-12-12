//! `fill_area`: each pixel's coverage the area of the path over it.
use zgx_aaa::{FillRule, Mask, Verb, fill_area};

/// A circle of radius `r` about (`cx`, `cy`), as four cubic quarters.
fn circle(cx: f32, cy: f32, r: f32, clockwise: bool) -> (Vec<[f32; 2]>, Vec<Verb>) {
    let k = 0.552_284_8 * r;
    let mut points = vec![
        [cx + r, cy],
        [cx + r, cy + k],
        [cx + k, cy + r],
        [cx, cy + r],
        [cx - k, cy + r],
        [cx - r, cy + k],
        [cx - r, cy],
        [cx - r, cy - k],
        [cx - k, cy - r],
        [cx, cy - r],
        [cx + k, cy - r],
        [cx + r, cy - k],
        [cx + r, cy],
    ];
    if !clockwise {
        points.reverse();
    }
    let verbs = vec![
        Verb::Move,
        Verb::Cubic,
        Verb::Cubic,
        Verb::Cubic,
        Verb::Cubic,
        Verb::Close,
    ];
    (points, verbs)
}

/// The share of pixel (`x`, `y`) within `inside`, sampled 128 by 128.
fn exact(x: i32, y: i32, inside: impl Fn(f32, f32) -> bool) -> u8 {
    let mut n = 0u32;
    for i in 0..128 {
        for j in 0..128 {
            let (sx, sy) = (
                x as f32 + (i as f32 + 0.5) / 128.,
                y as f32 + (j as f32 + 0.5) / 128.,
            );
            n += u32::from(inside(sx, sy));
        }
    }
    ((n * 255 + 8192) / 16384) as u8
}

fn at(mask: &Mask, x: i32, y: i32) -> u8 {
    let (cx, cy) = (x - mask.left, y - mask.top);
    if cx < 0 || cy < 0 || cx >= mask.width as i32 || cy >= mask.height as i32 {
        return 0;
    }
    mask.data[(cy as u32 * mask.width + cx as u32) as usize]
}

/// A circle's top row is covered by the area inside it within a level,
/// its curves flattened finely enough: where Skia's CPU fill is off by up
/// to 19 (227 where 208 is inside at x = 50).
#[test]
fn a_circles_top_row_is_covered_by_its_area() {
    let (points, verbs) = circle(55., 55., 55., true);
    let mask = fill_area(&points, &verbs, FillRule::NonZero, None);
    assert_eq!(
        (mask.left, mask.top, mask.width, mask.height),
        (0, 0, 110, 110)
    );
    let inside = |x: f32, y: f32| (x - 55.).hypot(y - 55.) <= 55.;
    let top: Vec<u8> = (50..54).map(|x| at(&mask, x, 0)).collect();
    let want: Vec<u8> = (50..54).map(|x| exact(x, 0, inside)).collect();
    assert_eq!(want, [208, 226, 240, 250]);
    assert!(
        top.iter().zip(&want).all(|(a, b)| a.abs_diff(*b) <= 1),
        "top row {top:?}, inside {want:?}"
    );
}

/// Every pixel of a polygon is covered by the area inside it within a
/// level, at every slope: a 2048-gon, a circle within a 10,000th of a pixel.
#[test]
fn every_pixel_is_covered_by_its_area() {
    let (cx, cy, r) = (55.3f32, 54.6f32, 52.7f32);
    let n = 2048;
    let points: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let a = i as f64 * core::f64::consts::TAU / n as f64;
            [
                cx + (r as f64 * a.cos()) as f32,
                cy + (r as f64 * a.sin()) as f32,
            ]
        })
        .collect();
    let mut verbs = vec![Verb::Move];
    verbs.extend((1..n).map(|_| Verb::Line));
    verbs.push(Verb::Close);
    let mask = fill_area(&points, &verbs, FillRule::NonZero, None);
    let inside = |x: f32, y: f32| (x - cx).hypot(y - cy) <= r;
    let mut worst = (0, 0, 0);
    for y in 0..112 {
        for x in 0..112 {
            let (got, want) = (at(&mask, x, y), exact(x, y, inside));
            if got.abs_diff(want) > worst.0 {
                worst = (got.abs_diff(want), x, y);
            }
        }
    }
    assert!(
        worst.0 <= 1,
        "off by {} at ({}, {})",
        worst.0,
        worst.1,
        worst.2
    );
}

/// A ring, a circle inside another: even-odd leaves its middle out
/// whichever way the inner one turns; nonzero, only where it turns back.
#[test]
fn rings_fill_by_their_rule() {
    for clockwise in [true, false] {
        let (mut points, mut verbs) = circle(40., 40., 30., true);
        let (inner, inner_verbs) = circle(40., 40., 12., clockwise);
        points.extend(inner);
        verbs.extend(inner_verbs);
        let even_odd = fill_area(&points, &verbs, FillRule::EvenOdd, None);
        let nonzero = fill_area(&points, &verbs, FillRule::NonZero, None);
        assert_eq!(at(&even_odd, 40, 40), 0, "even-odd's middle");
        assert_eq!(at(&even_odd, 40, 18), 255, "even-odd's ring");
        assert_eq!(at(&nonzero, 40, 18), 255, "nonzero's ring");
        let middle = at(&nonzero, 40, 40);
        assert_eq!(middle, if clockwise { 255 } else { 0 }, "nonzero's middle");
    }
}

/// Cut to a clip, its mask is the unclipped mask's window, byte for byte:
/// tiles of a raster meet without a seam.
#[test]
fn a_clipped_area_fill_is_the_unclipped_ones_window() {
    let (points, verbs) = circle(55.3, 47.8, 52.6, true);
    let whole = fill_area(&points, &verbs, FillRule::NonZero, None);
    for clip in [
        [-5, -5, 30, 30],
        [20, 10, 90, 40],
        [60, 60, 200, 200],
        [0, 50, 110, 51],
    ] {
        let cut = fill_area(&points, &verbs, FillRule::NonZero, Some(clip));
        assert!(cut.left >= clip[0] && cut.top >= clip[1]);
        assert!(cut.left + cut.width as i32 <= clip[2] && cut.top + cut.height as i32 <= clip[3]);
        for y in clip[1]..clip[3] {
            for x in clip[0]..clip[2] {
                let (a, b) = (at(&cut, x, y), at(&whole, x, y));
                assert_eq!(a, b, "({x}, {y}) in {clip:?}");
            }
        }
    }
}

/// Random paths, lines and curves crossing themselves, by both rules: a
/// clipped mask is the unclipped one's window, byte for byte.
#[test]
fn random_paths_clip_to_their_window_exactly() {
    let mut seed = 0x2545_f491_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let mut compared = 0;
    for case in 0..300 {
        let (mut points, mut verbs) = (Vec::new(), Vec::new());
        for _ in 0..1 + case % 3 {
            points.push([next() * 120. - 10., next() * 90. - 10.]);
            verbs.push(Verb::Move);
            for _ in 0..3 + case % 5 {
                let (verb, n) = match (next() * 3.) as u32 {
                    0 => (Verb::Line, 1),
                    1 => (Verb::Quad, 2),
                    _ => (Verb::Cubic, 3),
                };
                for _ in 0..n {
                    points.push([next() * 120. - 10., next() * 90. - 10.]);
                }
                verbs.push(verb);
            }
            verbs.push(Verb::Close);
        }
        let rule = if case % 2 == 0 {
            FillRule::NonZero
        } else {
            FillRule::EvenOdd
        };
        let whole = fill_area(&points, &verbs, rule, None);
        let (x, y) = ((next() * 100.) as i32 - 5, (next() * 70.) as i32 - 5);
        let clip = [
            x,
            y,
            x + 1 + (next() * 60.) as i32,
            y + 1 + (next() * 40.) as i32,
        ];
        let cut = fill_area(&points, &verbs, rule, Some(clip));
        for y in clip[1]..clip[3] {
            for x in clip[0]..clip[2] {
                let (a, b) = (at(&cut, x, y), at(&whole, x, y));
                assert_eq!(a, b, "case {case} ({x}, {y}) in {clip:?}");
                compared += u32::from(b > 0);
            }
        }
    }
    assert!(compared > 50_000, "{compared} covered pixels compared");
}
