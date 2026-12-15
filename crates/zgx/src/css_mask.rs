//! CSS's `mask-image`, `mask-size`, `mask-position` and `mask-repeat`
//! (`CssMask`): read from and written as CSS, and filled into an image mask
//! for a box's size at the flush.

use std::sync::Arc;

use crate::css_gradient::split_top;
use crate::decoration::CssGradient;
use crate::image::ImageData;
use crate::scene::Color;
use crate::scene::ImageMask;

/// CSS's mask layers over a box: `mask-image`'s images, gradients or
/// images, each sized, placed and repeated across the box as a background
/// is (`mask-size`, `mask-position`, `mask-repeat`, their lists repeated to
/// the images' count as CSS repeats them), from its border box, and added
/// together (`mask-composite: add`). The box and its subtree show through
/// their alpha.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct CssMask {
    /// `mask-image`'s layers, top first.
    pub images: Vec<MaskImage>,
    /// `mask-size`'s, repeated to the images' count.
    pub sizes: Vec<MaskSize>,
    /// `mask-position`'s, across and down.
    pub positions: Vec<(MaskOffset, MaskOffset)>,
    /// `mask-repeat`'s, across and down.
    pub repeats: Vec<(MaskRepeat, MaskRepeat)>,
}

/// One of `mask-image`'s layers.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum MaskImage {
    /// `none`: no layer, though it counts in the lists.
    None,
    /// One of CSS's gradients, over its tile.
    Gradient(CssGradient),
    /// `url(src)`, its picture once loaded: until then, or if it never
    /// loads, a layer of nothing (hiding what only it would show).
    Image {
        /// What `url()` names.
        src: Arc<str>,
        /// Its picture.
        image: Option<Arc<ImageData>>,
    },
}

/// A mask tile's size (`mask-size`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaskSize {
    /// As large as covers the box, keeping an image's proportions.
    Cover,
    /// As large as fits in it.
    Contain,
    /// Its width and height; `None` (`auto`) from the other and the
    /// image's proportions, or its own size, or (a gradient's) the box's.
    Sized(Option<MaskLength>, Option<MaskLength>),
}

/// A length in a mask's size or position.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaskLength {
    /// Points.
    Px(f32),
    /// A fraction of the box (for a position, of the room the tile leaves).
    Fraction(f32),
}

/// Where a mask's tile lies along one way: from the box's start, or its end
/// (`right 10px`, `bottom 20%`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskOffset {
    /// From the end, not the start.
    pub from_end: bool,
    /// How far.
    pub by: MaskLength,
}

/// How a mask's tile repeats along one way (`mask-repeat`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskRepeat {
    /// Over and over, from where it lies.
    Repeat,
    /// As many as fit whole, spread to the edges.
    Space,
    /// As many as fit, stretched to fill the box.
    Round,
    /// Once.
    NoRepeat,
}

impl MaskLength {
    fn of(self, whole: f32) -> f32 {
        match self {
            MaskLength::Px(v) => v,
            MaskLength::Fraction(f) => f * whole,
        }
    }
}

impl MaskOffset {
    const START: MaskOffset = MaskOffset {
        from_end: false,
        by: MaskLength::Fraction(0.),
    };
    const CENTER: MaskOffset = MaskOffset {
        from_end: false,
        by: MaskLength::Fraction(0.5),
    };
    /// Where the tile starts, `room` the box's length less the tile's.
    fn start(self, room: f32) -> f32 {
        match self.from_end {
            false => self.by.of(room),
            true => room - self.by.of(room),
        }
    }
}

/// The most texels a mask holds: past it, it is made coarser.
const MOST: f32 = 4_194_304.;

impl CssMask {
    /// `mask-image`'s `text` (gradients, `url()`s and `none`, comma
    /// separated; its colours read by zgx's), with no `url()` loaded, and
    /// the other three at their initial values: `None` if zgx can't read it.
    pub fn parse(text: &str) -> Option<Self> {
        Self::parse_with(text, &crate::theme::parse_color, &mut |_| None)
    }

    /// `parse`, its colours read by `color` and its `url()`s' pictures by
    /// `load` (`None`: not loaded, or not a picture).
    pub fn parse_with(
        text: &str,
        color: &dyn Fn(&str) -> Option<Color>,
        load: &mut dyn FnMut(&str) -> Option<Arc<ImageData>>,
    ) -> Option<Self> {
        let images = split_top(text.trim(), ',')
            .into_iter()
            .map(|layer| image(layer, color, load))
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            images,
            sizes: vec![MaskSize::Sized(None, None)],
            positions: vec![(MaskOffset::START, MaskOffset::START)],
            repeats: vec![(MaskRepeat::Repeat, MaskRepeat::Repeat)],
        })
    }

    /// `mask-size`'s `text`, if zgx reads it (`false`: it keeps its own).
    pub fn set_size(&mut self, text: &str) -> bool {
        list(text, size).map(|sizes| self.sizes = sizes).is_some()
    }

    /// `mask-position`'s `text`, if zgx reads it.
    pub fn set_position(&mut self, text: &str) -> bool {
        list(text, position)
            .map(|positions| self.positions = positions)
            .is_some()
    }

    /// `mask-repeat`'s `text`, if zgx reads it.
    pub fn set_repeat(&mut self, text: &str) -> bool {
        list(text, repeat)
            .map(|repeats| self.repeats = repeats)
            .is_some()
    }

    /// Whether any layer has an image (none: nothing is masked).
    pub fn masks(&self) -> bool {
        self.images.iter().any(|i| !matches!(i, MaskImage::None))
    }

    /// It as CSS's declarations: `mask-image:…;mask-size:…;mask-position:…;
    /// mask-repeat:…;` (what the DOM draws; `parse` and the setters read
    /// each back).
    pub fn css(&self) -> String {
        let join = |parts: Vec<String>| parts.join(", ");
        let images = join(self.images.iter().map(image_css).collect());
        let sizes = join(self.sizes.iter().map(|s| size_css(*s)).collect());
        let positions = join(
            (self.positions.iter())
                .map(|(x, y)| format!("{} {}", offset_css(*x, "right"), offset_css(*y, "bottom")))
                .collect(),
        );
        let repeats = join(self.repeats.iter().map(|r| repeat_css(*r)).collect());
        format!(
            "mask-image:{images};mask-size:{sizes};mask-position:{positions};mask-repeat:{repeats};"
        )
    }

    /// Its layers' alpha over a box of `size` points, a texel a device
    /// pixel at `scale` (coarser past `MOST` texels), from the box's
    /// top-left corner: `None` with no image to mask with.
    pub fn mask(&self, (w, h): (f32, f32), scale: f32) -> Option<ImageMask> {
        if !self.masks() || !(w > 0. && h > 0. && w.is_finite() && h.is_finite()) {
            return None;
        }
        let scale = if scale > 0. && scale.is_finite() {
            scale
        } else {
            1.
        };
        let scale = scale.min((MOST / (w * h)).sqrt());
        let (cols, rows) = ((w * scale).ceil().max(1.), (h * scale).ceil().max(1.));
        let (cols, rows) = (cols as usize, rows as usize);
        let mut alpha = vec![0f32; cols * rows];
        for (i, layer) in self.images.iter().enumerate() {
            let size = self.sizes[i % self.sizes.len()];
            let position = self.positions[i % self.positions.len()];
            let repeat = self.repeats[i % self.repeats.len()];
            add_layer(
                &mut alpha,
                (cols, rows),
                (w, h),
                scale,
                layer,
                size,
                position,
                repeat,
            );
        }
        let mut rgba = Vec::with_capacity(cols * rows * 4);
        for a in alpha {
            rgba.extend_from_slice(&[255, 255, 255, (a.clamp(0., 1.) * 255.).round() as u8]);
        }
        let image = ImageData::new(cols as u32, rows as u32, rgba).ok()?;
        Some(ImageMask {
            image: Arc::new(image),
            offset: (0., 0.),
            size: (cols as f32 / scale, rows as f32 / scale),
        })
    }
}

/// One layer's alpha added to `alpha` (`cols` by `rows` texels over a box
/// `w` by `h` points): its tiles placed as CSS places a background's, each
/// texel sampled at its middle.
#[allow(clippy::too_many_arguments)]
fn add_layer(
    alpha: &mut [f32],
    (cols, rows): (usize, usize),
    (w, h): (f32, f32),
    scale: f32,
    layer: &MaskImage,
    size: MaskSize,
    (px, py): (MaskOffset, MaskOffset),
    (rx, ry): (MaskRepeat, MaskRepeat),
) {
    enum Source<'a> {
        Gradient(crate::decoration::ResolvedGradient),
        Image(&'a [u8], usize, usize),
    }
    let intrinsic = match layer {
        MaskImage::None => return,
        MaskImage::Gradient(_) => None,
        MaskImage::Image { image: None, .. } => return,
        MaskImage::Image {
            image: Some(image), ..
        } => {
            if image.width() == 0 || image.height() == 0 {
                return;
            }
            Some((image.width() as f32, image.height() as f32))
        }
    };
    let (mut tw, mut th) = match size {
        MaskSize::Cover | MaskSize::Contain => match intrinsic {
            Some((iw, ih)) => {
                let r = match size {
                    MaskSize::Cover => (w / iw).max(h / ih),
                    _ => (w / iw).min(h / ih),
                };
                (iw * r, ih * r)
            }
            None => (w, h),
        },
        MaskSize::Sized(Some(x), Some(y)) => (x.of(w), y.of(h)),
        MaskSize::Sized(Some(x), None) => {
            let x = x.of(w);
            (x, intrinsic.map_or(h, |(iw, ih)| x * ih / iw))
        }
        MaskSize::Sized(None, Some(y)) => {
            let y = y.of(h);
            (intrinsic.map_or(w, |(iw, ih)| y * iw / ih), y)
        }
        MaskSize::Sized(None, None) => intrinsic.unwrap_or((w, h)),
    };
    if !(tw > 0. && th > 0. && tw.is_finite() && th.is_finite()) {
        return;
    }
    // `round`: as many as fit, stretched to fill; the other way follows to
    // keep the proportions where its size is `auto`.
    let auto = |of_x: bool| match size {
        MaskSize::Sized(x, y) => (if of_x { x } else { y }).is_none(),
        _ => false,
    };
    let (ow, oh) = (tw, th);
    if rx == MaskRepeat::Round {
        tw = w / (w / tw).round().max(1.);
    }
    if ry == MaskRepeat::Round {
        th = h / (h / th).round().max(1.);
    }
    if rx == MaskRepeat::Round && ry != MaskRepeat::Round && auto(false) {
        th = oh * tw / ow;
    }
    if ry == MaskRepeat::Round && rx != MaskRepeat::Round && auto(true) {
        tw = ow * th / oh;
    }
    let source = match layer {
        MaskImage::Gradient(gradient) => match gradient.resolve(tw, th) {
            Some(resolved) => Source::Gradient(resolved),
            None => return,
        },
        MaskImage::Image {
            image: Some(image), ..
        } => Source::Image(
            image.pixels(),
            image.width() as usize,
            image.height() as usize,
        ),
        _ => return,
    };
    // Each column's and row's place in its tile (0 to 1), if in one.
    let across = places(cols, w, tw, px, rx, scale);
    let down = places(rows, h, th, py, ry, scale);
    for (row, v) in down.iter().enumerate() {
        let Some(v) = v else { continue };
        let line = &mut alpha[row * cols..(row + 1) * cols];
        for (out, u) in line.iter_mut().zip(&across) {
            let Some(u) = u else { continue };
            let a = match &source {
                Source::Gradient(g) => g.color(u * tw, v * th)[3],
                Source::Image(pixels, iw, ih) => sample(pixels, (*iw, *ih), (*u, *v)),
            };
            *out = a + *out * (1. - a);
        }
    }
}

/// Where each of `count` texels' middles lies in a tile `tile` points long
/// placed along a box `length` long: a fraction of the tile, or none
/// between tiles or outside the only one. A tile starts on a whole device
/// pixel, as Chrome places backgrounds.
fn places(
    count: usize,
    length: f32,
    tile: f32,
    at: MaskOffset,
    repeat: MaskRepeat,
    scale: f32,
) -> Vec<Option<f32>> {
    let (start, period) = match repeat {
        MaskRepeat::Space if (length / tile).floor() >= 2. => {
            let fit = (length / tile).floor();
            (0., tile + (length - fit * tile) / (fit - 1.))
        }
        MaskRepeat::Repeat | MaskRepeat::Round => (at.start(length - tile), tile),
        _ => (at.start(length - tile), f32::INFINITY),
    };
    let start = (start * scale).round() / scale;
    (0..count)
        .map(|i| {
            let mut d = (i as f32 + 0.5) / scale - start;
            if period.is_finite() {
                d = d.rem_euclid(period);
            }
            (0. ..tile).contains(&d).then(|| d / tile)
        })
        .collect()
}

/// An image's alpha at (`u`, `v`) (fractions of it), bilinear between its
/// pixels' middles, its edges held.
fn sample(pixels: &[u8], (w, h): (usize, usize), (u, v): (f32, f32)) -> f32 {
    let x = (u * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize| pixels.get((y * w + x) * 4 + 3).copied().unwrap_or(0) as f32;
    let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * fx;
    let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * fx;
    (top + (bottom - top) * fy) / 255.
}

/// One of `mask-image`'s layers.
fn image(
    text: &str,
    color: &dyn Fn(&str) -> Option<Color>,
    load: &mut dyn FnMut(&str) -> Option<Arc<ImageData>>,
) -> Option<MaskImage> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("none") {
        return Some(MaskImage::None);
    }
    if let Some(inner) = text.strip_prefix("url(").and_then(|t| t.strip_suffix(')')) {
        let inner = inner.trim();
        let src = match inner.chars().next() {
            Some(q @ ('"' | '\'')) => inner.strip_prefix(q)?.strip_suffix(q)?,
            _ => inner,
        };
        if src.is_empty() {
            return None;
        }
        return Some(MaskImage::Image {
            src: src.into(),
            image: load(src),
        });
    }
    CssGradient::parse_with(text, color).map(MaskImage::Gradient)
}

/// A comma-separated list of `one`s, all of them read.
fn list<T>(text: &str, one: fn(&[&str]) -> Option<T>) -> Option<Vec<T>> {
    let items = (text.split(','))
        .map(|item| one(&item.split_whitespace().collect::<Vec<_>>()))
        .collect::<Option<Vec<_>>>()?;
    (!items.is_empty()).then_some(items)
}

/// A length: `N%` (a fraction), `Npx` or a bare 0.
fn length(word: &str) -> Option<MaskLength> {
    let number = |n: &str| n.parse::<f32>().ok().filter(|n| n.is_finite());
    if let Some(n) = word.strip_suffix('%') {
        return Some(MaskLength::Fraction(number(n)? / 100.));
    }
    if let Some(n) = word.strip_suffix("px") {
        return Some(MaskLength::Px(number(n)?));
    }
    (number(word)? == 0.).then_some(MaskLength::Px(0.))
}

/// `mask-size`'s one layer.
fn size(words: &[&str]) -> Option<MaskSize> {
    let side = |word: &str| match word {
        "auto" => Some(None),
        _ => length(word).filter(|l| l.of(1.) >= 0.).map(Some),
    };
    match words {
        ["cover"] => Some(MaskSize::Cover),
        ["contain"] => Some(MaskSize::Contain),
        [x] => Some(MaskSize::Sized(side(x)?, None)),
        [x, y] => Some(MaskSize::Sized(side(x)?, side(y)?)),
        _ => None,
    }
}

/// `mask-repeat`'s one layer.
fn repeat(words: &[&str]) -> Option<(MaskRepeat, MaskRepeat)> {
    let one = |word: &str| match word {
        "repeat" => Some(MaskRepeat::Repeat),
        "space" => Some(MaskRepeat::Space),
        "round" => Some(MaskRepeat::Round),
        "no-repeat" => Some(MaskRepeat::NoRepeat),
        _ => None,
    };
    match words {
        ["repeat-x"] => Some((MaskRepeat::Repeat, MaskRepeat::NoRepeat)),
        ["repeat-y"] => Some((MaskRepeat::NoRepeat, MaskRepeat::Repeat)),
        [both] => one(both).map(|r| (r, r)),
        [x, y] => Some((one(x)?, one(y)?)),
        _ => None,
    }
}

/// `mask-position`'s one layer: one or two values (keywords, lengths), or
/// three or four (keywords, each but `center` with an offset from its
/// edge).
fn position(words: &[&str]) -> Option<(MaskOffset, MaskOffset)> {
    // A keyword's way (`Some(true)` across) and offset.
    let keyword = |word: &str| -> Option<(Option<bool>, MaskOffset)> {
        let at = |from_end, f| MaskOffset {
            from_end,
            by: MaskLength::Fraction(f),
        };
        Some(match word {
            "left" => (Some(true), at(false, 0.)),
            "right" => (Some(true), at(false, 1.)),
            "top" => (Some(false), at(false, 0.)),
            "bottom" => (Some(false), at(false, 1.)),
            "center" => (None, MaskOffset::CENTER),
            _ => return None,
        })
    };
    let value = |word: &str| -> Option<(Option<bool>, MaskOffset)> {
        keyword(word).or_else(|| {
            let by = length(word)?;
            Some((
                Some(true),
                MaskOffset {
                    from_end: false,
                    by,
                },
            ))
        })
    };
    match words {
        [one] => {
            let (way, at) = value(one)?;
            Some(match way {
                Some(false) => (MaskOffset::CENTER, at),
                _ => (at, MaskOffset::CENTER),
            })
        }
        [a, b] => match (keyword(a), keyword(b)) {
            // Two keywords, either way round, but not two of one way.
            (Some((wa, a)), Some((wb, b))) => match (wa, wb) {
                (Some(true), Some(true)) | (Some(false), Some(false)) => None,
                (Some(false), _) | (_, Some(true)) => Some((b, a)),
                _ => Some((a, b)),
            },
            // A length: across, then down.
            (ka, kb) => {
                let x = match ka {
                    Some((Some(false), _)) => return None,
                    Some((_, at)) => at,
                    None => value(a)?.1,
                };
                let y = match kb {
                    Some((Some(true), _)) => return None,
                    Some((_, at)) => at,
                    None => value(b)?.1,
                };
                Some((x, y))
            }
        },
        [_, _, _] | [_, _, _, _] => {
            // Keywords, each followed by its offset from that edge.
            let (mut x, mut y, mut centers) = (None, None, 0);
            let mut i = 0;
            while i < words.len() {
                let edge = words[i];
                let (way, _) = keyword(edge)?;
                let by = words.get(i + 1).and_then(|w| length(w));
                i += 1 + usize::from(by.is_some());
                let at = match (edge, by) {
                    ("center", Some(_)) => return None,
                    ("center", None) => MaskOffset::CENTER,
                    (edge, by) => MaskOffset {
                        from_end: matches!(edge, "right" | "bottom"),
                        by: by.unwrap_or(MaskLength::Fraction(0.)),
                    },
                };
                match way {
                    Some(true) if x.is_none() => x = Some(at),
                    Some(false) if y.is_none() => y = Some(at),
                    None => centers += 1,
                    _ => return None,
                }
            }
            match (x, y, centers) {
                (Some(x), Some(y), 0) => Some((x, y)),
                (Some(x), None, 1) => Some((x, MaskOffset::CENTER)),
                (None, Some(y), 1) => Some((MaskOffset::CENTER, y)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn num(value: f32) -> String {
    let rounded = (value * 1000.).round() / 1000.;
    if rounded == rounded.trunc() {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

fn length_css(length: MaskLength) -> String {
    match length {
        MaskLength::Px(v) => format!("{}px", num(v)),
        MaskLength::Fraction(f) => format!("{}%", num(f * 100.)),
    }
}

fn image_css(image: &MaskImage) -> String {
    match image {
        MaskImage::None => "none".into(),
        MaskImage::Gradient(g) => g.css(),
        MaskImage::Image { src, .. } => format!("url(\"{src}\")"),
    }
}

fn size_css(size: MaskSize) -> String {
    let side = |s: Option<MaskLength>| s.map_or("auto".into(), length_css);
    match size {
        MaskSize::Cover => "cover".into(),
        MaskSize::Contain => "contain".into(),
        MaskSize::Sized(x, y) => format!("{} {}", side(x), side(y)),
    }
}

/// An offset, `end` its way's far edge's keyword.
fn offset_css(at: MaskOffset, end: &str) -> String {
    match at.from_end {
        false => length_css(at.by),
        true => format!("{end} {}", length_css(at.by)),
    }
}

fn repeat_css((x, y): (MaskRepeat, MaskRepeat)) -> String {
    let one = |r| match r {
        MaskRepeat::Repeat => "repeat",
        MaskRepeat::Space => "space",
        MaskRepeat::Round => "round",
        MaskRepeat::NoRepeat => "no-repeat",
    };
    format!("{} {}", one(x), one(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(image: &str) -> CssMask {
        CssMask::parse(image).unwrap()
    }

    #[test]
    fn masks_read_as_css_writes_them() {
        let mut m = mask("linear-gradient(#000, transparent), none, url('a b.png')");
        assert_eq!(m.images.len(), 3);
        assert!(
            matches!(&m.images[2], MaskImage::Image { src, image: None } if &**src == "a b.png")
        );
        assert!(m.set_size("50% auto, cover, 10px 20px"));
        assert!(m.set_position("right 10px bottom 20%, center, top"));
        assert!(m.set_repeat("no-repeat, repeat-x, space round"));
        let css = m.css();
        assert!(
            css.contains("mask-size:50% auto, cover, 10px 20px;"),
            "{css}"
        );
        assert!(
            css.contains("mask-position:right 10px bottom 20%, 50% 50%, 50% 0%;"),
            "{css}"
        );
        assert!(
            css.contains("mask-repeat:no-repeat no-repeat, repeat no-repeat, space round;"),
            "{css}"
        );
        // Each list read back as it was written.
        let mut again = mask("linear-gradient(#000, transparent), none, url('a b.png')");
        let field = |name: &str| {
            let at = css.find(&format!("{name}:")).unwrap() + name.len() + 1;
            css[at..at + css[at..].find(';').unwrap()].to_string()
        };
        assert!(again.set_size(&field("mask-size")));
        assert!(again.set_position(&field("mask-position")));
        assert!(again.set_repeat(&field("mask-repeat")));
        assert_eq!(again, m);
        // What zgx doesn't read.
        assert!(CssMask::parse("image-set(a.png 1x)").is_none());
        assert!(!m.set_size("auto auto auto"));
        assert!(!m.set_position("center 10px left"));
        assert!(!m.set_repeat("diagonal"));
        assert!(!mask("none").masks());
    }

    #[test]
    fn positions_read_as_backgrounds_do() {
        let p = |text: &str| position(&text.split_whitespace().collect::<Vec<_>>());
        let at = |f| MaskOffset {
            from_end: false,
            by: MaskLength::Fraction(f),
        };
        assert_eq!(p("top"), Some((MaskOffset::CENTER, at(0.))));
        assert_eq!(p("top right"), Some((at(1.), at(0.))));
        assert_eq!(p("left bottom"), Some((at(0.), at(1.))));
        assert_eq!(p("center left"), Some((at(0.), MaskOffset::CENTER)));
        assert_eq!(
            p("10px top"),
            Some((
                MaskOffset {
                    from_end: false,
                    by: MaskLength::Px(10.)
                },
                at(0.)
            ))
        );
        assert_eq!(p("top 10px"), None);
        assert_eq!(p("left right"), None);
        assert_eq!(
            p("bottom 5px center"),
            Some((
                MaskOffset::CENTER,
                MaskOffset {
                    from_end: true,
                    by: MaskLength::Px(5.)
                }
            ))
        );
    }

    /// The texel at (`x`, `y`)'s alpha, of 255.
    fn alpha(m: &ImageMask, x: usize, y: usize) -> u8 {
        let w = m.image.width() as usize;
        m.image.pixels()[(y * w + x) * 4 + 3]
    }

    #[test]
    fn tiles_lie_as_backgrounds_do() {
        // A hard-edged gradient, half opaque: its left half shows.
        let mut m = mask("linear-gradient(to right, #000 50%, transparent 50%)");
        let full = m.mask((40., 20.), 1.).unwrap();
        assert_eq!((full.image.width(), full.size), (40, (40., 20.)));
        assert_eq!((alpha(&full, 19, 5), alpha(&full, 20, 5)), (255, 0));
        // Tiles 10 wide repeat: every other 5 points.
        assert!(m.set_size("10px 100%"));
        let tiled = m.mask((40., 20.), 1.).unwrap();
        let row: Vec<u8> = (0..20).map(|x| alpha(&tiled, x, 5)).collect();
        assert_eq!(
            &row[..12],
            &[255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 255, 255]
        );
        // One tile, at the right: nothing else.
        assert!(m.set_repeat("no-repeat"));
        assert!(m.set_position("right"));
        let one = m.mask((40., 20.), 1.).unwrap();
        let row: Vec<u8> = (0..40).map(|x| alpha(&one, x, 5)).collect();
        assert!(row[..30].iter().all(|a| *a == 0) && row[30..35].iter().all(|a| *a == 255));
        // `space`: three tiles of 12 in 40, spread to the edges (14 apart).
        assert!(m.set_size("12px 100%"));
        assert!(m.set_repeat("space no-repeat"));
        let spaced = m.mask((40., 20.), 1.).unwrap();
        let shown: Vec<usize> = (0..40).filter(|x| alpha(&spaced, *x, 5) == 255).collect();
        let tiles = [0..6, 14..20, 28..34];
        assert_eq!(shown, tiles.into_iter().flatten().collect::<Vec<_>>());
        // `round`: 40 in tiles of 12 is three of 13.33.
        assert!(m.set_repeat("round no-repeat"));
        let round = m.mask((40., 20.), 1.).unwrap();
        assert_eq!((alpha(&round, 6, 5), alpha(&round, 7, 5)), (255, 0));
        // At 2x, a texel a device pixel.
        let fine = m.mask((40., 20.), 2.).unwrap();
        assert_eq!((fine.image.width(), fine.size), (80, (40., 20.)));
    }

    #[test]
    fn images_mask_by_their_alpha() {
        // A 2×1 picture, opaque then clear, over a box 4 wide.
        let picture = Arc::new(ImageData::new(2, 1, vec![9, 9, 9, 255, 9, 9, 9, 0]).unwrap());
        let mut m = CssMask::parse_with("url(p.png)", &|_| None, &mut |src| {
            (src == "p.png").then(|| picture.clone())
        })
        .unwrap();
        assert!(m.set_size("100% 100%"));
        let made = m.mask((4., 2.), 1.).unwrap();
        let row: Vec<u8> = (0..4).map(|x| alpha(&made, x, 0)).collect();
        assert_eq!(row, [255, 191, 64, 0]);
        // Not loaded: a layer of nothing, so nothing shows.
        let unloaded = CssMask::parse("url(q.png)").unwrap();
        let made = unloaded.mask((4., 2.), 1.).unwrap();
        assert!((0..4).all(|x| alpha(&made, x, 0) == 0));
        // Two layers add.
        let both = mask(
            "linear-gradient(to right, #000 50%, transparent 50%), \
             linear-gradient(to right, transparent 50%, #0008 50%)",
        );
        let made = both.mask((4., 2.), 1.).unwrap();
        let row: Vec<u8> = (0..4).map(|x| alpha(&made, x, 0)).collect();
        assert_eq!(row, [255, 255, 136, 136]);
    }
}
