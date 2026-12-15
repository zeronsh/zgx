// Copyright 2019 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::render::Context;

pub fn render(
    path: &usvg::Path,
    blend_mode: tiny_skia::BlendMode,
    ctx: &Context,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) {
    if !path.is_visible() {
        return;
    }

    if path.paint_order() == usvg::PaintOrder::FillAndStroke {
        fill_path(path, blend_mode, ctx, transform, pixmap);
        stroke_path(path, blend_mode, ctx, transform, pixmap);
    } else {
        stroke_path(path, blend_mode, ctx, transform, pixmap);
        fill_path(path, blend_mode, ctx, transform, pixmap);
    }
}

pub fn fill_path(
    path: &usvg::Path,
    blend_mode: tiny_skia::BlendMode,
    ctx: &Context,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) -> Option<()> {
    let fill = path.fill()?;

    // Horizontal and vertical lines cannot be filled. Skip.
    if path.data().bounds().width() == 0.0 || path.data().bounds().height() == 0.0 {
        return None;
    }

    let rule = match fill.rule() {
        usvg::FillRule::NonZero => tiny_skia::FillRule::Winding,
        usvg::FillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
    };

    let anti_alias = path.rendering_mode().use_shape_antialiasing();
    // zgx: a gradient dithered as Chrome's, where the path covers.
    if blend_mode == tiny_skia::BlendMode::SourceOver
        && draw_dithered(
            fill.paint(),
            fill.opacity(),
            path.data().bounds(),
            transform,
            anti_alias,
            pixmap,
            // (Its coverage the host's, where it has a raster of its own.)
            |into, shape, ts| {
                let fill = crate::coverage::Shape::Fill(rule);
                if !crate::coverage::draw(path.data(), fill, path.outline(), shape, ts, into) {
                    into.fill_path(path.data(), shape, rule, ts, None);
                }
            },
        )
        .is_some()
    {
        return Some(());
    }

    let pattern_pixmap;
    let mut paint = tiny_skia::Paint::default();
    match fill.paint() {
        usvg::Paint::Color(c) => {
            paint.set_color_rgba8(c.red, c.green, c.blue, fill.opacity().to_u8());
        }
        usvg::Paint::LinearGradient(lg) => {
            paint.shader = convert_linear_gradient(lg, fill.opacity())?;
        }
        usvg::Paint::RadialGradient(rg) => {
            paint.shader = convert_radial_gradient(rg, fill.opacity())?;
        }
        usvg::Paint::Pattern(pattern) => {
            let (patt_pix, patt_ts) = render_pattern_pixmap(pattern, ctx, transform)?;

            pattern_pixmap = patt_pix;
            paint.shader = tiny_skia::Pattern::new(
                pattern_pixmap.as_ref(),
                tiny_skia::SpreadMode::Repeat,
                // zgx: bilinear, as Chrome samples a pattern's tile (upstream: bicubic).
                tiny_skia::FilterQuality::Bilinear,
                fill.opacity().get(),
                patt_ts,
            );
        }
    }
    paint.anti_alias = anti_alias;
    paint.blend_mode = blend_mode;

    // zgx: the host's coverage, where it has a raster of its own.
    let shape = crate::coverage::Shape::Fill(rule);
    if crate::coverage::draw(
        path.data(),
        shape,
        path.outline(),
        &paint,
        transform,
        pixmap,
    ) {
        return Some(());
    }
    pixmap.fill_path(path.data(), &paint, rule, transform, None);
    Some(())
}

fn stroke_path(
    path: &usvg::Path,
    blend_mode: tiny_skia::BlendMode,
    ctx: &Context,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) -> Option<()> {
    let stroke = path.stroke()?;
    let anti_alias = path.rendering_mode().use_shape_antialiasing();
    // zgx: a gradient dithered as Chrome's, where the stroke covers. Not a
    // non-scaling stroke's, whose paint moves with it.
    if blend_mode == tiny_skia::BlendMode::SourceOver
        && !stroke.is_non_scaling()
        && dithered_stroke(path, stroke, transform, anti_alias, pixmap).is_some()
    {
        return Some(());
    }
    let pattern_pixmap;
    let mut paint = tiny_skia::Paint::default();
    match stroke.paint() {
        usvg::Paint::Color(c) => {
            paint.set_color_rgba8(c.red, c.green, c.blue, stroke.opacity().to_u8());
        }
        usvg::Paint::LinearGradient(lg) => {
            paint.shader = convert_linear_gradient(lg, stroke.opacity())?;
        }
        usvg::Paint::RadialGradient(rg) => {
            paint.shader = convert_radial_gradient(rg, stroke.opacity())?;
        }
        usvg::Paint::Pattern(pattern) => {
            let (patt_pix, patt_ts) = render_pattern_pixmap(pattern, ctx, transform)?;

            pattern_pixmap = patt_pix;
            paint.shader = tiny_skia::Pattern::new(
                pattern_pixmap.as_ref(),
                tiny_skia::SpreadMode::Repeat,
                // zgx: bilinear, as for a fill.
                tiny_skia::FilterQuality::Bilinear,
                stroke.opacity().get(),
                patt_ts,
            );
        }
    }
    paint.anti_alias = anti_alias;
    paint.blend_mode = blend_mode;

    // zgx: `vector-effect: non-scaling-stroke`: stroked where the document's
    // viewport is (the transform `render` was given), in the lengths it was
    // given, as Chrome strokes it.
    if stroke.is_non_scaling() {
        return non_scaling_stroke(path, stroke, paint, transform, pixmap);
    }

    let dash = stroke.dasharray().map(|d| (d, stroke.dashoffset()));
    let stroke = stroke.to_tiny_skia();
    // zgx: the host's coverage, where it has a raster of its own.
    let shape = crate::coverage::Shape::Stroke(&stroke, dash.filter(|_| stroke.dash.is_some()));
    if crate::coverage::draw(
        path.data(),
        shape,
        path.outline(),
        &paint,
        transform,
        pixmap,
    ) {
        return Some(());
    }
    pixmap.stroke_path(path.data(), &paint, &stroke, transform, None);

    Some(())
}

/// zgx: `path`'s `stroke` drawn in device space: the path moved there by
/// `transform`, and the stroke's lengths scaled by the viewport's transform
/// alone (`transform` without the path's own).
fn non_scaling_stroke(
    path: &usvg::Path,
    stroke: &usvg::Stroke,
    mut paint: tiny_skia::Paint,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) -> Option<()> {
    let viewport = transform.pre_concat(path.abs_transform().invert()?);
    let scale = (viewport.sx * viewport.sy - viewport.kx * viewport.ky)
        .abs()
        .sqrt();
    let mut device = stroke.to_tiny_skia();
    device.width *= scale;
    let dashes: Option<Vec<f32>> = stroke
        .dasharray()
        .map(|d| d.iter().map(|d| d * scale).collect());
    if let Some(dashes) = &dashes {
        device.dash = tiny_skia::StrokeDash::new(dashes.clone(), stroke.dashoffset() * scale);
    }
    let data = path.data().clone().transform(transform)?;
    // Its paint was placed in the path's space.
    paint.shader.transform(transform);
    // zgx: the host's coverage, where it has a raster of its own.
    let dash = dashes.as_deref().map(|d| (d, stroke.dashoffset() * scale));
    let shape = crate::coverage::Shape::Stroke(&device, dash.filter(|_| device.dash.is_some()));
    // Blink strokes it through a path moved to the viewport: an oval or a
    // rounded rect no longer.
    let outline = usvg::Outline::Path;
    let identity = tiny_skia::Transform::identity();
    if crate::coverage::draw(&data, shape, outline, &paint, identity, pixmap) {
        return Some(());
    }
    pixmap.stroke_path(
        &data,
        &paint,
        &device,
        tiny_skia::Transform::identity(),
        None,
    );
    Some(())
}

fn convert_linear_gradient(
    gradient: &usvg::LinearGradient,
    opacity: usvg::Opacity,
) -> Option<tiny_skia::Shader<'_>> {
    let (mode, points) = convert_base_gradient(gradient, opacity)?;

    let shader = tiny_skia::LinearGradient::new(
        (gradient.x1(), gradient.y1()).into(),
        (gradient.x2(), gradient.y2()).into(),
        points,
        mode,
        gradient.transform(),
    )?;

    Some(shader)
}

fn convert_radial_gradient(
    gradient: &usvg::RadialGradient,
    opacity: usvg::Opacity,
) -> Option<tiny_skia::Shader<'_>> {
    let (mode, points) = convert_base_gradient(gradient, opacity)?;

    let shader = tiny_skia::RadialGradient::new(
        (gradient.fx(), gradient.fy()).into(),
        gradient.fr().get(),
        (gradient.cx(), gradient.cy()).into(),
        gradient.r().get(),
        points,
        mode,
        gradient.transform(),
    )?;

    Some(shader)
}

fn convert_base_gradient(
    gradient: &usvg::BaseGradient,
    opacity: usvg::Opacity,
) -> Option<(tiny_skia::SpreadMode, Vec<tiny_skia::GradientStop>)> {
    let (mode, points) = base_stops(gradient, opacity);
    let points = points
        .into_iter()
        .map(|(offset, color)| tiny_skia::GradientStop::new(offset, color))
        .collect();

    Some((mode, points))
}

/// zgx: `stroke`, a gradient's, drawn dithered (`draw_dithered`) where
/// tiny-skia's `stroke_path` covers: its outline made as that makes it
/// (dashed, then stroked) and filled within its own bounds. A stroke thin
/// enough to be a hairline there is drawn so, within the path's bounds and
/// as far out as a join or a cap reaches. `None` where it isn't drawn so.
fn dithered_stroke(
    path: &usvg::Path,
    stroke: &usvg::Stroke,
    transform: tiny_skia::Transform,
    anti_alias: bool,
    pixmap: &mut tiny_skia::PixmapMut,
) -> Option<()> {
    if !matches!(
        stroke.paint(),
        usvg::Paint::LinearGradient(_) | usvg::Paint::RadialGradient(_)
    ) || crate::dither::origin().is_none()
    {
        return None;
    }
    let lines = stroke.to_tiny_skia();
    let dash = stroke.dasharray().map(|d| (d, stroke.dashoffset()));
    if hairline(lines.width, anti_alias, transform) {
        let reach = lines.width / 2.
            * match lines.line_join {
                tiny_skia::LineJoin::Miter | tiny_skia::LineJoin::MiterClip => {
                    lines.miter_limit.max(std::f32::consts::SQRT_2)
                }
                tiny_skia::LineJoin::Round | tiny_skia::LineJoin::Bevel => std::f32::consts::SQRT_2,
            };
        return draw_dithered(
            stroke.paint(),
            stroke.opacity(),
            path.data().bounds().outset(reach, reach)?,
            transform,
            anti_alias,
            pixmap,
            |into, shape, ts| {
                let lined =
                    crate::coverage::Shape::Stroke(&lines, dash.filter(|_| lines.dash.is_some()));
                if !crate::coverage::draw(path.data(), lined, path.outline(), shape, ts, into) {
                    into.stroke_path(path.data(), shape, &lines, ts, None);
                }
            },
        );
    }
    let scale = tiny_skia::PathStroker::compute_resolution_scale(&transform);
    let dashed;
    let source = match &lines.dash {
        Some(dash) => {
            dashed = path.data().dash(dash, scale)?;
            &dashed
        }
        None => path.data(),
    };
    let outline = source.stroke(&lines, scale)?;
    draw_dithered(
        stroke.paint(),
        stroke.opacity(),
        outline.bounds(),
        transform,
        anti_alias,
        pixmap,
        // (The host strokes the path itself, dashes and all, where it has a
        // raster of its own.)
        |into, shape, ts| {
            let lined =
                crate::coverage::Shape::Stroke(&lines, dash.filter(|_| lines.dash.is_some()));
            if !crate::coverage::draw(path.data(), lined, path.outline(), shape, ts, into) {
                into.fill_path(&outline, shape, tiny_skia::FillRule::Winding, ts, None);
            }
        },
    )
}

/// zgx: whether tiny-skia's `stroke_path` draws a stroke `width` wide under
/// `transform` as a hairline (its `treat_as_hairline`).
fn hairline(width: f32, anti_alias: bool, transform: tiny_skia::Transform) -> bool {
    let fast_len = |x: f32, y: f32| {
        let (x, y) = (x.abs(), y.abs());
        let (long, short) = if x < y { (y, x) } else { (x, y) };
        long + short * 0.5
    };
    width == 0.
        || (anti_alias
            && fast_len(transform.sx * width, transform.ky * width) <= 1.
            && fast_len(transform.kx * width, transform.sy * width) <= 1.)
}

/// zgx: `paint`, a gradient, drawn over `pixmap` dithered as Chrome draws
/// it, while gradients dither (`dither::origin`): `cover` draws the shape
/// opaque (with `shape`, under the transform it is given) into a pixmap of
/// the device pixels `bounds` (in the path's space, drawn under
/// `transform`) reaches, and each pixel it covers is worked out and drawn
/// as much as it covers it (`dither::draw`). `None` where it isn't drawn
/// so (tiny-skia's shader draws it).
fn draw_dithered(
    paint: &usvg::Paint,
    opacity: usvg::Opacity,
    bounds: tiny_skia::Rect,
    transform: tiny_skia::Transform,
    anti_alias: bool,
    pixmap: &mut tiny_skia::PixmapMut,
    cover: impl FnOnce(&mut tiny_skia::PixmapMut, &tiny_skia::Paint, tiny_skia::Transform),
) -> Option<()> {
    let origin = crate::dither::origin()?;
    let (base, geometry, placed): (&usvg::BaseGradient, _, _) = match paint {
        usvg::Paint::LinearGradient(lg) => (
            lg,
            crate::dither::Geometry::Linear {
                x1: lg.x1(),
                y1: lg.y1(),
                x2: lg.x2(),
                y2: lg.y2(),
            },
            lg.transform(),
        ),
        usvg::Paint::RadialGradient(rg) => (
            rg,
            crate::dither::Geometry::Radial {
                fx: rg.fx(),
                fy: rg.fy(),
                fr: rg.fr().get(),
                cx: rg.cx(),
                cy: rg.cy(),
                r: rg.r().get(),
            },
            rg.transform(),
        ),
        _ => return None,
    };
    let to_gradient = transform.pre_concat(placed).invert()?;
    let device = bounds.transform(transform)?;
    // A pixel past its edges, for its anti-aliased ones.
    let x0 = (device.left().floor() as i32 - 1).max(0);
    let y0 = (device.top().floor() as i32 - 1).max(0);
    let x1 = (device.right().ceil() as i32 + 1).min(pixmap.width() as i32);
    let y1 = (device.bottom().ceil() as i32 + 1).min(pixmap.height() as i32);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (spread, stops) = base_stops(base, opacity);
    let stops: Vec<(f32, [f32; 4])> = stops
        .iter()
        .map(|(offset, c)| (*offset, [c.red(), c.green(), c.blue(), c.alpha()]))
        .collect();
    let mut covered = tiny_skia::Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32)?;
    let shape = tiny_skia::Paint {
        anti_alias,
        ..Default::default()
    };
    cover(
        &mut covered.as_mut(),
        &shape,
        transform.post_translate(-x0 as f32, -y0 as f32),
    );
    crate::dither::draw(
        &geometry,
        &stops,
        spread,
        to_gradient,
        (x0, y0),
        &covered,
        origin,
        pixmap,
    )
}

/// A gradient's spread and stops (offset, colour), its `opacity` taken in,
/// and stops between them in sRGB where it mixes in linear RGB.
fn base_stops(
    gradient: &usvg::BaseGradient,
    opacity: usvg::Opacity,
) -> (tiny_skia::SpreadMode, Vec<(f32, tiny_skia::Color)>) {
    let mode = match gradient.spread_method() {
        usvg::SpreadMethod::Pad => tiny_skia::SpreadMode::Pad,
        usvg::SpreadMethod::Reflect => tiny_skia::SpreadMode::Reflect,
        usvg::SpreadMethod::Repeat => tiny_skia::SpreadMode::Repeat,
    };

    let mut points = Vec::with_capacity(gradient.stops().len());
    for stop in gradient.stops() {
        let alpha = stop.opacity() * opacity;
        let color = tiny_skia::Color::from_rgba8(
            stop.color().red,
            stop.color().green,
            stop.color().blue,
            alpha.to_u8(),
        );
        points.push((stop.offset().get(), color));
    }

    if gradient.color_interpolation() == usvg::ColorInterpolation::LinearRGB {
        points = linear_rgb_stops(&points);
    }

    (mode, points)
}

fn linear_rgb_stops(stops: &[(f32, tiny_skia::Color)]) -> Vec<(f32, tiny_skia::Color)> {
    const MAX_DEPTH: u8 = 8;
    const TOLERANCE: f32 = 0.5 / 255.0;

    type Rgba = [f32; 4];

    fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }

    fn to_linear(c: Rgba) -> Rgba {
        let f = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        [f(c[0]), f(c[1]), f(c[2]), c[3]]
    }

    fn to_srgb(c: Rgba) -> Rgba {
        let f = |v: f32| {
            if v <= 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            }
        };
        [f(c[0]), f(c[1]), f(c[2]), c[3]]
    }

    fn split(
        (a, b): (Rgba, Rgba),
        (pos_a, pos_b): (f32, f32),
        (t0, c0): (f32, Rgba),
        (t1, c1): (f32, Rgba),
        depth: u8,
        out: &mut Vec<(f32, tiny_skia::Color)>,
    ) {
        let t = (t0 + t1) / 2.0;
        let exact = to_srgb(mix(a, b, t));
        let approx = mix(c0, c1, 0.5);
        let close = (0..3).all(|i| (exact[i] - approx[i]).abs() <= TOLERANCE);
        if close || depth == MAX_DEPTH {
            return;
        }

        split((a, b), (pos_a, pos_b), (t0, c0), (t, exact), depth + 1, out);
        if let Some(color) = tiny_skia::Color::from_rgba(exact[0], exact[1], exact[2], exact[3]) {
            out.push((pos_a + (pos_b - pos_a) * t, color));
        }
        split((a, b), (pos_a, pos_b), (t, exact), (t1, c1), depth + 1, out);
    }

    let rgba = |c: tiny_skia::Color| [c.red(), c.green(), c.blue(), c.alpha()];

    let mut out = Vec::with_capacity(stops.len());
    for pair in stops.windows(2) {
        let (c0, c1) = (rgba(pair[0].1), rgba(pair[1].1));
        let positions = (pair[0].0, pair[1].0);
        out.push(pair[0]);
        if positions.0 < positions.1 {
            let colors = (to_linear(c0), to_linear(c1));
            split(colors, positions, (0.0, c0), (1.0, c1), 0, &mut out);
        }
    }
    out.extend(stops.last());
    out
}

fn render_pattern_pixmap(
    pattern: &usvg::Pattern,
    ctx: &Context,
    transform: tiny_skia::Transform,
) -> Option<(tiny_skia::Pixmap, tiny_skia::Transform)> {
    // zgx: the tile is drawn at the scale its matrix's QR decomposition
    // gives (its first column's length, and its area over that): a skewed
    // tile is drawn no finer than its area, as Chrome draws it (upstream:
    // both columns' lengths). Its size is rounded up, as Skia's picture
    // shader rounds it (upstream: to the nearest).
    let (sx, sy) = {
        let ts2 = transform.pre_concat(pattern.transform());
        let first = ts2.sx.hypot(ts2.ky);
        (first, (ts2.sx * ts2.sy - ts2.ky * ts2.kx).abs() / first)
    };

    let rect = pattern.rect();
    let img_size = tiny_skia::IntSize::from_wh(
        // A hair under a whole pixel, as float error leaves it, isn't one more.
        (rect.width() * sx - 1e-3).ceil() as u32,
        (rect.height() * sy - 1e-3).ceil() as u32,
    )?;
    let mut pixmap = tiny_skia::Pixmap::new(img_size.width(), img_size.height())?;

    let sx = img_size.width() as f32 / rect.width();
    let sy = img_size.height() as f32 / rect.height();
    let transform = tiny_skia::Transform::from_scale(sx, sy);
    let ctx = Context {
        max_bbox: ctx.max_bbox,
        needed_bbox: tiny_skia::IntRect::from_xywh(0, 0, pixmap.width(), pixmap.height())?,
    };
    // zgx: a tile's gradients undithered: its pixels aren't the page's.
    crate::dither::with_origin(None, || {
        crate::render::render_nodes(pattern.root(), &ctx, transform, &mut pixmap.as_mut())
    });

    let mut ts = tiny_skia::Transform::default();
    ts = ts.pre_concat(pattern.transform());
    ts = ts.pre_translate(rect.x(), rect.y());
    ts = ts.pre_scale(1.0 / sx, 1.0 / sy);

    // zgx: a tile drawn whole pixels to a pixel but at a fractional phase
    // (`x="3"` at 1.5x) is sampled where it falls, as Skia samples it.
    // tiny-skia takes every translate for nearest-neighbour, which snaps the
    // phase to a whole pixel; a scale off one by a part in a million keeps
    // its filtering, and moves no sample by a hundredth of a pixel.
    let to_device = transform.pre_concat(ts);
    if to_device.is_translate() && (to_device.tx.fract() != 0.0 || to_device.ty.fract() != 0.0) {
        ts = ts.pre_scale(1.0 + 1e-6, 1.0 + 1e-6);
    }

    Some((pixmap, ts))
}
