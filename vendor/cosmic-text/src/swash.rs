// SPDX-License-Identifier: MIT OR Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::boxed::Box;
#[cfg(feature = "no_std")]
use core_maths::CoreFloat;

use core::fmt;
use swash::scale::{image::Content, ScaleContext};
use swash::scale::{Render, Source, StrikeWith};
use swash::zeno::{Format, Vector};

use crate::{CacheKey, CacheKeyFlags, Color, FontSystem, HashMap, SubpixelBin};

pub use swash::scale::image::{Content as SwashContent, Image as SwashImage};
pub use swash::zeno::{Angle, Command, Placement, Transform};

/// zgx: a glyph's hinted outline at a size, kept for every raster of it
/// (`Hinted`); `None` for a glyph drawn otherwise (one without an outline).
type KeptOutline = Option<Kept>;

/// zgx: a glyph's hinted outline, its points and verbs, and once it is
/// drawn at a quarter-pixel place, its coverage four times as wide (`wide`).
struct Kept {
    points: Box<[Vector]>,
    verbs: Box<[swash::zeno::Verb]>,
    /// The outline rasterized at four times its width, where each pixel is
    /// four columns: a place `k` quarters of a pixel along sums four
    /// columns a pixel, from `k` columns before it. Coverage is area, which
    /// adds up, so that is the outline drawn at that place to within a
    /// rounding of each column.
    wide: Option<(Placement, Box<[u8]>)>,
}

/// zgx: hinted outlines kept by glyph and size (each `CacheKey` at subpixel
/// bin zero), so a glyph rasterized again (at another subpixel place, or
/// after its image was dropped) is scaled and hinted once: what hinting
/// gives is the same at every place (the offset applies after). A glyph of
/// a colour font, thickened, slanted or of a pixel font isn't kept. At most
/// `Hinted::MAX`, forgotten all at once past it and when the renderer rests
/// (`SwashCache::release_hinted`), which drops the map itself.
#[derive(Default)]
struct Hinted {
    outlines: HashMap<CacheKey, KeptOutline>,
    scratch: swash::zeno::Scratch,
}

impl Hinted {
    const MAX: usize = 2048;

    /// The key `cache_key`'s outline is kept by, if it is kept at all.
    fn key(cache_key: CacheKey) -> Option<CacheKey> {
        let plain = !cache_key
            .flags
            .intersects(CacheKeyFlags::FAKE_ITALIC | CacheKeyFlags::PIXEL_FONT | CacheKeyFlags::SMOOTHING);
        plain.then_some(CacheKey {
            x_bin: SubpixelBin::Zero,
            y_bin: SubpixelBin::Zero,
            ..cache_key
        })
    }

    /// `kept` drawn at `cache_key`'s place: a quarter-pixel place along x
    /// from its wide coverage (made on the first one), others rasterized.
    fn draw(scratch: &mut swash::zeno::Scratch, kept: &mut Kept, cache_key: CacheKey) -> SwashImage {
        use swash::zeno::{Mask, Origin};
        let offset = Vector::new(cache_key.x_bin.as_float(), cache_key.y_bin.as_float());
        let k = match cache_key.x_bin {
            SubpixelBin::Zero => 0,
            SubpixelBin::One => 1,
            SubpixelBin::Two => 2,
            SubpixelBin::Three => 3,
        };
        if k == 0 || cache_key.y_bin != SubpixelBin::Zero {
            return Self::image(scratch, (&kept.points, &kept.verbs), offset);
        }
        let (wide, columns) = kept.wide.get_or_insert_with(|| {
            let mut columns = Vec::new();
            let placement = Mask::with_scratch((&kept.points[..], &kept.verbs[..]), scratch)
                .format(Format::Alpha)
                .origin(Origin::BottomLeft)
                .transform(Some(Transform::scale(4., 1.)))
                .inspect(|fmt, w, h| columns.resize(fmt.buffer_size(w, h), 0))
                .render_into(&mut columns[..], None);
            (placement, columns.into())
        });
        if wide.width == 0 || wide.height == 0 {
            return Self::image(scratch, (&kept.points, &kept.verbs), offset);
        }
        let mut image = SwashImage::new();
        (image.placement, image.data) = place_columns(*wide, columns, k);
        image.content = Content::Mask;
        image.source = Source::Outline;
        image
    }

    /// `(points, verbs)` rasterized at `offset`, as `Render` draws an outline.
    fn image(
        scratch: &mut swash::zeno::Scratch,
        (points, verbs): (&[Vector], &[swash::zeno::Verb]),
        offset: Vector,
    ) -> SwashImage {
        use swash::zeno::{Mask, Origin};
        let mut image = SwashImage::new();
        image.placement = Mask::with_scratch((points, verbs), scratch)
            .format(Format::Alpha)
            .origin(Origin::BottomLeft)
            .offset(offset)
            .render_offset(offset)
            .inspect(|fmt, w, h| image.data.resize(fmt.buffer_size(w, h), 0))
            .render_into(&mut image.data[..], None);
        image.content = Content::Mask;
        image.source = Source::Outline;
        image
    }

    /// The bytes its outlines hold.
    fn bytes(&self) -> usize {
        self.outlines.capacity() * core::mem::size_of::<(CacheKey, KeptOutline)>()
            + (self.outlines.values().flatten())
                .map(|kept| {
                    kept.points.len() * core::mem::size_of::<Vector>()
                        + kept.verbs.len()
                        + kept.wide.as_ref().map_or(0, |(_, columns)| columns.len())
                })
                .sum::<usize>()
    }
}

/// zgx: a glyph's coverage `k` quarters of a pixel along x, from its
/// coverage four times as wide (`Kept::wide`): pixel `p` holds columns
/// `4p - k` to `4p - k + 3`.
fn place_columns(wide: Placement, columns: &[u8], k: i32) -> (Placement, Vec<u8>) {
    let first = (wide.left + k).div_euclid(4);
    let end = (wide.left + wide.width as i32 + k + 3).div_euclid(4);
    let width = (end - first) as usize;
    let mut data = vec![0; width * wide.height as usize];
    for (row, out) in columns
        .chunks_exact(wide.width as usize)
        .zip(data.chunks_exact_mut(width))
    {
        for (i, pixel) in out.iter_mut().enumerate() {
            let start = 4 * (first + i as i32) - k - wide.left;
            let sum: u32 = (start.max(0)..(start + 4).min(wide.width as i32))
                .map(|c| u32::from(row[c as usize]))
                .sum();
            *pixel = ((sum + 2) / 4) as u8;
        }
    }
    let placement = Placement {
        left: first,
        top: wide.top,
        width: width as u32,
        height: wide.height,
    };
    (placement, data)
}

fn swash_image(
    font_system: &mut FontSystem,
    context: &mut ScaleContext,
    hinted: Option<&mut Option<Box<Hinted>>>,
    cache_key: CacheKey,
) -> Option<SwashImage> {
    // The map, made by the first glyph kept, and the key it's kept by.
    let mut kept = (hinted.zip(Hinted::key(cache_key)))
        .map(|(hinted, at)| (&mut **hinted.get_or_insert_with(Box::default), at));
    if let Some((hinted, at)) = &mut kept {
        match hinted.outlines.get_mut(at) {
            Some(Some(kept)) => return Some(Hinted::draw(&mut hinted.scratch, kept, cache_key)),
            Some(None) => return None,
            None => {}
        }
    }
    let Some(font) = font_system.get_font(cache_key.font_id, cache_key.font_weight) else {
        log::warn!("did not find font {:?}", cache_key.font_id);
        return None;
    };

    let variable_width = font
        .as_swash()
        .variations()
        .find_by_tag(swash::Tag::from_be_bytes(*b"wght"));

    // Build the scaler
    let mut scaler = context
        .builder(font.as_swash())
        .size(f32::from_bits(cache_key.font_size_bits))
        .hint(!cache_key.flags.contains(CacheKeyFlags::DISABLE_HINTING));
    if let Some(variation) = variable_width {
        let wght = (
            swash::Tag::from_be_bytes(*b"wght"),
            // zgx: upstream's `f32::clamp` panicked on an axis whose minimum
            // is above its maximum.
            crate::clamp_to_axis(
                f32::from(cache_key.font_weight.0),
                variation.min_value(),
                variation.max_value(),
            ),
        );
        // zgx: and the optical size it was shaped at.
        let opsz = (cache_key.font_optical > 0).then(|| {
            (swash::Tag::from_be_bytes(*b"opsz"), f32::from(cache_key.font_optical))
        });
        scaler = scaler.normalized_coords(
            font.as_swash()
                .variations()
                .normalized_coords(std::iter::once(wght).chain(opsz)),
        );
    } else if cache_key.font_optical > 0 {
        scaler = scaler.normalized_coords(font.as_swash().variations().normalized_coords([(
            swash::Tag::from_be_bytes(*b"opsz"),
            f32::from(cache_key.font_optical),
        )]));
    }
    let mut scaler = scaler.build();

    // zgx: scaled and hinted once for every place (`Hinted`).
    if let Some((hinted, at)) = kept {
        if !scaler.has_color_outlines() && !scaler.has_color_bitmaps() && scaler.has_outlines() {
            let mut outline = scaler.scale_outline(cache_key.glyph_id).map(|outline| Kept {
                points: outline.points().into(),
                verbs: outline.verbs().into(),
                wide: None,
            });
            if hinted.outlines.len() >= Hinted::MAX {
                hinted.outlines.clear();
            }
            let image = (outline.as_mut()).map(|kept| Hinted::draw(&mut hinted.scratch, kept, cache_key));
            hinted.outlines.insert(at, outline);
            return image;
        }
    }

    // Compute the fractional offset-- you'll likely want to quantize this
    // in a real renderer
    let offset = if cache_key.flags.contains(CacheKeyFlags::PIXEL_FONT) {
        Vector::new(
            cache_key.x_bin.as_float().round(),
            cache_key.y_bin.as_float().round(),
        )
    } else {
        Vector::new(cache_key.x_bin.as_float(), cache_key.y_bin.as_float())
    };

    // Select our source order
    Render::new(&[
        // Color outline with the first palette
        Source::ColorOutline(0),
        // Color bitmap with best fit selection mode
        Source::ColorBitmap(StrikeWith::BestFit),
        // Standard scalable outline
        Source::Outline,
    ])
    // Select a subpixel format
    .format(Format::Alpha)
    // Apply the fractional offset
    .offset(offset)
    .transform(if cache_key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
        Some(Transform::skew(
            Angle::from_degrees(14.0),
            Angle::from_degrees(0.0),
        ))
    } else {
        None
    })
    // zgx: thickened as macOS's font smoothing does (`SMOOTHING`, set by the
    // renderer from the text's colour; macOS only): CoreGraphics' dilation,
    // read from its binary, of min(0.3, (0.0058 + 0.01 Lq) x size) pixels,
    // Lq the colour's linear luminance in quarters (level - 1) / 4.
    .dilate_box(smoothing_dilation(cache_key))
    // Render the image
    .render(&mut scaler, cache_key.glyph_id)
}

/// zgx: the dilation `cache_key`'s `SMOOTHING` level asks for, in pixels:
/// 0 at level 0.
fn smoothing_dilation(cache_key: CacheKey) -> f32 {
    let level = (cache_key.flags & CacheKeyFlags::SMOOTHING).bits() >> 6;
    if level == 0 {
        return 0.;
    }
    let lq = (level.min(5) - 1) as f32 / 4.;
    ((0.0058 + 0.01 * lq) * f32::from_bits(cache_key.font_size_bits)).min(0.3)
}

fn swash_outline_commands(
    font_system: &mut FontSystem,
    context: &mut ScaleContext,
    cache_key: CacheKey,
) -> Option<Box<[swash::zeno::Command]>> {
    use swash::zeno::PathData as _;

    let Some(font) = font_system.get_font(cache_key.font_id, cache_key.font_weight) else {
        log::warn!("did not find font {:?}", cache_key.font_id);
        return None;
    };

    let variable_width = font
        .as_swash()
        .variations()
        .find_by_tag(swash::Tag::from_be_bytes(*b"wght"));

    // Build the scaler
    let mut scaler = context
        .builder(font.as_swash())
        .size(f32::from_bits(cache_key.font_size_bits))
        .hint(!cache_key.flags.contains(CacheKeyFlags::DISABLE_HINTING));
    if let Some(variation) = variable_width {
        let wght = (
            swash::Tag::from_be_bytes(*b"wght"),
            // zgx: upstream's `f32::clamp` panicked on an axis whose minimum
            // is above its maximum.
            crate::clamp_to_axis(
                f32::from(cache_key.font_weight.0),
                variation.min_value(),
                variation.max_value(),
            ),
        );
        // zgx: and the optical size it was shaped at.
        let opsz = (cache_key.font_optical > 0).then(|| {
            (swash::Tag::from_be_bytes(*b"opsz"), f32::from(cache_key.font_optical))
        });
        scaler = scaler.normalized_coords(
            font.as_swash()
                .variations()
                .normalized_coords(std::iter::once(wght).chain(opsz)),
        );
    } else if cache_key.font_optical > 0 {
        scaler = scaler.normalized_coords(font.as_swash().variations().normalized_coords([(
            swash::Tag::from_be_bytes(*b"opsz"),
            f32::from(cache_key.font_optical),
        )]));
    }
    let mut scaler = scaler.build();

    // Scale the outline
    let mut outline = scaler
        .scale_outline(cache_key.glyph_id)
        .or_else(|| scaler.scale_color_outline(cache_key.glyph_id))?;

    if cache_key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
        outline.transform(&Transform::skew(
            Angle::from_degrees(14.0),
            Angle::from_degrees(0.0),
        ));
    }

    // Get the path information of the outline
    let path = outline.path();

    // Return the commands
    Some(path.commands().collect())
}

/// Cache for rasterizing with the swash scaler
pub struct SwashCache {
    context: ScaleContext,
    pub image_cache: HashMap<CacheKey, Option<SwashImage>>,
    pub outline_command_cache: HashMap<CacheKey, Option<Box<[swash::zeno::Command]>>>,
    /// zgx: hinted outlines, for a glyph rasterized again (`Hinted`), made
    /// by the first one kept.
    hinted: Option<Box<Hinted>>,
    /// zgx: off, every glyph scaled and drawn by itself (`keep_hinted`).
    keeps_hinted: bool,
}

impl fmt::Debug for SwashCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad("SwashCache { .. }")
    }
}

impl SwashCache {
    /// Create a new swash cache
    pub fn new() -> Self {
        Self {
            context: ScaleContext::new(),
            image_cache: HashMap::default(),
            outline_command_cache: HashMap::default(),
            hinted: None,
            keeps_hinted: true,
        }
    }

    /// zgx: how many hinted outlines it keeps (`Hinted`), and their bytes.
    pub fn hinted(&self) -> (usize, usize) {
        (self.hinted.as_ref())
            .map_or((0, 0), |hinted| (hinted.outlines.len(), hinted.bytes()))
    }

    /// zgx: forget its hinted outlines, and the map that held them (a
    /// renderer at rest).
    pub fn release_hinted(&mut self) {
        self.hinted = None;
    }

    /// zgx: whether it keeps hinted outlines at all: off, every glyph is
    /// scaled and drawn by itself (a test comparing the two).
    #[doc(hidden)]
    pub fn keep_hinted(&mut self, keep: bool) {
        self.keeps_hinted = keep;
        self.hinted = None;
    }

    /// Create a swash Image from a cache key, without caching results
    pub fn get_image_uncached(
        &mut self,
        font_system: &mut FontSystem,
        cache_key: CacheKey,
    ) -> Option<SwashImage> {
        swash_image(
            font_system,
            &mut self.context,
            self.keeps_hinted.then_some(&mut self.hinted),
            cache_key,
        )
    }

    /// Create a swash Image from a cache key, caching results
    pub fn get_image(
        &mut self,
        font_system: &mut FontSystem,
        cache_key: CacheKey,
    ) -> &Option<SwashImage> {
        self.image_cache
            .entry(cache_key)
            .or_insert_with(|| {
                swash_image(
            font_system,
            &mut self.context,
            self.keeps_hinted.then_some(&mut self.hinted),
            cache_key,
        )
            })
    }

    /// Creates outline commands
    pub fn get_outline_commands(
        &mut self,
        font_system: &mut FontSystem,
        cache_key: CacheKey,
    ) -> Option<&[swash::zeno::Command]> {
        self.outline_command_cache
            .entry(cache_key)
            .or_insert_with(|| swash_outline_commands(font_system, &mut self.context, cache_key))
            .as_deref()
    }

    /// Creates outline commands, without caching results
    pub fn get_outline_commands_uncached(
        &mut self,
        font_system: &mut FontSystem,
        cache_key: CacheKey,
    ) -> Option<Box<[swash::zeno::Command]>> {
        swash_outline_commands(font_system, &mut self.context, cache_key)
    }

    /// Enumerate pixels in an Image, use `with_image` for better performance
    pub fn with_pixels<F: FnMut(i32, i32, Color)>(
        &mut self,
        font_system: &mut FontSystem,
        cache_key: CacheKey,
        base: Color,
        mut f: F,
    ) {
        if let Some(image) = self.get_image(font_system, cache_key) {
            let x = image.placement.left;
            let y = -image.placement.top;

            match image.content {
                Content::Mask => {
                    let mut i = 0;
                    for off_y in 0..image.placement.height as i32 {
                        for off_x in 0..image.placement.width as i32 {
                            //TODO: blend base alpha?
                            f(
                                x + off_x,
                                y + off_y,
                                Color((u32::from(image.data[i]) << 24) | base.0 & 0xFF_FF_FF),
                            );
                            i += 1;
                        }
                    }
                }
                Content::Color => {
                    let mut i = 0;
                    for off_y in 0..image.placement.height as i32 {
                        for off_x in 0..image.placement.width as i32 {
                            //TODO: blend base alpha?
                            f(
                                x + off_x,
                                y + off_y,
                                Color::rgba(
                                    image.data[i],
                                    image.data[i + 1],
                                    image.data[i + 2],
                                    image.data[i + 3],
                                ),
                            );
                            i += 4;
                        }
                    }
                }
                Content::SubpixelMask => {
                    log::warn!("TODO: SubpixelMask");
                }
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use swash::{FontRef, Setting, Tag};

    // variations() resizes context.coords in place (stale values persist),
    // whereas using normalized_coords() clears and replaces them.
    #[test]
    fn no_coord_leakage_across_fonts() {
        let [Ok(sfns), Ok(sfns_italic)] = [
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/SFNSItalic.ttf",
        ]
        .map(std::fs::read) else {
            return;
        };
        let regular = FontRef::from_index(&sfns, 0).unwrap();
        let italic = FontRef::from_index(&sfns_italic, 0).unwrap();
        let wght = Tag::from_be_bytes(*b"wght");

        let render = |ctx: &mut ScaleContext, font: FontRef, weight: f32, use_normalized| {
            let mut b = ctx.builder(font).size(16.0).hint(true);
            if use_normalized {
                b = b.normalized_coords(font.variations().normalized_coords([(wght, weight)]));
            } else {
                b = b.variations(std::iter::once(Setting {
                    tag: wght,
                    value: weight,
                }));
            }
            Render::new(&[Source::Outline])
                .format(Format::Alpha)
                .render(&mut b.build(), 36)
        };

        // reference: regular@400 with no prior context
        let mut ctx = ScaleContext::new();
        let reference = render(&mut ctx, regular, 400.0, false).map(|i| i.data);

        // variations(): pollute ctx with italic@700, then render regular@400
        let mut ctx = ScaleContext::new();
        render(&mut ctx, italic, 700.0, false);
        let not_normalized = render(&mut ctx, regular, 400.0, false).map(|i| i.data);

        // normalized_coords(): same sequence
        let mut ctx = ScaleContext::new();
        render(&mut ctx, italic, 700.0, true);
        let normalized = render(&mut ctx, regular, 400.0, true).map(|i| i.data);

        assert_ne!(not_normalized, reference, "variations leak across fonts");
        assert_eq!(
            normalized, reference,
            "normalized_coords match clean render"
        );
    }
}

#[doc(hidden)]
pub mod wide_tests {
    use super::place_columns;
    use swash::scale::ScaleContext;
    use swash::zeno::{Format, Mask, Origin, Point, Transform, Vector, Verb};

    /// Each curve of `(points, verbs)` split into `n` along its parameter.
    fn split(points: &[Vector], verbs: &[Verb], n: usize) -> (Vec<Vector>, Vec<Verb>) {
        let (mut out, mut ops, mut i, mut at) = (Vec::new(), Vec::new(), 0, Point::ZERO);
        let lerp = |a: Point, b: Point, t: f32| a + (b - a) * t;
        for verb in verbs {
            match verb {
                Verb::MoveTo | Verb::LineTo => {
                    at = points[i];
                    out.push(at);
                    ops.push(*verb);
                    i += 1;
                }
                Verb::QuadTo => {
                    let (p0, p1, p2) = (at, points[i], points[i + 1]);
                    let b = |t: f32| lerp(lerp(p0, p1, t), lerp(p1, p2, t), t);
                    let d = |t: f32| ((p1 - p0) * (1. - t) + (p2 - p1) * t) * 2.;
                    for j in 0..n {
                        let (t0, t1) = (j as f32 / n as f32, (j + 1) as f32 / n as f32);
                        out.push(b(t0) + d(t0) * ((t1 - t0) / 2.));
                        out.push(b(t1));
                        ops.push(Verb::QuadTo);
                    }
                    at = p2;
                    i += 2;
                }
                Verb::CurveTo => {
                    let (p0, p1, p2, p3) = (at, points[i], points[i + 1], points[i + 2]);
                    let b = |t: f32| {
                        let (a, b, c) = (lerp(p0, p1, t), lerp(p1, p2, t), lerp(p2, p3, t));
                        lerp(lerp(a, b, t), lerp(b, c, t), t)
                    };
                    let d = |t: f32| {
                        ((p1 - p0) * ((1. - t) * (1. - t)) + (p2 - p1) * (2. * t * (1. - t)) + (p3 - p2) * (t * t)) * 3.
                    };
                    for j in 0..n {
                        let (t0, t1) = (j as f32 / n as f32, (j + 1) as f32 / n as f32);
                        let h = (t1 - t0) / 3.;
                        out.push(b(t0) + d(t0) * h);
                        out.push(b(t1) - d(t1) * h);
                        out.push(b(t1));
                        ops.push(Verb::CurveTo);
                    }
                    at = p3;
                    i += 3;
                }
                Verb::Close => ops.push(Verb::Close),
            }
        }
        (out, ops)
    }

    pub fn run(data: &[u8]) {
        let font = swash::FontRef::from_index(data, 0).unwrap();
        let mut context = ScaleContext::new();
        for n in [1, 16] {
            let (mut worst, mut off) = (0, [0usize; 4]);
            for size in [11., 13., 17., 24., 26.] {
                let mut scaler = context.builder(font).size(size).hint(true).build();
                for ch in "Rag Hamburgefonts, 0.5%!".chars() {
                    let id = font.charmap().map(ch);
                    let Some(outline) = scaler.scale_outline(id) else { continue };
                    let (points, verbs) = split(outline.points(), outline.verbs(), n);
                    let (mut columns, mut ws) = (Vec::new(), (0, 0));
                    let wide = Mask::new((&points[..], &verbs[..]))
                        .format(Format::Alpha)
                        .origin(Origin::BottomLeft)
                        .transform(Some(Transform::scale(4., 1.)))
                        .inspect(|f, w, h| { columns.resize(f.buffer_size(w, h), 0); ws = (w, h) })
                        .render_into(&mut columns[..], None);
                    if ws.0 == 0 || ws.1 == 0 { continue }
                    for k in 1..4 {
                        let offset = Vector::new(k as f32 / 4., 0.);
                        let mut reference = Vec::new();
                        let placement = Mask::new((&points[..], &verbs[..]))
                            .format(Format::Alpha)
                            .origin(Origin::BottomLeft)
                            .offset(offset)
                            .render_offset(offset)
                            .inspect(|f, w, h| reference.resize(f.buffer_size(w, h), 0))
                            .render_into(&mut reference[..], None);
                        let (summed_at, summed) = place_columns(wide, &columns, k);
                        assert_eq!(
                            (summed_at.left, summed_at.top, summed_at.width, summed_at.height),
                            (placement.left, placement.top, placement.width, placement.height),
                            "{ch} at {size}, {k}/4"
                        );
                        for (a, b) in summed.iter().zip(&reference) {
                            let d = a.abs_diff(*b) as usize;
                            worst = worst.max(d);
                            off[d.min(3)] += 1;
                        }
                    }
                }
            }
            eprintln!("curves split in {n}: worst {worst}, off by 0/1/2/3+: {off:?}");
        }
    }
}
