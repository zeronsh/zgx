// SPDX-License-Identifier: MIT OR Apache-2.0

use core::fmt::Display;

use core::ops::Range;

use crate::{math, CacheKey, CacheKeyFlags, Color, GlyphDecorationData};
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[cfg(not(feature = "std"))]
use core_maths::CoreFloat;

/// A laid out glyph
#[derive(Clone, Debug)]
pub struct LayoutGlyph {
    /// Start index of cluster in original line
    pub start: usize,
    /// End index of cluster in original line
    pub end: usize,
    /// Font size of the glyph
    pub font_size: f32,
    /// Font weight of the glyph
    pub font_weight: fontdb::Weight,
    /// zgx: the optical size it was shaped at (0: the font's default).
    pub font_optical: u16,
    /// Line height of the glyph, will override buffer setting
    pub line_height_opt: Option<f32>,
    /// Font id of the glyph
    pub font_id: fontdb::ID,
    /// Font id of the glyph
    pub glyph_id: u16,
    /// X offset of hitbox
    pub x: f32,
    /// Y offset of hitbox
    pub y: f32,
    /// Width of hitbox
    pub w: f32,
    /// Unicode `BiDi` embedding level, character is left-to-right if `level` is divisible by 2
    pub level: unicode_bidi::Level,
    /// X offset in line
    ///
    /// If you are dealing with physical coordinates, use [`Self::physical`] to obtain a
    /// [`PhysicalGlyph`] for rendering.
    ///
    /// This offset is useful when you are dealing with logical units and you do not care or
    /// cannot guarantee pixel grid alignment. For instance, when you want to use the glyphs
    /// for vectorial text, apply linear transformations to the layout, etc.
    pub x_offset: f32,
    /// Y offset in line
    ///
    /// If you are dealing with physical coordinates, use [`Self::physical`] to obtain a
    /// [`PhysicalGlyph`] for rendering.
    ///
    /// This offset is useful when you are dealing with logical units and you do not care or
    /// cannot guarantee pixel grid alignment. For instance, when you want to use the glyphs
    /// for vectorial text, apply linear transformations to the layout, etc.
    pub y_offset: f32,
    /// Optional color override
    pub color_opt: Option<Color>,
    /// Metadata from `Attrs`
    pub metadata: usize,
    /// [`CacheKeyFlags`]
    pub cache_key_flags: CacheKeyFlags,
}

/// A span of consecutive glyphs sharing the same text decoration.
#[derive(Clone, Debug, PartialEq)]
pub struct DecorationSpan {
    /// Range of glyph indices in `LayoutLine::glyphs` covered by this span
    pub glyph_range: Range<usize>,
    /// The decoration config and metrics
    pub data: GlyphDecorationData,
    /// Fallback color from the first glyph's `color_opt`
    pub color_opt: Option<Color>,
    /// Font size from the first glyph (used to scale EM-unit metrics)
    pub font_size: f32,
}

#[derive(Clone, Debug)]
pub struct PhysicalGlyph {
    /// Cache key, see [`CacheKey`]
    pub cache_key: CacheKey,
    /// Integer component of X offset in line
    pub x: i32,
    /// Integer component of Y offset in line
    pub y: i32,
}

impl LayoutGlyph {
    /// zgx: the flags of its key drawn at `scale`: with synthetic bold's
    /// stroke for its size (`FAKE_BOLD_LEVEL`) where it is emboldened. For a
    /// renderer making its keys itself, as `physical` makes them.
    #[inline]
    pub fn key_flags(&self, scale: f32) -> CacheKeyFlags {
        // The stroke follows the size before the scale.
        let _ = scale;
        let flags = self.cache_key_flags;
        if flags.contains(CacheKeyFlags::FAKE_BOLD) {
            flags.with_fake_bold_level(self.font_size)
        } else {
            flags
        }
    }

    #[inline]
    pub fn physical(&self, offset: (f32, f32), scale: f32) -> PhysicalGlyph {
        let x_offset = self.font_size * self.x_offset;
        let y_offset = self.font_size * self.y_offset;
        let flags = self.key_flags(scale);

        let (cache_key, x, y) = CacheKey::new(
            self.font_id,
            self.glyph_id,
            self.font_size * scale,
            (
                (self.x + x_offset).mul_add(scale, offset.0),
                math::truncf((self.y - y_offset).mul_add(scale, offset.1)), // Hinting in Y axis
            ),
            self.font_weight,
            self.font_optical,
            flags,
        );

        PhysicalGlyph { cache_key, x, y }
    }

    /// zgx patch: `physical` at no offset, as zgx-gpu places each glyph it
    /// draws: the same key and place, worked out without calls into libm.
    /// A fused multiply-add of nothing is the product, and below 2^23 a
    /// conversion to an integer truncates as `truncf` does (past it a float
    /// is whole already), where x86-64's baseline has no instruction for
    /// either and called `fmaf` and `truncf` for every glyph.
    #[inline]
    pub fn physical_at(&self, scale: f32) -> PhysicalGlyph {
        let x = (self.x + self.font_size * self.x_offset) * scale;
        let y = (self.y - self.font_size * self.y_offset) * scale;
        // Hinting in Y axis.
        let y = if y.abs() < 8_388_608. { y as i32 as f32 } else { y };
        let (cache_key, x, y) = CacheKey::new(
            self.font_id,
            self.glyph_id,
            self.font_size * scale,
            (x, y),
            self.font_weight,
            self.font_optical,
            self.key_flags(scale),
        );
        PhysicalGlyph { cache_key, x, y }
    }
}

/// A line of laid out glyphs
#[derive(Clone, Debug)]
pub struct LayoutLine {
    /// Width of the line
    pub w: f32,
    /// Maximum ascent of the glyphs in line
    pub max_ascent: f32,
    /// Maximum descent of the glyphs in line
    pub max_descent: f32,
    /// Maximum line height of any spans in line
    pub line_height_opt: Option<f32>,
    /// Glyphs in line
    pub glyphs: Vec<LayoutGlyph>,
    /// Text decoration spans covering ranges of glyphs
    pub decorations: Vec<DecorationSpan>,
    /// zgx patch: whether this is a CSS line box (`inline_line_box`), and
    /// its strut (`css_strut`); a line of text alone has its strut in its
    /// own metrics (`LayoutRunIter::last_strut`). In the line's padding: a
    /// line is no larger for it.
    pub css: CssStrut,
}

impl LayoutLine {
    /// zgx patch: whether this is a CSS line box (`inline_line_box`).
    #[inline]
    pub fn css_box(&self) -> bool {
        self.css != CssStrut::NONE
    }

    /// zgx patch: a CSS line box's strut, from which a renderer places its
    /// baseline at its own scale: the ascent, descent and line height of
    /// the run reaching highest above the baseline. Its descent is what
    /// puts its ascent and half its leading at the line's `max_ascent`.
    /// Zeros for a line holding an inline box, whose baseline stays where
    /// layout put it.
    #[inline]
    pub fn css_strut(&self) -> [f32; 3] {
        match self.css {
            CssStrut::NONE | CssStrut::BOXED => [0.0; 3],
            CssStrut([ascent, height]) => {
                let (ascent, height) = (f32::from(ascent) / 64.0, f32::from(height) / 64.0);
                [ascent, height + ascent - 2.0 * self.max_ascent, height]
            }
        }
    }
}

/// zgx patch: a CSS line box's strut (`LayoutLine::css_strut`): the ascent
/// and line height of the run reaching highest, in 64ths of a point, as a
/// LayoutUnit holds a length (a set line height exactly). Two halves of a
/// word, where a line has room left over beside its flag's byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CssStrut(pub [u16; 2]);

impl CssStrut {
    /// Not a CSS line box.
    pub const NONE: Self = Self([0, 0]);
    /// A CSS line box with no strut: it holds an inline box, or a run too
    /// large to keep (a line height of 1024 points or more).
    pub const BOXED: Self = Self([u16::MAX, u16::MAX]);

    /// The strut of a run reaching `ascent` above its baseline in a line
    /// `height` tall, both in points.
    pub fn new(ascent: f32, height: f32) -> Self {
        let (ascent, height) = ((ascent * 64.0).round(), (height * 64.0).round());
        if (0.0..65535.0).contains(&ascent) && (1.0..65535.0).contains(&height) {
            Self([ascent as u16, height as u16])
        } else {
            Self::BOXED
        }
    }
}

/// Wrapping mode
#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub enum Wrap {
    /// No wrapping
    None,
    /// Wraps at a glyph level
    Glyph,
    /// Wraps at the word level
    Word,
    /// Wraps at the word level, or fallback to glyph level if a word can't fit on a line by itself
    WordOrGlyph,
}

impl Display for Wrap {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::None => write!(f, "No Wrap"),
            Self::Word => write!(f, "Word Wrap"),
            Self::WordOrGlyph => write!(f, "Word Wrap or Character"),
            Self::Glyph => write!(f, "Character"),
        }
    }
}

/// Align or justify
#[derive(Debug, Eq, PartialEq, Clone, Copy)]
pub enum Align {
    Left,
    Right,
    Center,
    Justified,
    End,
}

impl Display for Align {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Left => write!(f, "Left"),
            Self::Right => write!(f, "Right"),
            Self::Center => write!(f, "Center"),
            Self::Justified => write!(f, "Justified"),
            Self::End => write!(f, "End"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Ellipsize {
    /// No Ellipsizing
    #[default]
    None,
    /// Ellipsizes the start of the last visual line that fits within the `EllipsizeHeightLimit`
    Start(EllipsizeHeightLimit),
    /// Ellipsizes the middle of the last visual line that fits within the `EllipsizeHeightLimit`.
    Middle(EllipsizeHeightLimit),
    /// Ellipsizes the end of the last visual line that fits within the `EllipsizeHeightLimit`.
    End(EllipsizeHeightLimit),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EllipsizeHeightLimit {
    /// Number of lines to show before ellipsizing the rest. Only works if `Wrap` is NOT set to
    /// `Wrap::None`. Otherwise, it will be ignored and the behavior will be the same as `Lines(1)`
    Lines(usize),
    /// Ellipsizes the last line that fits within the given height limit. If `Wrap` is set to
    /// `Wrap::None`, the behavior will be the same as `Lines(1)`
    Height(f32),
}

/// Metrics hinting strategy
#[derive(Debug, Eq, PartialEq, Clone, Copy, Default)]
pub enum Hinting {
    /// No metrics hinting.
    ///
    /// Glyphs will have subpixel coordinates.
    ///
    /// This is the default.
    #[default]
    Disabled,

    /// Metrics hinting.
    ///
    /// Glyphs will be snapped to integral coordinates in the X-axis during layout.
    /// This can improve readability for smaller text and/or low-DPI screens.
    ///
    /// However, in order to get the right effect, you must use physical coordinates
    /// during layout and avoid further scaling when rendering. Otherwise, the rounding
    /// errors can accumulate and glyph distances may look erratic.
    ///
    /// In other words, metrics hinting makes layouting dependent of the target
    /// resolution.
    Enabled,
}
