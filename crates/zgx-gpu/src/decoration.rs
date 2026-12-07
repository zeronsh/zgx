//! Detailed panel paint lowered into retained vector content.
use crate::GpuError;
use zgx::{
    canvas::*,
    decoration::{Background, BorderStyle, CornerCurve, Corners},
    scene::{Insets, QuadStyle, Rect},
};
fn radii(c: Corners, w: f32, h: f32) -> [(f32, f32); 4] {
    let r = [
        c.top_left.max(0.),
        c.top_right.max(0.),
        c.bottom_right.max(0.),
        c.bottom_left.max(0.),
    ];
    let factor = [
        (w, r[0] + r[1]),
        (w, r[3] + r[2]),
        (h, r[0] + r[3]),
        (h, r[1] + r[2]),
    ]
    .into_iter()
    .fold(1_f32, |scale, (size, sum)| {
        if sum > 0. {
            scale.min(size / sum)
        } else {
            scale
        }
    })
    .clamp(0., 1.);
    r.map(|r| (r * factor, r * factor))
}
/// How far along its sides a continuous corner starts, by its radius.
const CONTINUOUS_REACH: f32 = 1.528_665;
/// continuous.wgsl's field at `a`, for a way's progress `t` to the circle.
fn supercircle(a: [f32; 2], t: [f32; 2]) -> f32 {
    let (high, low) = (a[0].max(a[1]), a[0].min(a[1]));
    let s = if high > 0. { (low / high).min(1.) } else { 0. };
    let p = (((3.156_01 - 0.926_054 * s) * s - 3.641_22) * s + 1.268_03) * s + 0.268_531;
    let round = a[0].hypot(a[1]) + 1. - 1. / (1. - s * s * p);
    let v = a.map(|side| (side * CONTINUOUS_REACH - 0.528_665).max(0.));
    let circle = v[0].hypot(v[1]) * 0.654_165_6 + 0.345_834_4;
    let k = if a[1] > a[0] { t[0] } else { t[1] };
    round + (circle - round) * k - 1.
}
/// Lines to a corner's curve.
const CORNER_LINES: usize = 32;
/// `rounded`, its corners what continuous.wgsl draws: found along rays from
/// where the sides' straight parts end, for what can't draw on the quad path.
fn rounded_continuous(rect: Rect, r: [(f32, f32); 4]) -> Path {
    let points = continuous_points(rect, r);
    let mut p = Path::builder();
    for (i, &(x, y)) in points.iter().enumerate() {
        match i {
            0 => p.move_to(x, y),
            _ => p.line_to(x, y),
        };
    }
    p.close();
    p.build().expect("finite normalized corners")
}
/// `rounded_continuous`'s corners in order round the box, each once, from
/// the end of the top left corner, where `rounded` starts: dashes start there
/// on either curve.
fn continuous_points(rect: Rect, r: [(f32, f32); 4]) -> Vec<(f32, f32)> {
    let (x, y, right, bottom) = (rect.x, rect.y, rect.x + rect.width, rect.y + rect.height);
    let mut points: Vec<(f32, f32)> = Vec::with_capacity(4 * (CORNER_LINES + 1));
    // Each corner, with the way its sides run from it.
    for (radius, corner, across, down) in [
        (r[1].0, (right, y), -1., 1.),
        (r[2].0, (right, bottom), -1., -1.),
        (r[3].0, (x, bottom), 1., -1.),
        (r[0].0, (x, y), 1., 1.),
    ] {
        let reach = radius * CONTINUOUS_REACH;
        let t = [rect.width, rect.height]
            .map(|size| (2.891_557 - 1.445_778_5 * size / reach.max(1e-6)).clamp(0., 1.));
        // Clockwise round the box: a corner starts on its side across or down.
        let flip = across * down < 0.;
        for line in 0..=CORNER_LINES {
            let angle = std::f32::consts::FRAC_PI_2 * line as f32 / CORNER_LINES as f32;
            let (sin, cos) = angle.sin_cos();
            let (a, b) = if flip { (sin, cos) } else { (cos, sin) };
            // How far out along the ray, in `a`: the field rises along it.
            let (mut low, mut high) = (0.0_f32, 2.0_f32);
            for _ in 0..24 {
                let middle = (low + high) * 0.5;
                if supercircle([middle * a, middle * b], t) < 0. {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            let (px, py) = (
                corner.0 + across * reach * (1. - low * a),
                corner.1 + down * reach * (1. - low * b),
            );
            if points.last() != Some(&(px, py)) {
                points.push((px, py));
            }
        }
    }
    points.rotate_right(1);
    points
}
fn rounded(rect: Rect, r: [(f32, f32); 4]) -> Path {
    let (x, y, right, bottom) = (rect.x, rect.y, rect.x + rect.width, rect.y + rect.height);
    let k = 0.552_284_8;
    let mut p = Path::builder();
    p.move_to(x + r[0].0, y)
        .line_to(right - r[1].0, y)
        .cubic_to(
            Point::new(right - r[1].0 * (1. - k), y),
            Point::new(right, y + r[1].1 * (1. - k)),
            Point::new(right, y + r[1].1),
        )
        .line_to(right, bottom - r[2].1)
        .cubic_to(
            Point::new(right, bottom - r[2].1 * (1. - k)),
            Point::new(right - r[2].0 * (1. - k), bottom),
            Point::new(right - r[2].0, bottom),
        )
        .line_to(x + r[3].0, bottom)
        .cubic_to(
            Point::new(x + r[3].0 * (1. - k), bottom),
            Point::new(x, bottom - r[3].1 * (1. - k)),
            Point::new(x, bottom - r[3].1),
        )
        .line_to(x, y + r[0].1)
        .cubic_to(
            Point::new(x, y + r[0].1 * (1. - k)),
            Point::new(x + r[0].0 * (1. - k), y),
            Point::new(x + r[0].0, y),
        )
        .close();
    p.build().expect("finite normalized corners")
}
/// A box's detailed decoration (`style.decoration`) as canvas commands, at
/// `width` by `height`: what rasterizes when it can't draw analytically.
pub fn canvas(style: &QuadStyle, width: f32, height: f32) -> Result<Canvas, GpuError> {
    canvas_on(style, CornerCurve::Circular, width, height)
}
/// `canvas`, its corners on `curve`.
pub(crate) fn canvas_on(
    style: &QuadStyle,
    curve: CornerCurve,
    width: f32,
    height: f32,
) -> Result<Canvas, GpuError> {
    let Some(detail) = &style.decoration else {
        return Err(GpuError("missing detailed decoration".into()));
    };
    let corners = detail.corners.unwrap_or(Corners::all(style.radius));
    if ![
        width,
        height,
        corners.top_left,
        corners.top_right,
        corners.bottom_right,
        corners.bottom_left,
    ]
    .iter()
    .all(|v| v.is_finite())
    {
        return Err(GpuError("nonfinite decoration dimensions".into()));
    }
    let radius = radii(corners, width, height);
    let shape = match curve {
        CornerCurve::Continuous => rounded_continuous,
        CornerCurve::Circular => rounded,
    };
    let outer = shape(Rect::new(0., 0., width, height), radius);
    let mut canvas = Canvas::new();
    let background = match &detail.background {
        None => Brush::Solid(style.fill),
        Some(Background::Brush(brush)) => brush.clone(),
        Some(Background::Linear { angle, stops }) => {
            if !angle.is_finite() {
                return Err(GpuError("nonfinite gradient angle".into()));
            }
            let (sin, cos) = angle.sin_cos();
            let half = (width * cos.abs() + height * sin.abs()) * 0.5;
            Brush::linear(
                Point::new(width * 0.5 - cos * half, height * 0.5 - sin * half),
                Point::new(width * 0.5 + cos * half, height * 0.5 + sin * half),
                stops.clone(),
            )
            .map_err(|e| GpuError(e.into()))?
        }
        // Drawn over the fill by the renderer, not rasterized.
        Some(Background::Image { .. } | Background::Shader(_)) => Brush::Solid(style.fill),
    };
    canvas.fill(outer.clone(), background);
    let borders = detail
        .border_widths
        .unwrap_or(Insets::all(style.border_width));
    if ![borders.left, borders.top, borders.right, borders.bottom]
        .iter()
        .all(|v| v.is_finite())
    {
        return Err(GpuError("nonfinite border width".into()));
    }
    let left = borders.left.clamp(0., width);
    let right = borders.right.clamp(0., width - left);
    let top = borders.top.clamp(0., height);
    let bottom = borders.bottom.clamp(0., height - top);
    let maximum = left.max(right).max(top).max(bottom);
    if maximum > 0. && style.border_color.3 > 0 {
        let mut ring = Path::builder();
        ring.append(&outer);
        let inner = Rect::new(
            left,
            top,
            (width - left - right).max(0.),
            (height - top - bottom).max(0.),
        );
        if inner.width > 0. && inner.height > 0. {
            ring.append(&shape(
                inner,
                [
                    ((radius[0].0 - left).max(0.), (radius[0].1 - top).max(0.)),
                    ((radius[1].0 - right).max(0.), (radius[1].1 - top).max(0.)),
                    (
                        (radius[2].0 - right).max(0.),
                        (radius[2].1 - bottom).max(0.),
                    ),
                    ((radius[3].0 - left).max(0.), (radius[3].1 - bottom).max(0.)),
                ],
            ));
        }
        let ring = ring.build().unwrap();
        let frame = (Rect::new(0., 0., width, height), radius);
        styled_ring(
            &mut canvas,
            ring,
            frame,
            curve,
            maximum,
            detail.border_style,
            style.border_color,
        )?;
    }
    Ok(canvas)
}
/// A ring inside `outer` (rounded by its radii, on `curve`), `width` wide at most, drawn
/// solid, dashed (its ring stroked along `outer`, cut to the ring) or dotted
/// (`BorderStyle::DOTTED`: round dots `width` across along its middle,
/// spaced evenly all round), in `color`. `ring` is its area.
fn styled_ring(
    canvas: &mut Canvas,
    ring: Path,
    (outer, radius): (Rect, [(f32, f32); 4]),
    curve: CornerCurve,
    width: f32,
    style: BorderStyle,
    color: zgx::scene::Color,
) -> Result<(), GpuError> {
    let BorderStyle::Dashed { length, gap } = style else {
        canvas.fill_rule(ring, color, FillRule::EvenOdd);
        return Ok(());
    };
    if !length.is_finite()
        || !gap.is_finite()
        || length < 0.
        || gap < 0.
        || length > 0. && gap <= 0.
    {
        return Err(GpuError("invalid dashed border".into()));
    }
    let shape = match curve {
        CornerCurve::Continuous => rounded_continuous,
        CornerCurve::Circular => rounded,
    };
    if length > 0. {
        canvas
            .clip(ring, FillRule::EvenOdd)
            .stroke(
                shape(outer, radius),
                color,
                Stroke {
                    width: width * 2.,
                    dash: vec![length, gap],
                    ..Default::default()
                },
            )
            .restore();
        return Ok(());
    }
    // Dots on its middle line: the box inset by half the width, its corners
    // as much less round. As many as fit at their pitch, then spread evenly.
    let half = width / 2.;
    let middle = Rect::new(
        outer.x + half,
        outer.y + half,
        (outer.width - width).max(0.),
        (outer.height - width).max(0.),
    );
    let corners = radius.map(|(x, y)| ((x - half).max(0.), (y - half).max(0.)));
    let around = match curve {
        CornerCurve::Circular => perimeter(middle, corners),
        CornerCurve::Continuous => {
            let points = continuous_points(middle, corners);
            let next = points.iter().cycle().skip(1);
            let lines = points.iter().zip(next);
            lines.map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1)).sum()
        }
    };
    let pitch = width + if gap > 0. { gap } else { width };
    if around <= 0. || pitch <= 0. {
        return Ok(());
    }
    let dots = (around / pitch).round().max(1.);
    canvas.stroke(
        shape(middle, corners),
        color,
        Stroke {
            width,
            cap: LineCap::Round,
            dash: vec![0., around / dots],
            ..Default::default()
        },
    );
    Ok(())
}
/// How far round `rect` rounded by `radius` it is: its sides less the
/// corners, and each corner a quarter of an ellipse (Ramanujan's).
fn perimeter(rect: Rect, radius: [(f32, f32); 4]) -> f32 {
    let sides = 2. * (rect.width + rect.height) - radius.iter().map(|(x, y)| x + y).sum::<f32>();
    let quarter = |(a, b): (f32, f32)| {
        std::f32::consts::FRAC_PI_4 * (3. * (a + b) - ((3. * a + b) * (a + 3. * b)).sqrt())
    };
    sides + radius.into_iter().map(quarter).sum::<f32>()
}
/// A dashed or dotted outline (`Scene::outline_style`) of a box of `style`
/// `width` by `height`, on a canvas the size of the outline's outer box
/// (`Outline::outer`), at its origin: a ring of the outline's width, its
/// corners the box's radii grown by its offset and width (square ones stay
/// square), as `outline_quad` draws a solid one.
pub fn outline_canvas(
    style: &QuadStyle,
    outline: &zgx::scene::Outline,
    outline_style: BorderStyle,
    width: f32,
    height: f32,
) -> Result<Canvas, GpuError> {
    let grown = outline.offset + outline.width;
    let outer = Rect::new(0., 0., width + 2. * grown, height + 2. * grown);
    if !(outer.width.is_finite() && outer.height.is_finite())
        || outer.width <= 0.
        || outer.height <= 0.
    {
        return Err(GpuError("invalid outline".into()));
    }
    let corners = shadow_corners(style, width, height, 0.).map(|radius| {
        let radius = if radius > 0. {
            (radius + grown).max(0.)
        } else {
            0.
        };
        (radius, radius)
    });
    let w = outline.width.min(outer.width / 2.).min(outer.height / 2.);
    let inner = Rect::new(w, w, outer.width - 2. * w, outer.height - 2. * w);
    let mut ring = Path::builder();
    ring.append(&rounded(outer, corners));
    if inner.width > 0. && inner.height > 0. {
        ring.append(&rounded(
            inner,
            corners.map(|(x, y)| ((x - w).max(0.), (y - w).max(0.))),
        ));
    }
    let mut canvas = Canvas::new();
    styled_ring(
        &mut canvas,
        ring.build().unwrap(),
        (outer, corners),
        // (A dashed or dotted outline keeps to the circular corner.)
        CornerCurve::Circular,
        w,
        outline_style,
        outline.color,
    )?;
    Ok(canvas)
}
/// The texels each way of a shadow's corner tile (`shadow_tile`), per
/// corner: enough that they lie a sixth of a sigma apart or closer across
/// its corners' reach (bilinear between them within a third of a level
/// each way), or none for a corner too round for its blur, drawn by its
/// distance's blur (`shadow_coverage`) instead.
#[doc(hidden)]
pub fn shadow_tile_side(corners: [f32; 4], sigma: f32) -> Option<u32> {
    let radius = corners.into_iter().fold(0., f32::max);
    if sigma.is_nan() || sigma <= 0. || !radius.is_finite() {
        return None;
    }
    let spacings = 6. * (radius + 6. * sigma) / sigma;
    [32, 64, 96, 128]
        .into_iter()
        .find(|&side| (side - 1) as f32 >= spacings)
}

/// A shadow's corner tile: for each corner (top left, top right, bottom
/// right, bottom left; at 0 0, `side` 0, `side` `side` and 0 `side`), the
/// square its curve cuts from the box blurred (`notch`), `side` by `side`,
/// from three sigmas outside its two sides to its radius and three sigmas
/// in (texel centres at both ends), in 65,535ths; one for all four where
/// their radii are one (`side` square). It depends on the corner and the
/// blur alone, not the box: computed once (erf to 1.5e-7), read for every
/// pixel of every box with those corners. Symmetric, so half of each is
/// worked out, and a corner like one before it copies it.
#[doc(hidden)]
pub fn shadow_tile(corners: [f32; 4], sigma: f32, side: u32) -> Vec<u16> {
    let n = side as usize;
    let shared = corners.iter().all(|&r| r == corners[0]);
    let corners = if shared { &corners[..1] } else { &corners[..] };
    let mut tile = vec![0u16; corners.len() * n * n];
    let wide = if shared { n } else { 2 * n };
    let across = std::f32::consts::FRAC_1_SQRT_2 / sigma;
    let mut done: Vec<(f32, usize)> = Vec::new();
    for (k, &radius) in corners.iter().enumerate() {
        let origin = [(0, 0), (n, 0), (n, n), (0, n)][k];
        let at = |i: usize, j: usize| (origin.1 + j) * wide + origin.0 + i;
        if let Some(&(_, from)) = done.iter().find(|(r, _)| *r == radius) {
            let source = [(0, 0), (n, 0), (n, n), (0, n)][from];
            for j in 0..n {
                let row = (source.1 + j) * wide + source.0;
                tile.copy_within(row..row + n, at(0, j));
            }
            continue;
        }
        let step = (radius + 6. * sigma) / (n - 1) as f32;
        for j in 0..n {
            let dy = j as f32 * step - 3. * sigma;
            for i in 0..=j {
                let dx = i as f32 * step - 3. * sigma;
                let blurred = notch(dx, dy, radius, fine_erf(dx * across), sigma);
                let value = (blurred.clamp(0., 1.) * 65535.).round() as u16;
                tile[at(i, j)] = value;
                tile[at(j, i)] = value;
            }
        }
        done.push((radius, k));
    }
    tile
}

/// A box shadow's cover at `at`: its box `core` blurred by a Gaussian of
/// `sigma`, as Chrome's is. Blurring is linear, so it is the box's
/// rectangle blurred, ½(erf − erf) across times down exactly, less each
/// corner's notch blurred, read (bilinear) from its tile (`shadow_tile`,
/// `side` its corners' side) where the point lies within its reach.
/// `corners` as the tile was made for: each at most half the box's
/// narrower side. Along a side, past the corners and the other sides'
/// reach, one erf. `draw.wgsl`'s `shadow_tiled` reads the same.
#[doc(hidden)]
pub fn shadow_tiled(
    tile: &[u16],
    side: u32,
    at: (f32, f32),
    core: Rect,
    corners: [f32; 4],
    sigma: f32,
) -> f32 {
    let half = (core.width * 0.5, core.height * 0.5);
    let p = (at.0 - (core.x + half.0), at.1 - (core.y + half.1));
    // Into the box from its left, right, top and bottom sides; each axis's
    // nearer and farther.
    let into = [p.0 + half.0, half.0 - p.0, p.1 + half.1, half.1 - p.1];
    let (near, far) = (
        (into[0].min(into[1]), into[2].min(into[3])),
        (into[0].max(into[1]), into[2].max(into[3])),
    );
    let a = std::f32::consts::FRAC_1_SQRT_2 / sigma;
    let reach = corners.into_iter().fold(0., f32::max) + 3. * sigma;
    // Along a side, past every corner's reach and the other sides' blur:
    // that side's blurred edge alone (the rest cover wholly, within 4e-5).
    if far.0.min(far.1).min(near.0.max(near.1)) >= reach.max(4.1 * sigma) {
        return 0.5 + 0.5 * shadow_erf(near.0.min(near.1) * a);
    }
    let (ex, ey) = (shadow_erf(near.0 * a), shadow_erf(near.1 * a));
    let (fx, fy) = match far.0.min(far.1) * a < 2.9 {
        true => (shadow_erf(far.0 * a), shadow_erf(far.1 * a)),
        false => (1., 1.),
    };
    let mut cover = 0.25 * (ex + fx) * (ey + fy);
    let n = side as usize;
    let shared = tile.len() == n * n;
    let wide = if shared { n } else { 2 * n };
    let last = (n - 1) as f32;
    let corner_at = [
        (into[0], into[2]),
        (into[1], into[2]),
        (into[1], into[3]),
        (into[0], into[3]),
    ];
    // Past every corner's reach from the farther sides, only the point's
    // own corner's notch reaches it.
    let own = match (p.0 > 0., p.1 > 0.) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    };
    let reaching = match far.0 >= reach && far.1 >= reach {
        true => own..own + 1,
        false => 0..4,
    };
    for k in reaching {
        let (dx, dy) = corner_at[k];
        let radius = corners[k];
        if radius <= 0. || dx.max(dy) >= radius + 3. * sigma {
            continue;
        }
        let span = radius + 6. * sigma;
        let u = ((dx + 3. * sigma) / span).clamp(0., 1.) * last;
        let v = ((dy + 3. * sigma) / span).clamp(0., 1.) * last;
        let (i, j) = ((u as usize).min(n - 2), (v as usize).min(n - 2));
        let (fu, fv) = (u - i as f32, v - j as f32);
        let origin = if shared {
            (0, 0)
        } else {
            [(0, 0), (n, 0), (n, n), (0, n)][k]
        };
        let texel = |i: usize, j: usize| f32::from(tile[(origin.1 + j) * wide + origin.0 + i]);
        let top = texel(i, j) + (texel(i + 1, j) - texel(i, j)) * fu;
        let under = texel(i, j + 1) + (texel(i + 1, j + 1) - texel(i, j + 1)) * fu;
        cover -= (top + (under - top) * fv) / 65535.;
    }
    cover.max(0.)
}

/// A shadow's corners as its tile takes them (`shadow_tile`): each at most
/// half its box's narrower side, as a rounded box's are drawn.
#[doc(hidden)]
pub fn shadow_tile_corners(corners: [f32; 4], width: f32, height: f32) -> [f32; 4] {
    corners.map(|r| r.clamp(0., (width.min(height) * 0.5).max(0.)))
}

/// erf to 1.5e-7: Abramowitz and Stegun's 7.1.26.
fn fine_erf(x: f32) -> f32 {
    let z = x.abs();
    let t = 1. / (1. + 0.327_591_1 * z);
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    (1. - poly * (-z * z).exp()).copysign(x)
}

/// How much of a box shadow covers a point at signed `distance` from its
/// box (negative inside): the box blurred by a Gaussian of `sigma`
/// (`BoxShadow::blur_radius`, half the CSS blur), 0.5·erfc(d / (sigma·√2)),
/// so half at the edge. `draw.wgsl` computes the same.
pub fn shadow_coverage(distance: f32, sigma: f32) -> f32 {
    if sigma <= 0.001 {
        return if distance <= 0. { 1. } else { 0. };
    }
    let x = distance / (sigma * std::f32::consts::SQRT_2);
    let x2 = x * x;
    // Winitzki's erf, within about 1e-4.
    let erf =
        x.signum() * (1. - (-x2 * (1.273_239_5 + 0.147 * x2) / (1. + 0.147 * x2)).exp()).sqrt();
    0.5 - 0.5 * erf
}

/// A corner's notch blurred, at `dx`, `dy` into the box from the corner's
/// sides (`side` the erf of its vertical side): the notch's rows, each
/// blurred across exactly by erf at its two ends, weighted by the Gaussian
/// down. Rows are taken at even steps of u = √y (y down the notch), where
/// the notch's width r − u·√(2r − u²) is smooth (it rises steeply in y at
/// its top); three to each sigma of u·√(2r) (at most 24) keep well within
/// a level of the whole integral.
fn notch(dx: f32, dy: f32, radius: f32, side: f32, sigma: f32) -> f32 {
    let (low, high) = ((dy - 3. * sigma).max(0.), (dy + 3. * sigma).min(radius));
    if radius <= 0. || high <= low || dx > radius + 3. * sigma || dx < -3. * sigma {
        return 0.;
    }
    let (first, last) = (low.sqrt(), high.sqrt());
    let rows = (3. * (last - first) * (2. * radius).sqrt() / sigma)
        .ceil()
        .clamp(1., 24.);
    let step = (last - first) / rows;
    let across = std::f32::consts::FRAC_1_SQRT_2 / sigma;
    let mut total = 0.;
    for i in 0..rows as u32 {
        let u = first + step * (i as f32 + 0.5);
        let y = u * u;
        let w = radius - u * (2. * radius - y).max(0.).sqrt();
        let t = (dy - y) / sigma;
        total += (side - fine_erf((dx - w) * across)) * (-0.5 * t * t).exp() * 2. * u;
    }
    // ½(erf − erf), over σ√(2π) for the Gaussian.
    total * 0.5 * step / (sigma * 2.506_628_3)
}

/// erf for shadows: Abramowitz and Stegun's 7.1.28, within 3e-7, without
/// an exp or a square root (draw.wgsl's `shadow_erf`).
fn shadow_erf(x: f32) -> f32 {
    let z = x.abs();
    let d = 1.
        + z * (0.070_523_08
            + z * (0.042_282_01
                + z * (0.009_270_527
                    + z * (0.000_152_014_3 + z * (0.000_276_567_2 + z * 0.000_043_063_8)))));
    let d2 = d * d;
    let d4 = d2 * d2;
    let d8 = d4 * d4;
    (1. - 1. / (d8 * d8)).copysign(x)
}

/// Corner radius used by analytic outer shadows, with the same per-corner policy.
pub fn shadow_corners(style: &QuadStyle, width: f32, height: f32, spread: f32) -> [f32; 4] {
    let c = style
        .decoration
        .as_ref()
        .and_then(|d| d.corners)
        .unwrap_or(Corners::all(style.radius));
    radii(
        Corners {
            top_left: (c.top_left + spread).max(0.),
            top_right: (c.top_right + spread).max(0.),
            bottom_right: (c.bottom_right + spread).max(0.),
            bottom_left: (c.bottom_left + spread).max(0.),
        },
        width,
        height,
    )
    .map(|r| r.0)
}

#[cfg(test)]
mod shadow_tests {
    use super::shadow_coverage;
    use zgx::scene::Rect;
    #[test]
    fn shadow_coverage_is_a_blurred_edge() {
        // Half at the box's edge, as a blurred box is (not fully opaque up
        // to it, which drew a hard, dark band).
        assert!((shadow_coverage(0., 12.) - 0.5).abs() < 1e-3);
        // One sigma out and in: erfc(1/√2)/2 ≈ 0.159.
        assert!((shadow_coverage(12., 12.) - 0.1587).abs() < 2e-3);
        assert!((shadow_coverage(-12., 12.) - 0.8413).abs() < 2e-3);
        // Gone by three sigmas, falling all the way.
        assert!(shadow_coverage(36., 12.) < 0.002);
        let mut last = 1.;
        for d in -40..40 {
            let c = shadow_coverage(d as f32, 12.);
            assert!(c <= last + 1e-6);
            last = c;
        }
        // No blur: a hard edge.
        assert_eq!(shadow_coverage(0.5, 0.), 0.);
        assert_eq!(shadow_coverage(-0.5, 0.), 1.);
    }

    /// A rounded box blurred, the long way and exactly: across each of
    /// 4,000 rows down the box, between its corners' curves, by erf.
    fn exact(at: (f32, f32), core: Rect, corners: [f32; 4], sigma: f32) -> f32 {
        let erf = |x: f64| {
            let z = x.abs();
            let t = 1. / (1. + 0.327_591_1 * z);
            let poly = t
                * (0.254_829_592
                    + t * (-0.284_496_736
                        + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
            (1. - poly * (-z * z).exp()).copysign(x)
        };
        let (w, h, s) = (core.width as f64, core.height as f64, sigma as f64);
        let (px, py) = (at.0 as f64 - core.x as f64, at.1 as f64 - core.y as f64);
        let r = corners.map(|r| r as f64);
        // How far a corner of radius `r` takes a row `y` down from its side.
        let cut = |r: f64, y: f64| match y >= r {
            true => 0.,
            false => r - (r * r - (r - y) * (r - y)).max(0.).sqrt(),
        };
        let rows = 4000;
        let step = h / rows as f64;
        let mut total = 0.;
        for row in 0..rows {
            let y = (row as f64 + 0.5) * step;
            let (left, right) = match y < h / 2. {
                true => (cut(r[0], y), w - cut(r[1], y)),
                false => (cut(r[3], h - y), w - cut(r[2], h - y)),
            };
            let a = std::f64::consts::FRAC_1_SQRT_2 / s;
            let across = 0.5 * (erf((right - px) * a) - erf((left - px) * a));
            let t = (y - py) / s;
            total += across * (-0.5 * t * t).exp() / (s * 2.506_628_274_631) * step;
        }
        total as f32
    }

    /// A box's shadow, its rectangle blurred less its corners' notches read
    /// from their tile, is its rounded box blurred, within half a level:
    /// around each corner (rounded, square and each its own), along its
    /// sides, and in boxes smaller than their blur, where every side and
    /// corner reaches every point.
    #[test]
    fn a_shadow_read_from_its_corner_tile_is_its_box_blurred() {
        use super::{shadow_tile, shadow_tile_corners, shadow_tile_side, shadow_tiled};
        for (corners, sigma, size) in [
            ([12.; 4], 8., None),
            ([0.; 4], 6., None),
            ([4., 30., 12., 20.], 10., None),
            ([8.; 4], 2., None),
            ([16., 0., 16., 0.], 3., None),
            ([12.; 4], 15., Some((80., 90.))),
            ([35.; 4], 20., Some((70., 70.))),
            ([40.; 4], 6., Some((50., 120.))),
            ([6., 0., 10., 2.], 9., Some((24., 18.))),
        ] {
            let reach = corners.into_iter().fold(0., f32::max) + 6. * sigma;
            let (w, h) = size.unwrap_or((2. * reach + 40., 2. * reach + 10.));
            let core = Rect::new(0., 0., w, h);
            let corners = shadow_tile_corners(corners, w, h);
            let side = shadow_tile_side(corners, sigma).expect("a tile");
            let tile = shadow_tile(corners, sigma, side);
            for step in 0..=24 {
                let t = step as f32 / 24. * reach - 3. * sigma;
                for at in [
                    (t, -2.),
                    (-2., t),
                    (t, t * 0.6),
                    (w - t, -1.),
                    (w + 1., h - t),
                    (w - t * 0.7, h - t),
                    (t * 0.4, h - t),
                    (w * 0.5, t - reach),
                    (w * 0.5, h * 0.5),
                ] {
                    let got = shadow_tiled(&tile, side, at, core, corners, sigma);
                    let want = exact(at, core, corners, sigma);
                    assert!(
                        (got - want).abs() < 0.4 / 255.,
                        "{corners:?} sigma {sigma} {w}x{h} at {at:?}: {got} for {want}"
                    );
                }
            }
        }
        // Too round for its blur: no tile.
        assert_eq!(shadow_tile_side([40.; 4], 1.), None);
    }
}
