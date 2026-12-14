// SPDX-License-Identifier: MIT OR Apache-2.0

bitflags::bitflags! {
    /// Flags that change rendering
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
    #[repr(transparent)]
    pub struct CacheKeyFlags: u32 {
        /// Skew by 14 degrees to synthesize italic
        const FAKE_ITALIC = 1;
        /// Disable hinting
        const DISABLE_HINTING = 2;
        /// Render as a pixel font
        const PIXEL_FONT = 4;
        /// zgx: an inline box's glyph (`Attrs::inline_box`): it draws
        /// nothing, and its `y_offset` is how far its box's top is above the
        /// baseline, in EM.
        const INLINE_BOX = 8;
        /// zgx: an inline box placed at its line's top or bottom
        /// (`InlineAlign::Top`, `Bottom`), with `INLINE_BOX`.
        const INLINE_LINE_TOP = 16;
        const INLINE_LINE_BOTTOM = 32;
        /// zgx: how macOS's font smoothing thickens the glyph's strokes
        /// (three bits): 0 not at all, else 1 to 5 by the text's colour, as
        /// Core Text thickens it (light text most). Set after shaping, by
        /// the renderer, for Core Text to draw the glyph at (swash dilates
        /// its outline as much); on Windows the contrast zgx-text gives the
        /// mask for the text's colour, 1 to 4, the outline as it is.
        const SMOOTHING = 0b111 << 6;
        /// zgx: a span drawn in a fallback family (CSS's `font-family`
        /// list past its first): the index (`FontSystem::strut_index`) of
        /// its primary font, whose ascent and descent its glyphs take, as
        /// only that font's set a line box of a set line height in Blink.
        /// Cleared from the glyphs once they take them (`Attrs::strut`).
        const STRUT = 0xffff << 16;
        /// zgx: emboldened, as Blink synthesizes bold for a weight past 500
        /// in a face that isn't bold, by stroking its outline (Skia's
        /// `SkScalerContextRec::useStrokeForFakeBold`). Set by shaping;
        /// `LayoutGlyph::physical` adds the stroke's level for the text's
        /// size (`FAKE_BOLD_LEVEL`).
        const FAKE_BOLD = 1 << 9;
        /// zgx: with `FAKE_BOLD`, where the text's size (pixels before the
        /// scale, as Skia's text size) falls from 9 to 36 px, in sixteenths
        /// (five bits): the stroke's share of the size goes from 1/24 to
        /// 1/32 across it (`fake_bold_ratio`).
        const FAKE_BOLD_LEVEL = 0b11111 << 10;
    }
}

impl CacheKeyFlags {
    /// zgx: `FAKE_BOLD`'s level for text `size` pixels tall before the
    /// scale (`FAKE_BOLD_LEVEL`). Out of line: only synthetic bold asks.
    #[cold]
    #[inline(never)]
    #[must_use]
    pub fn with_fake_bold_level(self, size: f32) -> Self {
        let t = ((size - 9.) / 27.).clamp(0., 1.);
        let level = (t * 16.).round() as u32;
        self.difference(Self::FAKE_BOLD_LEVEL) | Self::from_bits_retain(level << 10)
    }

    /// zgx: the width a synthetic bold glyph's outline is stroked by, as a
    /// share of its size: Skia's `kStdFakeBoldInterpValues`, 1/24 at 9 px to
    /// 1/32 at 36, between them in a line. `None` without `FAKE_BOLD`.
    pub fn fake_bold_ratio(self) -> Option<f32> {
        self.contains(Self::FAKE_BOLD).then(|| {
            let level = (self.bits() & Self::FAKE_BOLD_LEVEL.bits()) >> 10;
            let t = level as f32 / 16.;
            1. / 24. + t * (1. / 32. - 1. / 24.)
        })
    }
}

/// zgx: every flag holds bits of its own: two claiming one bit would each
/// read the other's glyphs as theirs, and nothing would say so. `STRUT` is
/// left out: its bits are cleared from the glyphs once they take its font
/// (`Attrs::strut`), so flags set after shaping may use them.
const _: () = assert!(
    flags_disjoint(&NAMED_FLAGS, CacheKeyFlags::STRUT),
    "two CacheKeyFlags claim one bit"
);

/// Every flag `CacheKeyFlags` names.
const NAMED_FLAGS: [CacheKeyFlags; <CacheKeyFlags as bitflags::Flags>::FLAGS.len()] = {
    let named = <CacheKeyFlags as bitflags::Flags>::FLAGS;
    let mut flags = [CacheKeyFlags::empty(); <CacheKeyFlags as bitflags::Flags>::FLAGS.len()];
    let mut i = 0;
    while i < named.len() {
        flags[i] = *named[i].value();
        i += 1;
    }
    flags
};

/// zgx: whether `flags` hold disjoint bits, all but `shared`.
#[doc(hidden)]
pub const fn flags_disjoint(flags: &[CacheKeyFlags], shared: CacheKeyFlags) -> bool {
    let mut claimed = 0;
    let mut i = 0;
    while i < flags.len() {
        let bits = flags[i].bits();
        if bits != shared.bits() {
            if claimed & bits != 0 {
                return false;
            }
            claimed |= bits;
        }
        i += 1;
    }
    true
}

/// Key for building a glyph cache
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct CacheKey {
    /// Font ID
    pub font_id: fontdb::ID,
    /// Glyph ID
    pub glyph_id: u16,
    /// `f32` bits of font size
    pub font_size_bits: u32,
    /// Binning of fractional X offset
    pub x_bin: SubpixelBin,
    /// Binning of fractional Y offset
    pub y_bin: SubpixelBin,
    /// Font weight
    pub font_weight: fontdb::Weight,
    /// zgx: optical size (pixels; 0 for the font's default)
    pub font_optical: u16,
    /// [`CacheKeyFlags`]
    pub flags: CacheKeyFlags,
}

impl CacheKey {
    pub fn new(
        font_id: fontdb::ID,
        glyph_id: u16,
        font_size: f32,
        pos: (f32, f32),
        weight: fontdb::Weight,
        optical: u16,
        flags: CacheKeyFlags,
    ) -> (Self, i32, i32) {
        let (x, x_bin) = SubpixelBin::new(pos.0);
        let (y, y_bin) = SubpixelBin::new(pos.1);
        (
            Self {
                font_id,
                glyph_id,
                font_size_bits: font_size.to_bits(),
                x_bin,
                y_bin,
                flags,
                font_weight: weight,
                font_optical: optical,
            },
            x,
            y,
        )
    }
}

/// Binning of subpixel position for cache optimization
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SubpixelBin {
    Zero,
    One,
    Two,
    Three,
}

impl SubpixelBin {
    pub fn new(pos: f32) -> (i32, Self) {
        let trunc = pos as i32;
        let fract = pos - trunc as f32;

        if pos.is_sign_negative() {
            if fract > -0.125 {
                (trunc, Self::Zero)
            } else if fract > -0.375 {
                (trunc - 1, Self::Three)
            } else if fract > -0.625 {
                (trunc - 1, Self::Two)
            } else if fract > -0.875 {
                (trunc - 1, Self::One)
            } else {
                (trunc - 1, Self::Zero)
            }
        } else {
            #[allow(clippy::collapsible_else_if)]
            if fract < 0.125 {
                (trunc, Self::Zero)
            } else if fract < 0.375 {
                (trunc, Self::One)
            } else if fract < 0.625 {
                (trunc, Self::Two)
            } else if fract < 0.875 {
                (trunc, Self::Three)
            } else {
                (trunc + 1, Self::Zero)
            }
        }
    }

    pub const fn as_float(&self) -> f32 {
        match self {
            Self::Zero => 0.0,
            Self::One => 0.25,
            Self::Two => 0.5,
            Self::Three => 0.75,
        }
    }
}

#[test]
fn test_subpixel_bins() {
    // POSITIVE TESTS

    // Maps to 0.0
    assert_eq!(SubpixelBin::new(0.0), (0, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(0.124), (0, SubpixelBin::Zero));

    // Maps to 0.25
    assert_eq!(SubpixelBin::new(0.125), (0, SubpixelBin::One));
    assert_eq!(SubpixelBin::new(0.25), (0, SubpixelBin::One));
    assert_eq!(SubpixelBin::new(0.374), (0, SubpixelBin::One));

    // Maps to 0.5
    assert_eq!(SubpixelBin::new(0.375), (0, SubpixelBin::Two));
    assert_eq!(SubpixelBin::new(0.5), (0, SubpixelBin::Two));
    assert_eq!(SubpixelBin::new(0.624), (0, SubpixelBin::Two));

    // Maps to 0.75
    assert_eq!(SubpixelBin::new(0.625), (0, SubpixelBin::Three));
    assert_eq!(SubpixelBin::new(0.75), (0, SubpixelBin::Three));
    assert_eq!(SubpixelBin::new(0.874), (0, SubpixelBin::Three));

    // Maps to 1.0
    assert_eq!(SubpixelBin::new(0.875), (1, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(0.999), (1, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(1.0), (1, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(1.124), (1, SubpixelBin::Zero));

    // NEGATIVE TESTS

    // Maps to 0.0
    assert_eq!(SubpixelBin::new(-0.0), (0, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(-0.124), (0, SubpixelBin::Zero));

    // Maps to 0.25
    assert_eq!(SubpixelBin::new(-0.125), (-1, SubpixelBin::Three));
    assert_eq!(SubpixelBin::new(-0.25), (-1, SubpixelBin::Three));
    assert_eq!(SubpixelBin::new(-0.374), (-1, SubpixelBin::Three));

    // Maps to 0.5
    assert_eq!(SubpixelBin::new(-0.375), (-1, SubpixelBin::Two));
    assert_eq!(SubpixelBin::new(-0.5), (-1, SubpixelBin::Two));
    assert_eq!(SubpixelBin::new(-0.624), (-1, SubpixelBin::Two));

    // Maps to 0.75
    assert_eq!(SubpixelBin::new(-0.625), (-1, SubpixelBin::One));
    assert_eq!(SubpixelBin::new(-0.75), (-1, SubpixelBin::One));
    assert_eq!(SubpixelBin::new(-0.874), (-1, SubpixelBin::One));

    // Maps to 1.0
    assert_eq!(SubpixelBin::new(-0.875), (-1, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(-0.999), (-1, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(-1.0), (-1, SubpixelBin::Zero));
    assert_eq!(SubpixelBin::new(-1.124), (-1, SubpixelBin::Zero));
}
