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

/// zgx: a glyph's hinted outline at a size, its points and verbs, kept for
/// every subpixel place it is drawn at (`Hinted`); `None` for a glyph drawn
/// otherwise (one without an outline).
type KeptOutline = Option<(Box<[Vector]>, Box<[swash::zeno::Verb]>)>;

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
        // (A `SMOOTHING` level thickens the outline on macOS alone: elsewhere
        // every level's is the same, kept once.)
        let thickened = if cfg!(target_os = "macos") {
            CacheKeyFlags::SMOOTHING
        } else {
            CacheKeyFlags::empty()
        };
        let plain = !cache_key
            .flags
            .intersects(
                CacheKeyFlags::FAKE_ITALIC
                    | CacheKeyFlags::FAKE_BOLD
                    | CacheKeyFlags::PIXEL_FONT
                    | thickened,
            );
        plain.then_some(CacheKey {
            x_bin: SubpixelBin::Zero,
            y_bin: SubpixelBin::Zero,
            flags: cache_key.flags - CacheKeyFlags::SMOOTHING,
            ..cache_key
        })
    }

    /// `(points, verbs)` rasterized at `offset`: as Chrome's Skia fills a
    /// glyph's mask on Linux and the other unixes but Apple's and Android
    /// (`aaa`), as `Render` draws an outline elsewhere.
    #[cfg(all(unix, not(target_vendor = "apple"), not(target_os = "android")))]
    fn image(
        _scratch: &mut swash::zeno::Scratch,
        outline: (&[Vector], &[swash::zeno::Verb]),
        offset: Vector,
    ) -> SwashImage {
        skia_image(outline, offset)
    }

    /// `(points, verbs)` rasterized at `offset`, as `Render` draws an outline.
    #[cfg(not(all(unix, not(target_vendor = "apple"), not(target_os = "android"))))]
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
                .map(|(points, verbs)| {
                    points.len() * core::mem::size_of::<Vector>() + verbs.len()
                })
                .sum::<usize>()
    }
}

fn swash_image(
    font_system: &mut FontSystem,
    context: &mut ScaleContext,
    hinted: Option<&mut Option<Box<Hinted>>>,
    cache_key: CacheKey,
) -> Option<SwashImage> {
    let offset = Vector::new(cache_key.x_bin.as_float(), cache_key.y_bin.as_float());
    // The map, made by the first glyph kept, and the key it's kept by.
    let mut kept = (hinted.zip(Hinted::key(cache_key)))
        .map(|(hinted, at)| (&mut **hinted.get_or_insert_with(Box::default), at));
    if let Some((hinted, at)) = &mut kept {
        match hinted.outlines.get(at) {
            Some(Some((points, verbs))) => {
                return Some(Hinted::image(&mut hinted.scratch, (points, verbs), offset));
            }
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
        .hint(hinted_glyph(cache_key));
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
            let outline = scaler
                .scale_outline(cache_key.glyph_id)
                .map(|outline| (outline.points().into(), outline.verbs().into()));
            if hinted.outlines.len() >= Hinted::MAX {
                hinted.outlines.clear();
            }
            let image = (outline.as_ref())
                .map(|(points, verbs): &(Box<[Vector]>, Box<[swash::zeno::Verb]>)| {
                    Hinted::image(&mut hinted.scratch, (points, verbs), offset)
                });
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

    let bold = fake_bold(cache_key);
    // zgx: a COLRv1 glyph from its paint graph, gradients and all (swash
    // draws a colour font's COLRv0 layers alone).
    #[cfg(feature = "colr-v1")]
    if scaler.has_color_outlines() {
        let image = crate::colr_v1::image(
            font.data(),
            font.index(),
            cache_key.glyph_id,
            f32::from_bits(cache_key.font_size_bits),
            fake_italic_skew(cache_key),
            [1., 0., 0., 1.],
            (offset.x, -offset.y),
        );
        if image.is_some() {
            return image;
        }
    }

    // zgx: an outline glyph not kept (slanted, of a pixel font, or with
    // outlines not kept) is filled as Skia fills it too, as `Render` would
    // draw it: slanted after scaling. On macOS only synthetic bold, which
    // Chrome strokes from Core Text's path and fills with Skia
    // (`fGenerateImageFromPath`), with no smoothing's dilation and no mask
    // gamma: its other glyphs are Core Text's drawing.
    #[cfg(any(
        target_os = "macos",
        all(unix, not(target_vendor = "apple"), not(target_os = "android"))
    ))]
    if !scaler.has_color_outlines()
        && !scaler.has_color_bitmaps()
        && scaler.has_outlines()
        && skia_fills(cache_key)
    {
        let mut outline = scaler.scale_outline(cache_key.glyph_id)?;
        // Synthetic bold (`fake_bold`), then synthetic italic, as `Render`
        // takes them below: both, slanted before it grows (`slanted_bold`).
        if bold > 0. && cache_key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
            slanted_bold(&mut outline, bold);
        } else {
            if bold > 0. {
                outline.embolden(bold, bold);
            }
            if let Some(transform) = fake_styles(cache_key, bold) {
                outline.transform(&transform);
            }
        }
        return Some(skia_image((outline.points(), outline.verbs()), offset));
    }

    // zgx: bold and italic both, slanted before it grows (`slanted_bold`).
    if cache_key.flags.contains(CacheKeyFlags::FAKE_BOLD | CacheKeyFlags::FAKE_ITALIC)
        && bold > 0.
        && !scaler.has_color_outlines()
        && !scaler.has_color_bitmaps()
    {
        return slanted_bold_image(&mut scaler, cache_key, bold, offset);
    }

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
    // zgx: synthetic bold (`fake_bold`), then synthetic italic.
    .embolden(bold)
    .transform(fake_styles(cache_key, bold))
    // zgx: thickened as macOS's font smoothing does (`SMOOTHING`, set by the
    // renderer from the text's colour; macOS only): CoreGraphics' dilation,
    // read from its binary, of min(0.3, (0.0058 + 0.01 Lq) x size) pixels,
    // Lq the colour's linear luminance in quarters (level - 1) / 4.
    .dilate_box(smoothing_dilation(cache_key))
    // Render the image
    .render(&mut scaler, cache_key.glyph_id)
}

/// zgx: whether `cache_key`'s glyph is hinted: not where hinting is off,
/// nor slanted (`FAKE_ITALIC`), as Skia hints no glyph that isn't axis
/// aligned (its FreeType typeface's `onFilterRec`, fake italic's skew
/// included): Chrome draws a slanted glyph from its unhinted outline. Nor,
/// on macOS, synthetic bold (`FAKE_BOLD`): Chrome draws it there from the
/// stroked path Core Text gives (`CTFontCreatePathForGlyph`), unhinted at
/// every scale, where its other glyphs are Core Text's own drawing.
fn hinted_glyph(cache_key: CacheKey) -> bool {
    let unhinted = if cfg!(target_os = "macos") {
        CacheKeyFlags::FAKE_BOLD
    } else {
        CacheKeyFlags::empty()
    };
    !(cache_key.flags)
        .intersects(CacheKeyFlags::DISABLE_HINTING | CacheKeyFlags::FAKE_ITALIC | unhinted)
}

/// zgx: whether a glyph not kept is filled as Chrome's Skia fills a glyph's
/// mask (`skia_image`): on macOS a synthetic bold one, elsewhere one not
/// thickened.
#[cfg(any(
    target_os = "macos",
    all(unix, not(target_vendor = "apple"), not(target_os = "android"))
))]
fn skia_fills(cache_key: CacheKey) -> bool {
    if cfg!(target_os = "macos") {
        cache_key.flags.contains(CacheKeyFlags::FAKE_BOLD)
    } else {
        smoothing_dilation(cache_key) == 0.
    }
}

/// zgx: `(points, verbs)` at `offset` filled as Chrome's Skia fills a glyph's
/// mask (`aaa`).
#[cfg(any(
    target_os = "macos",
    all(unix, not(target_vendor = "apple"), not(target_os = "android"))
))]
fn skia_image((points, verbs): (&[Vector], &[swash::zeno::Verb]), offset: Vector) -> SwashImage {
    let mut image = SwashImage::new();
    (image.placement, image.data) = crate::aaa::skia_glyph_mask(points, verbs, offset);
    image.content = Content::Mask;
    image.source = Source::Outline;
    image
}

/// zgx: `cache_key`'s glyph through `matrix` (`[a, b, c, d]`: a point at
/// `(x, y)`, y down, goes to `(a x + c y, b x + d y)`), then moved `offset`
/// pixels (y down), as Skia draws a glyph under a transform in device
/// space: its outline at the key's size taken through the matrix, and
/// unhinted where that turns it or shears it down (hinted in y, Skia keeps
/// a shear across hinted), and thickened as its `SMOOTHING` says. Its subpixel bins are the caller's,
/// for keeping it; `offset` places it.
fn swash_image_transformed(
    font_system: &mut FontSystem,
    context: &mut ScaleContext,
    cache_key: CacheKey,
    [a, b, c, d]: [f32; 4],
    offset: (f32, f32),
) -> Option<SwashImage> {
    let font = font_system.get_font(cache_key.font_id, cache_key.font_weight)?;
    let variable_width = font
        .as_swash()
        .variations()
        .find_by_tag(swash::Tag::from_be_bytes(*b"wght"));
    // Hinted where the map keeps its lines level or turns them a quarter:
    // Skia hints in y (light hinting, as Linux's fontconfig asks) and then
    // takes the outline across, so a shear across keeps an upright glyph's
    // rows; a turn or a shear down does not.
    let aligned = b == 0. || (a == 0. && d == 0.);
    let mut scaler = context
        .builder(font.as_swash())
        .size(f32::from_bits(cache_key.font_size_bits))
        .hint(aligned && hinted_glyph(cache_key));
    if let Some(variation) = variable_width {
        let wght = (
            swash::Tag::from_be_bytes(*b"wght"),
            crate::clamp_to_axis(
                f32::from(cache_key.font_weight.0),
                variation.min_value(),
                variation.max_value(),
            ),
        );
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
    #[cfg(feature = "colr-v1")]
    if scaler.has_color_outlines() {
        let image = crate::colr_v1::image(
            font.data(),
            font.index(),
            cache_key.glyph_id,
            f32::from_bits(cache_key.font_size_bits),
            fake_italic_skew(cache_key),
            [a, b, c, d],
            offset,
        );
        if image.is_some() {
            return image;
        }
    }
    // Outlines are y up: the matrix as it maps them.
    let mut transform = Transform {
        xx: a,
        xy: -b,
        yx: -c,
        yy: d,
        x: 0.,
        y: 0.,
    };
    if cache_key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
        transform = Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))
            .then(&transform);
    }
    Render::new(&[
        Source::ColorOutline(0),
        Source::ColorBitmap(StrikeWith::BestFit),
        Source::Outline,
    ])
    .format(Format::Alpha)
    .offset(Vector::new(offset.0, -offset.1))
    .transform(Some(transform))
    // Thickened in device space, as macOS's smoothing thickens it there.
    .dilate_box(smoothing_dilation(cache_key))
    .render(&mut scaler, cache_key.glyph_id)
}

/// zgx: the slant a fake italic draws `cache_key` at (x per y, y up), as
/// the 14 degree skew swash is given for it.
#[cfg(feature = "colr-v1")]
fn fake_italic_skew(cache_key: CacheKey) -> f32 {
    if cache_key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
        14f32.to_radians().tan()
    } else {
        0.
    }
}

/// zgx: the dilation `cache_key`'s `SMOOTHING` level asks for, in pixels:
/// 0 at level 0, and off macOS (Windows' levels are a contrast zgx-text
/// gives the mask, not a thicker outline).
fn smoothing_dilation(cache_key: CacheKey) -> f32 {
    let level = (cache_key.flags & CacheKeyFlags::SMOOTHING).bits() >> 6;
    if level == 0 || !cfg!(target_os = "macos") {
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
        .hint(hinted_glyph(cache_key));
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

    let bold = fake_bold(cache_key);
    if bold > 0. && cache_key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
        slanted_bold(&mut outline, bold);
    } else {
        if bold > 0. {
            outline.embolden(bold, bold);
        }
        if let Some(transform) = fake_styles(cache_key, bold) {
            outline.transform(&transform);
        }
    }

    // Get the path information of the outline
    let path = outline.path();

    // Return the commands
    Some(path.commands().collect())
}

/// zgx: how far a synthetic bold glyph's outline grows on each side, in
/// pixels: half the width Skia strokes it by (`fake_bold_ratio` of its
/// size), as `embolden` takes it. 0 for one that isn't.
fn fake_bold(cache_key: CacheKey) -> f32 {
    cache_key
        .flags
        .fake_bold_ratio()
        .map_or(0., |ratio| ratio * f32::from_bits(cache_key.font_size_bits) / 2.)
}

/// zgx: synthetic italic's slant, 14°: Skia's skew of a quarter
/// (`SkFont::setSkewX(-1/4)`, Blink's `FontPlatformData::SetupSkFont`)
/// within a thousandth, which no parity scene tells apart.
fn fake_slant() -> Transform {
    Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))
}

/// zgx: a synthetic bold and italic glyph's `outline` slanted, then grown
/// by `bold` all round, as Skia strokes synthetic bold: in the glyph's
/// local space, its skew in it (`SkScalerContext::internalGetPath`), so the
/// slanted stems are as thick across as upright ones. Grown first, then
/// slanted, they were thinner, and the glyph sat lower than Chrome's.
fn slanted_bold(outline: &mut swash::scale::outline::Outline, bold: f32) {
    outline.transform(&fake_slant());
    outline.embolden(bold, bold);
    outline.transform(&Transform::translation(-bold, -bold));
}

/// zgx: `swash_image` for a glyph both synthetic bold and italic
/// (`slanted_bold`), drawn as `Render` draws an outline: out of line, as
/// few glyphs are.
#[cold]
#[inline(never)]
fn slanted_bold_image(
    scaler: &mut swash::scale::Scaler<'_>,
    cache_key: CacheKey,
    bold: f32,
    offset: Vector,
) -> Option<SwashImage> {
    let mut outline = scaler.scale_outline(cache_key.glyph_id)?;
    slanted_bold(&mut outline, bold);
    outline.dilate_box(smoothing_dilation(cache_key));
    let mut scratch = swash::zeno::Scratch::new();
    Some(Hinted::image(&mut scratch, (outline.points(), outline.verbs()), offset))
}

/// zgx: the transform synthetic styles take after `embolden` by `bold`:
/// back by `bold` (its outline grows by twice that right and up from where
/// it was, and Skia's stroke grows it by `bold` all round), then the
/// synthetic italic's slant. (A plain outline both bold and slanted is
/// slanted first: `slanted_bold`.)
fn fake_styles(cache_key: CacheKey, bold: f32) -> Option<Transform> {
    let italic = (cache_key.flags.contains(CacheKeyFlags::FAKE_ITALIC)).then(fake_slant);
    if bold > 0. {
        let back = Transform::translation(-bold, -bold);
        Some(italic.map_or(back, |slant| back.then(&slant)))
    } else {
        italic
    }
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

    /// zgx: `cache_key`'s glyph drawn through `matrix` and moved `offset`
    /// pixels (`swash_image_transformed`), uncached.
    pub fn get_image_transformed(
        &mut self,
        font_system: &mut FontSystem,
        cache_key: CacheKey,
        matrix: [f32; 4],
        offset: (f32, f32),
    ) -> Option<SwashImage> {
        swash_image_transformed(font_system, &mut self.context, cache_key, matrix, offset)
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
