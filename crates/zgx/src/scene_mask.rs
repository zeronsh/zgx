//! Masks of several layers (CSS's comma-separated `mask`): each layer an
//! image or a gradient sized, placed and tiled in the box, shown by its
//! alpha or its luminance, and composited over the layers below it as
//! `mask-composite` says. The layers are composited on the CPU, at device
//! pixels, into the one mask a node has (`Scene::set_mask`), made again as
//! the box or the pixel scale changes: a renderer draws it as any mask.
use super::{ImageMask, Insets, MaskLayout, MaskMode, MaskSize, NodeId, PAINTED, Scene};
use crate::image::ImageData;
use std::sync::Arc;

/// One layer of a mask (`Scene::set_mask_layers`).
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct MaskLayer {
    /// What it shows the node through.
    pub image: MaskImage,
    /// Its size, place, tiling and mode in the box. A gradient's own size is
    /// the box's (it has none of its own, as in CSS), so `Cover` and
    /// `Contain` are the box too.
    pub layout: MaskLayout,
    /// How it goes over the layers below it (the last layer is the
    /// bottom one, its own composite unused, as CSS lists them).
    pub composite: MaskComposite,
    /// The box it is sized and placed in (CSS's `mask-origin`).
    pub origin: MaskBox,
    /// The box it shows within, nothing outside it (CSS's `mask-clip`).
    pub clip: MaskBox,
}
/// A box of a node's (`MaskLayer::origin`, `clip`): its border box, inside
/// its border, or inside its padding too.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaskBox {
    /// The border box.
    #[default]
    Border,
    /// Inside the border.
    Padding,
    /// Inside the padding too.
    Content,
}
/// A mask layer's picture (`MaskLayer::image`).
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum MaskImage {
    /// A gradient over the layer's size.
    Gradient(crate::decoration::Gradient),
    /// An image, its pixels its points unless the layout sizes it.
    Image(Arc<ImageData>),
}
/// How a mask layer goes over those below it (CSS's `mask-composite`),
/// `s` the layer's coverage and `d` what lies below.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaskComposite {
    /// Over them: `s + d (1 - s)`.
    #[default]
    Add,
    /// Where they aren't: `s (1 - d)`.
    Subtract,
    /// Where they are too: `s d`.
    Intersect,
    /// Where one is and not both: `s (1 - d) + d (1 - s)`.
    Exclude,
}
impl MaskComposite {
    fn over(self, s: f32, d: f32) -> f32 {
        match self {
            MaskComposite::Add => s + d * (1. - s),
            MaskComposite::Subtract => s * (1. - d),
            MaskComposite::Intersect => s * d,
            MaskComposite::Exclude => s * (1. - d) + d * (1. - s),
        }
    }
}
/// A node's layers (`Scene::set_mask_layers`) and the box size and pixel
/// scale their mask was last made at.
#[derive(Debug)]
pub(crate) struct MaskLayers {
    pub(crate) layers: Arc<[MaskLayer]>,
    pub(crate) made: Made,
}
/// What a layered mask was made at: its box's size, the pixel scale, and
/// its border and content insets.
pub(crate) type Made = (f32, f32, f32, [f32; 8]);
/// The most pixels a composited mask has a side.
const MASK_PIXELS: u32 = 2048;

/// A layer's coverage at points in a `size` box, sampled at `scale`.
struct Sampler<'a> {
    image: Arc<ImageData>,
    at: (f32, f32),
    drawn: (f32, f32),
    tiles: (bool, bool),
    luminance: bool,
    pixels: &'a [u8],
}
impl Sampler<'_> {
    fn texel(&self, x: i64, y: i64) -> f32 {
        let (w, h) = (
            i64::from(self.image.width()),
            i64::from(self.image.height()),
        );
        let wrap = |v: i64, n: i64, tiles: bool| {
            if tiles {
                v.rem_euclid(n)
            } else {
                v.clamp(0, n - 1)
            }
        };
        let (x, y) = (wrap(x, w, self.tiles.0), wrap(y, h, self.tiles.1));
        let i = ((y * w + x) * 4) as usize;
        let p = &self.pixels[i..i + 4];
        let a = f32::from(p[3]) / 255.;
        if !self.luminance {
            return a;
        }
        // Rec. 709's weights over the premultiplied colour, as the GPU's.
        let luma = 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]);
        if self.image.is_premultiplied() {
            luma / 255.
        } else {
            luma / 255. * a
        }
    }
    /// Coverage at `(x, y)` points in the box.
    fn at(&self, x: f32, y: f32) -> f32 {
        if self.drawn.0 <= 0. || self.drawn.1 <= 0. {
            return 0.;
        }
        let mut u = (x - self.at.0) / self.drawn.0;
        let mut v = (y - self.at.1) / self.drawn.1;
        if self.tiles.0 {
            u = u.rem_euclid(1.);
        } else if !(0. ..1.).contains(&u) {
            return 0.;
        }
        if self.tiles.1 {
            v = v.rem_euclid(1.);
        } else if !(0. ..1.).contains(&v) {
            return 0.;
        }
        let tx = u * self.image.width() as f32 - 0.5;
        let ty = v * self.image.height() as f32 - 0.5;
        let (x0, y0) = (tx.floor(), ty.floor());
        let (fx, fy) = (tx - x0, ty - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let top = self.texel(x0, y0) * (1. - fx) + self.texel(x0 + 1, y0) * fx;
        let bottom = self.texel(x0, y0 + 1) * (1. - fx) + self.texel(x0 + 1, y0 + 1) * fx;
        top * (1. - fy) + bottom * fy
    }
}

/// `layers` composited into one mask over a `size` box at `scale` device
/// pixels a point, `border` and `content` its padding and content boxes'
/// insets: white, its alpha their coverage.
pub(crate) fn composite(
    layers: &[MaskLayer],
    size: (f32, f32),
    scale: f32,
    border: Insets,
    content: Insets,
) -> Option<ImageData> {
    let scale = if scale.is_finite() && scale > 0. {
        scale
    } else {
        1.
    };
    if !(size.0.is_finite() && size.1.is_finite()) || size.0 <= 0. || size.1 <= 0. {
        return None;
    }
    let side = |points: f32| ((points * scale).ceil() as u32).clamp(1, MASK_PIXELS);
    let (columns, rows) = (side(size.0), side(size.1));
    let mut coverage = vec![0f32; (columns * rows) as usize];
    // Each box as its corner and size in the border box's.
    let boxed = |b: MaskBox| -> ((f32, f32), (f32, f32)) {
        let inset = match b {
            MaskBox::Border => return ((0., 0.), size),
            MaskBox::Padding => border,
            MaskBox::Content => content,
        };
        (
            (inset.left, inset.top),
            (
                (size.0 - inset.left - inset.right).max(0.),
                (size.1 - inset.top - inset.bottom).max(0.),
            ),
        )
    };
    // From the bottom layer up.
    for (k, layer) in layers.iter().rev().enumerate() {
        let layout = &layer.layout;
        let (corner, area) = boxed(layer.origin);
        let (image, at, drawn) = match &layer.image {
            MaskImage::Gradient(gradient) => {
                let drawn = match layout.size {
                    MaskSize::Fraction(x, y) => (area.0 * x, area.1 * y),
                    _ => area,
                };
                let at = layout.position.map_or((0., 0.), |(x, y)| {
                    ((area.0 - drawn.0) * x, (area.1 - drawn.1) * y)
                });
                let image = gradient.colors(drawn.0 * scale, drawn.1 * scale);
                (image.map(Arc::new), at, drawn)
            }
            MaskImage::Image(image) => {
                let given = ImageMask {
                    image: image.clone(),
                    offset: (0., 0.),
                    size: (image.width() as f32, image.height() as f32),
                };
                let (at, drawn) = given.placed(Some(layout), area, scale);
                (Some(image.clone()), at, drawn)
            }
        };
        let at = (corner.0 + at.0, corner.1 + at.1);
        // Within its clip box, the part of each pixel inside it (an edge
        // between device pixels shows in part, as Chrome's clip does).
        let ((clip_x, clip_y), (clip_w, clip_h)) = boxed(layer.clip);
        let (step_x, step_y) = (size.0 / columns as f32, size.1 / rows as f32);
        let inside = |at: f32, step: f32, from: f32, length: f32| {
            let (low, high) = (
                (at - step / 2.).max(from),
                (at + step / 2.).min(from + length),
            );
            ((high - low) / step).clamp(0., 1.)
        };
        let Some(image) = image else {
            // Nothing to show: it covers nothing.
            for d in coverage.iter_mut() {
                *d = if k == 0 {
                    0.
                } else {
                    layer.composite.over(0., *d)
                };
            }
            continue;
        };
        let pixels = image.pixels();
        let sampler = Sampler {
            image: image.clone(),
            at,
            drawn,
            tiles: layout.repeat.axes(),
            luminance: layout.mode == MaskMode::Luminance,
            pixels,
        };
        for row in 0..rows {
            let y = (row as f32 + 0.5) * step_y;
            let down = inside(y, step_y, clip_y, clip_h);
            for column in 0..columns {
                let x = (column as f32 + 0.5) * step_x;
                let shown = down * inside(x, step_x, clip_x, clip_w);
                let s = if shown > 0. {
                    sampler.at(x, y) * shown
                } else {
                    0.
                };
                let d = &mut coverage[(row * columns + column) as usize];
                *d = if k == 0 {
                    s
                } else {
                    layer.composite.over(s, *d)
                };
            }
        }
    }
    let pixels: Vec<u8> = coverage
        .iter()
        .flat_map(|&c| {
            let a = (c.clamp(0., 1.) * 255. + 0.5) as u8;
            [a, a, a, a]
        })
        .collect();
    ImageData::new_premultiplied(columns, rows, pixels).ok()
}

impl Scene {
    /// Show node `id`'s subtree through `layers` (CSS's comma-separated
    /// `mask`, the first on top), composited as each says over those below
    /// it, at whatever size the box is laid out; `None`: no more mask. Its
    /// mask is made at the next flush, and again whenever the box's size or
    /// the pixel scale changes. It takes the place of an image or gradient
    /// mask.
    #[doc(hidden)]
    pub fn set_mask_layers(&mut self, id: NodeId, layers: Option<Arc<[MaskLayer]>>) {
        let held = (self.cold.as_ref()).and_then(|cold| cold.mask_layers.get(&id));
        if !self.contains(id) || held.map(|held| &held.layers) == layers.as_ref() {
            return;
        }
        let had = held.is_some();
        let maps = self.cold.get_or_insert_default();
        match layers {
            Some(layers) => {
                maps.mask_layers.insert(
                    id,
                    MaskLayers {
                        layers,
                        made: (-1., -1., -1., [0.; 8]),
                    },
                );
            }
            None => {
                maps.mask_layers.remove(&id);
                if had {
                    self.set_mask(id, None);
                }
            }
        }
        self.sync_cold(id);
        self.invalidate(id, PAINTED);
    }
    /// Whether any node has mask layers.
    #[inline]
    pub(crate) fn has_mask_layers(&self) -> bool {
        (self.cold.as_ref()).is_some_and(|cold| !cold.mask_layers.is_empty())
    }
    /// Node `id`'s mask layers (`set_mask_layers`), if it has them.
    #[doc(hidden)]
    pub fn mask_layers(&self, id: NodeId) -> Option<&[MaskLayer]> {
        (self.cold.as_ref())
            .and_then(|cold| cold.mask_layers.get(&id))
            .map(|held| &*held.layers)
    }
    /// Layered masks' images (`set_mask_layers`) made at their boxes' sizes
    /// and the pixel scale, where either changed.
    #[cold]
    #[inline(never)]
    pub(super) fn place_mask_layers(&mut self) {
        let Some(maps) = &mut self.cold else { return };
        let mut masks = std::mem::take(&mut maps.mask_layers);
        let scale = if self.pixel_scale > 0. {
            self.pixel_scale
        } else {
            1.
        };
        for (id, held) in &mut masks {
            if !self.contains(*id) {
                continue;
            }
            let bounds = self.world_bounds(*id);
            let (border, content) = (self.layout_border(*id), self.content_insets(*id));
            let sides = |i: Insets| [i.top, i.right, i.bottom, i.left];
            let (b, c) = (sides(border), sides(content));
            let made = (
                bounds.width,
                bounds.height,
                scale,
                [b[0], b[1], b[2], b[3], c[0], c[1], c[2], c[3]],
            );
            if held.made == made {
                continue;
            }
            held.made = made;
            let size = (bounds.width, bounds.height);
            let mask =
                composite(&held.layers, size, scale, border, content).map(|image| ImageMask {
                    image: Arc::new(image),
                    offset: (0., 0.),
                    size,
                });
            self.set_mask(*id, mask);
        }
        if let Some(maps) = &mut self.cold {
            maps.mask_layers = masks;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::GradientStop;
    use crate::decoration::{Gradient, ImageRepeat};
    use crate::scene::{Color, Style};

    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> MaskImage {
        let pixels: Vec<u8> = (0..width * height).flat_map(|_| rgba).collect();
        MaskImage::Image(Arc::new(ImageData::new(width, height, pixels).unwrap()))
    }
    fn layer(image: MaskImage, composite: MaskComposite, layout: MaskLayout) -> MaskLayer {
        MaskLayer {
            image,
            layout,
            composite,
            origin: MaskBox::Border,
            clip: MaskBox::Border,
        }
    }
    /// Coverage of `image` at pixel (`x`, `y`).
    fn at(image: &ImageData, x: u32, y: u32) -> u8 {
        image.pixels()[((y * image.width() + x) * 4 + 3) as usize]
    }

    #[test]
    fn layers_composite_as_css_says() {
        // The left half on top, the whole box below.
        let left = MaskLayout {
            size: MaskSize::Fraction(0.5, 1.),
            position: Some((0., 0.)),
            ..Default::default()
        };
        let whole = MaskLayout {
            size: MaskSize::Fraction(1., 1.),
            ..Default::default()
        };
        let half = |composite| {
            composite_of(&[
                layer(solid(1, 1, [0, 0, 0, 255]), composite, left),
                layer(solid(1, 1, [0, 0, 0, 128]), MaskComposite::Intersect, whole),
            ])
        };
        fn composite_of(layers: &[MaskLayer]) -> ImageData {
            composite(layers, (20., 10.), 1., Insets::default(), Insets::default()).unwrap()
        }
        let cases = [
            (MaskComposite::Add, [255, 128]),
            (MaskComposite::Subtract, [127, 0]),
            (MaskComposite::Intersect, [128, 0]),
            (MaskComposite::Exclude, [127, 128]),
        ];
        for (composite, [inside, outside]) in cases {
            let image = half(composite);
            assert_eq!((image.width(), image.height()), (20, 10));
            assert_eq!(at(&image, 4, 5), inside, "{composite:?} inside");
            assert_eq!(at(&image, 15, 5), outside, "{composite:?} outside");
        }
    }

    #[test]
    fn layers_tile_shine_and_sample_at_device_pixels() {
        // White then black, a texel a device pixel, tiled across 2 points
        // at a time and shown by its luminance: the black shows nothing.
        let checks: Vec<u8> = [
            [255u8, 255, 255, 255],
            [255; 4],
            [0, 0, 0, 255],
            [0, 0, 0, 255],
        ]
        .iter()
        .flat_map(|&c| c)
        .collect();
        let image = MaskImage::Image(Arc::new(ImageData::new(4, 1, checks).unwrap()));
        let tiled = MaskLayout {
            size: MaskSize::Fraction(0.2, 1.),
            repeat: ImageRepeat::RepeatX,
            mode: MaskMode::Luminance,
            ..Default::default()
        };
        let none = Insets::default();
        let mask = composite(
            &[layer(image, MaskComposite::Add, tiled)],
            (10., 4.),
            2.,
            none,
            none,
        )
        .unwrap();
        assert_eq!((mask.width(), mask.height()), (20, 8));
        let row: Vec<u8> = (0..8).map(|x| at(&mask, x, 4)).collect();
        assert_eq!(row, [255, 255, 0, 0, 255, 255, 0, 0]);
        assert_eq!(at(&mask, 19, 4), 0);
        // A gradient's size is the box's: black to clear down it.
        let stops = [
            GradientStop {
                offset: 0.,
                color: Color(0, 0, 0, 255),
            },
            GradientStop {
                offset: 1.,
                color: Color(0, 0, 0, 0),
            },
        ];
        let down = MaskImage::Gradient(Gradient::Linear {
            angle: std::f32::consts::FRAC_PI_2,
            stops: stops.to_vec().into(),
        });
        let mask = composite(
            &[layer(down, MaskComposite::Add, MaskLayout::default())],
            (10., 4.),
            2.,
            none,
            none,
        )
        .unwrap();
        assert!(at(&mask, 10, 0) > 200, "{}", at(&mask, 10, 0));
        assert!(at(&mask, 10, 7) < 55, "{}", at(&mask, 10, 7));
    }

    /// A layer is sized and placed in its origin box and shows only within
    /// its clip box (CSS's `mask-origin` and `mask-clip`).
    #[test]
    fn layers_lie_in_their_origin_box_and_show_in_their_clip_box() {
        // 30 by 20, a border of 2 and padding of 3: the content box is
        // (5, 5) to (25, 15), the padding box (2, 2) to (28, 18).
        let border = Insets::all(2.);
        let content = Insets::all(5.);
        let whole = MaskLayout {
            size: MaskSize::Fraction(1., 1.),
            ..Default::default()
        };
        let mask = |origin, clip, layout| {
            let layers = [MaskLayer {
                origin,
                clip,
                ..layer(solid(1, 1, [0, 0, 0, 255]), MaskComposite::Add, layout)
            }];
            composite(&layers, (30., 20.), 1., border, content).unwrap()
        };
        let row = |image: &ImageData| [1, 3, 6, 15, 24, 27, 29].map(|x| at(image, x, 10));
        // The content box's whole, nothing past it.
        let image = mask(MaskBox::Content, MaskBox::Border, whole);
        assert_eq!(row(&image), [0, 0, 255, 255, 255, 0, 0]);
        // Tiled from the content box, shown to the padding box's edge.
        let tiled = MaskLayout {
            repeat: crate::decoration::ImageRepeat::Repeat,
            ..whole
        };
        let image = mask(MaskBox::Content, MaskBox::Padding, tiled);
        assert_eq!(row(&image), [0, 255, 255, 255, 255, 255, 0]);
        // An edge between pixels shows the part of the pixel inside it.
        let half = Insets::all(2.5);
        let layers = [MaskLayer {
            clip: MaskBox::Padding,
            ..layer(solid(1, 1, [0, 0, 0, 255]), MaskComposite::Add, whole)
        }];
        let image = composite(&layers, (30., 20.), 1., half, half).unwrap();
        assert_eq!([1, 2, 3].map(|x| at(&image, x, 10)), [0, 128, 255]);
    }

    /// A radial gradient off the centre is CSS's `ellipse farthest-corner`:
    /// shaped as its farthest sides have it, not as the box is.
    #[test]
    fn off_centre_radials_take_the_farthest_sides_shape() {
        use crate::decoration::RadialStops;
        let stops = RadialStops::from([
            GradientStop {
                offset: 0.,
                color: Color(0, 0, 0, 255),
            },
            GradientStop {
                offset: 1.,
                color: Color(0, 0, 0, 0),
            },
        ]);
        let off = Gradient::Radial {
            center: (0.25, 0.5),
            radius: 1.,
            stops,
        };
        let image = off.colors(8., 8.).unwrap();
        // At (0.9375, 0.5625) of the box: 0.69 across of 0.75√2, 0.06 down
        // of 0.5√2, so 0.65 of the way out (the box's shape would give 0.77).
        let alpha = at(&image, 7, 4);
        assert!((86..=90).contains(&alpha), "{alpha}");
    }

    #[test]
    fn a_node_takes_its_layers_mask_at_its_size_and_follows_it() {
        let mut scene = Scene::new(100., 100.);
        let root = scene.root();
        let id = scene.append(
            root,
            crate::scene::NodeKind::Rect(Color(255, 0, 0, 255)),
            Style {
                width: Some(30.),
                height: Some(20.),
                ..Default::default()
            },
        );
        let layers: Arc<[MaskLayer]> = [layer(
            solid(1, 1, [0, 0, 0, 255]),
            MaskComposite::Add,
            MaskLayout {
                size: MaskSize::Fraction(1., 1.),
                ..Default::default()
            },
        )]
        .into();
        scene.set_mask_layers(id, Some(layers.clone()));
        assert_eq!(scene.mask_layers(id), Some(&*layers));
        scene.flush();
        let mask = scene.mask(id).expect("made at the flush");
        assert_eq!(mask.size, (30., 20.));
        assert_eq!((mask.image.width(), mask.image.height()), (30, 20));
        scene.set_style(
            id,
            Style {
                width: Some(40.),
                height: Some(20.),
                ..Default::default()
            },
        );
        scene.flush();
        assert_eq!(scene.mask(id).unwrap().size, (40., 20.));
        scene.set_mask_layers(id, None);
        assert!(scene.mask(id).is_none());
        assert!(scene.mask_layers(id).is_none());
    }
}
