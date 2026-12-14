// SPDX-License-Identifier: MIT OR Apache-2.0

//! zgx: COLRv1 colour glyphs (gradients, transforms, clips and blend modes,
//! as Segoe UI Emoji draws its emoji on Windows), which swash draws only as
//! their flat COLRv0 layers. Painted from the glyph's paint graph (skrifa)
//! with tiny-skia, as Chrome paints them with Skia: unhinted, in the first
//! palette's colours, a gradient interpolated unpremultiplied.

use skrifa::color::{
    Brush, ColorGlyphFormat, ColorPainter, ColorStop, CompositeMode, Extend,
    Transform as PaintTransform,
};
use skrifa::outline::{DrawSettings, OutlineGlyphCollection, OutlinePen};
use skrifa::prelude::{LocationRef, Size};
use skrifa::raw::types::BoundingBox;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use swash::scale::image::{Content, Image};
use swash::scale::Source;
use swash::zeno::Placement;
use tiny_skia as sk;

/// The largest image painted, in pixels a side (a glyph past it is left to
/// swash's COLRv0 layers).
const MAX_SIDE: f32 = 4096.;

/// `glyph_id`'s COLRv1 image at `size` pixels an em, or `None` for a glyph
/// without a COLRv1 paint graph (or one that doesn't paint). `skew` slants
/// it (x per y, y up, as a fake italic is), then `[a, b, c, d]` maps it (a
/// point at `(x, y)`, y down, goes to `(a x + c y, b x + d y)`), then it is
/// moved `offset` pixels (y down).
pub(crate) fn image(
    data: &[u8],
    index: u32,
    glyph_id: u16,
    size: f32,
    skew: f32,
    [a, b, c, d]: [f32; 4],
    offset: (f32, f32),
) -> Option<Image> {
    let font = FontRef::from_index(data, index).ok()?;
    let glyph = font
        .color_glyphs()
        .get_with_format(GlyphId::new(glyph_id.into()), ColorGlyphFormat::ColrV1)?;
    let s = size / f32::from(font.head().ok()?.units_per_em());
    // Font units (y up) to pixels from the pen (y down): slanted, scaled
    // and flipped, then mapped.
    let root = sk::Transform::from_row(
        a * s,
        b * s,
        (a * skew - c) * s,
        (b * skew - d) * s,
        offset.0,
        offset.1,
    );
    let mut paths = Paths {
        outlines: font.outline_glyphs(),
        kept: Vec::new(),
    };

    let mut bounds = Bounds {
        paths: &mut paths,
        transforms: vec![root],
        clips: vec![None],
        bounds: None,
    };
    glyph.paint(LocationRef::default(), &mut bounds).ok()?;
    let bounds = bounds.bounds?;
    let (left, top) = (bounds.left().floor(), bounds.top().floor());
    let (width, height) = (bounds.right().ceil() - left, bounds.bottom().ceil() - top);
    if !(width >= 1. && height >= 1. && width <= MAX_SIDE && height <= MAX_SIDE) {
        return None;
    }
    let (width, height) = (width as u32, height as u32);

    let palettes = font.color_palettes();
    let palette = palettes.get(0);
    let mut painter = Painter {
        paths: &mut paths,
        palette: palette.as_ref().map_or(&[], |palette| palette.colors()),
        transforms: vec![root.post_translate(-left, -top)],
        clips: vec![None],
        layers: vec![sk::Pixmap::new(width, height)?],
    };
    glyph.paint(LocationRef::default(), &mut painter).ok()?;
    let pixmap = painter.layers.swap_remove(0);

    let mut image = Image::new();
    image.source = Source::ColorOutline(0);
    image.content = Content::Color;
    image.placement = Placement {
        left: left as i32,
        top: -(top as i32),
        width,
        height,
    };
    // Premultiplied RGBA, as swash's colour images are.
    image.data = pixmap.take();
    Some(image)
}

/// The font's glyph outlines as paths (font units, y up), each made once.
struct Paths<'a> {
    outlines: OutlineGlyphCollection<'a>,
    kept: Vec<(GlyphId, Option<sk::Path>)>,
}

impl Paths<'_> {
    fn get(&mut self, glyph_id: GlyphId) -> Option<&sk::Path> {
        let at = match self.kept.iter().position(|(id, _)| *id == glyph_id) {
            Some(at) => at,
            None => {
                let mut pen = Pen(sk::PathBuilder::new());
                let drawn = self.outlines.get(glyph_id).and_then(|outline| {
                    let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
                    outline.draw(settings, &mut pen).ok()
                });
                let path = drawn.and_then(|_| pen.0.finish());
                self.kept.push((glyph_id, path));
                self.kept.len() - 1
            }
        };
        self.kept[at].1.as_ref()
    }
}

struct Pen(sk::PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(cx0, cy0, x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.cubic_to(cx0, cy0, cx1, cy1, x, y);
    }

    fn close(&mut self) {
        self.0.close();
    }
}

fn transform(t: PaintTransform) -> sk::Transform {
    sk::Transform::from_row(t.xx, t.yx, t.xy, t.yy, t.dx, t.dy)
}

fn box_path(clip: BoundingBox<f32>) -> Option<sk::Path> {
    let rect = sk::Rect::from_ltrb(clip.x_min, clip.y_min, clip.x_max, clip.y_max)?;
    Some(sk::PathBuilder::from_rect(rect))
}

/// The pixels a glyph's paint graph covers: every fill's clip, each clip
/// the bounds of its path through the transform.
struct Bounds<'a, 'p> {
    paths: &'a mut Paths<'p>,
    transforms: Vec<sk::Transform>,
    /// `None`: no clip yet (a fill without one isn't bounded, and is left
    /// out).
    clips: Vec<Option<sk::Rect>>,
    bounds: Option<sk::Rect>,
}

impl Bounds<'_, '_> {
    fn push_clip(&mut self, path: Option<sk::Path>) {
        let clip = path
            .and_then(|path| path.transform(*self.transforms.last().unwrap()))
            .map(|path| path.bounds());
        let clip = match (*self.clips.last().unwrap(), clip) {
            (Some(outer), Some(clip)) => outer.intersect(&clip),
            (None, clip) => clip,
            // An empty clip: nothing within it paints.
            (Some(_), None) => None,
        };
        // (An empty clip is an empty rectangle rather than none at all.)
        self.clips
            .push(Some(clip.unwrap_or(sk::Rect::from_xywh(0., 0., 0., 0.).unwrap())));
    }
}

impl ColorPainter for Bounds<'_, '_> {
    fn push_transform(&mut self, t: PaintTransform) {
        let top = *self.transforms.last().unwrap();
        self.transforms.push(top.pre_concat(transform(t)));
    }

    fn pop_transform(&mut self) {
        self.transforms.pop();
    }

    fn push_clip_glyph(&mut self, glyph_id: GlyphId) {
        let path = self.paths.get(glyph_id).cloned();
        self.push_clip(path);
    }

    fn push_clip_box(&mut self, clip: BoundingBox<f32>) {
        self.push_clip(box_path(clip));
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn fill(&mut self, _brush: Brush<'_>) {
        let Some(clip) = *self.clips.last().unwrap() else {
            return;
        };
        if clip.width() <= 0. || clip.height() <= 0. {
            return;
        }
        self.bounds = Some(match self.bounds {
            Some(bounds) => {
                sk::Rect::from_ltrb(
                    bounds.left().min(clip.left()),
                    bounds.top().min(clip.top()),
                    bounds.right().max(clip.right()),
                    bounds.bottom().max(clip.bottom()),
                )
                .unwrap_or(bounds)
            }
            None => clip,
        });
    }

    fn push_layer(&mut self, _mode: CompositeMode) {}
}

/// The glyph painted into `layers[0]`.
struct Painter<'a, 'p> {
    paths: &'a mut Paths<'p>,
    palette: &'a [skrifa::color::Color],
    transforms: Vec<sk::Transform>,
    /// `None`: no clip.
    clips: Vec<Option<sk::Mask>>,
    /// The layer painted into last; the glyph's own first.
    layers: Vec<sk::Pixmap>,
}

impl Painter<'_, '_> {
    fn push_clip(&mut self, path: Option<sk::Path>) {
        let layer = &self.layers[0];
        let at = *self.transforms.last().unwrap();
        let mask = match (self.clips.last().unwrap(), path) {
            (Some(outer), Some(path)) => {
                let mut mask = outer.clone();
                mask.intersect_path(&path, sk::FillRule::Winding, true, at);
                mask
            }
            (None, Some(path)) => {
                let mut mask = sk::Mask::new(layer.width(), layer.height()).unwrap();
                mask.fill_path(&path, sk::FillRule::Winding, true, at);
                mask
            }
            (_, None) => sk::Mask::new(layer.width(), layer.height()).unwrap(),
        };
        self.clips.push(Some(mask));
    }

    /// The palette's colour `index` (0xFFFF the text's, black here), its
    /// alpha times `alpha`.
    fn color(&self, index: u16, alpha: f32) -> sk::Color {
        let (r, g, b, a) = match self.palette.get(usize::from(index)) {
            Some(color) => (color.red, color.green, color.blue, color.alpha),
            None => (0, 0, 0, 255),
        };
        let alpha = (f32::from(a) / 255. * alpha).clamp(0., 1.);
        sk::Color::from_rgba(f32::from(r) / 255., f32::from(g) / 255., f32::from(b) / 255., alpha)
            .unwrap_or(sk::Color::TRANSPARENT)
    }

    fn stops(&self, stops: &[ColorStop]) -> Vec<(f32, sk::Color)> {
        (stops.iter())
            .map(|stop| (stop.offset, self.color(stop.palette_index, stop.alpha)))
            .collect()
    }

    /// The shader `brush` fills with, in the space `at` maps to pixels.
    fn shader(&self, brush: Brush<'_>, at: sk::Transform) -> Option<sk::Shader<'static>> {
        let point = |p: skrifa::raw::types::Point<f32>| sk::Point::from_xy(p.x, p.y);
        Some(match brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => sk::Shader::SolidColor(self.color(palette_index, alpha)),
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                extend,
            } => sk::LinearGradient::new(
                point(p0),
                point(p1),
                gradient_stops(self.stops(color_stops)),
                spread(extend),
                at,
            )?,
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                extend,
            } => {
                let (mut c0, mut c1) = (point(c0), point(c1));
                let (mut r0, mut r1) = (r0, r1);
                let mut stops = self.stops(color_stops);
                // A negative radius: the colour line cut where the radius
                // is 0, as skrifa leaves it to its client to.
                if r0 < 0. || r1 < 0. {
                    if r0 < 0. && r1 < 0. {
                        return None;
                    }
                    let t = r0 / (r0 - r1);
                    let c = sk::Point::from_xy(c0.x + (c1.x - c0.x) * t, c0.y + (c1.y - c0.y) * t);
                    let at_t = color_at(&stops, t);
                    if r0 < 0. {
                        (c0, r0) = (c, 0.);
                        stops.retain(|stop| stop.0 > t);
                        stops.insert(0, (t, at_t));
                        for stop in &mut stops {
                            stop.0 = (stop.0 - t) / (1. - t);
                        }
                    } else {
                        (c1, r1) = (c, 0.);
                        stops.retain(|stop| stop.0 < t);
                        stops.push((t, at_t));
                        for stop in &mut stops {
                            stop.0 /= t;
                        }
                    }
                }
                sk::RadialGradient::new(
                    c0,
                    r0,
                    c1,
                    r1,
                    gradient_stops(stops),
                    spread(extend),
                    at,
                )?
            }
            Brush::SweepGradient {
                c0,
                start_angle,
                end_angle,
                color_stops,
                extend,
            } => {
                // skrifa's angles go clockwise with y down (as Skia's do):
                // measured in the glyph's space flipped.
                sk::SweepGradient::new(
                    sk::Point::from_xy(c0.x, -c0.y),
                    start_angle,
                    end_angle,
                    gradient_stops(self.stops(color_stops)),
                    spread(extend),
                    at.pre_scale(1., -1.),
                )?
            }
        })
    }

    fn paint(&self, brush: Brush<'_>, at: sk::Transform) -> Option<sk::Paint<'static>> {
        Some(sk::Paint {
            shader: self.shader(brush, at)?,
            anti_alias: true,
            ..sk::Paint::default()
        })
    }
}

impl ColorPainter for Painter<'_, '_> {
    fn push_transform(&mut self, t: PaintTransform) {
        let top = *self.transforms.last().unwrap();
        self.transforms.push(top.pre_concat(transform(t)));
    }

    fn pop_transform(&mut self) {
        self.transforms.pop();
    }

    fn push_clip_glyph(&mut self, glyph_id: GlyphId) {
        let path = self.paths.get(glyph_id).cloned();
        self.push_clip(path);
    }

    fn push_clip_box(&mut self, clip: BoundingBox<f32>) {
        self.push_clip(box_path(clip));
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        let Some(paint) = self.paint(brush, *self.transforms.last().unwrap()) else {
            return;
        };
        let layer = self.layers.last_mut().unwrap();
        let all = sk::Rect::from_xywh(0., 0., layer.width() as f32, layer.height() as f32).unwrap();
        let clip = self.clips.last().unwrap().as_ref();
        layer.fill_rect(all, &paint, sk::Transform::identity(), clip);
    }

    // The glyph's own path filled, rather than a mask of it.
    fn fill_glyph(&mut self, glyph_id: GlyphId, brush_transform: Option<PaintTransform>, brush: Brush<'_>) {
        let brush_transform = brush_transform.map_or(sk::Transform::identity(), transform);
        let Some(paint) = self.paint(brush, brush_transform) else {
            return;
        };
        let Some(path) = self.paths.get(glyph_id) else {
            return;
        };
        let layer = self.layers.last_mut().unwrap();
        let clip = self.clips.last().unwrap().as_ref();
        let at = *self.transforms.last().unwrap();
        layer.fill_path(path, &paint, sk::FillRule::Winding, at, clip);
    }

    fn push_layer(&mut self, _mode: CompositeMode) {
        let (width, height) = (self.layers[0].width(), self.layers[0].height());
        self.layers.push(sk::Pixmap::new(width, height).unwrap());
    }

    fn pop_layer_with_mode(&mut self, mode: CompositeMode) {
        if self.layers.len() < 2 {
            return;
        }
        let layer = self.layers.pop().unwrap();
        let paint = sk::PixmapPaint {
            blend_mode: blend_mode(mode),
            ..sk::PixmapPaint::default()
        };
        let clip = self.clips.last().unwrap().as_ref();
        (self.layers.last_mut().unwrap())
            .draw_pixmap(0, 0, layer.as_ref(), &paint, sk::Transform::identity(), clip);
    }
}

fn gradient_stops(stops: Vec<(f32, sk::Color)>) -> Vec<sk::GradientStop> {
    (stops.into_iter())
        .map(|(offset, color)| sk::GradientStop::new(offset, color))
        .collect()
}

/// The colour `stops` give at `t`, interpolated unpremultiplied.
fn color_at(stops: &[(f32, sk::Color)], t: f32) -> sk::Color {
    let Some(after) = stops.iter().position(|stop| stop.0 >= t) else {
        return stops.last().map_or(sk::Color::TRANSPARENT, |stop| stop.1);
    };
    if after == 0 {
        return stops[0].1;
    }
    let ((o0, c0), (o1, c1)) = (stops[after - 1], stops[after]);
    let f = if o1 > o0 { (t - o0) / (o1 - o0) } else { 0. };
    let mix = |a: f32, b: f32| a + (b - a) * f;
    sk::Color::from_rgba(
        mix(c0.red(), c1.red()),
        mix(c0.green(), c1.green()),
        mix(c0.blue(), c1.blue()),
        mix(c0.alpha(), c1.alpha()),
    )
    .unwrap_or(c0)
}

fn spread(extend: Extend) -> sk::SpreadMode {
    match extend {
        Extend::Repeat => sk::SpreadMode::Repeat,
        Extend::Reflect => sk::SpreadMode::Reflect,
        _ => sk::SpreadMode::Pad,
    }
}

fn blend_mode(mode: CompositeMode) -> sk::BlendMode {
    use sk::BlendMode as B;
    match mode {
        CompositeMode::Clear => B::Clear,
        CompositeMode::Src => B::Source,
        CompositeMode::Dest => B::Destination,
        CompositeMode::DestOver => B::DestinationOver,
        CompositeMode::SrcIn => B::SourceIn,
        CompositeMode::DestIn => B::DestinationIn,
        CompositeMode::SrcOut => B::SourceOut,
        CompositeMode::DestOut => B::DestinationOut,
        CompositeMode::SrcAtop => B::SourceAtop,
        CompositeMode::DestAtop => B::DestinationAtop,
        CompositeMode::Xor => B::Xor,
        CompositeMode::Plus => B::Plus,
        CompositeMode::Screen => B::Screen,
        CompositeMode::Overlay => B::Overlay,
        CompositeMode::Darken => B::Darken,
        CompositeMode::Lighten => B::Lighten,
        CompositeMode::ColorDodge => B::ColorDodge,
        CompositeMode::ColorBurn => B::ColorBurn,
        CompositeMode::HardLight => B::HardLight,
        CompositeMode::SoftLight => B::SoftLight,
        CompositeMode::Difference => B::Difference,
        CompositeMode::Exclusion => B::Exclusion,
        CompositeMode::Multiply => B::Multiply,
        CompositeMode::HslHue => B::Hue,
        CompositeMode::HslSaturation => B::Saturation,
        CompositeMode::HslColor => B::Color,
        CompositeMode::HslLuminosity => B::Luminosity,
        _ => B::SourceOver,
    }
}
