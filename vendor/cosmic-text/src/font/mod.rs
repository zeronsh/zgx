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
    /// zgx: the weight it is instanced at: a static face's own weight, a
    /// variable face's `wght` as far as its axis reaches. Text asking more
    /// than it is emboldened by Blink's rules (`fake_bold`, shape.rs:
    /// `CacheKeyFlags::FAKE_BOLD`).
    pub(crate) weight: u16,
    /// zgx: the least weight asked of it that may be emboldened, by either
    /// of the platform's rules (`fake_bold`, shape.rs): text asking less (most
    /// text, regular of a regular) is shaped with one comparison.
    pub(crate) bold_from: u16,
    /// zgx: the generic families the database names it for (`GENERICS`'
    /// bits), for `is_of`: on Linux, where synthetic bold differs for a
    /// family's own face and a fallback's (`fake_bold`, shape.rs). Taken as it
    /// loads, so a generic family renamed after
    /// (`Database::set_sans_serif_family`) isn't seen by fonts already made.
    generics: u8,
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

    /// zgx: whether it is a face of `family` (one of its names, or the
    /// generic family's as the database named it when it loaded), not a
    /// fallback's. Its names are read from its `name` table when asked, as
    /// fontdb names a face (`family_names`): only text asking for more weight
    /// than it may have asks (`Font::bold_from`).
    pub(crate) fn is_of(&self, family: fontdb::Family<'_>) -> bool {
        match family {
            fontdb::Family::Name(name) => FontRef::from_index(self.data(), self.data.index)
                .is_ok_and(|font| family_names(&font, |own| same_name(own, name))),
            generic => GENERICS
                .iter()
                .position(|known| *known == generic)
                .is_some_and(|bit| self.generics & (1 << bit) != 0),
        }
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
        let instanced = font_ref
            .axes()
            .iter()
            .find(|axis| axis.tag() == Tag::new(b"wght"))
            .map_or(info.weight.0, |axis| {
                crate::clamp_to_axis(f32::from(weight.0), axis.min_value(), axis.max_value()) as u16
            });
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
        let generics = generics_of(db, info);

        Some(Self {
            id: info.id,
            optical: has_optical,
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
            weight: instanced,
            bold_from: crate::shape::bold_from(instanced),
            generics,
        })
    }
}

/// zgx: the generic families a face may be the database's for, as
/// `Font::generics`' bits.
const GENERICS: [fontdb::Family<'static>; 5] = [
    fontdb::Family::Serif,
    fontdb::Family::SansSerif,
    fontdb::Family::Cursive,
    fontdb::Family::Fantasy,
    fontdb::Family::Monospace,
];

/// zgx: the generic families `db` names `info` for (`Font::generics`),
/// where synthetic bold asks (Linux); elsewhere none.
fn generics_of(db: &fontdb::Database, info: &fontdb::FaceInfo) -> u8 {
    if cfg!(any(target_vendor = "apple", windows)) {
        return 0;
    }
    let named = |name: &str| info.families.iter().any(|(own, _)| own.eq_ignore_ascii_case(name));
    (GENERICS.iter().enumerate())
        .filter(|(_, generic)| named(db.family_name(generic)))
        .fold(0, |bits, (bit, _)| bits | 1 << bit)
}

/// zgx: whether `is` holds for one of `font`'s family names as fontdb takes
/// them (`FaceInfo::families`): its typographic family's (name ID 16), or
/// its family's (1) if it has none.
fn family_names(font: &FontRef<'_>, mut is: impl FnMut(skrifa::string::Chars<'_>) -> bool) -> bool {
    let mut any = false;
    use skrifa::string::StringId;
    for id in [StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME] {
        for name in font.localized_strings(id) {
            any = true;
            if is(name.chars()) {
                return true;
            }
        }
        if any {
            return false;
        }
    }
    false
}

/// zgx: whether `own` and `name` are the same name, ASCII case aside, as
/// fontdb matches family names.
fn same_name(own: impl Iterator<Item = char>, name: &str) -> bool {
    let mut name = name.chars();
    own.map(|own| name.next().is_some_and(|other| own.eq_ignore_ascii_case(&other)))
        .all(|same| same)
        && name.next().is_none()
}

/// zgx: `Font::color` once looked up.
const COLOR: u8 = 1;
const NOT_COLOR: u8 = 2;

/// zgx patch: the tables a glyph's image can come from, for swash: outlines
/// (TrueType, CFF, CFF2), bitmaps (sbix, CBDT, EBDT) or color layers (COLR).
const DRAWABLE: [&[u8; 4]; 7] = [b"glyf", b"CFF ", b"CFF2", b"sbix", b"CBDT", b"EBDT", b"COLR"];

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
