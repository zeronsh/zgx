//! Detailed panel paint lowered into retained vector content.
use crate::GpuError;
use std::sync::Arc;
use zgx::{
    canvas::*,
    decoration::{
        Background, BackgroundAttachment, BackgroundBox, BackgroundLayer, BackgroundLayers,
        BackgroundSize, BorderImage, BorderStyle, CornerCurve, Corners, EdgeRepeat, ImageWidth,
        LayerLength, LayerOffset, LayerPaint, Repeat, SliceLength,
    },
    scene::{Color, Insets, QuadStyle, Rect},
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
/// `rect` less `by` on each side, kept from turning inside out.
fn inset(rect: Rect, by: Insets) -> Rect {
    let side = |v: f32| if v.is_finite() { v.max(0.) } else { 0. };
    let (left, top) = (side(by.left).min(rect.width), side(by.top).min(rect.height));
    Rect::new(
        rect.x + left,
        rect.y + top,
        (rect.width - left - side(by.right)).max(0.),
        (rect.height - top - side(by.bottom)).max(0.),
    )
}
/// The most tiles a background layer draws; past them, one stretched over
/// its clip.
const MOST_TILES: usize = 4096;
/// A background layer's tile size over `area` (CSS's `background-size`, then
/// `round` repeats stretched to a whole number), its paint `own` size if it
/// has one (an image's); `None` if it shows nothing.
fn tile_size(layer: &BackgroundLayer, own: Option<(f32, f32)>, area: Rect) -> Option<(f32, f32)> {
    let (room_x, room_y) = (area.width, area.height);
    let (mut width, mut height) = match layer.size {
        BackgroundSize::Cover | BackgroundSize::Contain => match own {
            Some((w, h)) => {
                let (x, y) = (room_x / w, room_y / h);
                let scale = match layer.size {
                    BackgroundSize::Cover => x.max(y),
                    _ => x.min(y),
                };
                (w * scale, h * scale)
            }
            None => (room_x, room_y),
        },
        BackgroundSize::Sized(x, y) => {
            let side = |length: LayerLength, room: f32| match length {
                LayerLength::Auto => None,
                LayerLength::Points(v) => Some(v),
                LayerLength::Fraction(v) => Some(v * room),
            };
            match (side(x, room_x), side(y, room_y), own) {
                (Some(w), Some(h), _) => (w, h),
                (Some(w), None, Some((ow, oh))) => (w, w * oh / ow),
                (None, Some(h), Some((ow, oh))) => (h * ow / oh, h),
                (None, None, Some(own)) => own,
                (w, h, None) => (w.unwrap_or(room_x), h.unwrap_or(room_y)),
            }
        }
    };
    let round = |side: f32, room: f32| match room > 0. {
        true => room / (room / side).round().max(1.),
        false => side,
    };
    let (across, down) = (
        layer.repeat.x == Repeat::Round,
        layer.repeat.y == Repeat::Round,
    );
    let (was_width, was_height) = (width, height);
    if across {
        width = round(width, room_x);
    }
    if down {
        height = round(height, room_y);
    }
    // Rounded one way, its side the other way kept in proportion if auto.
    let auto = |pick: fn(LayerLength, LayerLength) -> LayerLength| match layer.size {
        BackgroundSize::Sized(x, y) => pick(x, y) == LayerLength::Auto,
        _ => false,
    };
    if across && !down && auto(|_, y| y) {
        height = was_height * width / was_width;
    } else if down && !across && auto(|x, _| x) {
        width = was_width * height / was_height;
    }
    (width.is_finite() && height.is_finite() && width > 0. && height > 0.)
        .then_some((width, height))
}
/// Where a background layer's tile `size` long lies along one side of the
/// origin box `(start, room)`, at `offset` (CSS's `background-position`).
fn tile_placed(size: f32, (start, room): (f32, f32), offset: LayerOffset) -> f32 {
    start + offset.fraction * (room - size) + offset.points
}
/// `rect`'s edges each on the nearest whole device pixel at `scale`, if
/// known: a background's box, as Blink snaps it.
fn on_pixels(rect: Rect, scale: Option<f32>) -> Rect {
    let (x, y) = (on_pixel(rect.x, scale), on_pixel(rect.y, scale));
    let right = on_pixel(rect.x + rect.width, scale);
    let bottom = on_pixel(rect.y + rect.height, scale);
    Rect::new(x, y, (right - x).max(0.), (bottom - y).max(0.))
}
/// `at` on a whole device pixel at `scale`, if known: where a tile laid once
/// lies, as Chrome snaps it.
fn on_pixel(at: f32, scale: Option<f32>) -> f32 {
    match scale {
        Some(scale) if scale > 0. => (at * scale).round() / scale,
        _ => at,
    }
}
/// Where a background layer's tiles `size` long start along one side, over
/// the origin box's side `(start, room)`, its first at `offset` (CSS's
/// `background-position`), repeated as `repeat` says: those reaching into
/// `from..to`, one laid once on a whole pixel at `scale`. `None` if there are
/// more than `MOST_TILES`.
fn tile_starts(
    repeat: Repeat,
    size: f32,
    (start, room): (f32, f32),
    offset: LayerOffset,
    (from, to): (f32, f32),
    scale: Option<f32>,
) -> Option<Vec<f32>> {
    let placed = tile_placed(size, (start, room), offset);
    let (first, step) = match repeat {
        Repeat::NoRepeat => return Some(vec![on_pixel(placed, scale)]),
        Repeat::Repeat | Repeat::Round => (placed, size),
        Repeat::Space => {
            let fit = (room / size).floor();
            if fit < 2. {
                return Some(vec![on_pixel(placed, scale)]);
            }
            (start, size + (room - fit * size) / (fit - 1.))
        }
    };
    // The first whose end passes `from`, to the last starting before `to`.
    let low = ((from - first - size) / step).floor() + 1.;
    let high = ((to - first) / step).ceil();
    if !(low.is_finite() && high.is_finite()) || high - low > MOST_TILES as f32 {
        return None;
    }
    Some(
        (low as i64..high as i64)
            .map(|k| first + k as f32 * step)
            .collect(),
    )
}
/// The tile of an image laid out with `space` (its `columns` and `rows`
/// starts, each `size` points, at `scale` device pixels a point), as Skia's
/// picture shader draws it (`SkPictureShader`): the image and its gap drawn
/// into a bitmap of whole device pixels, `ceil(period × scale)`, its image
/// stretched with it, the bitmap then repeated over the period and sampled
/// linearly. So each tile's edges spread over two pixels where the period
/// isn't whole, as Chrome's do. The bitmap, its period and which axes
/// repeat; None where it would be too large or no scale is known (each
/// tile drawn alone).
type SpacedTile = (zgx::image::ImageData, (f32, f32), (bool, bool));
fn spaced_tile(
    image: &Arc<zgx::image::ImageData>,
    (columns, rows): (&[f32], &[f32]),
    (width, height): (f32, f32),
    scale: Option<f32>,
) -> Option<SpacedTile> {
    let scale = scale?;
    let period = |starts: &[f32], size: f32| match starts {
        [a, b, ..] => (b - a, true),
        _ => (size, false),
    };
    let ((across, repeat_x), (down, repeat_y)) = (period(columns, width), period(rows, height));
    let (w, h) = ((across * scale).ceil(), (down * scale).ceil());
    // NaN fails each test too.
    let fits = w >= 1. && h >= 1. && w * h <= 4096. * 4096.;
    if !fits || scale <= 0. {
        return None;
    }
    let mut tile = Canvas::new();
    tile.image(
        image.clone(),
        Rect::new(0., 0., width * w / across, height * h / down),
        zgx::style::ObjectFit::Fill,
        0.,
        1.,
    );
    let bitmap = crate::canvas::rasterize(&tile, w, h, 1.).ok()?;
    Some((bitmap, (across, down), (repeat_x, repeat_y)))
}
/// A linear gradient along `angle`, its ends spanning `tile`.
fn spanning(tile: Rect, angle: f32, stops: &Arc<[GradientStop]>) -> Result<Brush, GpuError> {
    let (sin, cos) = angle.sin_cos();
    let (w, h) = (tile.width, tile.height);
    let half = (w * cos.abs() + h * sin.abs()) * 0.5;
    let (cx, cy) = (tile.x + w * 0.5, tile.y + h * 0.5);
    Brush::linear(
        Point::new(cx - cos * half, cy - sin * half),
        Point::new(cx + cos * half, cy + sin * half),
        stops.clone(),
    )
    .map_err(|e| GpuError(e.into()))
}
/// The most pixels a gradient border image is drawn in before it is cut.
const BORDER_IMAGE_PIXELS: f32 = 16_777_216.;
/// `image`'s pixels from (`x`, `y`), `width` by `height`, as an image of
/// their own (premultiplied if it is); `None` if empty.
fn cropped(
    image: &zgx::image::ImageData,
    (x, y, width, height): (u32, u32, u32, u32),
) -> Option<Arc<zgx::image::ImageData>> {
    let (iw, ih) = (image.width(), image.height());
    if width == 0 || height == 0 || x + width > iw || y + height > ih {
        return None;
    }
    let pixels = image.pixels();
    if pixels.len() != iw as usize * ih as usize * 4 {
        return None;
    }
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    for row in y..y + height {
        let start = (row as usize * iw as usize + x as usize) * 4;
        out.extend_from_slice(&pixels[start..start + width as usize * 4]);
    }
    let made = match image.is_premultiplied() {
        true => zgx::image::ImageData::new_premultiplied(width, height, out),
        false => zgx::image::ImageData::new(width, height, out),
    };
    made.ok().map(Arc::new)
}
/// `piece` drawn `width` by `height` points at `scale`, its size rounded to
/// whole device pixels: one tile of a border image's edge. `None` if too
/// large.
fn resampled(
    piece: &Arc<zgx::image::ImageData>,
    (width, height): (f32, f32),
    scale: f32,
) -> Result<Option<Arc<zgx::image::ImageData>>, GpuError> {
    let (w, h) = (
        (width * scale).round().max(1.),
        (height * scale).round().max(1.),
    );
    let pixels = w * h;
    if !pixels.is_finite() || pixels > BORDER_IMAGE_PIXELS || !scale.is_finite() || scale <= 0. {
        return Ok(None);
    }
    // A hair under, so the raster is `w` by `h` pixels, not one more.
    let (width, height) = (w / scale * (1. - 1e-6), h / scale * (1. - 1e-6));
    let mut drawn = Canvas::new();
    let whole = Rect::new(0., 0., width, height);
    drawn.image(piece.clone(), whole, zgx::style::ObjectFit::Fill, 0., 1.);
    let raster = crate::canvas::rasterize(&drawn, width, height, scale)?;
    Ok(Some(Arc::new(raster)))
}
/// `piece` drawn `width` by `height` points at the top left of a tile
/// `period` (its copy and the space after it) at `scale`: the tile on whole
/// device pixels, the piece stretched with it, as Skia rasterizes the tile of
/// Chrome's spaced pattern (a picture shader's) before repeating it. `None`
/// if too large.
fn spaced(
    piece: &Arc<zgx::image::ImageData>,
    (width, height): (f32, f32),
    period: (f32, f32),
    scale: f32,
) -> Result<Option<Arc<zgx::image::ImageData>>, GpuError> {
    let whole = |side: f32| (side * scale - 1e-3).ceil().max(1.);
    let pixels = (whole(period.0), whole(period.1));
    if !scale.is_finite()
        || scale <= 0.
        || !(pixels.0 * pixels.1).is_finite()
        || pixels.0 * pixels.1 > BORDER_IMAGE_PIXELS
        || !(width > 0. && height > 0.)
    {
        return Ok(None);
    }
    // How far the whole pixels stretch the tile, and the piece with it.
    let (kx, ky) = (pixels.0 / (period.0 * scale), pixels.1 / (period.1 * scale));
    let (w, h) = (pixels.0 / scale, pixels.1 / scale);
    let mut drawn = Canvas::new();
    let copy = Rect::new(0., 0., width * kx, height * ky);
    drawn.image(piece.clone(), copy, zgx::style::ObjectFit::Fill, 0., 1.);
    let raster = crate::canvas::rasterize(&drawn, w, h, scale)?;
    Ok(Some(Arc::new(raster)))
}
/// Where tiles `size` long lie along `(start, room)` as `repeat` fills it,
/// and their length: one stretched over it, tiles out from one in its
/// middle, a whole number stretched to fit, or as many as fit whole with
/// the room left spread around them (none if none fits). `None` past
/// `MOST_TILES`.
fn edge_tiles(repeat: EdgeRepeat, size: f32, (start, room): (f32, f32)) -> Option<(Vec<f32>, f32)> {
    if room <= 0. || !(size > 0. && size.is_finite()) {
        return Some((vec![], size));
    }
    let (first, size, count) = match repeat {
        EdgeRepeat::Stretch => return Some((vec![start], room)),
        EdgeRepeat::Round => {
            let count = (room / size).round().max(1.);
            (start, room / count, count)
        }
        EdgeRepeat::Repeat => {
            // Out both ways from the middle one.
            let middle = start + (room - size) / 2.;
            let before = ((middle - start) / size).ceil();
            let count = before + ((start + room - middle) / size).ceil();
            (middle - before * size, size, count)
        }
        EdgeRepeat::Space => {
            let count = (room / size).floor();
            let gap = (room - count * size) / (count + 1.);
            if count > MOST_TILES as f32 {
                return None;
            }
            let at = (0..count as usize).map(|k| start + gap + k as f32 * (size + gap));
            return Some((at.collect(), size));
        }
    };
    if count > MOST_TILES as f32 {
        return None;
    }
    Some((
        (0..count as usize)
            .map(|k| first + k as f32 * size)
            .collect(),
        size,
    ))
}
/// `image` drawn as CSS's border image over a box `width` by `height`
/// whose border is `borders` (top, right, bottom, left) wide: cut in nine,
/// the pieces laid on a grid of `border-image-width`, its lines on whole
/// device pixels at `scale` if known.
#[cold]
#[inline(never)]
fn border_imaged(
    canvas: &mut Canvas,
    image: &BorderImage,
    borders: [f32; 4],
    (width, height): (f32, f32),
    scale: Option<f32>,
) -> Result<(), GpuError> {
    // Its pixels, and how many of them a point (a slice's number) is.
    let (source, unit) = match &image.paint {
        LayerPaint::Image(source) => (source.clone(), 1.),
        LayerPaint::Linear { angle, stops } => {
            if !angle.is_finite() {
                return Err(GpuError("nonfinite gradient angle".into()));
            }
            let mut unit = scale.unwrap_or(1.).max(f32::EPSILON);
            let pixels = width * height * unit * unit;
            if !(pixels > 0. && pixels.is_finite()) {
                return Ok(());
            }
            if pixels > BORDER_IMAGE_PIXELS {
                unit *= (BORDER_IMAGE_PIXELS / pixels).sqrt();
            }
            let mut drawn = Canvas::new();
            let whole = Rect::new(0., 0., width, height);
            drawn.fill(Path::rectangle(whole), spanning(whole, *angle, stops)?);
            // An image of its own, dithered from its top left (as Chrome
            // rasterizes it), whatever the box's raster is placed at.
            let raster = crate::canvas::placed_at((0, 0), || {
                crate::canvas::rasterize(&drawn, width, height, unit)
            })?;
            (Arc::new(raster), unit)
        }
    };
    let (iw, ih) = (source.width() as f32, source.height() as f32);
    // Its cuts, in its pixels: top, right, bottom, left.
    let sides = [ih, iw, ih, iw];
    let cut = std::array::from_fn::<f32, 4, _>(|i| {
        let length = match image.slice.sides[i] {
            SliceLength::Pixels(v) => v * unit,
            SliceLength::Fraction(v) => v * sides[i],
        };
        length.clamp(0., sides[i]).round()
    });
    // The pieces' widths in the box, shrunk together to fit it: at a known
    // scale in whole device pixels, as Chrome lays them (a length's and a
    // shrunk width's rounded down, a number of borders' or the image's own
    // to the nearest, the border's snapped down to one at least).
    let pixel = scale.filter(|s| *s > 0. && s.is_finite());
    let whole = |v: f32, round: fn(f32) -> f32| match pixel {
        Some(s) => round(v * s + 1e-3) / s,
        None => v,
    };
    let border = |v: f32| match pixel {
        Some(s) if v > 0. && v * s < 1. => 1. / s,
        _ => whole(v, f32::floor),
    };
    let room = [height, width, height, width];
    let mut widths = std::array::from_fn::<f32, 4, _>(|i| {
        let w = match image.width.sides[i] {
            ImageWidth::Border(v) => whole(v * border(borders[i]), f32::round),
            ImageWidth::Points(v) => whole(v, f32::floor),
            ImageWidth::Fraction(v) => whole(v * room[i], f32::floor),
            ImageWidth::Auto => whole(cut[i] / unit, f32::round),
        };
        if w.is_finite() { w.max(0.) } else { 0. }
    });
    let fit = |a: f32, b: f32, room: f32| match a + b > room && a + b > 0. {
        true => room / (a + b),
        false => 1.,
    };
    let shrink = fit(widths[0], widths[2], height).min(fit(widths[3], widths[1], width));
    if shrink < 1. {
        for w in &mut widths {
            *w = whole(*w * shrink, f32::floor);
        }
    }
    let snap = |at: f32| on_pixel(at, scale);
    let [top, right, bottom, left] = widths;
    let xs = [0., snap(left), snap(width - right), width];
    let ys = [0., snap(top), snap(height - bottom), height];
    let [ct, cr, cb, cl] = cut;
    let us = [0., cl, iw - cr, iw];
    let vs = [0., ct, ih - cb, ih];
    // A piece's scale along a side: the dest's over the cut's, or of the
    // other edge, or none (its points as its pixels).
    let ratio = |dest: f32, cut: f32| (cut > 0. && dest > 0.).then_some(dest / cut);
    let across = ratio(top, ct).or(ratio(bottom, cb)).unwrap_or(1. / unit);
    let down = ratio(left, cl).or(ratio(right, cr)).unwrap_or(1. / unit);
    for row in 0..3 {
        for column in 0..3 {
            if row == 1 && column == 1 && !image.slice.fill {
                continue;
            }
            let (u0, u1, v0, v1) = (us[column], us[column + 1], vs[row], vs[row + 1]);
            let dest = Rect::new(
                xs[column],
                ys[row],
                xs[column + 1] - xs[column],
                ys[row + 1] - ys[row],
            );
            if u1 <= u0 || v1 <= v0 || dest.width <= 0. || dest.height <= 0. {
                continue;
            }
            let Some(piece) = cropped(
                &source,
                (u0 as u32, v0 as u32, (u1 - u0) as u32, (v1 - v0) as u32),
            ) else {
                continue;
            };
            // Corners stretch; edges and the middle fill their sides as
            // `repeat` says, their tiles in proportion with the edges'.
            let (repeat_x, repeat_y) = (
                match column {
                    1 => image.repeat.x,
                    _ => EdgeRepeat::Stretch,
                },
                match row {
                    1 => image.repeat.y,
                    _ => EdgeRepeat::Stretch,
                },
            );
            let tile_w = match row {
                1 => across * (u1 - u0),
                _ => ratio(dest.height, v1 - v0).unwrap_or(across) * (u1 - u0),
            };
            let tile_h = match column {
                0 | 2 => ratio(dest.width, u1 - u0).unwrap_or(down) * (v1 - v0),
                _ => down * (v1 - v0),
            };
            let (Some((columns, tile_w)), Some((rows, tile_h))) = (
                edge_tiles(repeat_x, tile_w, (dest.x, dest.width)),
                edge_tiles(repeat_y, tile_h, (dest.y, dest.height)),
            ) else {
                continue;
            };
            if columns.is_empty() || rows.is_empty() {
                continue;
            }
            // Repeated or rounded, a copy is drawn at its size first and
            // that copied, as Chrome's is: copies meet edge to edge, not
            // blended into the next one's first pixels. (Spaced ones are
            // drawn with their space, below.)
            let tiled = (repeat_x != EdgeRepeat::Stretch || repeat_y != EdgeRepeat::Stretch)
                && repeat_x != EdgeRepeat::Space
                && repeat_y != EdgeRepeat::Space;
            let piece = match scale {
                Some(scale) if tiled => {
                    resampled(&piece, (tile_w, tile_h), scale)?.unwrap_or(piece)
                }
                _ => piece,
            };
            let repeats =
                |repeat: EdgeRepeat| matches!(repeat, EdgeRepeat::Repeat | EdgeRepeat::Round);
            if repeat_x != EdgeRepeat::Space && repeat_y != EdgeRepeat::Space {
                // One pattern: copies meet without a seam.
                let tile = Rect::new(columns[0], rows[0], tile_w, tile_h);
                canvas.image_pattern(
                    piece,
                    tile,
                    (repeats(repeat_x), repeats(repeat_y)),
                    dest,
                    1.,
                );
                continue;
            }
            // Spaced, a copy and the space after it are one tile, drawn on
            // whole device pixels and that copied, as Chrome's spaced
            // pattern is: its copies filtered twice, as Chrome's are.
            let period = |repeat: EdgeRepeat, at: &[f32], size: f32| match (repeat, at) {
                (EdgeRepeat::Space, [first, next, ..]) => (*first, next - first, true),
                (EdgeRepeat::Space, _) => (at[0], size, false),
                _ => (at[0], size, repeats(repeat)),
            };
            if let Some(scale) = scale {
                let (x, w, across) = period(repeat_x, &columns, tile_w);
                let (y, h, down) = period(repeat_y, &rows, tile_h);
                if let Some(tile) = spaced(&piece, (tile_w, tile_h), (w, h), scale)? {
                    let at = Rect::new(x, y, w, h);
                    canvas.image_pattern(tile, at, (across, down), dest, 1.);
                    continue;
                }
            }
            if columns.len() * rows.len() > MOST_TILES {
                continue;
            }
            canvas.clip(Path::rectangle(dest), FillRule::Winding);
            for &y in &rows {
                for &x in &columns {
                    let tile = Rect::new(x, y, tile_w, tile_h);
                    canvas.image(piece.clone(), tile, zgx::style::ObjectFit::Fill, 0., 1.);
                }
            }
            canvas.restore();
        }
    }
    Ok(())
}
/// Backgrounds as CSS lays them (`Background::Layers`) on a box `size` with
/// corners `radius`, shaped by `shape`: its `fill` colour cut to the colour's
/// box, then each layer from the last up (the first lies on top), each laid
/// over its origin box in tiles repeated out to its clip box, cut to that
/// box with the outer corners less the inset (as a border's inner edge); a
/// tile laid once on a whole device pixel at `scale`, if known. A layer laid
/// over the window or the box's scroll content (`BackgroundAttachment`'s
/// `Fixed`, `Local`) is laid over `attached`'s, if known (CSS's: its origin
/// box is the viewport, or what scrolls), and cut to its clip box as any.
/// Where the scale is known its boxes are Blink's: from the box as laid
/// out (`from`, where it was snapped onto device pixels), each edge then on
/// the nearest pixel, as is the far end of a tile laid once.
fn laid(
    canvas: &mut Canvas,
    layers: &BackgroundLayers,
    style: &QuadStyle,
    (width, height): (f32, f32),
    (scale, attached, from): (Option<f32>, Option<Attached>, Option<Rect>),
    radius: [(f32, f32); 4],
    shape: &dyn Fn(Rect, [(f32, f32); 4]) -> Path,
) -> Result<(), GpuError> {
    let whole = Rect::new(0., 0., width, height);
    let laid_out = from.unwrap_or(whole);
    let padding_box = inset(laid_out, style.layout_border());
    // Where tiles are laid, from the box as painted.
    let painted_padding = inset(whole, style.layout_border());
    let origin = |which: BackgroundBox| match which {
        BackgroundBox::Border => whole,
        BackgroundBox::Padding => painted_padding,
        BackgroundBox::Content => inset(painted_padding, layers.padding),
    };
    // What they're cut to, from the box as laid out.
    let boxed = |which: BackgroundBox| match which {
        BackgroundBox::Border => whole,
        BackgroundBox::Padding => on_pixels(padding_box, scale),
        BackgroundBox::Content => on_pixels(inset(padding_box, layers.padding), scale),
    };
    let cut = |rect: Rect| {
        let (l, t) = (rect.x, rect.y);
        let (r, b) = (width - rect.x - rect.width, height - rect.y - rect.height);
        shape(
            rect,
            [
                ((radius[0].0 - l).max(0.), (radius[0].1 - t).max(0.)),
                ((radius[1].0 - r).max(0.), (radius[1].1 - t).max(0.)),
                ((radius[2].0 - r).max(0.), (radius[2].1 - b).max(0.)),
                ((radius[3].0 - l).max(0.), (radius[3].1 - b).max(0.)),
            ],
        )
    };
    // A layer laid over what a box scrolls is painted with it, inside the
    // box's padding (Chrome paints it in the scrolled contents): none under
    // its border. So is the colour under it, if the last is.
    let scrolls = attached.is_some_and(|attached| attached.content.is_some());
    let cut_to = |which: BackgroundBox, attachment| match (which, attachment) {
        (BackgroundBox::Border, BackgroundAttachment::Local) if scrolls => painted_padding,
        (which, _) => boxed(which),
    };
    let last = layers.layers.last().map(|layer| layer.attachment);
    canvas.fill(
        cut(cut_to(layers.clip, last.unwrap_or_default())),
        Brush::Solid(style.fill),
    );
    for layer in layers.layers.iter().rev() {
        let area = match (layer.attachment, attached, &layer.paint) {
            // An image's tiles on the window's device pixels, as Chrome
            // lays them (a gradient's run on from where the window is).
            (BackgroundAttachment::Fixed, Some(Attached { window, .. }), LayerPaint::Image(_)) => {
                Rect::new(
                    on_pixel(window.x, scale),
                    on_pixel(window.y, scale),
                    window.width,
                    window.height,
                )
            }
            (BackgroundAttachment::Fixed, Some(Attached { window, .. }), _) => window,
            // Its origin box round what scrolls, as far out from it as from
            // the box's content.
            (
                BackgroundAttachment::Local,
                Some(Attached {
                    content: Some(content),
                    ..
                }),
                _,
            ) => {
                let (outer, inner) = (origin(layer.origin), origin(BackgroundBox::Content));
                Rect::new(
                    content.x - (inner.x - outer.x),
                    content.y - (inner.y - outer.y),
                    content.width + outer.width - inner.width,
                    content.height + outer.height - inner.height,
                )
            }
            _ => origin(layer.origin),
        };
        let clip_box = cut_to(layer.clip, layer.attachment);
        let (across, down) = ((area.x, area.width), (area.y, area.height));
        let clip = cut(clip_box);
        let own = match &layer.paint {
            LayerPaint::Linear { angle, .. } if !angle.is_finite() => {
                return Err(GpuError("nonfinite gradient angle".into()));
            }
            LayerPaint::Linear { .. } => None,
            LayerPaint::Image(image) => Some((image.width() as f32, image.height() as f32)),
        };
        let Some((width, height)) = tile_size(layer, own, area) else {
            continue;
        };
        let gradient = spanning;
        // A tile's paint: a gradient, or an image filling it.
        // A row (or column) of tiles laid once across it reaches the pixel
        // nearest its end, as Blink's pattern fills its snapped rect; a
        // tile laid once both ways keeps its edges where they fall.
        let once = |(repeat, other): (Repeat, Repeat), end: f32| match repeat {
            Repeat::NoRepeat if other != Repeat::NoRepeat => on_pixel(end, scale) - end,
            _ => 0.,
        };
        let (x_once, y_once) = (
            (layer.repeat.x, layer.repeat.y),
            (layer.repeat.y, layer.repeat.x),
        );
        let paint = |canvas: &mut Canvas, tile: Rect, under: (f32, f32)| match &layer.paint {
            LayerPaint::Linear { angle, stops } => {
                // Reaching `under` on into the next tile, which covers it if
                // opaque: no seam where they meet inside a pixel. (A
                // translucent one would show through.)
                let under = match stops.iter().all(|stop| stop.color.3 == 255) {
                    true => under,
                    false => (0., 0.),
                };
                let under = (
                    under.0 + once(x_once, tile.x + tile.width),
                    under.1 + once(y_once, tile.y + tile.height),
                );
                let reach = Rect::new(tile.x, tile.y, tile.width + under.0, tile.height + under.1);
                canvas.fill(Path::rectangle(reach), gradient(tile, *angle, stops)?);
                Ok::<(), GpuError>(())
            }
            LayerPaint::Image(image) => {
                canvas.image(image.clone(), tile, zgx::style::ObjectFit::Fill, 0., 1.);
                Ok(())
            }
        };
        // An image repeated edge to edge (or once): one pattern, sampled
        // where each pixel falls, as CSS's is; copies meet without a seam.
        if let LayerPaint::Image(image) = &layer.paint
            && layer.repeat.x != Repeat::Space
            && layer.repeat.y != Repeat::Space
        {
            let repeats = |repeat: Repeat| repeat != Repeat::NoRepeat;
            let placed = |size: f32, side: (f32, f32), offset: LayerOffset, repeat: Repeat| {
                let at = tile_placed(size, side, offset);
                match repeats(repeat) {
                    true => at,
                    false => on_pixel(at, scale),
                }
            };
            let tile = Rect::new(
                placed(width, across, layer.position.x, layer.repeat.x),
                placed(height, down, layer.position.y, layer.repeat.y),
                width,
                height,
            );
            canvas.clip(clip, FillRule::Winding);
            canvas.image_pattern(
                image.clone(),
                tile,
                (repeats(layer.repeat.x), repeats(layer.repeat.y)),
                clip_box,
                1.,
            );
            canvas.restore();
            continue;
        }
        let columns = tile_starts(
            layer.repeat.x,
            width,
            across,
            layer.position.x,
            (clip_box.x, clip_box.x + clip_box.width),
            scale,
        );
        let rows = tile_starts(
            layer.repeat.y,
            height,
            down,
            layer.position.y,
            (clip_box.y, clip_box.y + clip_box.height),
            scale,
        );
        let tiles = columns.zip(rows);
        // An image spaced out (`space`): as Skia's picture shader lays a tile
        // and its gap, which Blink paints it with.
        if let (Some((columns, rows)), LayerPaint::Image(image)) = (&tiles, &layer.paint)
            && let Some((bitmap, period, repeat)) =
                spaced_tile(image, (columns, rows), (width, height), scale)
        {
            canvas.clip(clip, FillRule::Winding);
            canvas.image_pattern(
                Arc::new(bitmap),
                Rect::new(columns[0], rows[0], period.0, period.1),
                repeat,
                clip_box,
                1.,
            );
            canvas.restore();
            continue;
        }
        // One gradient tile over the whole clip: the clip filled with it.
        if let (Some(([x], [y])), LayerPaint::Linear { angle, stops }) =
            (tiles.as_ref().map(|(c, r)| (&c[..], &r[..])), &layer.paint)
            && *x <= clip_box.x
            && *y <= clip_box.y
            && x + width >= clip_box.x + clip_box.width
            && y + height >= clip_box.y + clip_box.height
        {
            let tile = Rect::new(*x, *y, width, height);
            canvas.fill(clip, gradient(tile, *angle, stops)?);
            continue;
        }
        match tiles {
            Some((columns, rows)) if columns.len() * rows.len() <= MOST_TILES => {
                // Tiles side by side, each reaching into the next.
                let under = |repeat: Repeat| match repeat {
                    Repeat::Repeat | Repeat::Round => 1.,
                    Repeat::NoRepeat | Repeat::Space => 0.,
                };
                let under = (under(layer.repeat.x), under(layer.repeat.y));
                canvas.clip(clip, FillRule::Winding);
                for &y in &rows {
                    for &x in &columns {
                        paint(canvas, Rect::new(x, y, width, height), under)?;
                    }
                }
                canvas.restore();
            }
            // Too many to draw: one, stretched over the clip.
            _ => {
                canvas.clip(clip, FillRule::Winding);
                paint(canvas, clip_box, (0., 0.))?;
                canvas.restore();
            }
        }
    }
    Ok(())
}
/// Where Chrome's gradient dither (`canvas::dither`) starts over `style`'s
/// box `width` by `height`, in points from its top left, where it isn't the
/// page's: the pattern is the device's pixels in the surface Chrome
/// rasterizes into. A gradient laid in repeated tiles is rasterized a tile
/// alone (Blink's pattern of a recorded tile), from the top left of its
/// first; a rounded box whose border lets its background show at the edge
/// paints its background in a layer cut to the box (Blink's
/// `kBackgroundBleedClipLayer`), from the box's.
pub(crate) fn dither_origin(style: &QuadStyle, width: f32, height: f32) -> Option<(f32, f32)> {
    let detail = style.decoration.as_ref()?;
    let background = detail.background.as_ref()?;
    if let Background::Layers(layers) = background {
        let whole = Rect::new(0., 0., width, height);
        let padding_box = inset(whole, style.layout_border());
        let boxed = |which: BackgroundBox| match which {
            BackgroundBox::Border => whole,
            BackgroundBox::Padding => padding_box,
            BackgroundBox::Content => inset(padding_box, layers.padding),
        };
        for layer in &layers.layers {
            if !matches!(layer.paint, LayerPaint::Linear { .. }) {
                continue;
            }
            let (clip, area) = (boxed(layer.clip), boxed(layer.origin));
            let Some((w, h)) = tile_size(layer, None, area) else {
                continue;
            };
            let x = tile_placed(w, (area.x, area.width), layer.position.x);
            let y = tile_placed(h, (area.y, area.height), layer.position.y);
            let covers = |repeat: Repeat, at: f32, size: f32, (from, to): (f32, f32)| {
                repeat == Repeat::NoRepeat || (at <= from && at + size >= to)
            };
            if !covers(layer.repeat.x, x, w, (clip.x, clip.x + clip.width))
                || !covers(layer.repeat.y, y, h, (clip.y, clip.y + clip.height))
            {
                return Some((x, y));
            }
        }
    }
    let corners = detail.corners.unwrap_or(Corners::all(style.radius));
    let rounded = [
        corners.top_left,
        corners.top_right,
        corners.bottom_right,
        corners.bottom_left,
    ]
    .iter()
    .any(|r| *r > 0.);
    let border = detail
        .border_widths
        .unwrap_or(Insets::all(style.border_width));
    let bordered = [border.left, border.top, border.right, border.bottom]
        .iter()
        .any(|w| *w > 0.)
        && style.border_color.3 > 0;
    let hides_edge = style.border_color.3 == 255 && detail.border_style == BorderStyle::Solid;
    (rounded && bordered && !hides_edge).then_some((0., 0.))
}
/// A box's detailed decoration (`style.decoration`) as canvas commands, at
/// `width` by `height`: what rasterizes when it can't draw analytically.
/// CSS's dashes and dots fall as on a 1x screen (`canvas_at`).
pub fn canvas(style: &QuadStyle, width: f32, height: f32) -> Result<Canvas, GpuError> {
    canvas_on(style, CornerCurve::Circular, width, height, 1., None, None)
}
/// `canvas` for drawing at `scale` device pixels a point: a border's CSS
/// dashes or dots (`BorderStyle::CssDashed`, `BorderStyle::DOTTED`) laid
/// out in its device pixels, as Blink lays them.
#[doc(hidden)]
pub fn canvas_at(
    style: &QuadStyle,
    width: f32,
    height: f32,
    scale: f32,
) -> Result<Canvas, GpuError> {
    canvas_on(
        style,
        CornerCurve::Circular,
        width,
        height,
        scale,
        None,
        None,
    )
}
/// Where a box's layers laid over something other than the box are laid,
/// from the box (in its points: its top left corner the origin): the
/// window's box (`BackgroundAttachment::Fixed`) and its scroll content's,
/// if it scrolls (`Local`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Attached {
    pub window: Rect,
    pub content: Option<Rect>,
}
/// `canvas_at`, its corners on `curve`, a layer laid over the window or the
/// box's scroll content over `attached`'s (without it, over its origin box,
/// as if it scrolled with the box), and its backgrounds' boxes from the box
/// as laid out (`laid_out`, in its own points, where it was snapped onto
/// device pixels: `Scene::background_laid_out`).
pub(crate) fn canvas_on(
    style: &QuadStyle,
    curve: CornerCurve,
    width: f32,
    height: f32,
    scale: f32,
    attached: Option<Attached>,
    laid_out: Option<Rect>,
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
    let border_image = match &detail.background {
        Some(Background::Layers(layers)) => layers.border_image.as_ref(),
        _ => None,
    };
    let whole = Rect::new(0., 0., width, height);
    let frame = (whole, radius);
    let widths = [top, right, bottom, left];
    let border_style = detail.border_style;
    // A rounded box's background and border, their edge cut once, as Blink
    // paints them (`ComputeBleedAvoidance`): under an opaque border all
    // round, the background shrunk by half the border (a sixth of a
    // double's), so none of it shows past the border's edge; under any
    // other, the two drawn as one group cut by the box's edge, the
    // background over all the box and the border out past it.
    let rounded = radius.iter().any(|&(x, y)| x > 0. || y > 0.);
    let bordered = border_image.is_none() && maximum > 0. && style.border_color.3 > 0;
    let obscures = style.border_color.3 == 255
        && widths.iter().all(|&w| w > 0.)
        && !matches!(border_style, BorderStyle::Dashed { .. });
    let shrunk = (rounded && bordered && obscures)
        .then(|| {
            let part = match border_style {
                BorderStyle::Double => 1. / 6.,
                _ => 0.5,
            };
            inset_shape(shape, frame, widths.map(|w| w * part))
        })
        .flatten();
    let grouped = rounded && bordered && !obscures;
    let past = Path::rectangle(Rect::new(-2., -2., width + 4., height + 4.));
    // The background's border box: past the box in a group, else shrunk
    // or the box's own.
    let border_box = match (grouped, &shrunk) {
        (true, _) => &past,
        (false, Some(shrunk)) => shrunk,
        (false, None) => &outer,
    };
    let cut = |rect: Rect, radii: [(f32, f32); 4]| match rect == whole {
        true => border_box.clone(),
        false => shape(rect, radii),
    };
    let mut canvas = Canvas::new();
    if grouped {
        canvas.group(outer.clone(), FillRule::Winding);
    }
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
        Some(Background::Layers(layers)) => {
            laid(
                &mut canvas,
                layers,
                style,
                (width, height),
                (Some(scale), attached, laid_out),
                radius,
                &cut,
            )?;
            Brush::Solid(Color(0, 0, 0, 0))
        }
    };
    if !matches!(detail.background, Some(Background::Layers(_))) {
        canvas.fill(border_box.clone(), background);
    }
    if let Some(image) = border_image {
        border_imaged(
            &mut canvas,
            image,
            [top, right, bottom, left],
            (width, height),
            Some(scale),
        )?;
    } else if bordered {
        let mut ring = Path::builder();
        ring.append(if grouped { &past } else { &outer });
        if let Some(inner) = inset_shape(shape, frame, widths) {
            ring.append(&inner);
        }
        let ring = ring.build().unwrap();
        // CSS's dashes, or its dots, as Blink lays a border's out (as an
        // outline's, `css_line`), in device pixels.
        let css = match border_style {
            BorderStyle::CssDashed => Some(false),
            style => (style == BorderStyle::DOTTED).then_some(true),
        };
        match css {
            Some(dotted) if scale.is_finite() && scale > 0. => {
                let line = (maximum, dotted, style.border_color);
                css_line(&mut canvas, ring, frame, curve, line, scale);
            }
            _ if relief(border_style) => css_relief(
                &mut canvas,
                (shape, frame),
                [top, right, bottom, left],
                (border_style, style.border_color),
                scale,
            ),
            _ => styled_ring(
                &mut canvas,
                ring,
                frame,
                curve,
                maximum,
                border_style,
                style.border_color,
            )?,
        }
    }
    if grouped {
        canvas.restore();
    }
    Ok(canvas)
}
/// Whether `style` is one of CSS's `double`, `groove`, `ridge`, `inset` and
/// `outset` (`css_relief` draws them).
fn relief(style: BorderStyle) -> bool {
    matches!(
        style,
        BorderStyle::Double
            | BorderStyle::Groove
            | BorderStyle::Ridge
            | BorderStyle::Inset
            | BorderStyle::Outset
    )
}
/// A box's outline at a rect with its corners' radii (`rounded`,
/// `rounded_continuous`).
type Shape = fn(Rect, [(f32, f32); 4]) -> Path;
/// The box `outer` (its corners `radius`), drawn by `shape`, `by` (top,
/// right, bottom, left) in from its edges, its corners as much less round:
/// none where nothing is left.
fn inset_shape(
    shape: Shape,
    (outer, radius): (Rect, [(f32, f32); 4]),
    [t, r, b, l]: [f32; 4],
) -> Option<Path> {
    let rect = Rect::new(
        outer.x + l,
        outer.y + t,
        (outer.width - l - r).max(0.),
        (outer.height - t - b).max(0.),
    );
    (rect.width > 0. && rect.height > 0.).then(|| {
        shape(
            rect,
            [
                ((radius[0].0 - l).max(0.), (radius[0].1 - t).max(0.)),
                ((radius[1].0 - r).max(0.), (radius[1].1 - t).max(0.)),
                ((radius[2].0 - r).max(0.), (radius[2].1 - b).max(0.)),
                ((radius[3].0 - l).max(0.), (radius[3].1 - b).max(0.)),
            ],
        )
    })
}
/// A border of CSS's `double`, `groove`, `ridge`, `inset` or `outset` style
/// (`relief`) in shades of `color`, round `outer` (its corners `radius`,
/// on the curve `shape` draws), `widths` (top, right, bottom, left) wide, as
/// Blink paints one (`BoxBorderPainter`): a double's lines a third of each
/// side, a groove's or ridge's halves, split in whole device pixels at
/// `scale`; each side in its own shade (`relief_color`), cut from the next on
/// the line from their outer corner through the inner one; a double under 3
/// device pixels wide, or a groove or ridge of 1, solid.
fn css_relief(
    canvas: &mut Canvas,
    (shape, (outer, radius)): (Shape, (Rect, [(f32, f32); 4])),
    widths: [f32; 4],
    (style, color): (BorderStyle, zgx::scene::Color),
    scale: f32,
) {
    let scale = if scale.is_finite() && scale > 0. {
        scale
    } else {
        1.
    };
    // The box `by` (top, right, bottom, left) in from `outer`, its corners
    // as much less round, or none where nothing is left.
    let inset = |by: [f32; 4]| {
        let [t, r, b, l] = by;
        let rect = Rect::new(
            outer.x + l,
            outer.y + t,
            outer.width - l - r,
            outer.height - t - b,
        );
        (rect.width > 0. && rect.height > 0.).then(|| {
            shape(
                rect,
                [
                    ((radius[0].0 - l).max(0.), (radius[0].1 - t).max(0.)),
                    ((radius[1].0 - r).max(0.), (radius[1].1 - t).max(0.)),
                    ((radius[2].0 - r).max(0.), (radius[2].1 - b).max(0.)),
                    ((radius[3].0 - l).max(0.), (radius[3].1 - b).max(0.)),
                ],
            )
        })
    };
    // The bands between each pair of boxes `in` from `outer`, filled even-odd.
    let bands = |of: &[[f32; 4]]| {
        let mut path = Path::builder();
        for &by in of {
            if let Some(edge) = inset(by) {
                path.append(&edge);
            }
        }
        path.build().ok()
    };
    // Blink splits its whole device pixel widths: a double's lines a third
    // of each (rounded); a groove's halves, round a rounded box, at half
    // (truncated: `CenterOutsets`), and along a square one's sides at the
    // middle rounded down the page and right (`DrawRidgeOrGrooveBoxSide`),
    // its top and left's outer half the larger.
    let device = widths.map(|w| (w * scale).round());
    let part = |f: fn(f32) -> f32| device.map(|w| f(w) / scale);
    let none = [0.; 4];
    let Some(ring) = bands(&[none, widths]) else {
        return;
    };
    let lines = || {
        bands(&[
            none,
            part(|w| (w / 3.).round()),
            part(|w| (w * 2. / 3.).round()),
            widths,
        ])
    };
    let half = match radius.iter().all(|&(x, y)| x <= 0. && y <= 0.) {
        true => {
            let [t, r, b, l] = device.map(|w| w * 0.5);
            [t.ceil(), r.floor(), b.floor(), l.ceil()].map(|w| w / scale)
        }
        false => part(|w| (w * 0.5).floor()),
    };
    let inner_half = || bands(&[half, widths]);
    // Each side's own style (Blink's `BorderEdge::EffectiveStyle`).
    let side_style = |w: f32| match style {
        BorderStyle::Double if w < 3. => BorderStyle::Solid,
        BorderStyle::Groove | BorderStyle::Ridge if w <= 1. => BorderStyle::Solid,
        style => style,
    };
    let drawn = device.into_iter().filter(|&w| w > 0.);
    // One colour all round: drawn whole, no seams on the diagonals.
    if drawn.clone().all(|w| side_style(w) == BorderStyle::Solid) {
        canvas.fill_rule(ring, color, FillRule::EvenOdd);
        return;
    }
    if drawn.clone().all(|w| side_style(w) == BorderStyle::Double) {
        if let Some(lines) = lines() {
            canvas.fill_rule(lines, color, FillRule::EvenOdd);
        }
        return;
    }
    for (side, &w) in device.iter().enumerate() {
        if w <= 0. {
            continue;
        }
        let Some(clip) = side_area(outer, widths, side) else {
            continue;
        };
        // Blink's `DarkenBoxSide`: an inset's top and left are darkened.
        let darken = |style: BorderStyle| (side == 0 || side == 3) == (style == BorderStyle::Inset);
        canvas.clip(clip, FillRule::Winding);
        match side_style(w) {
            BorderStyle::Double => {
                if let Some(lines) = lines() {
                    canvas.fill_rule(lines, color, FillRule::EvenOdd);
                }
            }
            style @ (BorderStyle::Groove | BorderStyle::Ridge) => {
                // Its outer half as an inset (groove) or outset (ridge)
                // side, its inner half the other way round.
                let outer_half = match style {
                    BorderStyle::Groove => darken(BorderStyle::Inset),
                    _ => darken(BorderStyle::Outset),
                };
                canvas.fill_rule(
                    ring.clone(),
                    relief_color(outer_half, color),
                    FillRule::EvenOdd,
                );
                if let Some(inner) = inner_half() {
                    canvas.fill_rule(inner, relief_color(!outer_half, color), FillRule::EvenOdd);
                }
            }
            style @ (BorderStyle::Inset | BorderStyle::Outset) => {
                let shade = relief_color(darken(style), color);
                canvas.fill_rule(ring.clone(), shade, FillRule::EvenOdd);
            }
            _ => {
                canvas.fill_rule(ring.clone(), color, FillRule::EvenOdd);
            }
        }
        canvas.restore();
    }
}
/// The part of the plane (round `outer`, a point past it) that side `side`
/// (0 top, 1 right, 2 bottom, 3 left) of a border `widths` (top, right,
/// bottom, left) wide paints: where it is nearer, for its width, than the
/// others, so it meets the next on the line from their outer corner through
/// their inner one (Blink's miter, `ClipBorderSidePolygon`). None if it has
/// none.
fn side_area(outer: Rect, widths: [f32; 4], side: usize) -> Option<Path> {
    let (x0, y0) = (outer.x, outer.y);
    let (x1, y1) = (outer.x + outer.width, outer.y + outer.height);
    // Each side's distance in from its edge, a·x + b·y + c.
    let distance = [(0., 1., -y0), (-1., 0., x1), (0., -1., y1), (1., 0., -x0)];
    let mut area = vec![
        (x0 - 1., y0 - 1.),
        (x1 + 1., y0 - 1.),
        (x1 + 1., y1 + 1.),
        (x0 - 1., y1 + 1.),
    ];
    let (s, ws) = (distance[side], widths[side]);
    for (other, &(a, b, c)) in distance.iter().enumerate() {
        let wo = widths[other];
        if other == side || wo <= 0. {
            continue;
        }
        // Kept where its distance over its width is no more than the
        // other's: wo·ds − ws·do ≤ 0.
        let plane = (wo * s.0 - ws * a, wo * s.1 - ws * b, wo * s.2 - ws * c);
        area = cut(&area, plane);
    }
    if area.len() < 3 {
        return None;
    }
    let mut path = Path::builder();
    for (i, &(x, y)) in area.iter().enumerate() {
        match i {
            0 => path.move_to(x, y),
            _ => path.line_to(x, y),
        };
    }
    path.close();
    path.build().ok()
}
/// Convex polygon `area` cut to where a·x + b·y + c ≤ 0 (`plane`).
fn cut(area: &[(f32, f32)], (a, b, c): (f32, f32, f32)) -> Vec<(f32, f32)> {
    let at = |(x, y): (f32, f32)| a * x + b * y + c;
    let mut kept = Vec::with_capacity(area.len() + 1);
    for (i, &p) in area.iter().enumerate() {
        let q = area[(i + 1) % area.len()];
        let (fp, fq) = (at(p), at(q));
        if fp <= 0. {
            kept.push(p);
        }
        if (fp <= 0.) != (fq <= 0.) {
            let t = fp / (fp - fq);
            kept.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
        }
    }
    kept
}
/// The shade Blink paints an `inset` or `outset` side of `color` in,
/// darkened (its top and left, inset) or lightened
/// (`CalculateInsetOutsetColor`, WebKit's): a colour near black lightened
/// once or twice, near white kept as it is lightened.
fn relief_color(darken: bool, color: zgx::scene::Color) -> zgx::scene::Color {
    let linear = |c: u8| {
        let c = f32::from(c) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(color.0) + 0.7152 * linear(color.1) + 0.0722 * linear(color.2);
    // Luminance of rgb(32, 32, 32) and of rgb(235, 235, 235).
    if luminance <= 0.014_443_844 {
        return if darken {
            lighter(color)
        } else {
            lighter(lighter(color))
        };
    }
    match darken {
        true => darker(color),
        false if luminance > 0.830_77 => color,
        false => lighter(color),
    }
}
/// Blink's `Color::Dark`: its brightest channel 0.33 lower, the others in
/// step, each to a whole 255th (truncated); white to rgb(171, 171, 171).
fn darker(color: zgx::scene::Color) -> zgx::scene::Color {
    if (color.0, color.1, color.2, color.3) == (255, 255, 255, 255) {
        return zgx::scene::Color(171, 171, 171, 255);
    }
    let v = f32::from(color.0.max(color.1).max(color.2)) / 255.;
    let by = if v == 0. {
        0.
    } else {
        ((v - 0.33) / v).max(0.)
    };
    scaled(color, by)
}
/// Blink's `Color::Light`: its brightest channel 0.33 higher (to 1 at
/// most), the others in step; black to rgb(84, 84, 84).
fn lighter(color: zgx::scene::Color) -> zgx::scene::Color {
    let v = f32::from(color.0.max(color.1).max(color.2)) / 255.;
    if v == 0. {
        return zgx::scene::Color(84, 84, 84, color.3);
    }
    scaled(color, (v + 0.33).min(1.) / v)
}
/// `color`'s red, green and blue times `by`, each to a whole 255th below
/// (Blink's `QuantizeTo8Bit`).
fn scaled(color: zgx::scene::Color, by: f32) -> zgx::scene::Color {
    let channel = |c: u8| {
        let v = f32::from(c) / 255. * by;
        (v * 255.999_98).clamp(0., 255.) as u8
    };
    zgx::scene::Color(
        channel(color.0),
        channel(color.1),
        channel(color.2),
        color.3,
    )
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
    let (length, gap) = match style {
        BorderStyle::Dashed { length, gap } => (length, gap),
        // CSS's dashes, in its ratio for the width (in points, its scale on
        // screen not known here).
        BorderStyle::CssDashed => BorderStyle::dash_ratio(width),
        _ => {
            canvas.fill_rule(ring, color, FillRule::EvenOdd);
            return Ok(());
        }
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
/// The dots or dashes of a dotted or dashed text line `thick` device pixels
/// thick and `length` long, as Blink strokes it (`DashEffectFromStrokeStyle`):
/// each one's start (a round dot's centre), length and whether it is a
/// round dot, from the line's start. Dashes are three thicknesses long and
/// two apart (two and one from 3 pixels thick), their gap evened out to end
/// the line on a dash (`SelectBestDashGap`); dots as long and as far apart
/// as the line is thick, square up to 3 pixels, and round past that, evened
/// out. A line too short for two is one.
pub(crate) fn line_dashes(
    dotted: bool,
    thick: f32,
    length: f32,
) -> impl Iterator<Item = (f32, f32, bool)> {
    let (on, off) = match (dotted, thick >= 3.) {
        (true, _) => (1., 1.),
        (false, true) => (2., 1.),
        (false, false) => (3., 2.),
    };
    dashes(dotted, thick, (on * thick, off * thick), length, length)
}
/// `line_dashes` of dashes `dash` long and `gap` apart (dots: as long and
/// as far apart as the line is thick) set out for a line `length` long and
/// laid along `along` from its start, which Blink moves in for the dots it
/// draws at a dotted line's ends (`EnforceDotsAtEndpoints`).
fn dashes(
    dotted: bool,
    thick: f32,
    (dash, gap): (f32, f32),
    length: f32,
    along: f32,
) -> impl Iterator<Item = (f32, f32, bool)> {
    let (dash, gap, round) = if dotted && thick > 3. {
        // Round dots, their ends drawn in from the line's.
        let gap = best_dash_gap(length, thick, thick) + thick - 0.01;
        (0., gap, true)
    } else if length <= 2. * dash {
        (length, length, false)
    } else if length <= 2. * dash + gap {
        let scaled = length / (2. * dash + gap);
        (dash * scaled, gap * scaled, false)
    } else if dotted {
        // Square dots as far apart as they are long: their gap kept.
        (dash, gap, false)
    } else {
        (dash, best_dash_gap(length, dash, gap), false)
    };
    let (first, last) = if round {
        (thick / 2., along - thick / 2.)
    } else {
        (0., along)
    };
    (0..)
        .map(move |k| first + k as f32 * (dash + gap))
        .take_while(move |&x| if round { x <= last + 0.01 } else { x < last })
        .map(move |x| (x, if round { 0. } else { dash.min(last - x) }, round))
}
/// The gap between dashes `dash` long along an open line `length` long that
/// comes closest to `gap` with a whole number of dashes ending on one
/// (Blink's `SelectBestDashGap`).
fn best_dash_gap(length: f32, dash: f32, gap: f32) -> f32 {
    best_gap(length, dash, gap, false)
}
/// `best_dash_gap` along a line that is `closed` or open: round a closed
/// one, as many gaps as dashes.
fn best_gap(length: f32, dash: f32, gap: f32, closed: bool) -> f32 {
    let open = if closed { 0. } else { 1. };
    let fewer = ((length + gap * open) / (dash + gap)).floor();
    let more = fewer + 1.;
    let fewer_gap = (length - fewer * dash) / (fewer - open);
    let more_gap = (length - more * dash) / (more - open);
    if more_gap <= 0. || (fewer_gap - gap).abs() < (more_gap - gap).abs() {
        fewer_gap
    } else {
        more_gap
    }
}
/// A square-cornered dashed or dotted outline's ring, `outer` less `width`
/// whole device pixels in, as Blink paints a box's outline (as a border of
/// its own, `PaintSingleRectOutline`, each side by `DrawDashedOrDottedBoxSide`):
/// in device pixels, each side a line from corner to corner across the
/// whole box, left to right or top to bottom, so each corner gets a dash
/// or dot of each side's; dashes `dash` long and `gap` apart (dotted,
/// `None`: CSS's dots). In points, `scale` device pixels each.
fn square_outline(outer: Rect, width: f32, dash: Option<(f32, f32)>, scale: f32) -> Option<Path> {
    let dotted = dash.is_none();
    let thick = width;
    let (dash, gap) = dash.unwrap_or((thick, thick));
    let mut path = Path::builder();
    // A box `from`..`to` along a side and `across`..`across + thick` across
    // it, in device pixels: a dash, or a round dot's square.
    let mut piece = |horizontal: bool, from: f32, to: f32, across: f32, round: bool| {
        let rect = match horizontal {
            true => Rect::new(from, across, to - from, thick),
            false => Rect::new(across, from, thick, to - from),
        };
        let rect = Rect::new(
            outer.x + rect.x / scale,
            outer.y + rect.y / scale,
            rect.width / scale,
            rect.height / scale,
        );
        match round {
            true => path.ellipse(rect),
            false => path.append(&Path::rectangle(rect)),
        };
    };
    let (w, h) = (outer.width * scale, outer.height * scale);
    for (horizontal, across, length) in [
        (true, 0., w),
        (true, h - thick, w),
        (false, 0., h),
        (false, w - thick, h),
    ] {
        let (mut start, mut stop) = (0., length);
        // Blink's `EnforceDotsAtEndpoints`: square dots (up to 3 pixels) a
        // whole dot at each end, the line between moved in for them.
        if dotted && thick <= 3. {
            let (t, long) = (thick as i32, length as i32);
            let (m4, m6) = (long % 4, long % 6);
            let (mut first, mut grow, mut shift) = (false, 0., 0.);
            let (mut last, mut last_grow) = (false, 0.);
            if (t == 1 && long % 2 == 0) || (t == 3 && m6 == 0) {
                (first, grow, shift) = (true, 1., 1.);
            }
            if (t == 2 && (m4 == 0 || m4 == 1)) || (t == 3 && (m6 == 1 || m6 == 2)) {
                (first, shift) = (true, -1.);
            }
            if (t == 2 && m4 == 0) || (t == 3 && m6 == 1) {
                last = true;
            }
            if (t == 2 && m4 == 3) || (t == 3 && (m6 == 4 || m6 == 5)) {
                (first, shift) = (true, 1.);
            }
            if t == 3 && m6 == 5 {
                last = true;
            } else if t == 3 && m6 == 0 {
                (last, last_grow) = (true, 1.);
            }
            if first {
                piece(horizontal, start, start + thick + grow, across, false);
                start += 2. * thick + shift;
            }
            if last {
                piece(horizontal, stop - thick - last_grow, stop, across, false);
                stop -= thick + last_grow + 1.;
            }
        }
        // (Capped, as a text line's are: a huge box's outline stays finite.)
        for (x, long, round) in dashes(dotted, thick, (dash, gap), length, stop - start).take(4096)
        {
            let x = start + x;
            match round {
                true => piece(horizontal, x - thick / 2., x + thick / 2., across, true),
                false => piece(horizontal, x, x + long, across, false),
            }
        }
    }
    path.build().ok()
}
/// A rounded dashed or dotted outline's line, as Blink strokes a box's
/// rounded outline (as a border, `DrawCurvedDashedDottedBoxSide`): its
/// middle, `outer` (rounded by `corners`) in by half its `width` device
/// pixels, as one closed line from the left end of its top on round
/// (where `rounded` starts too); dashes `dash` long and `gap` apart (dotted,
/// `None`: CSS's dots) in device pixels, the gap evened out round it
/// (`SelectBestDashGap`), to stroke 2.2 times as wide (the `Stroke`), for
/// the ring to cut; round dots (past 3 pixels) as wide as it, to fill
/// (`None`). Laid out along the line as Skia measures it (`Measured`), not
/// as long as it is: its corners a little shorter. In points, `scale`
/// device pixels each; its corners on `curve`. (Half an odd width is a
/// whole pixel less a half: Blink's `CenterOutsets` cuts it to whole
/// pixels.)
fn rounded_outline(
    outer: Rect,
    (corners, curve): ([(f32, f32); 4], CornerCurve),
    width: f32,
    dash: Option<(f32, f32)>,
    scale: f32,
) -> Option<(Path, Option<Stroke>)> {
    let half = (width / 2.).floor() / scale;
    let middle = Rect::new(
        outer.x + half,
        outer.y + half,
        (outer.width - 2. * half).max(0.),
        (outer.height - 2. * half).max(0.),
    );
    let radii = corners.map(|(x, y)| ((x - half).max(0.), (y - half).max(0.)));
    let device = Rect::new(
        middle.x * scale,
        middle.y * scale,
        middle.width * scale,
        middle.height * scale,
    );
    let line = Measured::new(device, radii.map(|(x, y)| (x * scale, y * scale)), curve);
    // (Blink's length, in whole pixels.)
    let around = line.length().trunc();
    let dotted = dash.is_none();
    let (on, off) = dash.unwrap_or((width, width));
    let (pattern, thick) = if dotted && width > 3. {
        let pitch = match around < 2. * width {
            true => 2. * width,
            false => best_gap(around, width, width, true) + width - 0.01,
        };
        ([0., pitch], width)
    } else {
        let pattern = if around <= 2. * on {
            [around, 0.]
        } else if around <= 2. * (on + off) {
            let scaled = around / (2. * (on + off));
            [on * scaled, off * scaled]
        } else if dotted {
            [on, off]
        } else {
            [on, best_gap(around, on, off, true)]
        };
        (pattern, 2.2 * width)
    };
    let stroke = Stroke {
        width: thick / scale,
        cap: LineCap::Butt,
        ..Default::default()
    };
    if pattern[1] <= 0. {
        let shape = match curve {
            CornerCurve::Continuous => rounded_continuous,
            CornerCurve::Circular => rounded,
        };
        return Some((shape(middle, radii), Some(stroke)));
    }
    let (path, dots) = line.dashed(pattern, thick, scale)?;
    Some((path, (!dots).then_some(stroke)))
}
/// A rounded outline's line (`rounded_outline`) in `color`, cut to `ring`.
fn rounded_line(
    canvas: &mut Canvas,
    ring: Path,
    line: Option<(Path, Option<Stroke>)>,
    color: zgx::scene::Color,
) {
    let Some((line, stroke)) = line else {
        return;
    };
    canvas.clip(ring, FillRule::EvenOdd);
    match stroke {
        Some(stroke) => canvas.stroke(line, color, stroke),
        None => canvas.fill(line, color),
    };
    canvas.restore();
}
/// A closed line as Skia measures it (`SkContourMeasure`), to lay dashes
/// along as Skia does (`SkDashPath`): its pieces, straight or a corner's
/// quarter conic, and the chords it is measured by, in order, each its
/// distance from the start at its end, its piece and the piece's parameter
/// there. A corner's chords halve it till each is within half a pixel of
/// the curve at its middle (`conic_too_curvy`), so a corner measures a
/// little shorter than its arc (0.2 pixels at a radius of 20), and dashes
/// past it land that much sooner.
struct Measured {
    pieces: Vec<Piece>,
    chords: Vec<(f32, usize, f32)>,
}
#[derive(Clone, Copy)]
enum Piece {
    Line([(f32, f32); 2]),
    /// A quarter ellipse from `[0]` to `[2]`, `[1]` the box's corner: a
    /// conic of weight √½, as Skia's rounded rectangle's.
    Corner([(f32, f32); 3]),
}
impl Piece {
    fn at(self, t: f32) -> (f32, f32) {
        match self {
            Piece::Line([_, b]) if t == 1. => b,
            Piece::Line([a, b]) => (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t),
            // `SkConic::evalAt`.
            Piece::Corner(p) => {
                const W: f32 = std::f32::consts::FRAC_1_SQRT_2;
                let along = |a: f32, b: f32, c: f32| {
                    let bw = b * W;
                    ((c - 2. * bw + a) * t + 2. * (bw - a)) * t + a
                };
                let b = 2. * (W - 1.);
                let over = (-b * t + b) * t + 1.;
                (
                    along(p[0].0, p[1].0, p[2].0) / over,
                    along(p[0].1, p[1].1, p[2].1) / over,
                )
            }
        }
    }
    /// Its part from `from` to `to` (parameters), from where a path is.
    fn part(self, path: &mut PathBuilder, from: f32, to: f32, scale: f32) {
        match self {
            Piece::Line(_) => {
                let (x, y) = self.at(to);
                path.line_to(x / scale, y / scale);
            }
            Piece::Corner([a, b, c]) => {
                // The arc between the points, by their angles round the
                // corner's centre, as a cubic.
                let o = (a.0 + c.0 - b.0, a.1 + c.1 - b.1);
                let (u, v) = ((a.0 - o.0, a.1 - o.1), (c.0 - o.0, c.1 - o.1));
                let angle = |p: (f32, f32)| {
                    let (x, y) = (p.0 - o.0, p.1 - o.1);
                    let along = |w: (f32, f32)| (x * w.0 + y * w.1) / (w.0 * w.0 + w.1 * w.1);
                    along(v).atan2(along(u))
                };
                let (start, end) = (angle(self.at(from)), angle(self.at(to)));
                let k = 4. / 3. * ((end - start) / 4.).tan();
                let point = |cos: f32, sin: f32| {
                    Point::new(
                        (o.0 + u.0 * cos + v.0 * sin) / scale,
                        (o.1 + u.1 * cos + v.1 * sin) / scale,
                    )
                };
                let ((s0, c0), (s1, c1)) = (start.sin_cos(), end.sin_cos());
                path.cubic_to(
                    point(c0 - k * s0, s0 + k * c0),
                    point(c1 + k * s1, s1 - k * c1),
                    point(c1, s1),
                );
            }
        }
    }
}
impl Measured {
    /// `rect` rounded by `radii` on `curve`, in device pixels, from the left
    /// end of its top (Skia's `addRRect` from index 0) clockwise. (A
    /// continuous corner is lines, as `rounded_continuous` draws it.)
    fn new(rect: Rect, radii: [(f32, f32); 4], curve: CornerCurve) -> Self {
        let mut line = Measured {
            pieces: Vec::with_capacity(8),
            chords: Vec::with_capacity(48),
        };
        if curve == CornerCurve::Continuous {
            let points = continuous_points(rect, radii);
            let next = points.iter().cycle().skip(1);
            for (&a, &b) in points.iter().zip(next) {
                line.add(Piece::Line([a, b]));
            }
            return line;
        }
        let (x, y, right, bottom) = (rect.x, rect.y, rect.x + rect.width, rect.y + rect.height);
        let r = radii;
        let corners = [
            [(right - r[1].0, y), (right, y), (right, y + r[1].1)],
            [
                (right, bottom - r[2].1),
                (right, bottom),
                (right - r[2].0, bottom),
            ],
            [(x + r[3].0, bottom), (x, bottom), (x, bottom - r[3].1)],
            [(x, y + r[0].1), (x, y), (x + r[0].0, y)],
        ];
        let mut at = (x + r[0].0, y);
        for corner in corners {
            line.add(Piece::Line([at, corner[0]]));
            line.add(Piece::Corner(corner));
            at = corner[2];
        }
        line
    }
    fn add(&mut self, piece: Piece) {
        let index = self.pieces.len();
        let before = self.length();
        match piece {
            Piece::Line([a, b]) => self.chord(before, (a, b), index, 1.),
            Piece::Corner(p) => {
                self.corner(p, before, (0, p[0]), (MAX_T, p[2]), index, 0);
            }
        };
        if self.length() > before {
            self.pieces.push(piece);
        }
    }
    /// A chord from `a` to `b` ending at `t` on piece `index`, measured on
    /// from `before`: kept if it adds to the length.
    fn chord(&mut self, before: f32, (a, b): ((f32, f32), (f32, f32)), index: usize, t: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let distance = before + (dx * dx + dy * dy).sqrt();
        if distance > before {
            self.chords.push((distance, index, t));
        }
    }
    /// `compute_conic_segs`: the corner `p` from `min` to `max` (parameters
    /// in 2³⁰ths, and their points), halved while its middle is more than
    /// half a pixel off the chord's, 8 times at most.
    fn corner(
        &mut self,
        p: [(f32, f32); 3],
        before: f32,
        (min, from): (i32, (f32, f32)),
        (max, to): (i32, (f32, f32)),
        index: usize,
        depth: u32,
    ) -> f32 {
        let half = (min + max) >> 1;
        let middle = Piece::Corner(p).at(t_value(half));
        if !(middle.0.is_finite() && middle.1.is_finite()) {
            return before;
        }
        let ends = ((from.0 + to.0) * 0.5, (from.1 + to.1) * 0.5);
        let off = (middle.0 - ends.0).abs().max((middle.1 - ends.1).abs());
        if depth < 8 && (max - min) >> 10 != 0 && off > 0.5 {
            let before = self.corner(p, before, (min, from), (half, middle), index, depth + 1);
            return self.corner(p, before, (half, middle), (max, to), index, depth + 1);
        }
        self.chord(before, (from, to), index, t_value(max));
        self.length()
    }
    fn length(&self) -> f32 {
        self.chords.last().map_or(0., |c| c.0)
    }
    /// `distanceToSegment`: the piece `distance` along is on, and where on
    /// it: between its chord's ends in proportion.
    fn find(&self, distance: f32) -> (usize, f32) {
        let i = self
            .chords
            .partition_point(|c| c.0 < distance)
            .min(self.chords.len() - 1);
        let (end, piece, t) = self.chords[i];
        let (start, from) = match i.checked_sub(1).map(|i| self.chords[i]) {
            Some((d, p, t)) if p == piece => (d, t),
            Some((d, ..)) => (d, 0.),
            None => (0., 0.),
        };
        (
            piece,
            from + (t - from) * (distance - start) / (end - start),
        )
    }
    /// Dashes `pattern[0]` long and `pattern[1]` apart along it from its
    /// start, as `SkDashPath` lays them: in double precision, the first
    /// last (joined to the one before if that ran to the end). Each a line
    /// to stroke, or (none long) a dot `thick` wide to fill, `true`; in
    /// points, `scale` pixels each.
    fn dashed(&self, pattern: [f32; 2], thick: f32, scale: f32) -> Option<(Path, bool)> {
        let mut path = Path::builder();
        let length = self.length();
        let dots = pattern[0] <= 0.;
        let mut dash = |from: f32, to: f32, start: bool| {
            let (from, to) = (from.max(0.), to.min(length));
            if from > to || self.chords.is_empty() {
                return;
            }
            let ((a, t0), (b, t1)) = (self.find(from), self.find(to));
            let (x, y) = self.pieces[a].at(t0);
            if dots {
                let r = thick / 2.;
                path.ellipse(Rect::new(
                    (x - r) / scale,
                    (y - r) / scale,
                    thick / scale,
                    thick / scale,
                ));
                return;
            }
            if start {
                path.move_to(x / scale, y / scale);
            }
            if a == b {
                if t1 > t0 {
                    self.pieces[a].part(&mut path, t0, t1, scale);
                }
                return;
            }
            self.pieces[a].part(&mut path, t0, 1., scale);
            for piece in &self.pieces[a + 1..b] {
                piece.part(&mut path, 0., 1., scale);
            }
            if t1 > 0. {
                self.pieces[b].part(&mut path, 0., t1, scale);
            }
        };
        // (Capped: a huge box's stays finite.)
        let (mut distance, mut on, mut first, mut added) = (0_f64, true, true, false);
        let mut steps = 0;
        while distance < f64::from(length) && steps < 8192 {
            let long = f64::from(pattern[usize::from(!on)]);
            added = false;
            if on && !first {
                added = true;
                dash(distance as f32, (distance + long) as f32, true);
            }
            (distance, on, first, steps) = (distance + long, !on, false, steps + 1);
        }
        dash(0., pattern[0], !added);
        Some((path.build().ok()?, dots))
    }
}
/// Skia's `SkContourMeasure` parameters: in 2³⁰ths.
const MAX_T: i32 = 0x3FFF_FFFF;
fn t_value(t: i32) -> f32 {
    t as f32 * (1. / MAX_T as f32)
}
/// A border's CSS dashes or dots (`dotted`), `width` wide at most round
/// `outer` (its corners `radius`, on `curve`), in `color`, as Blink paints
/// them at `scale` (`BoxBorderPainter`): in whole device pixels, as an
/// outline's are (`square_outline`, `rounded_outline`), the rounded ones
/// cut to the border's `ring`.
fn css_line(
    canvas: &mut Canvas,
    ring: Path,
    (outer, radius): (Rect, [(f32, f32); 4]),
    curve: CornerCurve,
    (width, dotted, color): (f32, bool, zgx::scene::Color),
    scale: f32,
) {
    let thick = (width * scale).round().max(1.);
    let dash = (!dotted).then(|| BorderStyle::dash_ratio(thick));
    if radius.iter().all(|&(x, y)| x <= 0. && y <= 0.) {
        if let Some(lines) = square_outline(outer, thick, dash, scale) {
            canvas.fill(lines, color);
        }
        return;
    }
    let line = rounded_outline(outer, (radius, curve), thick, dash, scale);
    rounded_line(canvas, ring, line, color);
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
    outline_canvas_at(style, outline, outline_style, (width, height), 1.)
}
/// `outline_canvas` for drawing at `scale` device pixels a point: a square
/// one's dashes or CSS's dots (`BorderStyle::DOTTED`) laid out in device
/// pixels, as Blink lays them (`square_outline`).
pub(crate) fn outline_canvas_at(
    style: &QuadStyle,
    outline: &zgx::scene::Outline,
    outline_style: BorderStyle,
    (width, height): (f32, f32),
    scale: f32,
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
    // Dashes, or CSS's dots, laid out as Blink lays them, in device pixels,
    // its width whole too.
    let blink = match outline_style {
        // CSS's dashes, in its ratio for the width on screen.
        BorderStyle::CssDashed => Some(Some(BorderStyle::dash_ratio(
            (outline.width * scale).round().max(1.),
        ))),
        BorderStyle::Dashed { length, gap } => match (length > 0., gap > 0.) {
            (true, true) => Some(Some((length * scale, gap * scale))),
            (false, false) => Some(None),
            _ => None,
        },
        _ => None,
    };
    let w = match blink {
        Some(_) => (outline.width * scale).round().max(1.) / scale,
        None => outline.width,
    };
    let w = w.min(outer.width / 2.).min(outer.height / 2.);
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
    if let Some(dash) = blink {
        let width = (w * scale).round();
        if corners.iter().all(|c| c.0 <= 0.) {
            if let Some(lines) = square_outline(outer, width, dash, scale) {
                canvas.fill(lines, outline.color);
            }
        } else {
            let corners = (corners, CornerCurve::Circular);
            let line = rounded_outline(outer, corners, width, dash, scale);
            rounded_line(&mut canvas, ring.build().unwrap(), line, outline.color);
        }
        return Ok(canvas);
    }
    if relief(outline_style) {
        // Blink paints a box's outline as a border of its style.
        let frame = (rounded as Shape, (outer, corners));
        let line = (outline_style, outline.color);
        css_relief(&mut canvas, frame, [w; 4], line, scale);
        return Ok(canvas);
    }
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
/// The texels each way of each corner of a shadow's corner tile
/// (`shadow_tile`), from four sigmas outside the corner's sides to its
/// radius and four sigmas in, as far apart as what they hold allows: a
/// tile holds what its distance's blur (`shadow_coverage`, which draw.wgsl
/// works out at each pixel) leaves out, small and smooth round a corner
/// much rounder than its blur. So a sixth of a sigma apart where the least
/// radius is under 1.25 sigmas (or where the tile holds its cover:
/// `shadow_tile_holds_cover`), a quarter under two, a third under four,
/// else a half: bilinear between them within half a level (a corner 16 px
/// round blurred σ 8 takes 32 texels a side, not 128, a fifteenth of a
/// frame's new tiles). A multiple of 8, from 16; none past 128, where the
/// shadow is drawn by its distance's blur alone (within a level there), or
/// for a box `width` by `height` of nothing.
#[doc(hidden)]
pub fn shadow_tile_side(corners: [f32; 4], sigma: f32, width: f32, height: f32) -> Option<u32> {
    let radius = corners.into_iter().fold(0., f32::max);
    // (Written so a NaN fits nothing.)
    let sized = width > 0. && height > 0.;
    if sigma.is_nan() || sigma <= 0. || !radius.is_finite() || !sized {
        return None;
    }
    let round = corners.into_iter().fold(f32::INFINITY, f32::min) / sigma;
    let per_sigma = match round < 1.25 || shadow_tile_holds_cover(corners, sigma, width, height) {
        true => 6.,
        false if round < 2. => 4.,
        false if round < 4. => 3.,
        false => 2.,
    };
    let spacings = per_sigma * (radius + 8. * sigma) / sigma;
    let side = ((spacings + 1.) / 8.).ceil().max(2.) * 8.;
    (side <= 128.).then_some(side as u32)
}

/// Whether a shadow's tile holds its cover itself, not what its distance's
/// blur leaves out: where a corner is less round than a sigma, or its box
/// `width` by `height` is under six sigmas across (`shadow_tile_whole`).
/// The distance turns there (along the corner's diagonal, the box's
/// middle) where its blur is still steep, and bilinear reads across that
/// bend came out up to 5 levels off. draw.wgsl knows it by its quad's
/// `options.w`, 2.
#[doc(hidden)]
pub fn shadow_tile_holds_cover(corners: [f32; 4], sigma: f32, width: f32, height: f32) -> bool {
    let least = corners.into_iter().fold(f32::INFINITY, f32::min);
    least < sigma
        || shadow_tile_small(corners, sigma, width, height) && width.min(height) < 6. * sigma
}

/// How far `into` (into the box from a corner's two sides) lies from the
/// box rounded there by `radius`, as draw.wgsl's shadow works it out:
/// negative inside.
fn corner_distance(into: (f32, f32), radius: f32) -> f32 {
    let (qx, qy) = (radius - into.0, radius - into.1);
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - radius
}

/// A tile's texel: `cover` less its distance's blur there, which draw.wgsl
/// adds back, in 65,535ths a half up (a half added and cut off).
fn tile_value(cover: f32, into: (f32, f32), radius: f32, sigma: f32) -> u16 {
    let blur = shadow_coverage(corner_distance(into, radius), sigma);
    ((cover - blur + 0.5).clamp(0., 1.) * 65535. + 0.5) as u16
}

/// A shadow's corner tile: for each corner (top left, top right, bottom
/// right, bottom left; at 0 0, `side` 0, `side` `side` and 0 `side`), its
/// box blurred there, `side` by `side`, from four sigmas outside its two
/// sides to its radius and four sigmas in (texel centres at both ends), in
/// 65,535ths: each side's blurred edge, ½(1 + erf), across times down,
/// less the square the corner's curve cuts away blurred (`notch`), less
/// its distance's blur (`tile_value`: draw.wgsl adds that back). Past it,
/// the tile's last texels hold the blur along a side. It depends on the
/// corners and the blur alone, not the box: computed once (erf to 1.5e-7),
/// read for every pixel of every box with those corners near enough to
/// them. Symmetric, so half of each is worked out, and a corner like one
/// before it copies it. A box too small for that has `shadow_tile_whole`.
#[doc(hidden)]
pub fn shadow_tile(corners: [f32; 4], sigma: f32, side: u32) -> Vec<u16> {
    let n = side as usize;
    let across = std::f32::consts::FRAC_1_SQRT_2 / sigma;
    let holds_cover = corners.into_iter().fold(f32::INFINITY, f32::min) < sigma;
    // Each distinct radius's quadrant, the half at and below its diagonal
    // (row by row, `i <= j`): the other half mirrors it.
    let mut halves: Vec<(f32, Vec<u16>)> = Vec::new();
    let quadrant: [usize; 4] = corners.map(|radius| {
        if let Some(k) = halves.iter().position(|(r, _)| *r == radius) {
            return k;
        }
        let step = (radius + 8. * sigma) / (n - 1) as f32;
        let erf: Vec<f32> = (0..n)
            .map(|i| fine_erf((i as f32 * step - 4. * sigma) * across))
            .collect();
        let xs = (0..n).map(|i| i as f32 * step - 4. * sigma).collect();
        let mut notched = Notches::new(radius, sigma, xs, erf.clone());
        let mut half = Vec::with_capacity(n * (n + 1) / 2);
        for j in 0..n {
            let dy = j as f32 * step - 4. * sigma;
            notched.row(dy);
            half.extend((0..=j).map(|i| {
                let blurred = 0.25 * (1. + erf[i]) * (1. + erf[j]) - notched.at(i);
                match holds_cover {
                    true => (blurred.clamp(0., 1.) * 65535. + 0.5) as u16,
                    false => tile_value(blurred, (i as f32 * step - 4. * sigma, dy), radius, sigma),
                }
            }));
        }
        halves.push((radius, half));
        halves.len() - 1
    });
    let texel = |half: &[u16], i: usize, j: usize| match i <= j {
        true => half[j * (j + 1) / 2 + i],
        false => half[i * (i + 1) / 2 + j],
    };
    // Rows top to bottom: corners 0 and 1, then 3 and 2.
    let mut tile = Vec::with_capacity(4 * n * n);
    for (left, right) in [(0, 1), (3, 2)] {
        let (left, right) = (&halves[quadrant[left]].1, &halves[quadrant[right]].1);
        for j in 0..n {
            tile.extend((0..n).map(|i| texel(left, i, j)));
            tile.extend((0..n).map(|i| texel(right, i, j)));
        }
    }
    tile
}

/// A corner's notches blurred (`notch`) on a tile's grid: the notch's rows
/// taken once for the corner, at even steps of u = √y (as `notch` takes
/// them, as finely), each row's blur across worked out once for each column
/// (`erf` of its far end, where it isn't spent), and the Gaussian down once
/// for each row of texels (`row`), over the rows within four sigmas of it.
struct Notches {
    radius: f32,
    sigma: f32,
    /// Each notch row's depth y and width w.
    rows: Vec<(f32, f32)>,
    /// u's step.
    du: f32,
    /// Each column's distance into the box from the corner's side, and its
    /// erf (the blur of that side across).
    xs: Vec<f32>,
    erf: Vec<f32>,
    /// Each column's erf at each row's far end: `columns` by `rows.len()`.
    ends: Vec<f32>,
    /// The current texel row's: its first notch row and their weights.
    first: usize,
    weights: Vec<f32>,
}
impl Notches {
    fn new(radius: f32, sigma: f32, xs: Vec<f32>, erf: Vec<f32>) -> Notches {
        let across = std::f32::consts::FRAC_1_SQRT_2 / sigma;
        let count = match radius > 0. {
            true => ((3. * radius.sqrt() * (2. * radius).sqrt() / sigma).ceil() as usize).max(4),
            false => 0,
        };
        let du = radius.max(0.).sqrt() / count.max(1) as f32;
        let rows: Vec<(f32, f32)> = (0..count)
            .map(|k| {
                let u = du * (k as f32 + 0.5);
                let y = u * u;
                (y, radius - u * (2. * radius - y).max(0.).sqrt())
            })
            .collect();
        let mut ends = Vec::with_capacity(xs.len() * count);
        for &dx in &xs {
            // (A column no notch reaches is never read: `at`.)
            if dx > radius + 4. * sigma || dx < -4. * sigma {
                ends.extend(std::iter::repeat_n(0., count));
                continue;
            }
            ends.extend(rows.iter().map(|&(_, w)| {
                // Spent past 5.5 sigmas either way: erf is ±1 there to
                // single precision.
                let x = (dx - w) * across;
                match x.abs() > 3.9 {
                    true => x.signum(),
                    false => fine_erf(x),
                }
            }));
        }
        Notches {
            radius,
            sigma,
            rows,
            du,
            xs,
            erf,
            ends,
            first: 0,
            weights: Vec::new(),
        }
    }
    /// The texel row `dy` into the box: the Gaussian down at each notch row
    /// within four sigmas of it.
    fn row(&mut self, dy: f32) {
        let (low, high) = (
            (dy - 4. * self.sigma).max(0.),
            (dy + 4. * self.sigma).min(self.radius),
        );
        self.weights.clear();
        if high <= low || self.rows.is_empty() {
            return;
        }
        let last = self.rows.len();
        self.first = ((low.sqrt() / self.du) as usize).min(last);
        let end = ((high.sqrt() / self.du).ceil() as usize).min(last);
        // ½(erf − erf) times the Gaussian down, over σ√(2π), times dy = 2u du.
        // The rows at the window's ends count for their part inside it. Four
        // sigmas, not three: past three the Gaussian still holds 0.27% of
        // the notch, a level where a corner far rounder than its blur meets
        // the blur's far side.
        let scale = 0.5 / (self.sigma * 2.506_628_3);
        let (sigma, du) = (self.sigma, self.du);
        let (from, to) = (low.sqrt(), high.sqrt());
        self.weights.extend((self.first..end).map(|k| {
            let a = (du * k as f32).max(from);
            let b = (du * (k + 1) as f32).min(to);
            let u = 0.5 * (a + b);
            let t = (dy - u * u) / sigma;
            (-0.5 * t * t).exp() * 2. * u * (b - a).max(0.) * scale
        }));
    }
    /// The notch blurred at column `i`, in the row last given to `row`.
    #[inline(always)]
    fn at(&self, i: usize) -> f32 {
        let dx = self.xs[i];
        if self.weights.is_empty() || dx > self.radius + 4. * self.sigma || dx < -4. * self.sigma {
            return 0.;
        }
        let side = self.erf[i];
        let ends = &self.ends[i * self.rows.len() + self.first..];
        (self.weights.iter().zip(ends))
            .map(|(weight, end)| weight * (side - end))
            .sum()
    }
}

/// Whether a shadow's box `width` by `height` is too small for one corner's
/// tile to hold its blur alone: a farther side's blur or another corner
/// reaches a point the tile is read for (within half the box of the
/// corner). Its cover is then every side's blur and every corner's tile
/// together (`shadow_tiled`).
#[doc(hidden)]
pub fn shadow_tile_small(corners: [f32; 4], sigma: f32, width: f32, height: f32) -> bool {
    let radius = corners.into_iter().fold(0., f32::max);
    let least = 2. * (radius + 3. * sigma).max(4. * sigma);
    !(width >= least && height >= least)
}

/// The box a small shadow's tile (`shadow_tile_whole`) is worked out for:
/// a side as long as a corner's tile wants (`shadow_tile_small`'s least)
/// has its far end out of reach, as a large box's corner tile has. Boxes
/// of one height and any width (a row of buttons, chips) then share a
/// tile, not one each: a list of them would want new tiles frame after
/// frame, past what a frame may build.
#[doc(hidden)]
pub fn shadow_tile_extent(corners: [f32; 4], sigma: f32, width: f32, height: f32) -> (f32, f32) {
    let radius = corners.into_iter().fold(0., f32::max);
    let least = 2. * (radius + 3. * sigma).max(4. * sigma);
    // Past every column and row a tile holds by more than erf's reach
    // (3.9 of `across`: 5.6 sigmas), its far side's notches none.
    let far = 2. * (radius + 8. * sigma);
    let extent = |s: f32| if s >= least { far } else { s };
    (extent(width), extent(height))
}

/// A shadow's corner tile for a box `width` by `height` too small for
/// `shadow_tile`'s (`shadow_tile_small`): laid out and read as that one is,
/// each corner's texels the whole box's cover there, as `shadow_tiled`
/// works it out: every side's blur, less every rounded corner's notch,
/// worked out on these texels from that corner's own sides (`Notches`: no
/// tile of notches read between). A corner reads it no farther than halfway across the box (and
/// a texel past, bilinear), so only those texels are worked out; past its
/// span (its radius and four sigmas) the read clamps, where the near side's
/// blur and notch are spent and the far side is no nearer, so draw.wgsl's
/// read draws it as it is. Four equal corners mirror one another: one is
/// worked out.
#[doc(hidden)]
pub fn shadow_tile_whole(
    corners: [f32; 4],
    sigma: f32,
    side: u32,
    width: f32,
    height: f32,
) -> Vec<u16> {
    let n = side as usize;
    let equal = corners.iter().all(|r| *r == corners[0]);
    let across = std::f32::consts::FRAC_1_SQRT_2 / sigma;
    // (A side as long as a corner's tile wants stays one: `shadow_tile_extent`.)
    let holds_cover = shadow_tile_holds_cover(corners, sigma, width, height);
    // Each corner's texels that are read, `columns` by `rows` of them.
    let quadrant = |k: usize| -> (usize, Vec<u16>) {
        let radius = corners[k];
        let step = (radius + 8. * sigma) / (n - 1) as f32;
        let reach = |half: f32| (((half + 4. * sigma) / step).ceil() as usize + 2).min(n);
        let (columns, rows) = (reach(width * 0.5), reach(height * 0.5));
        // Into the box from corner `k`'s two sides, at each column and row.
        let xs: Vec<f32> = (0..columns).map(|i| i as f32 * step - 4. * sigma).collect();
        let ys: Vec<f32> = (0..rows).map(|j| j as f32 * step - 4. * sigma).collect();
        // Each column's blur across, both sides; each row's down.
        let both = |at: &[f32], extent: f32| -> Vec<f32> {
            (at.iter())
                .map(|d| fine_erf(d * across) + fine_erf((extent - d) * across))
                .collect()
        };
        let (sides_x, sides_y) = (both(&xs, width), both(&ys, height));
        // Each rounded corner's notch, from its own sides: a corner on
        // `k`'s left or right side the same as `k`'s, else across the box.
        let left = |c: usize| c == 0 || c == 3;
        let top = |c: usize| c <= 1;
        let mut notches: Vec<(Notches, bool)> = (0..4)
            .filter(|&c| corners[c] > 0.)
            .map(|c| {
                let near_x = left(c) == left(k);
                let xs: Vec<f32> = match near_x {
                    true => xs.clone(),
                    false => xs.iter().map(|x| width - x).collect(),
                };
                let erf = xs.iter().map(|x| fine_erf(x * across)).collect();
                (Notches::new(corners[c], sigma, xs, erf), top(c) == top(k))
            })
            .collect();
        let mut texels = Vec::with_capacity(columns * rows);
        for (j, &dy) in ys.iter().enumerate() {
            for (notch, near_y) in &mut notches {
                notch.row(if *near_y { dy } else { height - dy });
            }
            let side_y = sides_y[j];
            texels.extend(sides_x.iter().enumerate().map(|(i, side_x)| {
                let mut cover = 0.25 * side_x * side_y;
                for (notch, _) in &notches {
                    cover -= notch.at(i);
                }
                match holds_cover {
                    true => (cover.clamp(0., 1.) * 65535. + 0.5) as u16,
                    false => tile_value(cover, (xs[i], dy), radius, sigma),
                }
            }));
        }
        (columns, texels)
    };
    // Four equal corners mirror one another: one is worked out.
    let quadrants: Vec<(usize, Vec<u16>)> = match equal {
        true => vec![quadrant(0)],
        false => (0..4).map(&quadrant).collect(),
    };
    let of = |k: usize| &quadrants[if equal { 0 } else { k }];
    // Rows top to bottom: corners 0 and 1, then 3 and 2. Texels past those
    // read are never read: 0.
    let mut tile = Vec::with_capacity(4 * n * n);
    for (left, right) in [(0, 1), (3, 2)] {
        for j in 0..n {
            for &(columns, ref texels) in [of(left), of(right)] {
                let row = texels.get(j * columns..(j + 1) * columns).unwrap_or(&[]);
                tile.extend_from_slice(row);
                tile.extend(std::iter::repeat_n(0, n - row.len()));
            }
        }
    }
    tile
}

/// A box shadow's cover at `at`: its box `core` blurred by a Gaussian of
/// `sigma`, as Chrome's is: its distance's blur (`shadow_coverage`) and
/// what the tile of the corner whose quarter of the box it is in holds
/// besides (`shadow_tile_for`, `side` its corners' side), read bilinear,
/// clamped to the tile's edge past it. `corners` as the tile was made for.
/// `draw.wgsl`'s quad shader reads the same.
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
    let k = match (p.0 > 0., p.1 > 0.) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    };
    let into = (half.0 - p.0.abs(), half.1 - p.1.abs());
    let held = tile_texel(tile, side, k, corners[k], sigma, into);
    match shadow_tile_holds_cover(corners, sigma, core.width, core.height) {
        true => held,
        false => held - 0.5 + shadow_coverage(corner_distance(into, corners[k]), sigma),
    }
}

/// A shadow's corner tile for its box `width` by `height` (`shadow_tile`,
/// or for a box too small for one, `shadow_tile_whole`), as the GPU's
/// atlas holds it.
#[doc(hidden)]
pub fn shadow_tile_for(
    corners: [f32; 4],
    sigma: f32,
    side: u32,
    width: f32,
    height: f32,
) -> Vec<u16> {
    match shadow_tile_small(corners, sigma, width, height) {
        false => shadow_tile(corners, sigma, side),
        true => {
            let (width, height) = shadow_tile_extent(corners, sigma, width, height);
            shadow_tile_whole(corners, sigma, side, width, height)
        }
    }
}

/// Corner `k`'s tile (of radius `radius`) read bilinear at `into`, into the
/// box from the corner's two sides, clamped to the tile.
fn tile_texel(tile: &[u16], side: u32, k: usize, radius: f32, sigma: f32, into: (f32, f32)) -> f32 {
    let n = side as usize;
    let last = (n - 1) as f32;
    // From four sigmas outside the corner's sides.
    let span = radius + 8. * sigma;
    let u = ((into.0 + 4. * sigma) / span).clamp(0., 1.) * last;
    let v = ((into.1 + 4. * sigma) / span).clamp(0., 1.) * last;
    let (i, j) = ((u as usize).min(n - 2), (v as usize).min(n - 2));
    let (fu, fv) = (u - i as f32, v - j as f32);
    let origin = [(0, 0), (n, 0), (n, n), (0, n)][k];
    let texel = |i: usize, j: usize| f32::from(tile[(origin.1 + j) * 2 * n + origin.0 + i]);
    let top = texel(i, j) + (texel(i + 1, j) - texel(i, j)) * fu;
    let under = texel(i, j + 1) + (texel(i + 1, j + 1) - texel(i, j + 1)) * fu;
    (top + (under - top) * fv) / 65535.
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
/// its top): twelve to each sigma of u·√(2r), four times `Notches`', for
/// its test to hold it to.
#[cfg(test)]
fn notch(dx: f32, dy: f32, radius: f32, side: f32, sigma: f32) -> f32 {
    let (low, high) = ((dy - 4. * sigma).max(0.), (dy + 4. * sigma).min(radius));
    if radius <= 0. || high <= low || dx > radius + 4. * sigma || dx < -4. * sigma {
        return 0.;
    }
    let (first, last) = (low.sqrt(), high.sqrt());
    let rows = (12. * (last - first) * (2. * radius).sqrt() / sigma)
        .ceil()
        .max(1.);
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
    use super::{Notches, fine_erf, notch, shadow_coverage};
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

    /// A tile's notches, worked out a row at a time (`Notches`), are each
    /// the notch worked out alone (`notch`).
    #[test]
    fn a_tiles_notches_are_each_worked_out_alone() {
        // `Notches` (a tile's rows of notch at once) against `notch` (one
        // point's, four times as fine): within a fifth of a level (of 255)
        // everywhere. (They differ where the Gaussian is cut off, three
        // sigmas away: `notch` exactly there, `Notches` at a row's middle.
        // A tile against the exact blur: `a_shadow_read_from_...`.)
        for (radius, sigma) in [(4., 2.), (12., 4.), (41., 20.), (60., 3.), (2., 10.)] {
            let n = 64;
            let step = (radius + 8. * sigma) / (n - 1) as f32;
            let across = std::f32::consts::FRAC_1_SQRT_2 / sigma;
            let erf: Vec<f32> = (0..n)
                .map(|i| fine_erf((i as f32 * step - 4. * sigma) * across))
                .collect();
            let xs = (0..n).map(|i| i as f32 * step - 4. * sigma).collect();
            let mut notches = Notches::new(radius, sigma, xs, erf.clone());
            let mut worst = 0f32;
            for j in 0..n {
                let dy = j as f32 * step - 4. * sigma;
                notches.row(dy);
                for (i, &side) in erf.iter().enumerate() {
                    let dx = i as f32 * step - 4. * sigma;
                    let alone = notch(dx, dy, radius, side, sigma);
                    worst = worst.max((notches.at(i) - alone).abs());
                }
            }
            assert!(
                worst * 255. < 0.2,
                "r {radius} σ {sigma}: {:.3} of a level",
                worst * 255.
            );
        }
    }

    /// A box's shadow read from its corners' tile is its rounded box
    /// blurred, within 0.6 of a level: around each corner (rounded, square
    /// and each its own), along its sides and across the box, in boxes
    /// large and as small as hold a tile, where a farther side's blur and
    /// the other corners come nearest; and in boxes smaller, read from all
    /// four corners' tiles: a circle as wide as four sigmas, a box narrow
    /// and tall, one smaller than its blur.
    #[test]
    fn a_shadow_read_from_its_corner_tile_is_its_box_blurred() {
        use super::{
            shadow_tile_corners, shadow_tile_for, shadow_tile_side, shadow_tile_small, shadow_tiled,
        };
        enum Size {
            Large,
            Least,
            Small(f32, f32),
        }
        for (corners, sigma, size) in [
            ([12.; 4], 8., Size::Large),
            ([0.; 4], 6., Size::Large),
            ([4., 30., 12., 20.], 10., Size::Large),
            ([8.; 4], 2., Size::Large),
            ([16., 0., 16., 0.], 3., Size::Large),
            ([12.; 4], 15., Size::Least),
            ([35.; 4], 20., Size::Least),
            ([40.; 4], 6., Size::Least),
            ([6., 0., 10., 2.], 9., Size::Least),
            ([41.; 4], 20., Size::Small(82., 82.)),
            ([12.; 4], 15., Size::Small(80., 90.)),
            ([6., 0., 10., 2.], 9., Size::Small(30., 200.)),
            ([4., 20., 0., 8.], 12., Size::Small(60., 40.)),
            ([0.; 4], 6., Size::Small(170., 12.)),
            ([0.; 4], 10., Size::Small(12., 6.)),
            // A 2 px blur round a 10 px corner (64 texels a side, not 128),
            // and a pill 43 px round blurred 16 px (32, not 96).
            ([10.; 4], 1., Size::Large),
            ([43.; 4], 8., Size::Small(96., 86.)),
            ([3.; 4], 1., Size::Large),
            ([20.; 4], 0.5, Size::Large),
            ([8.; 4], 6., Size::Large),
            ([16.; 4], 16., Size::Large),
            ([12.; 4], 10., Size::Large),
            ([13.; 4], 10., Size::Large),
            ([7.; 4], 4., Size::Large),
            ([19.; 4], 10., Size::Large),
        ] {
            let radius = corners.into_iter().fold(0., f32::max);
            let reach = radius + 6. * sigma;
            let least = 2. * (radius + 3. * sigma).max(4. * sigma);
            let (w, h) = match size {
                Size::Least => (least, least + 7.),
                Size::Large => (2. * reach + 40., 2. * reach + 10.),
                Size::Small(w, h) => (w, h),
            };
            let core = Rect::new(0., 0., w, h);
            let corners = shadow_tile_corners(corners, w, h);
            let small = matches!(size, Size::Small(..));
            assert_eq!(shadow_tile_small(corners, sigma, w, h), small, "{w}x{h}");
            let side = shadow_tile_side(corners, sigma, w, h).expect("a tile");
            let tile = shadow_tile_for(corners, sigma, side, w, h);
            let check = |at: (f32, f32)| {
                let got = shadow_tiled(&tile, side, at, core, corners, sigma);
                let want = exact(at, core, corners, sigma);
                assert!(
                    (got - want).abs() < 0.6 / 255.,
                    "{corners:?} sigma {sigma} {w}x{h} at {at:?}: {got} for {want}"
                );
            };
            for step in 0..=24 {
                let t = step as f32 / 24. * (reach + sigma) - 4. * sigma;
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
                    check(at);
                }
            }
            for row in 0..=12 {
                for column in 0..=12 {
                    let at = |i: i32, size: f32| -4. * sigma + i as f32 / 12. * (size + 8. * sigma);
                    check((at(column, w), at(row, h)));
                }
            }
        }
        // A corner too round for its blur, or no box: no tile.
        assert_eq!(shadow_tile_side([120.; 4], 2., 400., 400.), None);
        assert_eq!(shadow_tile_side([12.; 4], 8., 0., 400.), None);
        assert_eq!(shadow_tile_side([12.; 4], f32::NAN, 400., 400.), None);
        assert_eq!(shadow_tile_side([12.; 4], 8., f32::NAN, 400.), None);
    }
}
#[cfg(test)]
mod spaced_tests {
    use super::spaced;
    use std::sync::Arc;
    /// A spaced border image's tile, its copy 6 points and its period 6.25
    /// at 1x: 7 whole pixels (Skia's picture shader rounds the tile up),
    /// the copy stretched with it to 6.72, so its last column is partly
    /// covered and the one after it clear.
    #[test]
    fn a_spaced_tile_lies_on_whole_pixels_its_copy_stretched() {
        let green = [0, 255, 0, 255].repeat(4);
        let piece = Arc::new(zgx::image::ImageData::new(2, 2, green).unwrap());
        let tile = spaced(&piece, (6., 6.), (6.25, 6.), 1.).unwrap().unwrap();
        assert_eq!((tile.width(), tile.height()), (7, 6));
        let alpha = |x: usize| tile.pixels()[x * 4 + 3];
        assert_eq!(alpha(5), 255, "the copy, stretched past 6");
        assert!(
            (100..255).contains(&alpha(6)),
            "its edge, partly: {}",
            alpha(6)
        );
        let tall = spaced(&piece, (6., 6.), (6.25, 6.), 2.).unwrap().unwrap();
        assert_eq!((tall.width(), tall.height()), (13, 12), "13 pixels at 2x");
    }
}
#[cfg(test)]
mod bleed_tests {
    use super::canvas_on;
    use std::sync::Arc;
    use zgx::{
        canvas::GradientStop,
        decoration::{Background, CornerCurve, Decoration},
        scene::{Color, QuadStyle},
    };
    /// A 160 by 45 box rounded 22 with a border of `border` 12 wide over a
    /// gradient from green at the top to near black, at 1x: per row of its
    /// top left corner, the colour (straight) of its partly covered pixels
    /// on the box's edge against the border's own in the middle of the row.
    fn corner_edge(border: Color) -> Vec<(i32, i32)> {
        let stops = vec![
            GradientStop {
                offset: 0.,
                color: Color(34, 197, 94, 255),
            },
            GradientStop {
                offset: 1.,
                color: Color(17, 24, 39, 255),
            },
        ];
        let style = QuadStyle {
            radius: 22.,
            border_width: 12.,
            border_color: border,
            decoration: Some(Arc::new(Decoration {
                background: Some(Background::Linear {
                    angle: std::f32::consts::FRAC_PI_2,
                    stops: stops.into(),
                }),
                ..Default::default()
            })),
            ..Default::default()
        };
        let canvas = canvas_on(&style, CornerCurve::Circular, 160., 45., 1., None, None).unwrap();
        let image = crate::canvas::rasterize(&canvas, 160., 45., 1.).unwrap();
        let at = |x: usize, y: usize| {
            let i = (y * 160 + x) * 4;
            let p = &image.pixels()[i..i + 4];
            (i32::from(p[1]), i32::from(p[3]))
        };
        let mut seen = Vec::new();
        for y in 0..12 {
            let (ring, _) = at(40, y);
            for x in 0..22 {
                let (green, alpha) = at(x, y);
                if (40..215).contains(&alpha) && (x + y) < 22 {
                    seen.push((green, ring));
                }
            }
        }
        seen
    }
    /// A border round a rounded box cuts the background at the box's edge
    /// once, as Chrome's does: none of the gradient shows past the border's
    /// edge, which is the border's colour, only partly covering, there.
    #[test]
    fn a_rounded_border_cuts_its_background_once() {
        for border in [Color(255, 255, 255, 120), Color(37, 99, 235, 255)] {
            let seen = corner_edge(border);
            assert!(seen.len() > 6, "{border:?}: {seen:?}");
            for (green, ring) in seen {
                assert!(
                    (green - ring).abs() <= 3,
                    "{border:?}: the edge {green} not the border's {ring}"
                );
            }
        }
    }
}
