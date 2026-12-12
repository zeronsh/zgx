//! Optional detailed paint styles; ordinary quads keep their existing fast path.
use crate::{
    canvas::{Brush, GradientStop},
    scene::{BoxShadow, Insets},
};
use std::sync::Arc;
/// A radius for each corner of a box, in logical points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    /// The top-left corner's.
    pub top_left: f32,
    /// The top-right corner's.
    pub top_right: f32,
    /// The bottom-right corner's.
    pub bottom_right: f32,
    /// The bottom-left corner's.
    pub bottom_left: f32,
}
impl Corners {
    /// The same `radius` at every corner.
    pub fn all(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }
}
/// The shape of a box's rounded corners.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CornerCurve {
    /// A quarter circle of the radius.
    #[default]
    Circular,
    /// As `CALayer`'s `cornerCurve = continuous`, the corners of iOS: the
    /// curve eases out of the sides, starting 1.53 radii along them, and
    /// becomes the circular one as the box gets too small for that, each way
    /// on its own.
    ///
    /// Not for apps yet: on macOS and iOS a window that has drawn a
    /// continuous box leaves direct Metal for the wgpu path, for good, until
    /// direct Metal draws the curve. Direct3D 11 draws it circular.
    Continuous,
}
/// How a border is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum BorderStyle {
    /// One unbroken line.
    #[default]
    Solid,
    /// Dashes `length` long with `gap` between them. A `length` of 0 draws
    /// dots (CSS's `dotted`, `BorderStyle::DOTTED`): round, as wide as the
    /// line, `gap` apart (0: as far apart as they are wide), spaced evenly
    /// round the box.
    Dashed {
        /// Each dash's length, in logical points (above 0; 0, a dot).
        length: f32,
        /// The room between dashes, in logical points (above 0; for dots,
        /// 0 or more).
        gap: f32,
    },
    /// CSS's `double`: two lines, the outer a third of the width and the
    /// inner a third, a third apart (in whole device pixels, as Chrome
    /// splits it); solid under 3 device pixels wide.
    #[doc(hidden)]
    Double,
    /// CSS's `groove`: carved in, its outer half the colour darkened on the
    /// top and left sides and lightened on the bottom and right, its inner
    /// half the other way round (Chrome's shades); solid at 1 device pixel.
    #[doc(hidden)]
    Groove,
    /// CSS's `ridge`: `Groove` turned out, its outer half lit on the top and
    /// left.
    #[doc(hidden)]
    Ridge,
    /// CSS's `inset`: the box pressed in, its top and left sides darkened
    /// and its bottom and right lightened (Chrome's shades).
    #[doc(hidden)]
    Inset,
    /// CSS's `outset`: the box raised, `Inset`'s shades the other way round.
    #[doc(hidden)]
    Outset,
}
impl BorderStyle {
    /// Round dots as wide as the line, as far apart as they are wide, evenly
    /// round the box (CSS's `dotted`): `Dashed` of length 0.
    pub const DOTTED: Self = Self::Dashed {
        length: 0.,
        gap: 0.,
    };
    /// CSS's `dashed`: dashes and gaps in the ratio Chrome draws for the
    /// line's thickness on screen, three thicknesses on and two off, two and
    /// one from 3 device pixels thick (`dash_ratio`): `Dashed` of length
    /// and gap -1, where the thickness isn't known yet.
    #[doc(hidden)]
    pub const CSS_DASHED: Self = Self::Dashed {
        length: -1.,
        gap: -1.,
    };
    /// Whether it is `CSS_DASHED`.
    #[doc(hidden)]
    pub fn is_css_dashed(self) -> bool {
        self == Self::CSS_DASHED
    }
    /// CSS's dashes (`CSS_DASHED`) on a line `thick` device pixels thick,
    /// as (dash, gap) in those pixels: Blink's `DashLengthRatio` and
    /// `DashGapRatio`, 3 and 2 times its thickness, 2 and 1 from 3 pixels.
    #[doc(hidden)]
    pub fn dash_ratio(thick: f32) -> (f32, f32) {
        let (on, off) = if thick >= 3. { (2., 1.) } else { (3., 2.) };
        (on * thick, off * thick)
    }
}
/// What fills a box, in place of or over its `fill` colour.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Background {
    /// A brush: one colour, a gradient or stripes.
    Brush(Brush),
    /// Angle in clockwise radians; endpoints span the allocated box (its
    /// border box). Styles give a box with a border CSS's gradient, over its
    /// padding box and repeated under the border, as `Layers`.
    Linear {
        /// The direction, in radians clockwise from left to right.
        angle: f32,
        /// The colours along it, in offset order.
        stops: Arc<[GradientStop]>,
    },
    /// An image filling the box as `fit` places it (centred; CSS
    /// `background-size` cover/contain, `object-fit` alike), over the
    /// box's `fill` colour, cut to its rounded corners, under its border
    /// and children.
    Image {
        /// The decoded image.
        image: Arc<crate::image::ImageData>,
        /// How it is fitted to the box.
        fit: crate::style::ObjectFit,
    },
    /// A fragment shader filling the box (see `FillShader`), over its
    /// `fill` colour where it returns transparency, cut to its rounded
    /// corners, under its border and children. Its uniforms are the node's
    /// (`Scene::set_shader_uniforms`).
    Shader(Arc<FillShader>),
    /// One of CSS's gradients, repeating or not, laid over the box at
    /// whatever size it is (`CssGradient`).
    #[doc(hidden)]
    Css(Arc<CssGradient>),
    /// Backgrounds laid as CSS lays them (see `BackgroundLayers`): what
    /// styles give a box whose background a plain fill or `Linear` can't
    /// say, a gradient inside a border among them. Rasterized, its corners
    /// cut, under its border and children.
    #[doc(hidden)]
    Layers(Arc<BackgroundLayers>),
}
/// What a box's styles say of its background beyond its paint, each CSS's
/// property of the name (`None`: not set): what `css_layers` lays.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CssBackground {
    /// `background-clip` (CSS's: the border box).
    pub clip: Option<BackgroundBox>,
    /// `background-origin` (CSS's: the padding box).
    pub origin: Option<BackgroundBox>,
    /// `background-size`.
    pub size: Option<BackgroundSize>,
    /// `background-position`.
    pub position: Option<BackgroundPosition>,
    /// `background-repeat`.
    pub repeat: Option<BackgroundRepeat>,
    /// `background-attachment`.
    pub attachment: Option<BackgroundAttachment>,
}
impl CssBackground {
    /// Whether it sets how a layer's tiles lie (size, position, repeat or
    /// attachment).
    fn tiled(&self) -> bool {
        self.size.is_some()
            || self.position.is_some()
            || self.repeat.is_some()
            || self.attachment.is_some()
    }
    /// What it sets, and where it doesn't, what `box_wide` does: a layer's
    /// properties over the box's single-layer ones.
    #[must_use]
    pub fn or(self, box_wide: Self) -> Self {
        Self {
            clip: self.clip.or(box_wide.clip),
            origin: self.origin.or(box_wide.origin),
            size: self.size.or(box_wide.size),
            position: self.position.or(box_wide.position),
            repeat: self.repeat.or(box_wide.repeat),
            attachment: self.attachment.or(box_wide.attachment),
        }
    }
}
/// One background layer as styles give it (`Styled::bg_layers`): what it
/// paints, and CSS's properties for it, each `None` for the box's own
/// (`bg_clip`, `bg_size`...) or else CSS's default.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct LayerStyle {
    /// What it paints.
    pub paint: LayerPaint,
    /// Its clip, origin, size, position, repeat and attachment.
    pub css: CssBackground,
}
/// `quad`'s decoration with its background laid as CSS lays it, where a
/// plain fill, `Background::Linear` or `Background::Image` would not: a
/// linear gradient inside a border spans the padding box and repeats under
/// the border, and `css`'s clip and origin cut its colour and paint and lay
/// its paint, the content box `padding` inside the padding box, in tiles of
/// its size at its position, repeated as it says. A gradient takes CSS's
/// defaults for what `css` leaves unset; an image keeps what `bg_image`
/// gives it (sized as its `fit` says, centred, once). `None`: it is laid as
/// CSS's already, or is a shader. Out of line: styles ask it of decorated
/// boxes alone.
///
/// `list` (CSS's lists of layers, `Styled::bg_layers`) replaces its
/// gradient or image: each layer takes CSS's defaults for what neither it
/// nor `css` sets, and the colour the last one's clip.
///
/// `border_image` (`Styled::border_image`) draws its border, whatever lies
/// under it (but for a brush or a shader: those keep their border).
#[doc(hidden)]
#[inline(never)]
pub fn css_layers(
    quad: &crate::scene::QuadStyle,
    css: &CssBackground,
    list: Option<&[LayerStyle]>,
    border_image: Option<BorderImage>,
    padding: Insets,
) -> Option<Arc<Decoration>> {
    let detail = quad.decoration.as_deref()?;
    let imaged = border_image.is_some();
    let laid = |layers, clip| {
        Some(Arc::new(Decoration {
            background: Some(Background::Layers(Arc::new(BackgroundLayers {
                layers,
                clip,
                padding,
                border_image,
            }))),
            ..detail.clone()
        }))
    };
    if let Some(list) = list {
        let layers: Vec<BackgroundLayer> = list
            .iter()
            .map(|layer| {
                let own = layer.css.or(*css);
                BackgroundLayer {
                    paint: layer.paint.clone(),
                    clip: own.clip.unwrap_or(BackgroundBox::Border),
                    origin: own.origin.unwrap_or(BackgroundBox::Padding),
                    size: own.size.unwrap_or_default(),
                    position: own.position.unwrap_or_default(),
                    repeat: own.repeat.unwrap_or_default(),
                    attachment: own.attachment.unwrap_or_default(),
                }
            })
            .collect();
        let clip = layers
            .last()
            .map_or(css.clip.unwrap_or(BackgroundBox::Border), |last| last.clip);
        return laid(layers, clip);
    }
    let (clip, origin) = (
        css.clip.unwrap_or(BackgroundBox::Border),
        css.origin.unwrap_or(BackgroundBox::Padding),
    );
    let layers = match &detail.background {
        // Its colour alone: as plain unless cut inside the border.
        None if clip != BackgroundBox::Border || imaged => vec![],
        Some(Background::Linear { angle, stops })
            if clip != BackgroundBox::Border
                || origin != BackgroundBox::Padding
                || css.tiled()
                || quad.layout_border() != Insets::default()
                || imaged =>
        {
            vec![BackgroundLayer {
                paint: LayerPaint::Linear {
                    angle: *angle,
                    stops: stops.clone(),
                },
                clip,
                origin,
                size: css.size.unwrap_or_default(),
                position: css.position.unwrap_or_default(),
                repeat: css.repeat.unwrap_or_default(),
                attachment: css.attachment.unwrap_or_default(),
            }]
        }
        Some(Background::Image { image, fit })
            if css.clip.is_some() || css.origin.is_some() || css.tiled() || imaged =>
        {
            let fitted = match fit {
                crate::style::ObjectFit::Fill => {
                    BackgroundSize::Sized(LayerLength::Fraction(1.), LayerLength::Fraction(1.))
                }
                crate::style::ObjectFit::Cover => BackgroundSize::Cover,
                crate::style::ObjectFit::None => BackgroundSize::default(),
                crate::style::ObjectFit::Contain | crate::style::ObjectFit::ScaleDown => {
                    BackgroundSize::Contain
                }
            };
            vec![BackgroundLayer {
                paint: LayerPaint::Image(image.clone()),
                clip,
                origin,
                size: css.size.unwrap_or(fitted),
                position: css.position.unwrap_or(BackgroundPosition::CENTER),
                repeat: css.repeat.unwrap_or(BackgroundRepeat {
                    x: Repeat::NoRepeat,
                    y: Repeat::NoRepeat,
                }),
                attachment: css.attachment.unwrap_or_default(),
            }]
        }
        _ => return None,
    };
    laid(layers, clip)
}
/// A box's backgrounds as CSS lays them: its colour (the box's `fill`) cut to
/// `clip`, and over it each layer, the first on top, each laid over its
/// origin box and repeated out to its clip box.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundLayers {
    /// The layers, the first on top (CSS's `background-image` list).
    pub layers: Vec<BackgroundLayer>,
    /// The box its `fill` colour is cut to (CSS's: the last layer's clip).
    pub clip: BackgroundBox,
    /// Its padding, where the content box lies inside the padding box.
    pub padding: Insets,
    /// What draws its border in place of the border's colour, if anything.
    pub border_image: Option<BorderImage>,
}
/// One background layer (`BackgroundLayers`).
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundLayer {
    /// What it paints.
    pub paint: LayerPaint,
    /// The box it is cut to (CSS's `background-clip`; the border box).
    pub clip: BackgroundBox,
    /// The box it is laid over (CSS's `background-origin`; the padding box),
    /// repeated out to the clip.
    pub origin: BackgroundBox,
    /// Its tiles' size (CSS's `background-size`; a gradient's, the origin
    /// box).
    pub size: BackgroundSize,
    /// Where its first tile lies in the origin box (CSS's
    /// `background-position`; its top-left corner).
    pub position: BackgroundPosition,
    /// How it repeats out to the clip (CSS's `background-repeat`; every
    /// way).
    pub repeat: BackgroundRepeat,
    /// What it's laid over as things scroll (CSS's `background-attachment`;
    /// its box).
    pub attachment: BackgroundAttachment,
}
/// What a background layer paints.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum LayerPaint {
    /// A linear gradient along `angle` (radians clockwise from left to
    /// right), its ends spanning each tile, as `Background::Linear` spans
    /// the whole box.
    Linear {
        /// The direction.
        angle: f32,
        /// The colours along it, in offset order.
        stops: Arc<[GradientStop]>,
    },
    /// An image, a pixel a point at its own size, stretched to each tile.
    Image(Arc<crate::image::ImageData>),
}
/// One side of a background tile (`BackgroundSize::Sized`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LayerLength {
    /// The image's own (kept in proportion to the other side where that is
    /// given); a gradient's, the origin box's.
    #[default]
    Auto,
    /// Points.
    Points(f32),
    /// A fraction of the origin box's side (CSS's percentage over 100).
    Fraction(f32),
}
impl LayerLength {
    /// From CSS's `auto`, `12px` (or a bare number of points) or `50%`.
    fn parse(token: &str) -> Option<Self> {
        if token == "auto" {
            return Some(Self::Auto);
        }
        let (number, fraction) = LayerOffset::number(token)?;
        (number >= 0.).then_some(match fraction {
            true => Self::Fraction(number),
            false => Self::Points(number),
        })
    }
    fn css(self, out: &mut String) {
        use std::fmt::Write as _;
        let _ = match self {
            Self::Auto => write!(out, "auto"),
            Self::Points(v) => write!(out, "{v}px"),
            Self::Fraction(v) => write!(out, "{}%", v * 100.),
        };
    }
}
/// A background layer's tile size (CSS's `background-size`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BackgroundSize {
    /// As large as covers the origin box, in proportion.
    Cover,
    /// As large as fits in the origin box, in proportion.
    Contain,
    /// Its width and height.
    Sized(LayerLength, LayerLength),
}
impl Default for BackgroundSize {
    fn default() -> Self {
        Self::Sized(LayerLength::Auto, LayerLength::Auto)
    }
}
impl BackgroundSize {
    /// From CSS's syntax: `"cover"`, `"contain"`, or a width and an
    /// optional height (`auto`, `12px`, `50%`; the height `auto` if left
    /// out).
    pub fn parse(css: &str) -> Option<Self> {
        let tokens: Vec<&str> = css.split_whitespace().collect();
        match tokens[..] {
            ["cover"] => Some(Self::Cover),
            ["contain"] => Some(Self::Contain),
            [width] => Some(Self::Sized(LayerLength::parse(width)?, LayerLength::Auto)),
            [width, height] => Some(Self::Sized(
                LayerLength::parse(width)?,
                LayerLength::parse(height)?,
            )),
            _ => None,
        }
    }
    /// CSS's syntax for it.
    pub fn css(self) -> String {
        match self {
            Self::Cover => "cover".into(),
            Self::Contain => "contain".into(),
            Self::Sized(width, height) => {
                let mut out = String::new();
                width.css(&mut out);
                out.push(' ');
                height.css(&mut out);
                out
            }
        }
    }
}
/// Where a background tile lies along one side of the origin box: `fraction`
/// of the room it leaves (its side less the tile's), then `points` further.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayerOffset {
    /// The share of the room left: 0 at the start, 1 at the end.
    pub fraction: f32,
    /// Points on from there.
    pub points: f32,
}
impl LayerOffset {
    /// A number of points (`12px`, or bare) or a percentage (`50%`, as a
    /// fraction, and `true`).
    fn number(token: &str) -> Option<(f32, bool)> {
        let (digits, fraction) = match token.strip_suffix('%') {
            Some(digits) => (digits, true),
            None => (token.strip_suffix("px").unwrap_or(token), false),
        };
        let value: f32 = digits.parse().ok().filter(|v: &f32| v.is_finite())?;
        Some(match fraction {
            true => (value / 100., true),
            false => (value, false),
        })
    }
    /// `token` (`12px` or `50%`) from the start, or from the end where
    /// `from_end`.
    fn along(token: &str, from_end: bool) -> Option<Self> {
        let (value, fraction) = Self::number(token)?;
        Some(match (fraction, from_end) {
            (true, false) => Self {
                fraction: value,
                points: 0.,
            },
            (true, true) => Self {
                fraction: 1. - value,
                points: 0.,
            },
            (false, false) => Self {
                fraction: 0.,
                points: value,
            },
            (false, true) => Self {
                fraction: 1.,
                points: -value,
            },
        })
    }
    fn css(self, out: &mut String) {
        use std::fmt::Write as _;
        let _ = match (self.fraction, self.points) {
            (fraction, 0.) => write!(out, "{}%", fraction * 100.),
            (0., points) => write!(out, "{points}px"),
            (fraction, points) => write!(out, "calc({}% + {points}px)", fraction * 100.),
        };
    }
}
/// Where a background layer's first tile lies in its origin box (CSS's
/// `background-position`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BackgroundPosition {
    /// Across.
    pub x: LayerOffset,
    /// Down.
    pub y: LayerOffset,
}
impl BackgroundPosition {
    /// In the middle both ways.
    pub const CENTER: Self = Self {
        x: LayerOffset {
            fraction: 0.5,
            points: 0.,
        },
        y: LayerOffset {
            fraction: 0.5,
            points: 0.,
        },
    };
    /// From CSS's syntax: one to four of `left`, `center`, `right`, `top`,
    /// `bottom`, `12px` and `50%`, as `background-position` takes them
    /// (`"right 10px bottom 20%"`, `"center top"`, `"25% 75%"`).
    pub fn parse(css: &str) -> Option<Self> {
        let tokens: Vec<&str> = css.split_whitespace().collect();
        let keyword = |token: &str| match token {
            "left" => Some((Some(true), 0.)),
            "right" => Some((Some(true), 1.)),
            "top" => Some((Some(false), 0.)),
            "bottom" => Some((Some(false), 1.)),
            "center" => Some((None, 0.5)),
            _ => None,
        };
        let at = |fraction: f32| LayerOffset {
            fraction,
            points: 0.,
        };
        // (Whether it is across, if a keyword says; the offset.)
        let one = |token: &str| -> Option<(Option<bool>, LayerOffset, bool)> {
            match keyword(token) {
                Some((across, fraction)) => Some((across, at(fraction), true)),
                None => Some((None, LayerOffset::along(token, false)?, false)),
            }
        };
        match tokens[..] {
            [only] => {
                let (across, offset, _) = one(only)?;
                Some(match across {
                    Some(false) => Self {
                        x: at(0.5),
                        y: offset,
                    },
                    _ => Self {
                        x: offset,
                        y: at(0.5),
                    },
                })
            }
            [first, second] => {
                let (a, first, a_word) = one(first)?;
                let (b, second, b_word) = one(second)?;
                // Across, then down; two keywords either way round.
                let swap = a == Some(false) || b == Some(true);
                match (a == b && a.is_some(), swap) {
                    (true, _) => None,
                    (false, true) if a_word && b_word => Some(Self {
                        x: second,
                        y: first,
                    }),
                    (false, true) => None,
                    (false, false) => Some(Self {
                        x: first,
                        y: second,
                    }),
                }
            }
            [_, _, _] | [_, _, _, _] => {
                // Two keywords either way round, each but `center` with
                // the length from it after it.
                let mut sides = Vec::with_capacity(2);
                let mut rest = &tokens[..];
                while let [word, tail @ ..] = rest {
                    let (across, fraction) = keyword(word)?;
                    rest = tail;
                    let offset = match tail {
                        [length, tail @ ..] if across.is_some() && keyword(length).is_none() => {
                            rest = tail;
                            LayerOffset::along(length, fraction == 1.)?
                        }
                        _ => at(fraction),
                    };
                    sides.push((across, offset));
                }
                let [(a, first), (b, second)] = sides[..] else {
                    return None;
                };
                match (a == b && a.is_some(), a == Some(false) || b == Some(true)) {
                    (true, _) => None,
                    (false, true) => Some(Self {
                        x: second,
                        y: first,
                    }),
                    (false, false) => Some(Self {
                        x: first,
                        y: second,
                    }),
                }
            }
            _ => None,
        }
    }
    /// CSS's syntax for it.
    pub fn css(self) -> String {
        let mut out = String::new();
        self.x.css(&mut out);
        out.push(' ');
        self.y.css(&mut out);
        out
    }
}
/// How a background layer repeats along one side (CSS's
/// `background-repeat`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    /// Tile after tile, both ways from its position.
    #[default]
    Repeat,
    /// Once, at its position.
    NoRepeat,
    /// As many whole tiles as fit in the origin box, spread out to touch
    /// its edges (once, at its position, where two don't fit).
    Space,
    /// Tiles stretched to fit a whole number in the origin box.
    Round,
}
impl Repeat {
    fn parse(token: &str) -> Option<Self> {
        match token {
            "repeat" => Some(Self::Repeat),
            "no-repeat" => Some(Self::NoRepeat),
            "space" => Some(Self::Space),
            "round" => Some(Self::Round),
            _ => None,
        }
    }
    fn css(self) -> &'static str {
        match self {
            Self::Repeat => "repeat",
            Self::NoRepeat => "no-repeat",
            Self::Space => "space",
            Self::Round => "round",
        }
    }
}
/// How a background layer repeats across and down (CSS's
/// `background-repeat`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackgroundRepeat {
    /// Across.
    pub x: Repeat,
    /// Down.
    pub y: Repeat,
}
impl BackgroundRepeat {
    /// From CSS's syntax: `repeat-x`, `repeat-y`, or one or two of
    /// `repeat`, `no-repeat`, `space` and `round` (across, then down).
    pub fn parse(css: &str) -> Option<Self> {
        let tokens: Vec<&str> = css.split_whitespace().collect();
        let (x, y) = match tokens[..] {
            ["repeat-x"] => (Repeat::Repeat, Repeat::NoRepeat),
            ["repeat-y"] => (Repeat::NoRepeat, Repeat::Repeat),
            [both] => (Repeat::parse(both)?, Repeat::parse(both)?),
            [x, y] => (Repeat::parse(x)?, Repeat::parse(y)?),
            _ => return None,
        };
        Some(Self { x, y })
    }
    /// CSS's syntax for it.
    pub fn css(self) -> String {
        format!("{} {}", self.x.css(), self.y.css())
    }
}
/// One of a box's three nested boxes, as CSS's `background-clip` and
/// `background-origin` name them: the box to its border's outer edge, inside
/// its border, or inside its padding too.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BackgroundBox {
    /// To the border's outer edge (`border-box`).
    Border,
    /// Inside the border (`padding-box`).
    Padding,
    /// Inside the border and the padding (`content-box`).
    Content,
}
impl BackgroundBox {
    /// From CSS's name: `"border-box"`, `"padding-box"` or `"content-box"`
    /// (or without `-box`).
    pub fn parse(name: &str) -> Option<Self> {
        match name.strip_suffix("-box").unwrap_or(name) {
            "border" => Some(Self::Border),
            "padding" => Some(Self::Padding),
            "content" => Some(Self::Content),
            _ => None,
        }
    }
    /// CSS's name for it.
    pub fn css(self) -> &'static str {
        match self {
            Self::Border => "border-box",
            Self::Padding => "padding-box",
            Self::Content => "content-box",
        }
    }
}
/// What a background layer is laid over as things scroll (CSS's
/// `background-attachment`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BackgroundAttachment {
    /// Its box: it moves with the box, scrolled or not (`scroll`).
    #[default]
    Scroll,
    /// The window: its origin box is the viewport, so it stays where it is
    /// as the box scrolls past it (`fixed`).
    Fixed,
    /// A scroll view's content: it scrolls with what the box holds
    /// (`local`).
    Local,
}
impl BackgroundAttachment {
    /// From CSS's name: `"scroll"`, `"fixed"` or `"local"`.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim() {
            "scroll" => Some(Self::Scroll),
            "fixed" => Some(Self::Fixed),
            "local" => Some(Self::Local),
            _ => None,
        }
    }
    /// CSS's name for it.
    pub fn css(self) -> &'static str {
        match self {
            Self::Scroll => "scroll",
            Self::Fixed => "fixed",
            Self::Local => "local",
        }
    }
}
/// A box's border drawn from an image (CSS's `border-image`): `paint` cut in
/// nine by `slice`, its corners drawn in the corners of the border, its
/// edges along the sides (as `repeat` says) and its middle, if `slice`
/// fills, over the box inside them. It takes the border's place (its
/// colour and style aren't drawn); the border's widths still lay the box
/// out. Not cut by the box's rounded corners, as CSS's isn't.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct BorderImage {
    /// What it is cut from: an image, or a gradient the size of the box
    /// (CSS's `border-image-source`).
    pub paint: LayerPaint,
    /// Where it is cut (`border-image-slice`).
    pub slice: BorderImageSlice,
    /// How wide its pieces lie in the box (`border-image-width`).
    pub width: BorderImageWidth,
    /// How its edges and middle fill their sides (`border-image-repeat`).
    pub repeat: BorderImageRepeat,
}
/// What a box's styles say of its border image beyond its paint, each CSS's
/// property of the name (`None`: CSS's default).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CssBorderImage {
    /// `border-image-slice` (CSS's: `100%`).
    pub slice: Option<BorderImageSlice>,
    /// `border-image-width` (CSS's: `1`, the border's widths).
    pub width: Option<BorderImageWidth>,
    /// `border-image-repeat` (CSS's: `stretch`).
    pub repeat: Option<BorderImageRepeat>,
}
impl CssBorderImage {
    /// `paint` as a border image laid as it says.
    pub fn with(self, paint: LayerPaint) -> BorderImage {
        BorderImage {
            paint,
            slice: self.slice.unwrap_or_default(),
            width: self.width.unwrap_or_default(),
            repeat: self.repeat.unwrap_or_default(),
        }
    }
}
/// One inset of a border image's cuts (`BorderImageSlice`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SliceLength {
    /// The image's pixels (a gradient's points).
    Pixels(f32),
    /// A fraction of the image's side (CSS's percentage over 100).
    Fraction(f32),
}
impl SliceLength {
    fn css(self, out: &mut String) {
        use std::fmt::Write as _;
        let _ = match self {
            Self::Pixels(v) => write!(out, "{v}"),
            Self::Fraction(v) => write!(out, "{}%", v * 100.),
        };
    }
}
/// Where a border image is cut (CSS's `border-image-slice`): insets from
/// its top, right, bottom and left edges, and whether its middle is drawn
/// (`fill`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderImageSlice {
    /// Top, right, bottom and left.
    pub sides: [SliceLength; 4],
    /// Whether the middle is drawn too.
    pub fill: bool,
}
impl Default for BorderImageSlice {
    fn default() -> Self {
        Self {
            sides: [SliceLength::Fraction(1.); 4],
            fill: false,
        }
    }
}
/// One to four values (top, right, bottom, left, as CSS's box sides
/// repeat them).
fn four<T: Copy>(values: &[T]) -> Option<[T; 4]> {
    Some(match *values {
        [a] => [a; 4],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    })
}
impl BorderImageSlice {
    /// From CSS's syntax: one to four numbers (the image's pixels) or
    /// percentages, and `fill` before or after them.
    pub fn parse(css: &str) -> Option<Self> {
        let mut tokens: Vec<&str> = css.split_whitespace().collect();
        let fill = match (tokens.first(), tokens.last()) {
            (Some(&"fill"), _) => {
                tokens.remove(0);
                true
            }
            (_, Some(&"fill")) => {
                tokens.pop();
                true
            }
            _ => false,
        };
        let mut sides = Vec::new();
        for token in tokens {
            let side = match token.strip_suffix('%') {
                Some(digits) => SliceLength::Fraction(digits.parse::<f32>().ok()? / 100.),
                None => SliceLength::Pixels(token.parse().ok()?),
            };
            match side {
                SliceLength::Pixels(v) | SliceLength::Fraction(v)
                    if !(v.is_finite() && v >= 0.) =>
                {
                    return None;
                }
                _ => sides.push(side),
            }
        }
        Some(Self {
            sides: four(&sides)?,
            fill,
        })
    }
    /// CSS's syntax for it.
    pub fn css(self) -> String {
        let mut out = String::new();
        for (i, side) in self.sides.into_iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            side.css(&mut out);
        }
        if self.fill {
            out.push_str(" fill");
        }
        out
    }
}
/// One side of a border image's width (`BorderImageWidth`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageWidth {
    /// That many times the border's width on that side.
    Border(f32),
    /// Points.
    Points(f32),
    /// A fraction of the box's side (its width for left and right, its
    /// height for top and bottom).
    Fraction(f32),
    /// Its slice's own size.
    Auto,
}
impl ImageWidth {
    fn parse(token: &str) -> Option<Self> {
        if token == "auto" {
            return Some(Self::Auto);
        }
        let (digits, make): (&str, fn(f32) -> Self) = match token {
            t if t.ends_with('%') => (&t[..t.len() - 1], |v| Self::Fraction(v / 100.)),
            t if t.ends_with("px") => (&t[..t.len() - 2], Self::Points),
            t => (t, Self::Border),
        };
        let value: f32 = digits.parse().ok()?;
        (value.is_finite() && value >= 0.).then(|| make(value))
    }
    fn css(self, out: &mut String) {
        use std::fmt::Write as _;
        let _ = match self {
            Self::Border(v) => write!(out, "{v}"),
            Self::Points(v) => write!(out, "{v}px"),
            Self::Fraction(v) => write!(out, "{}%", v * 100.),
            Self::Auto => write!(out, "auto"),
        };
    }
}
/// How wide a border image's pieces lie in the box (CSS's
/// `border-image-width`): its top, right, bottom and left.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderImageWidth {
    /// Top, right, bottom and left.
    pub sides: [ImageWidth; 4],
}
impl Default for BorderImageWidth {
    fn default() -> Self {
        Self {
            sides: [ImageWidth::Border(1.); 4],
        }
    }
}
impl BorderImageWidth {
    /// From CSS's syntax: one to four of a number (times the border's
    /// width), `12px`, `10%` or `auto`.
    pub fn parse(css: &str) -> Option<Self> {
        let sides: Option<Vec<ImageWidth>> =
            css.split_whitespace().map(ImageWidth::parse).collect();
        Some(Self {
            sides: four(&sides?)?,
        })
    }
    /// CSS's syntax for it.
    pub fn css(self) -> String {
        let mut out = String::new();
        for (i, side) in self.sides.into_iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            side.css(&mut out);
        }
        out
    }
}
/// How a border image's edge fills its side (`BorderImageRepeat`).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeRepeat {
    /// Stretched along the side (`stretch`).
    #[default]
    Stretch,
    /// Tiled out from the middle of the side (`repeat`).
    Repeat,
    /// Tiled, stretched to a whole number of tiles (`round`).
    Round,
    /// Tiled, as many as fit whole, the room left spread between them
    /// (`space`).
    Space,
}
impl EdgeRepeat {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "stretch" => Self::Stretch,
            "repeat" => Self::Repeat,
            "round" => Self::Round,
            "space" => Self::Space,
            _ => return None,
        })
    }
    fn css(self) -> &'static str {
        match self {
            Self::Stretch => "stretch",
            Self::Repeat => "repeat",
            Self::Round => "round",
            Self::Space => "space",
        }
    }
}
/// How a border image's edges and middle fill their sides (CSS's
/// `border-image-repeat`): `x` along the top and bottom, `y` down the left
/// and right.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BorderImageRepeat {
    /// Across.
    pub x: EdgeRepeat,
    /// Down.
    pub y: EdgeRepeat,
}
impl BorderImageRepeat {
    /// From CSS's syntax: one or two of `stretch`, `repeat`, `round` and
    /// `space` (across, then down).
    pub fn parse(css: &str) -> Option<Self> {
        let tokens: Vec<&str> = css.split_whitespace().collect();
        let (x, y) = match tokens[..] {
            [both] => (EdgeRepeat::parse(both)?, EdgeRepeat::parse(both)?),
            [x, y] => (EdgeRepeat::parse(x)?, EdgeRepeat::parse(y)?),
            _ => return None,
        };
        Some(Self { x, y })
    }
    /// CSS's syntax for it.
    pub fn css(self) -> String {
        format!("{} {}", self.x.css(), self.y.css())
    }
}
/// A fill written as a WGSL function the GPU runs for every pixel of a box:
///
/// ```wgsl
/// fn fill(input: FillInput) -> vec4<f32>
/// ```
///
/// returning a straight-alpha colour. `FillInput` holds `p` (the pixel's
/// logical position from the box's top-left), `size` (the box's logical
/// size), `time` (seconds, as the node's uniforms set it), `scale` (device
/// pixels per logical pixel) and `params` (`array<vec4<f32>, 4>`: the
/// node's sixteen user floats, colours or anything else). Its helper
/// functions and constants may sit alongside; names starting `zgx_` are
/// reserved. A shader that fails to compile fills with the box's colour.
#[derive(Debug)]
pub struct FillShader {
    id: u64,
    source: Arc<str>,
    fps: Option<f32>,
    /// Whether its source calls `zgx_backdrop` (a layer shader's read of
    /// what lies behind it: `Scene::set_layer_shader`).
    reads_backdrop: bool,
    /// Whether what it draws depends on where things are in the window
    /// (`FillShader::reads_window`).
    reads_window: bool,
    /// Whether its inputs change as frames draw (`FillShader::runs_each_frame`).
    runs_each_frame: bool,
    /// What a layer shader reads besides its layer (`FillShader::with_inputs`).
    inputs: Option<Box<ShaderInputs>>,
}
/// How large a pass's texture is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PassSize {
    /// This many pixels, whatever the box's size (a simulation's grid).
    Pixels(u32, u32),
    /// This fraction of its box's device pixels: drawn again from nothing
    /// when that changes.
    OfBox(f32),
}
/// What a pass's texture holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PassFormat {
    /// Eight bits a channel, 0 to 1.
    #[default]
    Rgba8,
    /// Sixteen-bit floats a channel: past 1 and below 0, filterable.
    Rgba16Float,
}
/// One step of a layer shader's chain: a WGSL `run(input: PassInput)`,
/// drawing a texture the passes after it and the shader sample by its name.
#[derive(Clone, Debug)]
pub struct ShaderPass {
    /// Its name: `zgx_<name>(uv)` samples it, `zgx_<name>_texel(xy)` reads a
    /// texel and `zgx_<name>_size()` is its size. An identifier.
    pub name: String,
    /// Its WGSL.
    pub source: String,
    /// How large its texture is.
    pub size: PassSize,
    /// What its texture holds.
    pub format: PassFormat,
    /// Its own last result stays readable (under its name) as it draws the
    /// next: state from frame to frame. Costs a second texture.
    pub feedback: bool,
    /// Times it runs a frame (`PassInput::step` counts them): a solver's
    /// iterations.
    pub steps: u32,
    /// It draws once (again if its size changes), then only its texture is
    /// read: what doesn't move.
    pub once: bool,
}
/// What a layer shader reads besides its layer: see `FillShader::with_inputs`.
#[derive(Clone, Debug, Default)]
pub struct ShaderInputs {
    /// Passes, in the order they draw each frame.
    pub passes: Vec<ShaderPass>,
    /// Pictures to sample by name, as passes are.
    pub images: Vec<(String, Arc<crate::image::ImageData>)>,
    /// GPU views (`GpuView::id`) to sample by name, as passes are: each
    /// drawn into a texture of its box's size before each frame by its
    /// painter, with the renderer's device and an encoder of its own, so a
    /// Rust effect can run anything its device has (a compute pass). The
    /// caller keeps its `GpuView`.
    pub views: Vec<(String, u64)>,
    /// A tag: the rounded boxes of the nodes carrying it
    /// (`Styled::geometry_tag`), as data for the passes and the shader.
    pub geometry: Option<u64>,
}
/// The tag `name` is, for `ShaderInputs::geometry` and `Styled::geometry_tag`.
pub fn geometry_tag(name: &str) -> u64 {
    // FNV-1a: stable, and no table to keep.
    name.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}
impl FillShader {
    /// `source`, its time advancing at most `fps` times a second (a dither
    /// drifting at 30 fps redraws at 30 fps): `None` for every frame.
    pub fn new(source: impl Into<Arc<str>>, fps: Option<f32>) -> Arc<Self> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let source: Arc<str> = source.into();
        Arc::new(Self {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            reads_backdrop: source.contains("zgx_backdrop"),
            reads_window: names_window(&source),
            runs_each_frame: false,
            source,
            fps: fps.filter(|fps| fps.is_finite() && *fps > 0.),
            inputs: None,
        })
    }
    /// A layer shader that also samples `inputs`: passes the renderer runs
    /// before each frame showing it, pictures, and tagged nodes' boxes. One
    /// such shader is one running effect, with one set of textures: made
    /// when it first draws, freed with it, and nothing for a shader without.
    /// The nodes showing it share them, so give each effect its own.
    pub fn with_inputs(
        source: impl Into<Arc<str>>,
        fps: Option<f32>,
        inputs: ShaderInputs,
    ) -> Arc<Self> {
        let mut shader = Self::new(source, fps);
        let made = Arc::get_mut(&mut shader).expect("just made");
        made.reads_window |= inputs.geometry.is_some()
            || inputs.passes.iter().any(|pass| names_window(&pass.source));
        made.runs_each_frame =
            !inputs.views.is_empty() || inputs.passes.iter().any(|pass| !pass.once);
        made.inputs = Some(Box::new(inputs));
        shader
    }
    /// What it reads besides its layer (`with_inputs`).
    pub fn inputs(&self) -> Option<&ShaderInputs> {
        self.inputs.as_deref()
    }
    /// Stable for this shader's lifetime: renderers cache its pipeline by it.
    pub fn id(&self) -> u64 {
        self.id
    }
    /// Its WGSL source.
    pub fn source(&self) -> &str {
        &self.source
    }
    /// The most times a second its time advances; `None`, every frame.
    pub fn fps(&self) -> Option<f32> {
        self.fps
    }
    /// Whether, as a layer shader, it reads what lies behind it
    /// (`zgx_backdrop`): its source names it.
    pub fn reads_backdrop(&self) -> bool {
        self.reads_backdrop
    }
    /// Whether, as a layer shader, what it draws depends on where things are
    /// in the window, so that it doesn't move with its node: its source or a
    /// pass's names `zgx_window`, `zgx_rect` or a pass's `area`, or it reads
    /// tagged nodes' boxes.
    pub fn reads_window(&self) -> bool {
        self.reads_window
    }
    /// Whether what it samples changes with each frame rendered that shows
    /// its box, damaged or not: a pass that isn't `once`, or a GPU view.
    pub fn runs_each_frame(&self) -> bool {
        self.runs_each_frame
    }
}
/// Whether WGSL `source` names what places it in the window.
fn names_window(source: &str) -> bool {
    source.contains("zgx_window")
        || source.contains("zgx_rect")
        || source.contains("zgx_origin")
        || source.contains(".area")
}
impl PartialEq for FillShader {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
static DECLARED_LAYERS: std::sync::Mutex<Vec<std::sync::Weak<FillShader>>> =
    std::sync::Mutex::new(Vec::new());
static LAYERS_DECLARED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Have every renderer start compiling layer shader `shader` ahead of its
/// first draw: for what must show at once when it does (a one-shot), where it
/// holds no layer until then.
pub fn declare_layer_shader(shader: &Arc<FillShader>) {
    let mut declared = DECLARED_LAYERS.lock().unwrap_or_else(|p| p.into_inner());
    declared.retain(|shader| shader.strong_count() > 0);
    declared.push(Arc::downgrade(shader));
    LAYERS_DECLARED.fetch_add(1, std::sync::atomic::Ordering::Release);
}
/// How many layer shaders were declared (`declare_layer_shader`).
#[inline]
pub fn layer_shaders_declared() -> u64 {
    LAYERS_DECLARED.load(std::sync::atomic::Ordering::Acquire)
}
/// Those declared, if any were since `seen` (updated).
pub fn declared_layer_shaders(seen: &mut u64) -> Vec<Arc<FillShader>> {
    let count = layer_shaders_declared();
    if count == *seen {
        return Vec::new();
    }
    *seen = count;
    let declared = DECLARED_LAYERS.lock().unwrap_or_else(|p| p.into_inner());
    declared
        .iter()
        .filter_map(std::sync::Weak::upgrade)
        .collect()
}
/// A shader fill's per-node uniforms (`Scene::set_shader_uniforms`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShaderUniforms {
    /// Seconds.
    pub time: f32,
    /// Sixteen user values, as four vec4s.
    pub params: [[f32; 4]; 4],
}
/// The layer shader `hue_rotate`, `sepia` and `invert` share: the layer's
/// colours through the matrix in its uniforms, in the straight sRGB values
/// CSS filters them in. One for a thread: its pipeline is made once.
pub fn color_filter_shader() -> Arc<FillShader> {
    thread_local! {
        static SHADER: Arc<FillShader> = FillShader::new(
            "fn layer(input: LayerInput) -> vec4<f32> {
    let c = input.color.rgb;
    let r = dot(input.params[0].xyz, c) + input.params[0].w;
    let g = dot(input.params[1].xyz, c) + input.params[1].w;
    let b = dot(input.params[2].xyz, c) + input.params[2].w;
    return vec4(clamp(vec3(r, g, b), vec3(0.0), vec3(1.0)), input.color.a);
}",
            None,
        );
    }
    SHADER.with(Arc::clone)
}

/// The fill shader `Styled::bg_radial` shares: `params[0]` its centre, as
/// fractions of the box, its size against CSS's default ellipse reaching the
/// farthest corner, and where its middle stop lies; `params[1..4]` its three
/// colours, mixed premultiplied as CSS's are. One for a thread: its pipeline
/// is made once.
pub fn radial_shader() -> Arc<FillShader> {
    thread_local! {
        static SHADER: Arc<FillShader> = FillShader::new(
            "fn fill(input: FillInput) -> vec4<f32> {
    let g = input.params[0];
    let centre = g.xy;
    let far = max(centre, vec2(1.0) - centre) * 1.41421356 * max(g.z, 0.0001);
    let t = clamp(length((input.p / input.size - centre) / far), 0.0, 1.0);
    let a = vec4(input.params[1].rgb * input.params[1].a, input.params[1].a);
    let b = vec4(input.params[2].rgb * input.params[2].a, input.params[2].a);
    let c = vec4(input.params[3].rgb * input.params[3].a, input.params[3].a);
    let m = select(
        mix(b, c, (t - g.w) / max(1.0 - g.w, 0.00001)),
        mix(a, b, t / max(g.w, 0.00001)),
        t < g.w,
    );
    return vec4(m.rgb / max(m.a, 0.00001), m.a);
}",
            None,
        );
    }
    SHADER.with(Arc::clone)
}
/// A radial gradient's stops: two or three, from the centre to the edge, as
/// an array of either length. More can't be written: they don't fit its
/// shader's uniforms (native gradients wait for 0.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadialStops {
    first: crate::canvas::GradientStop,
    middle: Option<crate::canvas::GradientStop>,
    last: crate::canvas::GradientStop,
}
impl From<[crate::canvas::GradientStop; 2]> for RadialStops {
    fn from([first, last]: [crate::canvas::GradientStop; 2]) -> Self {
        Self {
            first,
            middle: None,
            last,
        }
    }
}
impl From<[crate::canvas::GradientStop; 3]> for RadialStops {
    fn from([first, middle, last]: [crate::canvas::GradientStop; 3]) -> Self {
        Self {
            first,
            middle: Some(middle),
            last,
        }
    }
}
impl RadialStops {
    /// Its stops, from the centre out.
    pub(crate) fn stops(&self) -> impl Iterator<Item = crate::canvas::GradientStop> {
        [Some(self.first), self.middle, Some(self.last)]
            .into_iter()
            .flatten()
    }
}
/// A linear or radial gradient over a node's box, at whatever size it is
/// laid out. As a mask (`Scene::set_mask_gradient`, CSS's `mask-image`
/// with a gradient) its alpha shows the subtree: where it's opaque the
/// subtree shows, where it's transparent it doesn't, its colours aside.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Gradient {
    /// Along `angle` (radians clockwise from left to right), its ends
    /// spanning the box, as `Background::Linear` (CSS's `linear-gradient`).
    Linear {
        /// The direction, in radians clockwise from left to right.
        angle: f32,
        /// The alphas along it, in offset order.
        stops: Arc<[crate::canvas::GradientStop]>,
    },
    /// An ellipse the box's shape about `center` (fractions of the box),
    /// `radius` 1 reaching its farthest corner, as `Styled::bg_radial`
    /// (CSS's `radial-gradient`): a vignette.
    Radial {
        /// Its middle, in fractions of the box.
        center: (f32, f32),
        /// How far it reaches: 1, the farthest corner.
        radius: f32,
        /// The alphas from the middle out.
        stops: RadialStops,
    },
}
impl Gradient {
    /// Its alpha over a `width` by `height` box, one texel a point (at most
    /// `MASK_TEXELS` a side, each then covering more), sampled at each
    /// texel's middle: a mask image (`ImageMask`) of the box.
    pub(crate) fn image(&self, width: f32, height: f32) -> Option<crate::image::ImageData> {
        self.raster(width, height, false)
    }
    /// Its colours over a `width` by `height` box, as `image` samples its
    /// alpha: what gradient text shows (`Scene::set_text_gradient`).
    pub(crate) fn colors(&self, width: f32, height: f32) -> Option<crate::image::ImageData> {
        self.raster(width, height, true)
    }
    fn raster(&self, width: f32, height: f32, colored: bool) -> Option<crate::image::ImageData> {
        if !(width.is_finite() && height.is_finite()) || width <= 0. || height <= 0. {
            return None;
        }
        let (columns, rows) = (
            (width.ceil() as u32).clamp(1, MASK_TEXELS),
            (height.ceil() as u32).clamp(1, MASK_TEXELS),
        );
        let stops: Vec<crate::canvas::GradientStop> = match self {
            Self::Linear { stops, .. } => stops.to_vec(),
            Self::Radial { stops, .. } => stops.stops().collect(),
        };
        // Its colour at `t`, or white of its alpha alone.
        let color = |t: f32| -> [u8; 4] {
            let t = if t.is_finite() { t.clamp(0., 1.) } else { 0. };
            let at = stops.iter().position(|stop| stop.offset >= t);
            let channels = |c: crate::scene::Color| [c.0, c.1, c.2, c.3].map(f32::from);
            let c = match at {
                None => stops.last().map_or([255.; 4], |stop| channels(stop.color)),
                Some(0) => channels(stops[0].color),
                Some(i) => {
                    let (before, after) = (stops[i - 1], stops[i]);
                    let span = after.offset - before.offset;
                    let f = if span > 0. {
                        (t - before.offset) / span
                    } else {
                        1.
                    };
                    let (b, a) = (channels(before.color), channels(after.color));
                    std::array::from_fn(|k| b[k] + (a[k] - b[k]) * f)
                }
            };
            let c = c.map(|v| v.round().clamp(0., 255.) as u8);
            if colored { c } else { [255, 255, 255, c[3]] }
        };
        let t: Box<dyn Fn(f32, f32) -> f32> = match *self {
            Self::Linear { angle, .. } => {
                let (sin, cos) = angle.sin_cos();
                let half = (width * cos.abs() + height * sin.abs()) * 0.5;
                Box::new(move |x, y| {
                    let along = (x - width * 0.5) * cos + (y - height * 0.5) * sin;
                    if half > 0. {
                        along / (2. * half) + 0.5
                    } else {
                        0.
                    }
                })
            }
            Self::Radial { center, radius, .. } => {
                // The farthest corner, in fractions of the box.
                let far = [(0., 0.), (1., 0.), (0., 1.), (1., 1.)]
                    .into_iter()
                    .map(|(x, y): (f32, f32)| (x - center.0).hypot(y - center.1))
                    .fold(0f32, f32::max);
                let reach = radius * far;
                Box::new(move |x, y| {
                    let d = (x / width - center.0).hypot(y / height - center.1);
                    if reach > 0. { d / reach } else { 1. }
                })
            }
        };
        let mut pixels = Vec::with_capacity((columns * rows * 4) as usize);
        for row in 0..rows {
            let y = (row as f32 + 0.5) * height / rows as f32;
            for column in 0..columns {
                let x = (column as f32 + 0.5) * width / columns as f32;
                pixels.extend(color(t(x, y)));
            }
        }
        crate::image::ImageData::new(columns, rows, pixels).ok()
    }
}
/// The most texels a gradient mask's image has a side (`Gradient::image`).
const MASK_TEXELS: u32 = 512;
/// One of CSS's gradients over a box, at whatever size it is laid out:
/// `linear-gradient`, `radial-gradient` or `conic-gradient`, or their
/// `repeating-` forms, its stops placed as CSS places them (`resolve`) and
/// its colours mixed as Chrome mixes them (`ResolvedGradient::color`).
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct CssGradient {
    /// Its shape.
    pub kind: CssGradientKind,
    /// Its colours, in order: two at least.
    pub stops: Arc<[CssStop]>,
    /// Whether its stops repeat, from the first's position to the last's,
    /// all along it (`repeating-linear-gradient` and the rest).
    pub repeating: bool,
}
/// A `CssGradient`'s shape.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CssGradientKind {
    /// Along `angle` (radians clockwise from left to right, as
    /// `Background::Linear`'s), its line through the box's middle as long as
    /// the box is across that way, as CSS's is.
    Linear {
        /// The direction, in radians clockwise from left to right.
        angle: f32,
    },
    /// Toward a corner (CSS's `to top right` and the rest): across the box
    /// at whatever angle puts its middle through the other two corners.
    LinearToCorner {
        /// Toward the right corners, not the left.
        right: bool,
        /// Toward the bottom ones, not the top.
        bottom: bool,
    },
    /// Out from `center` to an ellipse, or a circle, of `size`.
    Radial {
        /// Its middle, across and down.
        center: (CssLength, CssLength),
        /// A circle, not an ellipse.
        circle: bool,
        /// How far it reaches.
        size: RadialSize,
    },
    /// Round `center`, clockwise from `from` radians clockwise from up.
    Conic {
        /// Its middle, across and down.
        center: (CssLength, CssLength),
        /// Where it starts, in radians clockwise from up.
        from: f32,
    },
}
/// How far a radial `CssGradient` reaches (CSS's `<radial-extent>`, or its
/// radii).
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadialSize {
    /// To the box's side nearest its middle (each way, for an ellipse).
    ClosestSide,
    /// To the side farthest from it.
    FarthestSide,
    /// Through the corner nearest it.
    ClosestCorner,
    /// Through the corner farthest from it (CSS's default).
    FarthestCorner,
    /// These radii, in points, across and down (a circle's, the first).
    Radii(f32, f32),
}
/// A `CssGradient`'s colour and where it lies, if it says.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CssStop {
    /// Its colour.
    pub color: crate::scene::Color,
    /// Where it lies; `None`, evenly between its neighbours (the first at
    /// the start, the last at the end).
    pub at: Option<CssLength>,
}
/// A length in a `CssGradient`: where a stop lies along it, or where its
/// middle lies across or down the box.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CssLength {
    /// A fraction: of the gradient's line (its ray, out to a radial's size
    /// across; a conic's turn), or of the box.
    Fraction(f32),
    /// Points (not along a conic).
    Points(f32),
}
impl CssLength {
    /// It in points, of `whole` for a fraction.
    fn of(self, whole: f32) -> f32 {
        match self {
            Self::Fraction(f) => f * whole,
            Self::Points(p) => p,
        }
    }
}
/// A `CssGradient` laid over a `width` by `height` box (`CssGradient::resolve`).
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedGradient {
    shape: ResolvedShape,
    /// Its stops' offsets along it, in order, and their colours
    /// premultiplied (0 to 1).
    stops: Vec<(f32, [f32; 4])>,
    repeating: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum ResolvedShape {
    /// From `start` along `step` (a point's offset, its distance along over
    /// the line's length squared).
    Linear { start: (f32, f32), step: (f32, f32) },
    /// Out from `center` to `radii`.
    Radial {
        center: (f32, f32),
        radii: (f32, f32),
    },
    /// Round `center`, from `from` radians clockwise from up.
    Conic { center: (f32, f32), from: f32 },
}
impl CssGradient {
    /// It laid over a `width` by `height` box: where its line, ray or turn
    /// lies, and its stops placed along it as CSS places them (one without a
    /// position evenly between its neighbours, the first at 0 and the last
    /// at 1; none before one ahead of it). `None` for a box of nothing, or
    /// what can't be drawn: fewer than two stops, a position or geometry
    /// not finite.
    pub fn resolve(&self, width: f32, height: f32) -> Option<ResolvedGradient> {
        if !(width.is_finite() && height.is_finite() && width > 0. && height > 0.)
            || self.stops.len() < 2
        {
            return None;
        }
        let corners = [(0., 0.), (width, 0.), (0., height), (width, height)];
        let kind = match self.kind {
            // Square to the line through the other two corners.
            CssGradientKind::LinearToCorner { right, bottom } => {
                let (x, y) = (
                    if right { height } else { -height },
                    if bottom { width } else { -width },
                );
                CssGradientKind::Linear { angle: y.atan2(x) }
            }
            kind => kind,
        };
        let (shape, length) = match kind {
            CssGradientKind::LinearToCorner { .. } => return None,
            CssGradientKind::Linear { angle } => {
                if !angle.is_finite() {
                    return None;
                }
                let (sin, cos) = angle.sin_cos();
                let length = width * cos.abs() + height * sin.abs();
                let start = (
                    width * 0.5 - cos * length * 0.5,
                    height * 0.5 - sin * length * 0.5,
                );
                let step = (cos / length, sin / length);
                (ResolvedShape::Linear { start, step }, length)
            }
            CssGradientKind::Radial {
                center,
                circle,
                size,
            } => {
                let c = (center.0.of(width), center.1.of(height));
                let sides = (c.0.min(width - c.0).abs(), c.1.min(height - c.1).abs());
                let far_sides = (c.0.max(width - c.0).abs(), c.1.max(height - c.1).abs());
                let to = |(x, y): (f32, f32)| (x - c.0, y - c.1);
                let corner = |far: bool| {
                    corners
                        .map(to)
                        .into_iter()
                        .reduce(|a, b| {
                            let (da, db) = (a.0.hypot(a.1), b.0.hypot(b.1));
                            if (db > da) == far && db != da { b } else { a }
                        })
                        .unwrap_or((0., 0.))
                };
                // An ellipse through a corner keeps the shape its sides
                // would give it (CSS's, and Blink's `EllipseRadius`).
                let through = |(x, y): (f32, f32), (a, b): (f32, f32)| {
                    if a > 0. && b > 0. {
                        let ratio = a / b;
                        let ry = (x * x / (ratio * ratio) + y * y).sqrt();
                        (ry * ratio, ry)
                    } else {
                        (0., 0.)
                    }
                };
                let radii = match (size, circle) {
                    (RadialSize::Radii(x, y), false) => (x, y),
                    (RadialSize::Radii(r, _), true) => (r, r),
                    (RadialSize::ClosestSide, false) => sides,
                    (RadialSize::ClosestSide, true) => {
                        let r = sides.0.min(sides.1);
                        (r, r)
                    }
                    (RadialSize::FarthestSide, false) => far_sides,
                    (RadialSize::FarthestSide, true) => {
                        let r = far_sides.0.max(far_sides.1);
                        (r, r)
                    }
                    (RadialSize::ClosestCorner | RadialSize::FarthestCorner, circle) => {
                        let far = size == RadialSize::FarthestCorner;
                        let (x, y) = corner(far);
                        match circle {
                            true => {
                                let r = x.hypot(y);
                                (r, r)
                            }
                            false => {
                                through((x.abs(), y.abs()), if far { far_sides } else { sides })
                            }
                        }
                    }
                };
                if !(c.0.is_finite() && c.1.is_finite() && radii.0 >= 0. && radii.1 >= 0.)
                    || !radii.0.is_finite()
                    || !radii.1.is_finite()
                {
                    return None;
                }
                (ResolvedShape::Radial { center: c, radii }, radii.0)
            }
            CssGradientKind::Conic { center, from } => {
                let c = (center.0.of(width), center.1.of(height));
                if !(c.0.is_finite() && c.1.is_finite() && from.is_finite()) {
                    return None;
                }
                (ResolvedShape::Conic { center: c, from }, 0.)
            }
        };
        // Positions as fractions, CSS's fix-up: none before the largest ahead.
        let mut at: Vec<Option<f32>> = self
            .stops
            .iter()
            .map(|stop| match stop.at? {
                CssLength::Fraction(f) => Some(f),
                CssLength::Points(p) if length > 0. => Some(p / length),
                // A length of nothing: every point is the start.
                CssLength::Points(_) => Some(0.),
            })
            .collect();
        if at.iter().flatten().any(|f| !f.is_finite()) {
            return None;
        }
        let last = at.len() - 1;
        at[0].get_or_insert(0.);
        at[last].get_or_insert(1.);
        let mut most = f32::MIN;
        for f in at.iter_mut().flatten() {
            most = most.max(*f);
            *f = most;
        }
        // Each run without a position evenly between its neighbours.
        let mut i = 0;
        while i < at.len() {
            if at[i].is_some() {
                i += 1;
                continue;
            }
            let before = at[i - 1].unwrap_or(0.);
            let end = (i..at.len()).find(|&k| at[k].is_some()).unwrap_or(last);
            let after = at[end].unwrap_or(before);
            let n = (end - i + 1) as f32;
            for (k, slot) in at[i..end].iter_mut().enumerate() {
                *slot = Some(before + (after - before) * (k + 1) as f32 / n);
            }
            i = end;
        }
        let premultiplied = |c: crate::scene::Color| {
            let a = f32::from(c.3) / 255.;
            [
                f32::from(c.0) / 255. * a,
                f32::from(c.1) / 255. * a,
                f32::from(c.2) / 255. * a,
                a,
            ]
        };
        let stops = self
            .stops
            .iter()
            .zip(at)
            .map(|(stop, at)| (at.unwrap_or(0.), premultiplied(stop.color)))
            .collect();
        Some(ResolvedGradient {
            shape,
            stops,
            repeating: self.repeating,
        })
    }
}
impl ResolvedGradient {
    /// Its colour, premultiplied (0 to 1), at (`x`, `y`) in its box: the
    /// stops either side of where it lies along it mixed premultiplied (as
    /// CSS mixes them), two at one place a hard edge, the first and last
    /// colours past them; repeated from the first to the last, for a
    /// repeating one, or their average where they span nothing.
    pub fn color(&self, x: f32, y: f32) -> [f32; 4] {
        let t = match self.shape {
            ResolvedShape::Linear { start, step } => {
                (x - start.0) * step.0 + (y - start.1) * step.1
            }
            ResolvedShape::Radial { center, radii } => {
                let (dx, dy) = (x - center.0, y - center.1);
                match (radii.0 > 0., radii.1 > 0.) {
                    (true, true) => (dx / radii.0).hypot(dy / radii.1),
                    // A ray of nothing: all of it past the end (CSS's
                    // degenerate radial).
                    _ => f32::MAX,
                }
            }
            ResolvedShape::Conic { center, from } => {
                // Clockwise from up, as screen coordinates turn; a point on
                // its start line at the end of the turn, as Chrome's is.
                let turn = (x - center.0).atan2(-(y - center.1)) - from;
                let t = (turn / std::f32::consts::TAU).rem_euclid(1.);
                if t <= 0. { 1. } else { t }
            }
        };
        self.at(t)
    }
    /// Its colour at offset `t` along it.
    fn at(&self, t: f32) -> [f32; 4] {
        let stops = &self.stops;
        let (first, last) = (stops[0].0, stops[stops.len() - 1].0);
        let t = match self.repeating {
            true => {
                let period = last - first;
                if period <= 0. || t == f32::MAX {
                    return self.average();
                }
                first + (t - first).rem_euclid(period)
            }
            false => t,
        };
        // The first stop after `t` (at it, a hard edge takes the later).
        let after = stops.partition_point(|s| s.0 <= t);
        match after {
            0 => stops[0].1,
            n if n == stops.len() => stops[n - 1].1,
            n => {
                let ((a, ca), (b, cb)) = (stops[n - 1], stops[n]);
                let f = if b > a { (t - a) / (b - a) } else { 1. };
                std::array::from_fn(|k| ca[k] + (cb[k] - ca[k]) * f)
            }
        }
    }
    /// The colour its stops average to over their span (premultiplied):
    /// what CSS draws for a repeating gradient of no length, its stops then
    /// spaced evenly over some length.
    fn average(&self) -> [f32; 4] {
        let stops = &self.stops;
        let span = stops[stops.len() - 1].0 - stops[0].0;
        let n = (stops.len() - 1) as f32;
        let mut sum = [0.; 4];
        for pair in stops.windows(2) {
            let ((a, ca), (b, cb)) = (pair[0], pair[1]);
            let share = if span > 0. { (b - a) / span } else { 1. / n };
            for k in 0..4 {
                sum[k] += (ca[k] + cb[k]) * 0.5 * share;
            }
        }
        sum
    }
}
/// `Styled::bg_radial`'s uniforms: `center` in fractions of the box, `radius`
/// 1 for CSS's default.
pub fn radial_uniforms(center: (f32, f32), radius: f32, stops: RadialStops) -> ShaderUniforms {
    let color = |stop: &crate::canvas::GradientStop| {
        let c = stop.color;
        [
            f32::from(c.0) / 255.,
            f32::from(c.1) / 255.,
            f32::from(c.2) / 255.,
            f32::from(c.3) / 255.,
        ]
    };
    let (first, last) = (color(&stops.first), color(&stops.last));
    let (middle, at) = match &stops.middle {
        Some(middle) => (color(middle), middle.offset),
        None => (mix_colors(first, last), 0.5),
    };
    ShaderUniforms {
        time: 0.,
        params: [[center.0, center.1, radius, at], first, middle, last],
    }
}
/// Halfway between two straight colours, as a premultiplied mix is.
fn mix_colors(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let alpha = (a[3] + b[3]) / 2.;
    let channel = |k: usize| {
        if alpha > 0. {
            (a[k] * a[3] + b[k] * b[3]) / 2. / alpha
        } else {
            0.
        }
    };
    [channel(0), channel(1), channel(2), alpha]
}
/// What a box's plain style can't say: per-corner radii, per-side and
/// dashed borders, gradient, image and shader backgrounds, more shadows.
/// Each unset field keeps the plain style's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decoration {
    /// What fills the box; `None`, the style's `fill` colour.
    pub background: Option<Background>,
    /// Its corner radii; `None`, the style's `radius` at every corner.
    pub corners: Option<Corners>,
    /// Its border widths; `None`, the style's `border_width` on every side.
    pub border_widths: Option<Insets>,
    /// Solid or dashed.
    pub border_style: BorderStyle,
    /// Some(empty) explicitly clears all shadows; None inherits the legacy shadow.
    /// The first lies on top, as CSS's `box-shadow` list.
    pub shadows: Option<Arc<[BoxShadow]>>,
    /// Shadows inside the box (CSS's `inset`), over its fill and under its
    /// children, from the padding edge inside its border: the padding box
    /// less itself moved by the offset and shrunk by the spread, cut to its
    /// inner corners (a 1-point top highlight is
    /// `inset 0 1px`), their blur as CSS's: softened into the box from that
    /// edge, half their colour on it. A box with a shader fill
    /// (`Background::Shader`) draws none: the shader shades it whole.
    pub inset_shadows: Option<Arc<[BoxShadow]>>,
    /// Where it clips (`overflow: hidden`), its descendants fade out over
    /// this many points inside its rounded edge, rather than being cut at
    /// it: a soft oval reveal, its clip inset animated. Computed per pixel
    /// in the shader quads already run for rounded clips: no layer, no
    /// mask. 0 cuts.
    pub clip_feather: f32,
}
pub use crate::css_clip::{ClipShape, CssClipPath, ShapeBox, ShapeRadius};
#[doc(hidden)]
pub use crate::css_filter::{CssFilter, FilterFunction};
#[doc(hidden)]
pub use crate::css_mask::{CssMask, MaskImage, MaskLength, MaskOffset, MaskRepeat, MaskSize};
