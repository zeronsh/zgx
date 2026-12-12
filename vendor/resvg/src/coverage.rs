// Copyright 2026 the zgx Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! zgx: a host's own raster of a path's coverage, in place of tiny-skia's
//! anti-aliased fills and strokes. zgx draws an SVG's paths as Chrome's GPU
//! raster does (4x multisampled, zgx-aaa); the paint, its blending and
//! everything else stay resvg's.

use std::sync::RwLock;

/// What a path is drawn as.
#[derive(Clone, Copy, Debug)]
#[doc(hidden)]
pub enum Shape<'a> {
    /// Filled by the rule.
    Fill(tiny_skia::FillRule),
    /// Stroked, its dashes too.
    Stroke(&'a tiny_skia::Stroke, Option<Dash<'a>>),
}

/// A stroke's dashes: its intervals (on, off, ...) and its offset, as the
/// stroke's own `StrokeDash` was made from (it keeps them to itself).
#[doc(hidden)]
pub type Dash<'a> = (&'a [f32], f32);

/// A path's coverage: `width` x `height` bytes, rows down, the first pixel at
/// (`left`, `top`) in the pixmap's pixels.
#[derive(Clone, Debug, Default)]
#[doc(hidden)]
pub struct Coverage {
    /// Its first pixel's column.
    pub left: i32,
    /// Its first pixel's row.
    pub top: i32,
    /// Pixels a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Coverage, 0 to 255.
    pub data: Vec<u8>,
}

/// `path` (its element's `Outline`) drawn as its `Shape` by the `Transform`
/// (into the pixmap's pixels), as coverage within the `IntRect` (the
/// pixmap's own); `None` leaves the path to tiny-skia.
#[doc(hidden)]
pub type Rasterizer = fn(
    &tiny_skia::Path,
    Shape<'_>,
    usvg::Outline,
    tiny_skia::Transform,
    tiny_skia::IntRect,
) -> Option<Coverage>;

static RASTERIZER: RwLock<Option<Rasterizer>> = RwLock::new(None);

/// Draws every anti-aliased fill and stroke's coverage with `rasterizer`, for
/// every document after (`None`: tiny-skia's, as upstream).
#[doc(hidden)]
pub fn set_rasterizer(rasterizer: Option<Rasterizer>) {
    *RASTERIZER.write().unwrap_or_else(|e| e.into_inner()) = rasterizer;
}

/// `path` (its element's `outline`) drawn as `shape` with `paint` (its shader
/// in the path's space) by `transform`, through the rasterizer set. False when none is, the paint
/// isn't anti-aliased, or the rasterizer leaves the path to tiny-skia.
pub(crate) fn draw(
    path: &tiny_skia::Path,
    shape: Shape<'_>,
    outline: usvg::Outline,
    paint: &tiny_skia::Paint,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) -> bool {
    // A path's own blend is source-over, or clear in a clip's mask; others
    // (a group's) are blended as layers.
    let clear = match paint.blend_mode {
        tiny_skia::BlendMode::SourceOver => false,
        tiny_skia::BlendMode::Clear => true,
        _ => return false,
    };
    if !paint.anti_alias {
        return false;
    }
    let Some(rasterizer) = *RASTERIZER.read().unwrap_or_else(|e| e.into_inner()) else {
        return false;
    };
    let (width, height) = (pixmap.width(), pixmap.height());
    let Some(clip) = tiny_skia::IntRect::from_xywh(0, 0, width, height) else {
        return false;
    };
    let Some(coverage) = rasterizer(path, shape, outline, transform, clip) else {
        return false;
    };
    // The part on the pixmap.
    let (x0, y0) = (coverage.left.max(0), coverage.top.max(0));
    let x1 = (coverage.left + coverage.width as i32).min(width as i32);
    let y1 = (coverage.top + coverage.height as i32).min(height as i32);
    if x0 >= x1 || y0 >= y1 {
        return true;
    }
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    // The coverage's rows on the pixmap, each with its pixels' bytes there.
    let stride = width as usize * 4;
    let rows = (y0..y1).map(|y| {
        let from =
            (y - coverage.top) as usize * coverage.width as usize + (x0 - coverage.left) as usize;
        let at = y as usize * stride + x0 as usize * 4;
        (
            &coverage.data[from..from + w as usize],
            at..at + w as usize * 4,
        )
    });
    if clear {
        // Clear through the coverage: each pixel kept by what it leaves.
        let pixels = pixmap.data_mut();
        for (row, bytes) in rows {
            for (pixel, &c) in pixels[bytes].chunks_exact_mut(4).zip(row) {
                let keep = 255 - u32::from(c);
                for v in pixel {
                    *v = ((u32::from(*v) * keep + 127) / 255) as u8;
                }
            }
        }
        return true;
    }
    if let tiny_skia::Shader::SolidColor(color) = paint.shader {
        // A solid paint laid on through the coverage, source-over.
        let color = color.premultiply().to_color_u8();
        let source = [color.red(), color.green(), color.blue(), color.alpha()].map(u32::from);
        let pixels = pixmap.data_mut();
        for (row, bytes) in rows {
            for (pixel, &c) in pixels[bytes].chunks_exact_mut(4).zip(row) {
                if c == 0 {
                    continue;
                }
                let s = source.map(|v| (v * u32::from(c) + 127) / 255);
                let keep = 255 - s[3];
                for (v, s) in pixel.iter_mut().zip(s) {
                    *v = (s + (u32::from(*v) * keep + 127) / 255) as u8;
                }
            }
        }
        return true;
    }
    let mut data = Vec::with_capacity((w * h) as usize);
    for (row, _) in rows {
        data.extend_from_slice(row);
    }
    if data.iter().all(|&v| v == 0) {
        return true;
    }
    let mut fill = paint.clone();
    fill.anti_alias = false;
    // The shader into the pixmap's pixels, as tiny-skia's fill would place it,
    // then to the layer's: painted through the coverage onto a layer the
    // path's size, then laid on (a source-over draw is linear in its source).
    fill.shader.transform(transform);
    fill.shader
        .transform(tiny_skia::Transform::from_translate(-x0 as f32, -y0 as f32));
    let (Some(size), Some(mut layer)) = (
        tiny_skia::IntSize::from_wh(w, h),
        tiny_skia::Pixmap::new(w, h),
    ) else {
        return true;
    };
    let Some(mask) = tiny_skia::Mask::from_vec(data, size) else {
        return true;
    };
    let rect = tiny_skia::Rect::from_xywh(0., 0., w as f32, h as f32).unwrap();
    layer.fill_rect(rect, &fill, tiny_skia::Transform::identity(), Some(&mask));
    pixmap.draw_pixmap(
        x0,
        y0,
        layer.as_ref(),
        &tiny_skia::PixmapPaint::default(),
        tiny_skia::Transform::identity(),
        None,
    );
    true
}
