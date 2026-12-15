// SPDX-License-Identifier: MIT OR Apache-2.0

use harfrust::Shaper;
use linebender_resource_handle::{Blob, FontData};
use skrifa::raw::{ReadError, TableProvider as _};
use skrifa::{metrics::Metrics, prelude::*};
// re-export skrifa
pub use skrifa;
// re-export peniko::Font;
#[cfg(feature = "peniko")]
pub use linebender_resource_handle::FontData as PenikoFont;

use core::fmt;

use alloc::sync::Arc;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use fontdb::Style;
use self_cell::self_cell;

pub mod fallback;
pub use fallback::{Fallback, PlatformFallback};

pub use self::system::*;
mod system;

struct OwnedFaceData {
    data: Arc<dyn AsRef<[u8]> + Send + Sync>,
    shaper_data: harfrust::ShaperData,
    shaper_instance: harfrust::ShaperInstance,
    metrics: Metrics,
}

self_cell!(
    struct OwnedFace {
        owner: OwnedFaceData,

        #[covariant]
        dependent: Shaper,
    }
);

struct FontMonospaceFallback {
    monospace_em_width: Option<f32>,
    scripts: Vec<[u8; 4]>,
    unicode_codepoints: Vec<u32>,
}

/// A font
pub struct Font {
    #[cfg(feature = "swash")]
    swash: (u32, swash::CacheKey),
    harfrust: OwnedFace,
    data: FontData,
    id: fontdb::ID,
    monospace_fallback: Option<FontMonospaceFallback>,
    pub(crate) italic_or_oblique: bool,
    /// zgx: whether it is bold at the weight it is instanced at, 600 or
    /// more: a static face's own weight, a variable face's `wght` as far as
    /// its axis reaches. Text asking more than 500 of a face that isn't is
    /// emboldened (`CacheKeyFlags::FAKE_BOLD`).
    pub(crate) bold: bool,
    /// zgx: whether it has an optical size axis (`opsz`).
    optical: bool,
    /// zgx: whether its advances follow the size by a tracking table
    /// (`trak`), as Core Text and HarfBuzz apply it: shaped at its point
    /// size, an instance a size.
    tracked: bool,
    /// zgx: whether its glyphs' shapes are only in a table swash can't draw
    /// (Apple's `hvgl`), for the platform's rasterizer.
    platform_outlines: bool,
    /// zgx: whether it has color glyphs (`is_color`): 0 until asked, then
    /// `COLOR` or `NOT_COLOR`.
    color: core::sync::atomic::AtomicU8,
    /// zgx: its ascent, descent and line gap in ems, as `line_metrics` gives.
    line_metrics: [f32; 3],
    /// zgx: whether it is Apple Color Emoji (`apple_emoji`).
    #[cfg(target_os = "macos")]
    apple_emoji: bool,
}

impl fmt::Debug for Font {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Font")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Font {
    pub const fn id(&self) -> fontdb::ID {
        self.id
    }

    pub fn monospace_em_width(&self) -> Option<f32> {
        self.monospace_fallback
            .as_ref()
            .and_then(|x| x.monospace_em_width)
    }

    pub fn scripts(&self) -> &[[u8; 4]] {
        self.monospace_fallback.as_ref().map_or(&[], |x| &x.scripts)
    }

    pub fn unicode_codepoints(&self) -> &[u32] {
        self.monospace_fallback
            .as_ref()
            .map_or(&[], |x| &x.unicode_codepoints)
    }

    pub fn data(&self) -> &[u8] {
        self.data.data.data()
    }

    /// zgx: its index in its file's collection (0 for a single font).
    pub(crate) fn index(&self) -> u32 {
        self.data.index
    }

    pub fn shaper(&self) -> &harfrust::Shaper<'_> {
        self.harfrust.borrow_dependent()
    }

    /// zgx: whether it has an optical size axis (`opsz`), so its shapes
    /// and advances follow the size.
    pub fn has_optical(&self) -> bool {
        self.optical
    }

    /// zgx: whether it is another instance at each size: an optical size
    /// axis, or a tracking table (`trak`) its advances follow.
    pub fn sized(&self) -> bool {
        self.optical || self.tracked
    }

    /// zgx: whether its glyphs' shapes are only where swash can't draw them
    /// (Apple's `hvgl`, macOS 26's PingFang): zgx-gpu draws them through Core
    /// Text. Only on macOS; elsewhere such a face gives no font.
    pub fn needs_platform_outlines(&self) -> bool {
        self.platform_outlines
    }

    /// zgx: whether it is Apple Color Emoji, whose glyphs Core Text sets
    /// larger below 25 device pixels (`FontSystem::set_emoji_size`).
    #[cfg(target_os = "macos")]
    pub fn is_apple_emoji(&self) -> bool {
        self.apple_emoji
    }

    /// zgx: whether it has color glyphs (`COLR`, `CBDT` or `sbix`), as an
    /// emoji font does. Looked up when first asked, which only text asking
    /// for emoji presentation does, and kept: fallback for an emoji asks it
    /// of every face it passes.
    pub fn is_color(&self) -> bool {
        use core::sync::atomic::Ordering::Relaxed;
        match self.color.load(Relaxed) {
            0 => {
                let color = self.has_color_tables();
                self.color.store(if color { COLOR } else { NOT_COLOR }, Relaxed);
                color
            }
            known => known == COLOR,
        }
    }

    #[cold]
    #[inline(never)]
    fn has_color_tables(&self) -> bool {
        #[cfg(feature = "swash")]
        {
            let font = self.as_swash();
            [b"COLR", b"CBDT", b"sbix"]
                .iter()
                .any(|tag| swash::TableProvider::table_by_tag(&font, swash::tag_from_bytes(tag)).is_some())
        }
        #[cfg(not(feature = "swash"))]
        false
    }

    pub(crate) fn shaper_instance(&self) -> &harfrust::ShaperInstance {
        &self.harfrust.borrow_owner().shaper_instance
    }

    pub fn metrics(&self) -> &Metrics {
        &self.harfrust.borrow_owner().metrics
    }

    /// zgx: its ascent, descent (positive below the baseline) and line gap,
    /// in ems, from the tables the platform's text system reads them from,
    /// as Chrome takes CSS's `line-height: normal` from them: on macOS Core
    /// Text's, `hhea`'s; elsewhere FreeType's, the OS/2 table's typographic
    /// metrics where it sets `USE_TYPO_METRICS` and `hhea`'s otherwise
    /// (`metrics`).
    pub fn line_metrics(&self) -> [f32; 3] {
        self.line_metrics
    }

    #[cfg(feature = "peniko")]
    pub fn as_peniko(&self) -> PenikoFont {
        self.data.clone()
    }

    #[cfg(feature = "swash")]
    pub fn as_swash(&self) -> swash::FontRef<'_> {
        let swash = &self.swash;
        swash::FontRef {
            data: self.data(),
            offset: swash.0,
            key: swash.1,
        }
    }
}

impl Font {
    pub fn new(db: &fontdb::Database, id: fontdb::ID, weight: fontdb::Weight) -> Option<Self> {
        Self::new_at(db, id, weight, 0)
    }

    /// zgx: instanced at an optical size too (pixels, the `opsz` axis; 0
    /// leaves the font's default), for fonts that have one; and tracked at
    /// it, where it has a tracking table (`trak`).
    pub fn new_at(
        db: &fontdb::Database,
        id: fontdb::ID,
        weight: fontdb::Weight,
        optical: u16,
    ) -> Option<Self> {
        let info = db.face(id)?;

        let data = match &info.source {
            fontdb::Source::Binary(data) => Arc::clone(data),
            #[cfg(feature = "std")]
            fontdb::Source::File(path) => {
                log::warn!("Unsupported fontdb Source::File('{}')", path.display());
                return None;
            }
            #[cfg(feature = "std")]
            fontdb::Source::SharedFile(_path, data) => Arc::clone(data),
        };

        // It's a bit unfortunate but we need to parse the data into a `FontRef`
        // twice--once to construct the HarfRust `ShaperInstance` and
        // `ShaperData`, and once to create the persistent `FontRef` tied to the
        // lifetime of the face data.
        let font_ref = FontRef::from_index((*data).as_ref(), info.index).ok()?;
        let has_optical = font_ref.axes().iter().any(|axis| axis.tag() == Tag::new(b"opsz"));
        let bold = font_ref
            .axes()
            .iter()
            .find(|axis| axis.tag() == Tag::new(b"wght"))
            .map_or(f32::from(info.weight.0), |axis| {
                crate::clamp_to_axis(f32::from(weight.0), axis.min_value(), axis.max_value())
            })
            >= 600.;
        let location = if optical > 0 {
            font_ref.axes().location([
                (Tag::new(b"wght"), weight.0 as f32),
                (Tag::new(b"opsz"), f32::from(optical)),
            ])
        } else {
            font_ref
                .axes()
                .location([(Tag::new(b"wght"), weight.0 as f32)])
        };
        let metrics = font_ref.metrics(Size::unscaled(), &location);
        let line_metrics = {
            let em = f32::from(metrics.units_per_em.max(1));
            let shared = [metrics.ascent, -metrics.descent, metrics.leading];
            #[cfg(target_os = "macos")]
            let units = font_ref.hhea().ok().map_or(shared, |hhea| {
                [
                    f32::from(hhea.ascender().to_i16()),
                    -f32::from(hhea.descender().to_i16()),
                    f32::from(hhea.line_gap().to_i16()),
                ]
            });
            #[cfg(not(target_os = "macos"))]
            let units = shared;
            units.map(|unit| unit / em)
        };
        // zgx: a tracking table (`trak`) applies at the point size the
        // shaper is given, as HarfBuzz applies it where Chrome shapes with
        // it: Chrome's advances in SF (system-ui), `.PingFang UI` and
        // `.CJK Symbols Fallback` include it (SF's is 0 at 12 px, the size
        // harfrust takes when given none, -12/2048 em at 13, +6 at 24).
        // With a statistics table (`STAT`, which harfrust also asks) and no
        // bitmaps (`sbix`: Blink measures those through Skia, untracked).
        // Optical size 0 is no size: untracked.
        let tracked = font_ref.table_data(Tag::new(b"trak")).is_some()
            && font_ref.table_data(Tag::new(b"sbix")).is_none();
        let point_size = (tracked && optical > 0).then_some(f32::from(optical));
        // zgx patch: a face without units per em (a bitmap-only font such
        // as macOS's GB18030Bitmap, which has no `head` table) lays every
        // glyph out infinitely wide: it can't be shaped, so it is no font
        // (fallback passes it by).
        if metrics.units_per_em == 0 {
            return None;
        }
        // zgx patch: a face with no outlines swash can draw (macOS 26's
        // PingFangUI, whose shapes are only in Apple's `hvgl` table) shapes,
        // and draws every glyph blank: it is no font either, and fallback
        // takes the next face that covers the text (Heiti, Hiragino). On
        // macOS an `hvgl` face is one: zgx-gpu draws its glyphs through Core
        // Text (`platform_outlines`). Asked once a face, as it loads.
        let drawable = has_drawable_outlines(&font_ref);
        let platform_outlines = !drawable
            && cfg!(target_os = "macos")
            && font_ref.table_data(Tag::new(b"hvgl")).is_some();
        if !drawable && !platform_outlines {
            log::debug!("{}: no outlines to draw", info.post_script_name);
            return None;
        }

        let monospace_fallback = if cfg!(feature = "monospace_fallback") {
            (|| {
                let glyph_metrics = font_ref.glyph_metrics(Size::unscaled(), &location);
                let charmap = font_ref.charmap();
                let monospace_em_width = info
                    .monospaced
                    .then(|| {
                        let hor_advance = glyph_metrics.advance_width(charmap.map(' ')?)?;
                        let upem = metrics.units_per_em;
                        Some(hor_advance / f32::from(upem))
                    })
                    .flatten();

                if info.monospaced && monospace_em_width.is_none() {
                    None?;
                }

                let scripts = font_ref
                    .gpos()
                    .ok()?
                    .script_list()
                    .ok()?
                    .script_records()
                    .iter()
                    .chain(
                        font_ref
                            .gsub()
                            .ok()?
                            .script_list()
                            .ok()?
                            .script_records()
                            .iter(),
                    )
                    .map(|script| script.script_tag().into_bytes())
                    .collect();

                let mut unicode_codepoints = Vec::new();

                for (code_point, _) in charmap.mappings() {
                    unicode_codepoints.push(code_point);
                }

                unicode_codepoints.shrink_to_fit();

                Some(FontMonospaceFallback {
                    monospace_em_width,
                    scripts,
                    unicode_codepoints,
                })
            })()
        } else {
            None
        };

        let (shaper_instance, shaper_data) = {
            (
                harfrust::ShaperInstance::from_coords(&font_ref, location.coords().iter().copied()),
                harfrust::ShaperData::new(&font_ref),
            )
        };

        Some(Self {
            id: info.id,
            optical: has_optical,
            #[cfg(target_os = "macos")]
            apple_emoji: info.post_script_name == "AppleColorEmoji"
                && font_ref.table_data(Tag::new(b"sbix")).is_some(),
            tracked,
            platform_outlines,
            color: core::sync::atomic::AtomicU8::new(0),
            line_metrics,
            monospace_fallback,
            #[cfg(feature = "swash")]
            swash: {
                let swash = swash::FontRef::from_index((*data).as_ref(), info.index as usize)?;
                (swash.offset, swash.key)
            },
            harfrust: OwnedFace::try_new(
                OwnedFaceData {
                    data: Arc::clone(&data),
                    shaper_data,
                    shaper_instance,
                    metrics,
                },
                |OwnedFaceData {
                     data,
                     shaper_data,
                     shaper_instance,
                     ..
                 }| {
                    let font_ref = FontRef::from_index((**data).as_ref(), info.index)?;
                    let shaper = shaper_data
                        .shaper(&font_ref)
                        .instance(Some(shaper_instance))
                        .point_size(point_size)
                        .build();
                    Ok::<_, ReadError>(shaper)
                },
            )
            .ok()?,
            data: FontData::new(Blob::new(data), info.index),
            italic_or_oblique: info.style == Style::Italic || info.style == Style::Oblique,
            bold,
        })
    }
}

/// zgx: `Font::color` once looked up.
const COLOR: u8 = 1;
const NOT_COLOR: u8 = 2;

/// zgx patch: the tables a glyph's image can come from, for swash: outlines
/// (TrueType, CFF, CFF2), bitmaps (sbix, CBDT, EBDT) or color layers (COLR).
const DRAWABLE: [&[u8; 4]; 7] = [b"glyf", b"CFF ", b"CFF2", b"sbix", b"CBDT", b"EBDT", b"COLR"];

/// zgx: the glyphs `font`'s `GPOS` kerns into the space, in order
/// (`FontSystem::space_kerned`): the first glyphs of pairs whose second
/// is the space (format 1), and those in a first class with a value for the
/// space's second class (format 2), a value at its default instance or in a
/// variation's device table (SF's is 0 at 16 px and grows with `opsz`). A
/// pair starting with the space, or a ligature taking one, isn't looked for:
/// shaping a word with the space after it catches only what kerns into one.
pub(crate) fn kerns_into_space(font: &FontRef<'_>) -> Arc<[u16]> {
    use skrifa::raw::tables::gpos::{PairPos, PositionSubtables};
    let Some(space) = font.charmap().map(' ') else {
        return Arc::from([]);
    };
    let space = space.to_u32();
    let Ok(lookups) = font.gpos().and_then(|gpos| gpos.lookup_list()) else {
        return Arc::from([]);
    };
    // Read from the table's bytes, not parsed record by record (a font
    // with thousands of pairs read each in full as it loads): a pair set's
    // second glyphs, then one value's x fields.
    let mut glyphs = Vec::new();
    for lookup in lookups.lookups().iter().flatten() {
        let Ok(PositionSubtables::Pair(pairs)) = lookup.subtables() else {
            continue;
        };
        for pair in pairs.iter().flatten() {
            match pair {
                // Each set's records in the order of their second glyphs:
                // its count, then each record's second glyph and values.
                PairPos::Format1(pair) => {
                    let Ok(coverage) = pair.coverage() else { continue };
                    let format = pair.value_format1();
                    let record = 2 + format.record_byte_len() + pair.value_format2().record_byte_len();
                    for (first, set) in coverage.iter().zip(pair.pair_sets().iter()) {
                        let Ok(set) = set else { continue };
                        let data = set.offset_data();
                        let second = |at: usize| data.read_at::<u16>(2 + at * record).ok();
                        let (mut low, mut high) = (0, usize::from(set.pair_value_count()));
                        while low < high {
                            let middle = (low + high) / 2;
                            let Some(second) = second(middle) else { break };
                            match u32::from(second) {
                                second if second == space => {
                                    if moves_x(data.as_bytes(), 4 + middle * record, format) {
                                        glyphs.push(first.to_u16());
                                    }
                                    break;
                                }
                                second if second < space => low = middle + 1,
                                _ => high = middle,
                            }
                        }
                    }
                }
                // After its 16-byte header, each first class's values for
                // every second class, in order.
                PairPos::Format2(pair) => {
                    let (Ok(coverage), Ok(first), Ok(second)) =
                        (pair.coverage(), pair.class_def1(), pair.class_def2())
                    else {
                        continue;
                    };
                    let class = usize::from(second.get(GlyphId::new(space)));
                    if class == 0 {
                        continue;
                    }
                    let format = pair.value_format1();
                    let value = format.record_byte_len() + pair.value_format2().record_byte_len();
                    let row = usize::from(pair.class2_count()) * value;
                    let data = pair.offset_data().as_bytes();
                    let kerned: Vec<u16> = (0..pair.class1_count())
                        .filter(|&at| moves_x(data, 16 + usize::from(at) * row + class * value, format))
                        .collect();
                    if kerned.is_empty() {
                        continue;
                    }
                    glyphs.extend(
                        coverage
                            .iter()
                            .filter(|glyph| kerned.contains(&first.get(*glyph)))
                            .map(|glyph| glyph.to_u16()),
                    );
                }
            }
        }
    }
    glyphs.sort_unstable();
    glyphs.dedup();
    Arc::from(glyphs)
}

/// zgx: the glyphs of `BREAKS` that start a pair in `font`'s `GPOS`, in
/// order (`FontSystem::kerns_from_break`): a word ending in one where a
/// line may break with no space after it is shaped with the next word's
/// first character, as Blink shapes the words between spaces whole (DejaVu
/// Sans kerns its hyphen 74 units of 2048 into a "B"). A pair's value isn't
/// read: a word shaped with a character its last glyph doesn't kern into is
/// shaped as before.
pub(crate) fn kerns_from_breaks(font: &FontRef<'_>) -> Arc<[u16]> {
    use skrifa::raw::tables::gpos::{PairPos, PositionSubtables};
    let Ok(lookups) = font.gpos().and_then(|gpos| gpos.lookup_list()) else {
        return Arc::from([]);
    };
    let charmap = font.charmap();
    let breaks: Vec<GlyphId> = BREAKS.chars().filter_map(|c| charmap.map(c)).collect();
    let mut glyphs = Vec::new();
    for lookup in lookups.lookups().iter().flatten() {
        let Ok(PositionSubtables::Pair(pairs)) = lookup.subtables() else {
            continue;
        };
        for pair in pairs.iter().flatten() {
            let coverage = match pair {
                PairPos::Format1(pair) => pair.coverage(),
                PairPos::Format2(pair) => pair.coverage(),
            };
            let Ok(coverage) = coverage else { continue };
            let starting = breaks.iter().filter(|glyph| coverage.get(**glyph).is_some());
            glyphs.extend(starting.map(|glyph| glyph.to_u32() as u16));
        }
    }
    glyphs.sort_unstable();
    glyphs.dedup();
    Arc::from(glyphs)
}

/// zgx: the characters a line may break after with no space, whose glyphs
/// may kern into the word after them (`kerns_from_breaks`): hyphen-minus,
/// the hyphen, en and em dashes and the slash.
const BREAKS: &str = "-\u{2010}\u{2013}\u{2014}/";

/// zgx: the bytes a word ending in one of `BREAKS` may end in ('-', '/',
/// and the last of U+2010's, U+2013's and U+2014's), each 1; 0 for others
/// (`may_end_in_break`).
static BREAK_ENDS: [u8; 256] = {
    let mut ends = [0; 256];
    let mut at = 0;
    while at < 5 {
        ends[[b'-', b'/', 0x90, 0x93, 0x94][at] as usize] = 1;
        at += 1;
    }
    ends
};

/// zgx: whether a word whose last byte is `byte` may end in one of
/// `BREAKS` (a hyphen), which a face may kern into the word after it
/// (`FontSystem::kerns_from_break`): one load, for every word a cache
/// shapes or lays out.
#[doc(hidden)]
#[inline]
pub fn may_end_in_break(byte: u8) -> bool {
    BREAK_ENDS[usize::from(byte)] != 0
}

/// zgx: whether `text` holds a break of `BREAKS` with a character after
/// it, which a face may kern into (`FontSystem::kerns_from_break`): found by
/// the bytes it may start with (a hyphen, a slash, or 0xE2, which leads
/// U+2010, U+2013 and U+2014), not by looking at every word of a line.
#[inline]
pub(crate) fn may_hold_break(text: &str) -> bool {
    let bytes = text.as_bytes();
    let Some(last) = bytes.len().checked_sub(1) else {
        return false;
    };
    memchr::memchr3_iter(b'-', b'/', 0xE2, &bytes[..last]).any(|at| match bytes[at] {
        0xE2 => {
            bytes[at + 1] == 0x80
                && bytes.get(at + 2).is_some_and(|&byte| may_end_in_break(byte))
                && may_start_after_break(bytes.get(at + 3))
        }
        _ => may_start_after_break(bytes.get(at + 1)),
    })
}

/// zgx: whether a word with a face's pair into it may start at the byte
/// after a break, `next`: not where none follows, nor at a space (a word
/// before one is shaped with it only where a face kerns into it,
/// `FontSystem::kerns_into_space`), nor at a hyphen or a slash, which no
/// line breaks before ("---", "//"): one test, not a word's lookup, for
/// the breaks of a table's rules, a comment's slashes and a list's
/// bullets.
#[doc(hidden)]
#[inline]
pub fn may_start_after_break(next: Option<&u8>) -> bool {
    !matches!(next, None | Some(b' ' | b'\t' | b'\n' | b'\r' | b'-' | b'/'))
}

/// zgx: whether the value record at `at` in `data`, in `format`, moves its
/// glyph along x: a placement or an advance not 0, or a device or variation
/// table for either (SF's grows with `opsz` from 0). Its fields lie in their
/// bits' order, each two bytes.
fn moves_x(data: &[u8], at: usize, format: skrifa::raw::tables::gpos::ValueFormat) -> bool {
    // X placement, x advance and their device tables.
    const ALONG_X: u16 = 0x01 | 0x04 | 0x10 | 0x40;
    let bits = format.bits();
    let mut field = at;
    for bit in 0..8 {
        let flag = 1u16 << bit;
        if bits & flag == 0 {
            continue;
        }
        if flag & ALONG_X != 0 {
            match data.get(field..field + 2) {
                Some(&[high, low]) if high | low != 0 => return true,
                Some(_) => {}
                None => return false,
            }
        }
        field += 2;
    }
    false
}

/// zgx patch: whether `font` has any of `DRAWABLE`.
fn has_drawable_outlines(font: &FontRef<'_>) -> bool {
    DRAWABLE
        .iter()
        .any(|tag| font.table_data(Tag::new(tag)).is_some())
}

#[cfg(test)]
mod test {
    #[test]
    fn test_fonts_load_time() {
        use crate::FontSystem;
        use sys_locale::get_locale;

        #[cfg(not(target_arch = "wasm32"))]
        let now = std::time::Instant::now();

        let mut db = fontdb::Database::new();
        let locale = get_locale().expect("Local available");
        db.load_system_fonts();
        FontSystem::new_with_locale_and_db(locale, db);

        #[cfg(not(target_arch = "wasm32"))]
        println!("Fonts load time {}ms.", now.elapsed().as_millis());
    }
}
