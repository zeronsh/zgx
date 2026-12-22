use crate::{Attrs, Family, FamilyOwned, Font, FontMatchAttrs, HashMap, ShapeBuffer};
use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;
use core::ops::{Deref, DerefMut};
use fontdb::{FaceInfo, Query, Style};
use skrifa::raw::{ReadError, TableProvider as _};
use skrifa::MetadataProvider;

// re-export fontdb and harfrust
pub use fontdb;
pub use harfrust;

use super::fallback::{Fallback, Fallbacks, MonospaceFallbackInfo, PlatformFallback};

// The fields are used in the derived Ord implementation for sorting fallback candidates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FontMatchKey {
    pub(crate) not_emoji: bool,
    pub(crate) font_weight_diff: u16,
    pub(crate) font_stretch_diff: u16,
    pub(crate) font_style_diff: u8,
    pub(crate) font_weight: u16,
    pub(crate) font_stretch: u16,
    pub(crate) id: fontdb::ID,
    pub(crate) variable_weight_match: bool,
    /// zgx patch: the face fontdb's query picks for the family asked for
    /// (CSS font matching), put first (`get_font_matches`): a family without
    /// the weight asked for draws in it (`default_font_match_key`). In the
    /// key's padding: keys are as large as they were.
    pub(crate) query: bool,
}

// zgx patch: `query` sits in the key's padding (a fallback looks at keys by
// the thousand).
const _: () = assert!(core::mem::size_of::<FontMatchKey>() == 20);

/// zgx patch: `db.query`, an app's faces first: where a face loaded from
/// bytes (`fontdb::Source::Binary`, a font an app gave) is of a family asked
/// for, that family's faces are the app's alone, as CSS's `@font-face`
/// family hides a local font of the same name; the system's (from files)
/// otherwise. fontdb takes the face loaded first among equals, and system
/// faces load first, so an app's own DejaVu Sans lost to the system's. The
/// app's faces are matched as fontdb matches (CSS font matching), in a
/// database of them alone; a family no app face has asks nothing more. A
/// generic family (`sans-serif`) is the system's, as in CSS.
fn query_app_first(db: &fontdb::Database, query: &fontdb::Query<'_>) -> Option<fontdb::ID> {
    for family in query.families {
        let name = db.family_name(family);
        let apps: Vec<&FaceInfo> = match family {
            Family::Name(_) => db
                .faces()
                .filter(|face| {
                    matches!(face.source, fontdb::Source::Binary(_))
                        && face.families.iter().any(|(family, _)| family == name)
                })
                .collect(),
            _ => Vec::new(),
        };
        if apps.is_empty() {
            if let Some(id) = db.query(&fontdb::Query {
                families: core::slice::from_ref(family),
                ..*query
            }) {
                return Some(id);
            }
            continue;
        }
        let mut alone = fontdb::Database::new();
        for face in &apps {
            alone.push_face_info((*face).clone());
        }
        let found = alone.query(&fontdb::Query {
            families: &[Family::Name(name)],
            ..*query
        })?;
        let index = alone.faces().position(|face| face.id == found)?;
        return Some(apps[index].id);
    }
    None
}

impl FontMatchKey {
    fn new(
        attrs: &Attrs,
        face: &FaceInfo,
        db: &fontdb::Database,
        weight_axes: &mut HashMap<fontdb::ID, Option<(f32, f32)>>,
    ) -> FontMatchKey {
        // TODO: smarter way of detecting emoji
        let not_emoji = !face.post_script_name.contains("Emoji");
        let font_weight_diff = attrs.weight.0.abs_diff(face.weight.0);

        // zgx patch: the face's weight axis is read from its file once, not
        // for every new family, weight and style asked for.
        let variable_weight_match = font_weight_diff != 0
            && weight_axes
                .entry(face.id)
                .or_insert_with(|| read_weight_axis(db, face.id))
                .is_some_and(|(min, max)| {
                    let w = attrs.weight.0 as f32;
                    w >= min && w <= max
                });
        let font_weight = face.weight.0;
        let font_stretch_diff = attrs.stretch.to_number().abs_diff(face.stretch.to_number());
        let font_stretch = face.stretch.to_number();
        let font_style_diff = match (attrs.style, face.style) {
            (Style::Normal, Style::Normal)
            | (Style::Italic, Style::Italic)
            | (Style::Oblique, Style::Oblique) => 0,
            (Style::Italic, Style::Oblique) | (Style::Oblique, Style::Italic) => 1,
            (Style::Normal, Style::Italic)
            | (Style::Normal, Style::Oblique)
            | (Style::Italic, Style::Normal)
            | (Style::Oblique, Style::Normal) => 2,
        };
        let id = face.id;
        FontMatchKey {
            not_emoji,
            font_weight_diff,
            font_stretch_diff,
            font_style_diff,
            font_weight,
            font_stretch,
            id,
            variable_weight_match,
            query: false,
        }
    }
}

/// zgx patch: `id`, the face CSS matches to `weight`, or the face of its
/// family DirectWrite matches (`FontSystem::nearest_weight`), as Chrome
/// draws an installed family on Windows: the nearest weight, the heavier of
/// two as near. Segoe UI draws 500 in its Semibold (CSS: its Regular) and
/// 800 in its Black. A face the app gave from memory keeps CSS's match, as a
/// web font does in Chrome, and so does a face variable in weight that holds
/// it.
#[cold]
#[inline(never)]
fn nearest_weight(
    db: &fontdb::Database,
    weight_axes: &mut HashMap<fontdb::ID, Option<(f32, f32)>>,
    id: fontdb::ID,
    weight: fontdb::Weight,
) -> fontdb::ID {
    let installed = |face: &FaceInfo| !matches!(face.source, fontdb::Source::Binary(_));
    let Some(face) = db.face(id) else {
        return id;
    };
    if face.weight == weight || !installed(face) {
        return id;
    }
    let family = face.families.first().map(|(name, _)| name);
    let near = db
        .faces()
        .filter(|other| {
            other.style == face.style
                && other.stretch == face.stretch
                && installed(other)
                && other.families.first().map(|(name, _)| name) == family
        })
        .min_by_key(|other| (other.weight.0.abs_diff(weight.0), core::cmp::Reverse(other.weight.0)))
        .map_or(id, |other| other.id);
    // A face variable in weight draws the weight itself.
    let w = f32::from(weight.0);
    let axis = *weight_axes.entry(id).or_insert_with(|| read_weight_axis(db, id));
    if axis.is_some_and(|(min, max)| w >= min && w <= max) {
        id
    } else {
        near
    }
}

/// zgx patch: a face's `wght` axis range, from its file.
fn read_weight_axis(db: &fontdb::Database, id: fontdb::ID) -> Option<(f32, f32)> {
    db.with_face_data(id, |font_data, face_index| {
        let font_ref = skrifa::FontRef::from_index(font_data, face_index).ok()?;
        let axis = font_ref.axes().get_by_tag(skrifa::Tag::new(b"wght"))?;
        Some((axis.min_value(), axis.max_value()))
    })
    .flatten()
}

struct FontCachedCodepointSupportInfo {
    supported: Vec<u32>,
    not_supported: Vec<u32>,
}

impl FontCachedCodepointSupportInfo {
    const SUPPORTED_MAX_SZ: usize = 512;
    const NOT_SUPPORTED_MAX_SZ: usize = 1024;

    fn new() -> Self {
        Self {
            supported: Vec::with_capacity(Self::SUPPORTED_MAX_SZ),
            not_supported: Vec::with_capacity(Self::NOT_SUPPORTED_MAX_SZ),
        }
    }

    #[inline(always)]
    fn unknown_has_codepoint(
        &mut self,
        font_codepoints: &[u32],
        codepoint: u32,
        supported_insert_pos: usize,
        not_supported_insert_pos: usize,
    ) -> bool {
        let ret = font_codepoints.contains(&codepoint);
        if ret {
            // don't bother inserting if we are going to truncate the entry away
            if supported_insert_pos != Self::SUPPORTED_MAX_SZ {
                self.supported.insert(supported_insert_pos, codepoint);
                self.supported.truncate(Self::SUPPORTED_MAX_SZ);
            }
        } else {
            // don't bother inserting if we are going to truncate the entry away
            if not_supported_insert_pos != Self::NOT_SUPPORTED_MAX_SZ {
                self.not_supported
                    .insert(not_supported_insert_pos, codepoint);
                self.not_supported.truncate(Self::NOT_SUPPORTED_MAX_SZ);
            }
        }
        ret
    }

    #[inline(always)]
    fn has_codepoint(&mut self, font_codepoints: &[u32], codepoint: u32) -> bool {
        match self.supported.binary_search(&codepoint) {
            Ok(_) => true,
            Err(supported_insert_pos) => match self.not_supported.binary_search(&codepoint) {
                Ok(_) => false,
                Err(not_supported_insert_pos) => self.unknown_has_codepoint(
                    font_codepoints,
                    codepoint,
                    supported_insert_pos,
                    not_supported_insert_pos,
                ),
            },
        }
    }
}

/// zgx: whether any text has asked for hyphenation (`FontFeatures::HYPHENS`), set by
/// the caller the first time one does (`note_hyphens`): until then, shaping a
/// line looks for nothing.
static HYPHENS_IN_USE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// zgx: some text hyphenates: lines shaped from now on look for their points.
pub fn note_hyphens() {
    HYPHENS_IN_USE.store(true, core::sync::atomic::Ordering::Relaxed);
}

/// zgx: a word's hyphenation points, as byte offsets inside it, given the
/// word and a locale (`FontSystem::set_hyphenator`).
pub type Hyphenator = std::sync::Arc<dyn Fn(&str, &str) -> Vec<usize> + Send + Sync>;

/// zgx patch: what `FontSystem::primary_line_pitch` keeps a pitch by,
/// two words compared as they are: the caller's packing of a size, a
/// weight and a style, and a named family's name by its allocation's
/// address (or a small number for a generic family), which the kept pitch
/// holds (`PitchAsk::held`) so that no other name takes it.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PitchKey {
    pub words: u64,
    pub name: usize,
}

/// zgx patch: what `FontSystem::primary_line_pitch` asks of a key it
/// doesn't keep.
#[doc(hidden)]
#[derive(Debug)]
pub struct PitchAsk<'a, 'f> {
    pub family: (Family<'f>, fontdb::Weight, fontdb::Style),
    pub attrs: Attrs<'a>,
    /// The name the key's `name` is the address of, if any.
    pub held: Option<&'f Arc<str>>,
}

/// zgx patch: what a `FontSystem::primary_line_pitch` kept was asked by
/// (its key and pitch in `line_pitch_keys`, at the same index).
struct LinePitch {
    held: Option<Arc<str>>,
    family: FamilyOwned,
}

/// Access to the system fonts.
pub struct FontSystem {
    /// The locale of the system.
    locale: String,

    /// zgx: whether `locale` is the language an app's text is in
    /// (`set_language`), not the system's.
    language_set: bool,

    /// zgx: whether that language is Chinese, Japanese or Korean, which
    /// then says what language Han characters are in (`han_by_language`).
    han_by_language: bool,

    /// The underlying font database.
    db: fontdb::Database,

    /// Cache for loaded fonts from the database.
    /// zgx: by optical size too (0: the font's default).
    font_cache: HashMap<(fontdb::ID, fontdb::Weight, u16), Option<Arc<Font>>>,

    /// zgx: each face's glyphs it kerns into a space (`space_kerned`), read
    /// once a face asked for.
    space_kerned: HashMap<fontdb::ID, Arc<[u16]>>,

    /// zgx: whether a face loaded so far kerns a glyph into a space
    /// (`space_kerning`), worked out as each loads: until one does, no word
    /// is looked at for it.
    space_kerning: bool,

    /// zgx: the face last asked about in `kerns_into_space`, with its
    /// glyphs it kerns into a space.
    last_kerned: (fontdb::ID, Option<Arc<[u16]>>),

    /// zgx: each face's breaks (a hyphen) it kerns into a word after them
    /// (`kerns_from_break`), read once a face is asked about: only where a
    /// word ends in one.
    break_kerned: HashMap<fontdb::ID, Arc<[u16]>>,

    /// zgx: the face last asked about in `kerns_from_break`, with its
    /// breaks it kerns.
    last_break_kerned: (fontdb::ID, Arc<[u16]>),

    /// zgx: `SPACE` once `space_kerning`, and `BROKEN` once a word ending
    /// in a break its face kerns has been shaped alone (`ShapeWord::plain`,
    /// `shaped_break`): one field for `kerning_past_words`.
    past_kerning: u8,

    /// Sorted unique ID's of all Monospace fonts in DB
    monospace_font_ids: Vec<fontdb::ID>,

    /// Sorted unique ID's of all Monospace fonts in DB per script.
    /// A font may support multiple scripts of course, so the same ID
    /// may appear in multiple map value vecs.
    per_script_monospace_font_ids: HashMap<[u8; 4], Vec<fontdb::ID>>,

    /// Cache for font codepoint support info
    font_codepoint_support_info_cache: HashMap<fontdb::ID, FontCachedCodepointSupportInfo>,

    /// Cache for font matches.
    font_matches_cache: HashMap<FontMatchAttrs, Arc<Vec<FontMatchKey>>>,

    /// zgx patch: the matches and first font of the last attributes runs
    /// shaped with, newest last (`FontSystem::first_font`).
    first_font: Vec<FirstFont>,

    /// zgx patch: and of families with no face of their own, newest last
    /// (`FontSystem::first_fallback`).
    first_fallback: Vec<FirstFallback>,

    /// zgx patch: the faces `query_face` found, by family, weight and style.
    face_queries: Vec<(FamilyOwned, fontdb::Weight, fontdb::Style, Option<fontdb::ID>)>,

    /// zgx patch: each common fallback family's faces (`common_faces`), found
    /// once, not by comparing every face's names with it on each fallback
    /// word: its span of `common_ids` by its place in the list (`u32::MAX`
    /// not yet found), all in two allocations. Forgotten when the database
    /// or the lists can change (`db_mut`, `set_language`).
    common_spans: Vec<(u32, u32)>,
    common_ids: Vec<fontdb::ID>,

    /// zgx patch: the faces spans in fallback families take their ascent
    /// and descent from (`strut_index`), never forgotten: spans keep their
    /// indices.
    struts: Vec<fontdb::ID>,

    /// zgx patch: `primary_line_metrics`, by family, weight and style.
    line_faces: Vec<(FamilyOwned, fontdb::Weight, fontdb::Style, Option<([f32; 3], bool)>)>,
    /// zgx patch: `primary_line_pitch`'s, their keys apart (`line_pitch_keys`)
    /// to be looked through densely, and the index last found.
    line_pitches: Vec<LinePitch>,
    line_pitch_keys: Vec<(PitchKey, f32)>,
    line_pitch_last: usize,

    /// zgx: where a word may break with a hyphen (`FontFeatures::HYPHENS`).
    hyphenator: Option<Hyphenator>,

    /// zgx patch: each face's `wght` axis range (`None`: not variable in
    /// weight), read from its file the first time a match needs it.
    weight_axes: HashMap<fontdb::ID, Option<(f32, f32)>>,

    /// zgx patch: an installed family's face is matched to a weight as
    /// DirectWrite matches it (`nearest_weight`), not as CSS does. On
    /// Windows, where Chrome matches installed families with DirectWrite.
    nearest_weight: bool,

    /// zgx patch: what a fallback search's last stage, every face in turn,
    /// found for each character it was asked for: the first face holding
    /// it, or none. That stage loads each face it looks at (some 400 on
    /// iOS), so it runs once a character; forgotten when the database can
    /// change (`db_mut`).
    pub(crate) scanned: HashMap<char, Option<fontdb::ID>>,

    /// zgx patch: how many times that stage has run (`full_scans`).
    pub(crate) full_scans: u64,

    /// zgx patch: the platform's own choice of face for a character the
    /// run's face lacks (`set_platform_fallback`), asked before the fallback
    /// lists, and what it gave; boxed, as most platforms have none (one
    /// pointer then, not three maps, in a struct every shaping call moves).
    #[cfg(feature = "std")]
    pub(crate) platform: Option<Box<Platform>>,

    /// zgx patch: the size (pixels) Core Text sets Apple Color Emoji's
    /// glyphs at for a size on the device, where it differs
    /// (`set_emoji_size`).
    #[cfg(target_os = "macos")]
    pub(crate) emoji_size: Option<fn(u16) -> f32>,

    /// Scratch buffer for shaping and laying out.
    pub(crate) shape_buffer: ShapeBuffer,

    /// Buffer for use in `FontFallbackIter`.
    pub(crate) monospace_fallbacks_buffer: BTreeSet<MonospaceFallbackInfo>,

    /// Cache for shaped runs
    #[cfg(feature = "shape-run-cache")]
    pub shape_run_cache: crate::ShapeRunCache,

    /// List of fallbacks
    pub(crate) dyn_fallback: Box<dyn Fallback>,

    /// List of fallbacks
    pub(crate) fallbacks: Fallbacks,

    /// zgx: the family of the system's face (`is_system_family`), once found;
    /// forgotten when the database can change (`db_mut`).
    system_family: Option<Option<Box<str>>>,
}

/// zgx patch: a platform's fallback, what it gave each character at a
/// weight and size (the face and the weight to instance it at, or none;
/// asked once each, forgotten when the database can change: `db_mut`).
#[cfg(feature = "std")]
pub(crate) struct Platform {
    fallback: Box<PlatformFallbackFn>,
    /// The standard font families of a locale (the language text is in:
    /// `set_language`'s, else the system's), tried before `fallback`
    /// (Chrome's per-script standard font for the content's language).
    standard: fn(&str) -> &'static [&'static str],
    /// How many of its faces for a word's characters the search under way
    /// has given (`FontFallbackIter::next_platform`).
    pub(crate) next: usize,
    /// Device pixels a pixel of the text is drawn at (`set_device_scale`),
    /// at which `fallback` is asked.
    scale: f32,
    /// Keyed by the size `fallback` was asked at, in device pixels, and the
    /// language the text said (`platform_face`).
    faces: HashMap<(char, u16, u16, Option<fontdb::ID>, u32), Option<(fontdb::ID, u16)>>,
}

/// zgx patch: a face the platform's fallback picked (`set_platform_fallback`).
#[cfg(feature = "std")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformFace {
    /// Its PostScript name, which finds it in the database.
    pub post_script_name: String,
    /// Its file, loaded if the database lacks it.
    pub path: std::path::PathBuf,
    /// The weight (`wght`) to instance it at.
    pub weight: u16,
}

/// zgx patch: a platform's fallback: the face for a character at a weight
/// and size (pixels), if it has one, starting from the face the run lacks
/// it in (in its database), if the run has one: Blink asks Core Text from
/// the run's own font (`font_data_to_substitute`), whose cascade differs
/// from the system font's (a web font's `▾` is Lucida Grande's, not SF's).
#[cfg(feature = "std")]
pub type PlatformFallbackFn =
    dyn Fn(char, u16, u16, Option<(&fontdb::Database, fontdb::ID)>) -> Option<PlatformFace> + Send + Sync;

impl fmt::Debug for FontSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontSystem")
            .field("locale", &self.locale)
            .field("db", &self.db)
            .finish_non_exhaustive()
    }
}

/// zgx: sized instances kept a face and weight (`FontSystem::load_font_at`):
/// an interface's text sizes, with room for a zoom's.
const SIZES: usize = 8;

/// zgx patch: attributes kept by `FontSystem::first_font` (an interface's
/// few text styles: sizes, weights, families).
const FIRST_FONTS: usize = 8;

/// zgx patch: the font matches of a run's attributes, and the first font
/// of their fallback (see `FontSystem::first_font`).
#[derive(Debug)]
struct FirstFont {
    attrs: FontMatchAttrs,
    optical: u16,
    fonts: Arc<Vec<FontMatchKey>>,
    font: Arc<Font>,
}

/// zgx patch: where a family with no face of its own went in its search: the
/// fallback it found for runs of `scripts`, and where it stopped
/// (`FontSystem::first_fallback`).
#[derive(Debug)]
struct FirstFallback {
    attrs: FontMatchAttrs,
    optical: u16,
    /// The size the platform's fallback was asked at (`Attrs::platform_size`).
    #[cfg(target_os = "macos")]
    platform_size: u16,
    font: Arc<Font>,
    scripts: Vec<unicode_script::Script>,
    /// What Han characters' language was (`ShapeBuffer::han`), with Han among
    /// `scripts`.
    han: u32,
    place: crate::font::fallback::SearchPlace,
}

impl FirstFallback {
    /// Whether the platform's fallback was asked at the size `attrs` asks
    /// it at (always, but on macOS).
    #[inline]
    fn platform_matches(&self, attrs: &Attrs<'_>) -> bool {
        #[cfg(target_os = "macos")]
        return self.platform_size == attrs.fallback_size();
        #[cfg(not(target_os = "macos"))]
        {
            let _ = attrs;
            true
        }
    }
}

impl FontSystem {
    /// zgx patch: how many shape plans shaping has made, for a test that
    /// they're kept (`NUM_SHAPE_PLANS`).
    #[doc(hidden)]
    pub fn shape_plans_made(&self) -> usize {
        self.shape_buffer.plans_made
    }

    /// zgx patch: gives back the scratch of shaping, for an app at rest.
    pub fn rest(&mut self) {
        self.shape_buffer.rest();
    }

    const FONT_MATCHES_CACHE_SIZE_LIMIT: usize = 256;
    /// Create a new [`FontSystem`], that allows access to any installed system fonts
    ///
    /// # Timing
    ///
    /// This function takes some time to run. On the release build, it can take up to a second,
    /// while debug builds can take up to ten times longer. For this reason, it should only be
    /// called once, and the resulting [`FontSystem`] should be shared.
    pub fn new() -> Self {
        Self::new_with_fonts(core::iter::empty())
    }

    /// Create a new [`FontSystem`] with a pre-specified set of fonts.
    pub fn new_with_fonts(fonts: impl IntoIterator<Item = fontdb::Source>) -> Self {
        let locale = Self::get_locale();
        log::debug!("Locale: {locale}");

        let mut db = fontdb::Database::new();

        Self::load_fonts(&mut db, fonts.into_iter());

        //TODO: configurable default fonts
        db.set_monospace_family("Noto Sans Mono");
        db.set_sans_serif_family("Open Sans");
        db.set_serif_family("DejaVu Serif");

        Self::new_with_locale_and_db_and_fallback(locale, db, PlatformFallback)
    }

    /// zgx patch: a [`FontSystem`] over a database the caller loaded (from a
    /// cache of the system's fonts, say), with [`Self::new`]'s locale and
    /// default families.
    pub fn new_with_db(mut db: fontdb::Database) -> Self {
        db.set_monospace_family("Noto Sans Mono");
        db.set_sans_serif_family("Open Sans");
        db.set_serif_family("DejaVu Serif");
        Self::new_with_locale_and_db_and_fallback(Self::get_locale(), db, PlatformFallback)
    }

    /// zgx patch: the face's `wght` axis range (`None`: not variable in
    /// weight), as font matching reads it.
    pub fn weight_axis(&mut self, id: fontdb::ID) -> Option<(f32, f32)> {
        let db = &self.db;
        *self
            .weight_axes
            .entry(id)
            .or_insert_with(|| read_weight_axis(db, id))
    }

    /// zgx patch: gives font matching a face's `wght` axis range (from a
    /// cache), so it need not read the face's file.
    pub fn set_weight_axis(&mut self, id: fontdb::ID, axis: Option<(f32, f32)>) {
        self.weight_axes.insert(id, axis);
    }

    /// zgx patch: whether installed families' faces are matched to a
    /// weight as DirectWrite matches them (`nearest_weight`); on Windows
    /// from the start. Forgets the matches made.
    #[doc(hidden)]
    pub fn set_nearest_weight(&mut self, on: bool) {
        self.nearest_weight = on;
        let _ = self.db_mut();
        #[cfg(feature = "shape-run-cache")]
        self.shape_run_cache.clear();
    }

    /// Create a new [`FontSystem`] with a pre-specified locale, font database and font fallback list.
    pub fn new_with_locale_and_db_and_fallback(
        locale: String,
        db: fontdb::Database,
        impl_fallback: impl Fallback + 'static,
    ) -> Self {
        let mut monospace_font_ids = db
            .faces()
            .filter(|face_info| {
                face_info.monospaced && !face_info.post_script_name.contains("Emoji")
            })
            .map(|face_info| face_info.id)
            .collect::<Vec<_>>();
        monospace_font_ids.sort();

        let mut per_script_monospace_font_ids: HashMap<[u8; 4], BTreeSet<fontdb::ID>> =
            HashMap::default();

        if cfg!(feature = "monospace_fallback") {
            for &id in &monospace_font_ids {
                db.with_face_data(id, |font_data, face_index| {
                    let face = skrifa::FontRef::from_index(font_data, face_index)?;
                    for script in face
                        .gpos()?
                        .script_list()?
                        .script_records()
                        .iter()
                        .chain(face.gsub()?.script_list()?.script_records().iter())
                    {
                        per_script_monospace_font_ids
                            .entry(script.script_tag().into_bytes())
                            .or_default()
                            .insert(id);
                    }
                    Ok::<_, ReadError>(())
                });
            }
        }

        let per_script_monospace_font_ids = per_script_monospace_font_ids
            .into_iter()
            .map(|(k, v)| (k, Vec::from_iter(v)))
            .collect();

        let fallbacks = Fallbacks::new(&impl_fallback, &[], han_locale(&locale));

        Self {
            locale,
            language_set: false,
            han_by_language: false,
            db,
            monospace_font_ids,
            per_script_monospace_font_ids,
            font_cache: HashMap::default(),
            space_kerned: HashMap::default(),
            space_kerning: false,
            last_kerned: (fontdb::ID::dummy(), None),
            break_kerned: HashMap::default(),
            last_break_kerned: (fontdb::ID::dummy(), Arc::from([])),
            past_kerning: 0,
            font_matches_cache: HashMap::default(),
            first_font: Vec::new(),
            first_fallback: Vec::new(),
            face_queries: Vec::new(),
            common_spans: Vec::new(),
            common_ids: Vec::new(),
            struts: Vec::new(),
            line_faces: Vec::new(),
            line_pitches: Vec::new(),
            line_pitch_keys: Vec::new(),
            line_pitch_last: 0,
            scanned: HashMap::default(),
            full_scans: 0,
            #[cfg(feature = "std")]
            platform: None,
            #[cfg(target_os = "macos")]
            emoji_size: None,
            hyphenator: None,
            weight_axes: HashMap::default(),
            nearest_weight: cfg!(windows),
            font_codepoint_support_info_cache: HashMap::default(),
            monospace_fallbacks_buffer: BTreeSet::default(),
            #[cfg(feature = "shape-run-cache")]
            shape_run_cache: crate::ShapeRunCache::default(),
            shape_buffer: ShapeBuffer::default(),
            dyn_fallback: Box::new(impl_fallback),
            fallbacks,
            system_family: None,
        }
    }

    /// Create a new [`FontSystem`] with a pre-specified locale and font database.
    pub fn new_with_locale_and_db(locale: String, db: fontdb::Database) -> Self {
        Self::new_with_locale_and_db_and_fallback(locale, db, PlatformFallback)
    }

    /// Get the locale.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// zgx: the language text is in, as an app says it (its i18n locale, as
    /// CSS's `lang` on a document's root), or `None` for the system's again.
    /// Han characters take its fallback fonts (`ja` a Japanese one, `zh-TW`
    /// a traditional Chinese one), and where it is Chinese, Japanese or
    /// Korean a line's own kana or hangul no longer say otherwise
    /// (`ShapeLine::build`). The fallback lists and the runs shaped with the
    /// old ones start again; text shaped before is to be shaped again.
    pub fn set_language(&mut self, language: Option<&str>) {
        let locale = language.map_or_else(Self::get_locale, str::to_owned);
        if locale == self.locale && language.is_some() == self.language_set {
            return;
        }
        self.locale = locale;
        self.language_set = language.is_some();
        self.han_by_language = self.language_set
            && ["zh", "ja", "ko"].iter().any(|l| is_language(&self.locale, l));
        self.fallbacks = Fallbacks::new(&*self.dyn_fallback, &[], han_locale(&self.locale));
        // zgx patch: what a search found went by the lists it replaces.
        self.common_spans.clear();
        self.common_ids.clear();
        self.first_font.clear();
        self.first_fallback.clear();
        #[cfg(feature = "shape-run-cache")]
        self.shape_run_cache.clear();
        // zgx patch: and the platform's faces by its standard font.
        #[cfg(feature = "std")]
        if let Some(platform) = &mut self.platform {
            platform.faces.clear();
        }
    }

    /// zgx: whether an app set a Chinese, Japanese or Korean language
    /// (`set_language`), which Han characters then take over a line's hint.
    pub(crate) fn han_by_language(&self) -> bool {
        self.han_by_language
    }

    /// zgx: where words with `FontFeatures::HYPHENS` may break, a hyphen drawn at
    /// the end of the line: given a word and the system's locale, the byte
    /// offsets inside it. `None`, the default: none do, but at soft hyphens.
    pub fn set_hyphenator(&mut self, hyphenator: Option<Hyphenator>) {
        self.hyphenator = hyphenator;
    }

    /// zgx: whether words may be hyphenated (a hyphenator is set).
    pub(crate) fn hyphenates(&self) -> bool {
        HYPHENS_IN_USE.load(core::sync::atomic::Ordering::Relaxed) && self.hyphenator.is_some()
    }

    /// zgx: the hyphenation points of `word`, if words are hyphenated.
    pub(crate) fn hyphenate(&self, word: &str) -> Option<Vec<usize>> {
        let hyphenator = self.hyphenator.as_ref()?;
        Some(hyphenator(word, &self.locale))
    }

    /// zgx: about the bytes shaping holds on the heap between runs, for a
    /// memory report: its reused buffers (`ShapeBuffer::heap_bytes`) and the
    /// caches its font searches keep (matches, first fonts and fallbacks,
    /// characters scanned, codepoint support, weight axes, monospace ids).
    /// The parsed fonts and the database are counted apart. Walked when
    /// asked, nothing kept as it runs.
    pub fn cache_bytes(&self) -> usize {
        fn table<K, V>(map: &HashMap<K, V>) -> usize {
            map.capacity() * (size_of::<K>() + size_of::<V>() + 1)
        }
        let matches: usize = self
            .font_matches_cache
            .values()
            .map(|keys| keys.capacity() * size_of::<FontMatchKey>())
            .sum();
        let support: usize = self
            .font_codepoint_support_info_cache
            .values()
            .map(|info| (info.supported.capacity() + info.not_supported.capacity()) * 4)
            .sum();
        let per_script: usize = self
            .per_script_monospace_font_ids
            .values()
            .map(|ids| ids.capacity() * size_of::<fontdb::ID>())
            .sum();
        self.shape_buffer.heap_bytes()
            + table(&self.font_matches_cache)
            + matches
            + self.first_font.capacity() * size_of::<FirstFont>()
            + self.first_fallback.capacity() * size_of::<FirstFallback>()
            + self
                .first_fallback
                .iter()
                .map(|first| first.scripts.capacity() * size_of::<unicode_script::Script>())
                .sum::<usize>()
            + self.face_queries.capacity()
                * size_of::<(FamilyOwned, fontdb::Weight, fontdb::Style, Option<fontdb::ID>)>()
            + self.struts.capacity() * size_of::<fontdb::ID>()
            + self.line_faces.capacity()
                * size_of::<(FamilyOwned, fontdb::Weight, fontdb::Style, Option<([f32; 3], bool)>)>()
            + self.line_pitches.capacity() * size_of::<LinePitch>()
            + self.line_pitch_keys.capacity() * size_of::<(PitchKey, f32)>()
            + table(&self.scanned)
            + table(&self.font_codepoint_support_info_cache)
            + support
            + table(&self.weight_axes)
            + table(&self.per_script_monospace_font_ids)
            + per_script
            + self.monospace_font_ids.capacity() * size_of::<fontdb::ID>()
            + table(&self.font_cache)
    }

    /// zgx: how many fonts are loaded (parsed and kept), for a memory report:
    /// a face's one instance at several weights once.
    pub fn loaded_fonts(&self) -> usize {
        let mut fonts: Vec<*const Font> =
            self.font_cache.values().flatten().map(Arc::as_ptr).collect();
        fonts.sort_unstable();
        fonts.dedup();
        fonts.len()
    }

    /// Get the database.
    /// zgx: whether face `id` is of the system's sans-serif family, which a family
    /// falls back to first, as Chrome's family list ends in `system-ui,
    /// sans-serif` (`shape::is_system_face`). With sans-serif's family not
    /// installed (cosmic-text's Open Sans, on most Linux systems), the
    /// family text in it falls back to: the first common fallback installed
    /// (DejaVu Sans, which fontconfig's sans-serif, and so Chrome's, is there
    /// too). Found once, with every face looked at.
    pub(crate) fn is_system_family(&mut self, id: fontdb::ID) -> bool {
        if self.system_family.is_none() {
            let db = &self.db;
            let installed = |name: &str| {
                db.faces()
                    .any(|face| face.families.iter().any(|(family, _)| family == name))
            };
            let sans = db.family_name(&fontdb::Family::SansSerif);
            let family = if installed(sans) {
                Some(sans)
            } else {
                self.fallbacks.common_fallback().iter().copied().find(|name| installed(name))
            };
            self.system_family = Some(family.map(Into::into));
        }
        let (Some(Some(name)), Some(face)) = (&self.system_family, self.db.face(id)) else {
            return false;
        };
        face.families.iter().any(|(family, _)| family == &**name)
    }

    pub const fn db(&self) -> &fontdb::Database {
        &self.db
    }

    /// Get a mutable reference to the database.
    pub fn db_mut(&mut self) -> &mut fontdb::Database {
        self.font_matches_cache.clear();
        self.system_family = None;
        self.first_font.clear();
        self.first_fallback.clear();
        self.face_queries.clear();
        self.common_spans.clear();
        self.common_ids.clear();
        self.line_faces.clear();
        self.line_pitches.clear();
        self.line_pitch_keys.clear();
        self.scanned.clear();
        self.space_kerned.clear();
        self.last_kerned = (fontdb::ID::dummy(), None);
        self.break_kerned.clear();
        self.last_break_kerned = (fontdb::ID::dummy(), Arc::from([]));
        #[cfg(feature = "std")]
        if let Some(platform) = &mut self.platform {
            platform.faces.clear();
        }
        &mut self.db
    }

    /// zgx patch: the platform's own fallback, asked for a character a run's
    /// face lacks before the fallback lists are: macOS's Core Text, as
    /// Chrome asks it (zgx-gpu installs it), which picks faces the lists
    /// can't name (`.PingFang UI SC`, `.CJK Symbols Fallback SC`) and the
    /// weight to draw them at. `None` from it goes on to the lists.
    #[cfg(feature = "std")]
    pub fn set_platform_fallback(
        &mut self,
        fallback: Option<Box<PlatformFallbackFn>>,
        standard: fn(&str) -> &'static [&'static str],
    ) {
        // (The scale text is drawn at: `set_device_scale`.)
        let scale = self.shape_buffer.device_scale.max(1.);
        self.platform = fallback.map(|fallback| {
            Box::new(Platform {
                fallback,
                standard,
                next: 0,
                scale,
                faces: HashMap::default(),
            })
        });
    }

    /// zgx patch: Apple Color Emoji's glyphs set at `size(device px)`
    /// pixels where that size on the device is less than 25, as Core Text
    /// sets them (and Chrome, laying out in device pixels): a 16 px emoji
    /// is 20 px at 1x, its advance and its picture. None: at their size.
    #[cfg(target_os = "macos")]
    pub fn set_emoji_size(&mut self, size: Option<fn(u16) -> f32>) {
        self.emoji_size = size;
        #[cfg(feature = "shape-run-cache")]
        self.shape_run_cache.clear();
    }

    /// zgx patch: the size Apple Color Emoji is set at for `device` pixels
    /// on the device (`set_emoji_size`): `device` itself from 25 up, or
    /// where none is set.
    #[cfg(target_os = "macos")]
    #[inline]
    pub fn emoji_size(&self, device: u16) -> f32 {
        match self.emoji_size {
            Some(size) if device < 25 => size(device),
            _ => f32::from(device),
        }
    }

    /// zgx patch: the device pixels a pixel of the text it shapes is drawn
    /// at (a window's scale), at which the platform's fallback is asked for
    /// a face: Chrome lays text out at the zoom a device scale is, and Core
    /// Text's substitute for Han at 16 px is `.PingFang UI SC`'s Text face
    /// at 1x but its Display face (narrower) from 20 device pixels, 1.25x
    /// and 2x. Shaping, optical size and tracking stay at the text's own
    /// size, as Chrome's do. A line's runs are a whole number of 64ths of
    /// a device pixel wide, as Blink lays them out at the zoom. Whether the
    /// scale moved: text laid out before is to be laid out again, and if it
    /// can change the faces text shapes in (a platform fallback is
    /// installed: macOS), runs shaped before are forgotten.
    #[cfg(feature = "std")]
    pub fn set_device_scale(&mut self, scale: f32) -> bool {
        if !(scale.is_finite() && scale > 0.) || self.shape_buffer.device_scale.max(1.) == scale {
            return false;
        }
        self.shape_buffer.device_scale = scale;
        let Some(platform) = &mut self.platform else {
            return true;
        };
        if platform.scale == scale {
            return true;
        }
        platform.scale = scale;
        // What a search found may have been the platform's face at the old
        // scale.
        self.first_font.clear();
        self.first_fallback.clear();
        #[cfg(feature = "shape-run-cache")]
        self.shape_run_cache.clear();
        true
    }

    /// zgx patch: the face the platform's fallback gives `c` at `weight` and
    /// `size` (pixels), from the run's face `base`, in a text saying it is in
    /// language `said` (`FontFeatures::said_language`, 0 for none), loaded
    /// into the database if it isn't, and the weight to instance it at;
    /// asked once each.
    #[cfg(feature = "std")]
    pub(crate) fn platform_face(
        &mut self,
        c: char,
        weight: u16,
        size: u16,
        base: Option<fontdb::ID>,
        said: u32,
    ) -> Option<(fontdb::ID, u16)> {
        let platform = self.platform.as_ref()?;
        // Asked at the size it is drawn at (`set_device_scale`); 0 is no
        // size, the fallback's default.
        let size = match platform.scale == 1. {
            true => size,
            false => (f32::from(size) * platform.scale).round().min(f32::from(u16::MAX)) as u16,
        };
        let key = (c, weight, size, base, said);
        if let Some(known) = platform.faces.get(&key) {
            return *known;
        }
        // (Out while the database may load a file, then back.)
        let mut platform = self.platform.take()?;
        // The language's standard font first, as Chrome tries its
        // per-script standard font (`webkit.webprefs.fonts.standard.<script>`,
        // by the content's language) before the platform's; matched by family
        // at the weight as CSS matches it. The language is the text's own
        // where it says one (`lang`), else the font system's, made with it,
        // so what is kept stands for it.
        let locale = said_locale(said).unwrap_or(&self.locale);
        let standard = ((platform.standard)(locale).iter()).find_map(|family| {
            let id = self.query_face(Family::Name(family), fontdb::Weight(weight), Style::Normal)?;
            let mut one = [0; 4];
            let holds = self.family_face_covers_in_word(id, fontdb::Weight(weight), c.encode_utf8(&mut one));
            (holds == Some(1)).then_some((id, weight))
        });
        if standard.is_some() {
            platform.faces.insert(key, standard);
            self.platform = Some(platform);
            return standard;
        }
        let found = (platform.fallback)(c, weight, size, base.map(|id| (&self.db, id))).and_then(|face| {
            // By its name; a variable face's named instance (Core Text's
            // `.CJKSymbolsFallbackSC-Medium`) by the face it instances, in
            // the same file, named alike up to the style
            // (`.CJKSymbolsFallbackSC-Regular`), at the weight it gives.
            let stem = |name: &str| name.rsplit_once('-').map_or(name, |(stem, _)| stem).to_owned();
            let wanted = stem(&face.post_script_name);
            let find = |db: &fontdb::Database| {
                let in_file = |info: &&FaceInfo| match &info.source {
                    fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => *path == face.path,
                    fontdb::Source::Binary(_) => false,
                };
                db.faces()
                    .find(|info| info.post_script_name == face.post_script_name)
                    .or_else(|| {
                        db.faces()
                            .filter(in_file)
                            .find(|info| stem(&info.post_script_name) == wanted)
                    })
                    .map(|info| info.id)
            };
            let id = find(&self.db).or_else(|| {
                // Outside the directories the system's fonts load from
                // (a private framework's): loaded as it's first needed.
                self.db.load_font_file(&face.path).ok()?;
                find(&self.db)
            })?;
            Some((id, face.weight))
        });
        platform.faces.insert(key, found);
        self.platform = Some(platform);
        found
    }

    /// zgx patch: how many times a fallback search has looked at every face
    /// for characters no listed fallback holds; once a character at most
    /// while the database stays as it is. For tests and counters.
    pub fn full_scans(&self) -> u64 {
        self.full_scans
    }

    /// zgx patch: the face `db().query` gives for one family at a weight
    /// and style, found once: a query reads every installed face's names
    /// (hundreds on macOS, more on Windows), and a text with fallback
    /// families asks for each family's face whenever it is laid out anew.
    /// Forgotten when the database can change (`db_mut`).
    pub fn query_face(
        &mut self,
        family: Family<'_>,
        weight: fontdb::Weight,
        style: fontdb::Style,
    ) -> Option<fontdb::ID> {
        if let Some((.., id)) = self
            .face_queries
            .iter()
            .find(|(f, w, s, _)| *w == weight && *s == style && f.as_family() == family)
        {
            return *id;
        }
        let id = query_app_first(
            &self.db,
            &fontdb::Query {
                families: &[family],
                weight,
                style,
                ..Default::default()
            },
        );
        let id = match id {
            Some(id) if self.nearest_weight => Some(nearest_weight(&self.db, &mut self.weight_axes, id, weight)),
            id => id,
        };
        // An app's few text styles; more are asked for again.
        if self.face_queries.len() == 64 {
            self.face_queries.clear();
        }
        self.face_queries
            .push((FamilyOwned::new(family), weight, style, id));
        id
    }

    /// zgx patch: the index `Attrs::strut` takes for `face`, the primary
    /// font of a text with fallback families (1 on; 0, none, past the
    /// 65,535th face).
    pub fn strut_index(&mut self, face: fontdb::ID) -> u16 {
        let at = match self.struts.iter().position(|&kept| kept == face) {
            Some(at) => at,
            None => {
                self.struts.push(face);
                self.struts.len() - 1
            }
        };
        u16::try_from(at + 1).unwrap_or(0)
    }

    /// zgx patch: the face `strut_index` gave `index`.
    pub(crate) fn strut_face(&self, index: u16) -> Option<fontdb::ID> {
        self.struts.get(usize::from(index).checked_sub(1)?).copied()
    }

    /// zgx patch: the faces of `family`, the `at`th common fallback family:
    /// found by name once (`common_spans`), then by its place.
    pub(crate) fn common_faces(&mut self, at: usize, family: &str) -> &[fontdb::ID] {
        if self.common_spans.len() <= at {
            let count = self.fallbacks.common_fallback().len().max(at + 1);
            self.common_spans.resize(count, (u32::MAX, 0));
        }
        let (mut start, mut end) = self.common_spans[at];
        if start == u32::MAX {
            if self.common_ids.capacity() == 0 {
                self.common_ids.reserve(16);
            }
            start = self.common_ids.len() as u32;
            let faces = self.db.faces();
            self.common_ids.extend(
                faces
                    .filter(|face| face.families.iter().any(|(name, _)| name == family))
                    .map(|face| face.id),
            );
            end = self.common_ids.len() as u32;
            self.common_spans[at] = (start, end);
        }
        &self.common_ids[start as usize..end as usize]
    }

    /// zgx patch: `new_with_db`, falling back through `fallback`'s lists: a
    /// system made once with them, not made again to change them.
    #[doc(hidden)]
    pub fn new_with_db_and_fallback(
        mut db: fontdb::Database,
        fallback: impl Fallback + 'static,
    ) -> Self {
        db.set_monospace_family("Noto Sans Mono");
        db.set_sans_serif_family("Open Sans");
        db.set_serif_family("DejaVu Serif");
        Self::new_with_locale_and_db_and_fallback(Self::get_locale(), db, fallback)
    }

    /// Consume this [`FontSystem`] and return the locale and database.
    pub fn into_locale_and_db(self) -> (String, fontdb::Database) {
        (self.locale, self.db)
    }

    /// zgx: whether any face loaded so far kerns a glyph into a space after
    /// it (`space_kerned`): where none does, words are shaped alone without
    /// looking at their last glyphs.
    #[inline]
    pub fn space_kerning(&self) -> bool {
        self.space_kerning
    }

    /// zgx: whether a word shaped alone may need shaping again with what
    /// follows it: a face kerns into a space (`space_kerning`), or a word
    /// that may end in a break has been shaped alone (`broken`). One field,
    /// for a caller's check of every text it lays out.
    #[inline]
    pub fn kerning_past_words(&self) -> bool {
        self.past_kerning != 0
    }

    /// zgx: `past_kerning`'s bit for a face kerning into a space.
    const SPACE: u8 = 1;
    /// zgx: `past_kerning`'s bit for a word ending in a break its face
    /// kerns (`shaped_break`).
    pub(crate) const BROKEN: u8 = 2;

    /// zgx: whether a word shaped alone (`ShapeWord::plain`) has ended in a
    /// break (a hyphen) its face kerns into a word after it: until one has,
    /// a caller keeping words shaped alone (zgx's word cache) has none to
    /// shape again.
    #[inline]
    pub fn broken(&self) -> bool {
        self.past_kerning & Self::BROKEN != 0
    }

    /// zgx: a word whose last byte may end a break (`may_end_in_break`)
    /// shaped alone into `glyphs`: `BROKEN` where its last glyph is a break
    /// its face kerns (`kerns_from_break`). Out of line: most words end in
    /// no break, and where no face kerns one (Geist, Inter), a text's words
    /// are never looked at again for one.
    #[cold]
    #[inline(never)]
    pub(crate) fn shaped_break(&mut self, glyphs: &[crate::ShapeGlyph]) {
        if let Some(glyph) = glyphs.last() {
            if self.kerns_from_break(glyph.font_id, glyph.glyph_id) {
                self.past_kerning |= Self::BROKEN;
            }
        }
    }

    /// zgx: whether glyph `glyph` is a break (a hyphen, a dash, a slash)
    /// face `id` kerns into a word after it (`kerns_from_breaks`, read the
    /// first time a face is asked), the last face asked about kept.
    pub fn kerns_from_break(&mut self, id: fontdb::ID, glyph: u16) -> bool {
        if self.last_break_kerned.0 != id {
            let db = &self.db;
            let glyphs = self.break_kerned.entry(id).or_insert_with(|| break_kerned(db, id));
            self.last_break_kerned = (id, glyphs.clone());
        }
        self.last_break_kerned.1.binary_search(&glyph).is_ok()
    }

    /// zgx: whether face `id` kerns glyph `glyph` into a space after it
    /// (`space_kerned`), the last face asked about kept.
    pub fn kerns_into_space(&mut self, id: fontdb::ID, glyph: u16) -> bool {
        if self.last_kerned.0 != id {
            self.last_kerned = (id, self.space_kerned(id));
        }
        (self.last_kerned.1.as_ref()).is_some_and(|glyphs| glyphs.binary_search(&glyph).is_ok())
    }

    /// zgx: the glyphs face `id` kerns into a space after them, in order, if
    /// any (SF's comma, full stop and ellipsis, closer by up to a pixel at
    /// 24 px): a word ending in one before a space is shaped with the space
    /// (`shape::respace`), as Blink shapes such a face's runs whole
    /// rather than word by word (`HasSpaceInLigaturesOrKerning`).
    pub fn space_kerned(&mut self, id: fontdb::ID) -> Option<Arc<[u16]>> {
        let db = &self.db;
        let glyphs = self
            .space_kerned
            .entry(id)
            .or_insert_with(|| space_kerned(db, id));
        (!glyphs.is_empty()).then(|| glyphs.clone())
    }

    /// Get a font by its ID and weight.
    pub fn get_font(&mut self, id: fontdb::ID, weight: fontdb::Weight) -> Option<Arc<Font>> {
        self.get_font_at(id, weight, 0)
    }

    /// zgx: the font instanced at an optical size (pixels; 0 for its
    /// default), for fonts with an `opsz` axis.
    pub fn get_font_at(
        &mut self,
        id: fontdb::ID,
        weight: fontdb::Weight,
        optical: u16,
    ) -> Option<Arc<Font>> {
        // A font without the axis or a tracking table is one instance at
        // every size.
        if optical > 0 && !self.get_font_at(id, weight, 0)?.sized() {
            return self.get_font_at(id, weight, 0);
        }
        if let Some(font) = self.font_cache.get(&(id, weight, optical)) {
            return font.clone();
        }
        self.load_font_at(id, weight, optical)
    }

    /// zgx: `get_font_at`'s instance made, the first time it is asked for;
    /// a sized one (an optical size axis or tracking: one a size) kept with
    /// at most `SIZES` of its face and weight, the farthest size going.
    /// Out of line: a font is made once, asked for at every word.
    #[cold]
    #[inline(never)]
    fn load_font_at(
        &mut self,
        id: fontdb::ID,
        weight: fontdb::Weight,
        optical: u16,
    ) -> Option<Arc<Font>> {
        // A face not variable in weight is the same font at every weight:
        // asked for at another (an app's regular face, bold text drawn in
        // it, thickened), its one instance, not a second parse and shaper.
        let made = self
            .font_cache
            .iter()
            .find(|((face, _, size), font)| *face == id && *size == optical && font.is_some())
            .and_then(|(_, font)| font.clone());
        if let Some(font) = made {
            if self.weight_axis(id).is_none() {
                self.font_cache.insert((id, weight, optical), Some(font.clone()));
                return Some(font);
            }
        }
        #[cfg(feature = "std")]
        unsafe {
            self.db.make_shared_face_data(id);
        }
        let font = match Font::new_at(&self.db, id, weight, optical) {
            Some(font) => {
                // Its `GPOS` read for pairs into a space as it loads
                // (`space_kerned`, once a face): a word's glyphs are in
                // faces loaded before it is looked at.
                if !self.space_kerning {
                    self.space_kerning = self.space_kerned(id).is_some();
                    self.past_kerning |= u8::from(self.space_kerning) * Self::SPACE;
                }
                Some(Arc::new(font))
            }
            None => {
                log::warn!(
                    "failed to load font '{}'",
                    self.db.face(id)?.post_script_name
                );
                None
            }
        };
        // At most `SIZES` sizes of a face and weight: past them, the one
        // farthest from this size goes (a zoom's steps away from where it
        // is). Counted in the cache itself, which keeps no order of its own:
        // the font system every shaping call reaches stays the size it was.
        if optical > 0 {
            let sizes = (self.font_cache.keys())
                .filter(|key| key.0 == id && key.1 == weight && key.2 > 0)
                .map(|key| key.2);
            if sizes.clone().count() >= SIZES {
                let far = sizes.max_by_key(|size| size.abs_diff(optical)).expect("counted");
                self.font_cache.remove(&(id, weight, far));
            }
        }
        self.font_cache.insert((id, weight, optical), font.clone());
        font
    }

    pub fn is_monospace(&self, id: fontdb::ID) -> bool {
        self.monospace_font_ids.binary_search(&id).is_ok()
    }

    pub fn get_monospace_ids_for_scripts(
        &self,
        scripts: impl Iterator<Item = [u8; 4]>,
    ) -> Vec<fontdb::ID> {
        let mut ret = scripts
            .filter_map(|script| self.per_script_monospace_font_ids.get(&script))
            .flat_map(|ids| ids.iter().copied())
            .collect::<Vec<_>>();
        ret.sort();
        ret.dedup();
        ret
    }

    /// zgx patch: how many of `word`'s characters a monospace family's own
    /// face covers. Without `monospace_fallback` no face lists its
    /// codepoints, so the family's face seemed to cover none of a word: the
    /// first word of monospaced text parsed every fixed-width face on the
    /// system (13 on a Mac) to settle on that face anyway. Its character map
    /// answers instead. (Only here: what other searches make of a face's
    /// coverage stays as it was.)
    pub(crate) fn family_face_covers_in_word(
        &mut self,
        id: fontdb::ID,
        weight: fontdb::Weight,
        word: &str,
    ) -> Option<usize> {
        #[cfg(feature = "swash")]
        {
            let font = self.get_font(id, weight)?;
            if font.unicode_codepoints().is_empty() {
                let charmap = font.as_swash().charmap();
                return Some(word.chars().filter(|&ch| charmap.map(ch) != 0).count());
            }
        }
        self.get_font_supported_codepoints_in_word(id, weight, word)
    }

    #[inline(always)]
    pub fn get_font_supported_codepoints_in_word(
        &mut self,
        id: fontdb::ID,
        weight: fontdb::Weight,
        word: &str,
    ) -> Option<usize> {
        self.get_font(id, weight).map(|font| {
            let code_points = font.unicode_codepoints();
            let cache = self
                .font_codepoint_support_info_cache
                .entry(id)
                .or_insert_with(FontCachedCodepointSupportInfo::new);
            word.chars()
                .filter(|ch| cache.has_codepoint(code_points, u32::from(*ch)))
                .count()
        })
    }

    /// zgx patch: the font matches of `attrs`, and the first font a
    /// fallback iterator over them gives (its default family's face), if a
    /// run last shaped with the same attributes found them. Each word of a
    /// run looked its matches up by an owned key and walked them to its
    /// family's face again; the same attributes give the same of both.
    pub(crate) fn first_font(&self, attrs: &Attrs<'_>) -> Option<(Arc<Vec<FontMatchKey>>, Arc<Font>)> {
        self.first_font
            .iter()
            .rev()
            // A font without an optical size axis or tracking is the same
            // instance at every size (`get_font_at`).
            .find(|first| {
                first.attrs.matches(attrs)
                    && (first.optical == attrs.optical || !first.font.sized())
            })
            .map(|first| (first.fonts.clone(), first.font.clone()))
    }

    /// zgx patch: the face a run with `attrs` takes first: its family's, or
    /// for a family with no face installed the fallback shaping takes for
    /// it, as a run's shaping finds it (`first_font` when one has).
    pub fn primary_font(&mut self, attrs: &Attrs<'_>) -> Option<Arc<Font>> {
        // The matches shaping keeps too (`font_matches_cache`): a run of
        // the same attributes shapes from them, found once for both.
        let fonts = self.get_font_matches(attrs);
        let families = [&attrs.family];
        crate::fallback::FontFallbackIter::new(self, &fonts, &families, &[], "", attrs.weight, attrs.optical)
            .next()
    }

    /// zgx patch: the pitch kept by `key` (`primary_line_pitch`), if
    /// any: a text at `line-height: normal` reads a stored number whenever
    /// it is laid out anew.
    #[inline]
    pub fn kept_line_pitch(&mut self, key: PitchKey) -> Option<f32> {
        let keys = &self.line_pitch_keys;
        if let Some(&(kept, found)) = keys.get(self.line_pitch_last) {
            if kept == key {
                return Some(found);
            }
        }
        let index = keys.iter().rposition(|(kept, _)| *kept == key)?;
        self.line_pitch_last = index;
        Some(self.line_pitch_keys[index].1)
    }

    /// zgx patch: `pitch` of `primary_line_metrics` (`None` where no face
    /// is found) for a `key` not kept (`kept_line_pitch`), kept by it from
    /// now on: the metrics found and rounded once. `ask` gives the family,
    /// attrs and name `key` stands for: a pitch kept for another copy of
    /// the same name is found by its letters. Forgotten when the database
    /// can change (`db_mut`).
    #[inline(never)]
    pub fn primary_line_pitch<'a, 'f>(
        &mut self,
        key: PitchKey,
        ask: impl FnOnce() -> PitchAsk<'a, 'f>,
        adjust: fn(&str) -> bool,
        pitch: impl FnOnce(Option<([f32; 3], bool)>) -> f32,
    ) -> f32 {
        let ask = ask();
        if let Some(index) = self
            .line_pitches
            .iter()
            .zip(&self.line_pitch_keys)
            .position(|(kept, (kept_key, _))| {
                kept_key.words == key.words && kept.family.as_family() == ask.family.0
            })
        {
            self.line_pitch_keys[index].0 = key;
            self.line_pitches[index].held = ask.held.cloned();
            self.line_pitch_last = index;
            return self.line_pitch_keys[index].1;
        }
        let attrs = ask.attrs;
        let found = pitch(self.primary_line_metrics(ask.family, || attrs, adjust));
        // An app's few text styles and sizes; more are asked for again.
        if self.line_pitches.len() == 64 {
            self.line_pitches.clear();
            self.line_pitch_keys.clear();
        }
        self.line_pitch_last = self.line_pitches.len();
        self.line_pitch_keys.push((key, found));
        self.line_pitches.push(LinePitch {
            held: ask.held.cloned(),
            family: FamilyOwned::new(ask.family.0),
        });
        found
    }

    /// zgx patch: `primary_font`'s `line_metrics` for a run's family,
    /// weight and style (its `attrs`, made only when they are first asked
    /// for), and what `adjust` says of the face's first family
    /// name, found once: a text at `line-height: normal` asks for them
    /// whenever it is laid out anew. Forgotten when the database can change
    /// (`db_mut`).
    pub fn primary_line_metrics<'a>(
        &mut self,
        (family, weight, style): (Family<'_>, fontdb::Weight, fontdb::Style),
        attrs: impl FnOnce() -> Attrs<'a>,
        adjust: fn(&str) -> bool,
    ) -> Option<([f32; 3], bool)> {
        if let Some((.., found)) = self
            .line_faces
            .iter()
            .find(|(f, w, s, _)| *w == weight && *s == style && f.as_family() == family)
        {
            return *found;
        }
        let attrs = attrs();
        let attrs = &attrs;
        let found = self.primary_font(attrs).map(|font| {
            let adjusted = self
                .db
                .face(font.id())
                .and_then(|face| face.families.first())
                .is_some_and(|(name, _)| adjust(name));
            (font.line_metrics(), adjusted)
        });
        // An app's few text styles; more are asked for again.
        if self.line_faces.len() == 64 {
            self.line_faces.clear();
        }
        self.line_faces
            .push((FamilyOwned::new(attrs.family), attrs.weight, attrs.style, found));
        found
    }

    /// zgx patch: keep what `first_font` gives for `attrs`.
    pub(crate) fn keep_first_font(
        &mut self,
        attrs: &Attrs<'_>,
        fonts: &Arc<Vec<FontMatchKey>>,
        font: &Arc<Font>,
    ) {
        if self.first_font.len() == FIRST_FONTS {
            self.first_font.remove(0);
        }
        self.first_font.push(FirstFont {
            attrs: attrs.into(),
            optical: attrs.optical,
            fonts: fonts.clone(),
            font: font.clone(),
        });
    }

    /// zgx patch: for a family with no face of its own, the fallback its
    /// search found for a run of `scripts`, and where it stopped. That search
    /// looks at no word's characters, so what it finds goes by these alone.
    /// Apart from `first_font`, whose hits don't pay for it.
    pub(crate) fn first_fallback(
        &self,
        attrs: &Attrs<'_>,
        scripts: &[unicode_script::Script],
    ) -> Option<(Arc<Font>, crate::font::fallback::SearchPlace)> {
        let han = self.shape_buffer.han;
        self.first_fallback
            .iter()
            .rev()
            .find(|first| {
                first.attrs.matches(attrs)
                    && (first.optical == attrs.optical || !first.font.sized())
                    && first.platform_matches(attrs)
                    && first.scripts == scripts
                    && (first.han == han || !scripts.contains(&unicode_script::Script::Han))
            })
            .map(|first| (first.font.clone(), first.place))
    }

    /// zgx patch: keep what `first_fallback` gives.
    pub(crate) fn keep_first_fallback(
        &mut self,
        attrs: &Attrs<'_>,
        scripts: &[unicode_script::Script],
        font: &Arc<Font>,
        place: crate::font::fallback::SearchPlace,
    ) {
        if self.first_fallback.len() == FIRST_FONTS {
            self.first_fallback.remove(0);
        }
        self.first_fallback.push(FirstFallback {
            attrs: attrs.into(),
            optical: attrs.optical,
            #[cfg(target_os = "macos")]
            platform_size: attrs.fallback_size(),
            font: font.clone(),
            scripts: scripts.to_vec(),
            han: self.shape_buffer.han,
            place,
        });
    }

    /// How many runs' first fonts are kept, for tests.
    #[doc(hidden)]
    pub fn first_fonts_kept(&self) -> usize {
        self.first_font.len() + self.first_fallback.len()
    }

    pub fn get_font_matches(&mut self, attrs: &Attrs<'_>) -> Arc<Vec<FontMatchKey>> {
        // Clear the cache first if it reached the size limit
        if self.font_matches_cache.len() >= Self::FONT_MATCHES_CACHE_SIZE_LIMIT {
            log::trace!("clear font mache cache");
            self.font_matches_cache.clear();
            self.first_font.clear();
            self.first_fallback.clear();
        }

        self.font_matches_cache
            //TODO: do not create AttrsOwned unless entry does not already exist
            .entry(attrs.into())
            .or_insert_with(|| {
                #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
                let now = std::time::Instant::now();

                let mut font_match_keys = self
                    .db
                    .faces()
                    .map(|face| FontMatchKey::new(attrs, face, &self.db, &mut self.weight_axes))
                    .collect::<Vec<_>>();

                // Sort so we get the keys with weight_offset=0 first
                font_match_keys.sort();

                // db.query is better than above, but returns just one font
                let query = Query {
                    families: &[attrs.family],
                    weight: attrs.weight,
                    stretch: attrs.stretch,
                    style: attrs.style,
                };

                let id = query_app_first(&self.db, &query);
                let id = match id {
                    Some(id) if self.nearest_weight => {
                        Some(nearest_weight(&self.db, &mut self.weight_axes, id, attrs.weight))
                    }
                    id => id,
                };
                if let Some(id) = id {
                    if let Some(i) = font_match_keys
                        .iter()
                        .enumerate()
                        .find(|(_i, key)| key.id == id)
                        .map(|(i, _)| i)
                    {
                        // if exists move to front
                        let mut match_key = font_match_keys.remove(i);
                        match_key.query = true;
                        font_match_keys.insert(0, match_key);
                    } else if let Some(face) = self.db.face(id) {
                        // else insert in front
                        let mut match_key =
                            FontMatchKey::new(attrs, face, &self.db, &mut self.weight_axes);
                        match_key.query = true;
                        font_match_keys.insert(0, match_key);
                    } else {
                        log::error!("Could not get face from db, that should've been there.");
                    }
                }

                #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
                {
                    let elapsed = now.elapsed();
                    log::debug!("font matches for {attrs:?} in {elapsed:?}");
                }

                Arc::new(font_match_keys)
            })
            .clone()
    }

    #[cfg(feature = "std")]
    fn get_locale() -> String {
        sys_locale::get_locale().unwrap_or_else(|| {
            log::warn!("failed to get system locale, falling back to en-US");
            String::from("en-US")
        })
    }

    #[cfg(not(feature = "std"))]
    fn get_locale() -> String {
        String::from("en-US")
    }

    #[cfg(feature = "std")]
    fn load_fonts(db: &mut fontdb::Database, fonts: impl Iterator<Item = fontdb::Source>) {
        #[cfg(not(target_arch = "wasm32"))]
        let now = std::time::Instant::now();

        db.load_system_fonts();
        #[cfg(target_os = "macos")]
        load_pingfang(db);

        for source in fonts {
            db.load_font_source(source);
        }

        #[cfg(not(target_arch = "wasm32"))]
        log::debug!(
            "Parsed {} font faces in {}ms.",
            db.len(),
            now.elapsed().as_millis()
        );
    }

    #[cfg(not(feature = "std"))]
    fn load_fonts(db: &mut fontdb::Database, fonts: impl Iterator<Item = fontdb::Source>) {
        for source in fonts {
            db.load_font_source(source);
        }
    }
}

/// A value borrowed together with an [`FontSystem`]
#[derive(Debug)]
pub struct BorrowedWithFontSystem<'a, T> {
    pub(crate) inner: &'a mut T,
    pub(crate) font_system: &'a mut FontSystem,
}

impl<T> Deref for BorrowedWithFontSystem<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.inner
    }
}

impl<T> DerefMut for BorrowedWithFontSystem<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.inner
    }
}

/// zgx: PingFang, macOS's Chinese face (simplified, traditional and Hong
/// Kong's), where `load_system_fonts` didn't find it: macOS 26 keeps it in
/// a private framework, where Core Text finds it, outside the font
/// directories fontdb reads. Without it the fallback lists' PingFang named
/// nothing, and Chinese text took Arial Unicode MS.
#[cfg(all(feature = "std", target_os = "macos"))]
fn load_pingfang(db: &mut fontdb::Database) {
    const PINGFANG: &str =
        "/System/Library/PrivateFrameworks/FontServices.framework/Resources/Reserved/PingFangUI.ttc";
    let found = db
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name == "PingFang SC"));
    if !found {
        // Not there (another macOS): the lists' next face stands in.
        let _ = db.load_font_file(PINGFANG);
    }
}

/// zgx: whether `locale`'s language subtag is `language` (`ja` of
/// `ja-JP`), in any case. Without allocating: a font system's locale is
/// read as it is made.
fn is_language(locale: &str, language: &str) -> bool {
    locale
        .split(['-', '_'])
        .next()
        .is_some_and(|subtag| subtag.eq_ignore_ascii_case(language))
}

/// zgx: `locale` as the platform fallback lists name Han's languages
/// (`han_unification`): `ja`, `ko`, `zh-HK`, `zh-TW`, or `zh-CN` for any
/// other (simplified Chinese, the lists' default for every locale they
/// don't name). A system's locale is `ja-JP`, say, which they never
/// matched: upstream gave a Japanese system Chinese Han.
fn han_locale(locale: &str) -> &'static str {
    let mut subtags = locale.split(['-', '_']);
    let language = subtags.next().unwrap_or_default();
    if language.eq_ignore_ascii_case("ja") {
        "ja"
    } else if language.eq_ignore_ascii_case("ko") {
        "ko"
    } else if !language.eq_ignore_ascii_case("zh") {
        "zh-CN"
    } else if subtags.clone().any(|s| s.eq_ignore_ascii_case("hk") || s.eq_ignore_ascii_case("mo")) {
        "zh-HK"
    } else if subtags.any(|s| s.eq_ignore_ascii_case("tw") || s.eq_ignore_ascii_case("hant")) {
        "zh-TW"
    } else {
        "zh-CN"
    }
}

#[cfg(test)]
mod han_locale_tests {
    use super::han_locale;

    #[test]
    fn a_locale_names_han_as_the_fallback_lists_do() {
        for (locale, han) in [
            ("ja-JP", "ja"),
            ("ja", "ja"),
            ("ko_KR", "ko"),
            ("zh-TW", "zh-TW"),
            ("zh-Hant", "zh-TW"),
            ("zh-Hant-HK", "zh-HK"),
            ("zh-HK", "zh-HK"),
            ("zh-CN", "zh-CN"),
            ("zh-Hans-SG", "zh-CN"),
            ("en-US", "zh-CN"),
            ("", "zh-CN"),
        ] {
            assert_eq!(han_locale(locale), han, "{locale}");
        }
    }
}

/// zgx: the breaks face `id` kerns into a word (`FontSystem::kerns_from_break`).
#[cold]
fn break_kerned(db: &fontdb::Database, id: fontdb::ID) -> Arc<[u16]> {
    db.with_face_data(id, |data, index| {
        skrifa::FontRef::from_index(data, index)
            .map_or_else(|_| Arc::from([]), |face| super::kerns_from_breaks(&face))
    })
    .unwrap_or_else(|| Arc::from([]))
}

/// zgx: the glyphs face `id` kerns into a space (`FontSystem::space_kerned`).
/// A file's are kept for the process, so new font systems don't read a
/// system face's `GPOS` again: files don't change under a running app.
#[cold]
fn space_kerned(db: &fontdb::Database, id: fontdb::ID) -> Arc<[u16]> {
    let scan = || {
        db.with_face_data(id, |data, index| {
            skrifa::FontRef::from_index(data, index)
                .map_or_else(|_| Arc::from([]), |face| super::kerns_into_space(&face))
        })
        .unwrap_or_else(|| Arc::from([]))
    };
    #[cfg(feature = "std")]
    if let Some(face) = db.face(id) {
        if let fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) = &face.source {
            // FxHash, not std's: each `RandomState` made takes the thread's
            // next keys, and every map made after it would hash otherwise.
            type Files = HashMap<(std::path::PathBuf, u32), Arc<[u16]>>;
            static FILES: std::sync::Mutex<Option<Files>> = std::sync::Mutex::new(None);
            let key = (path.clone(), face.index);
            if let Some(glyphs) = FILES.lock().ok().and_then(|files| files.as_ref()?.get(&key).cloned()) {
                return glyphs;
            }
            let glyphs = scan();
            if let Ok(mut files) = FILES.lock() {
                files.get_or_insert_with(Default::default).insert(key, glyphs.clone());
            }
            return glyphs;
        }
    }
    scan()
}

/// zgx: the locale a text saying it is in language `said` stands for
/// (`FontFeatures::HAN`: 1 Japanese, 2 Korean, 4 simplified, 5 traditional
/// and 6 Hong Kong Chinese), for its script's standard font; none for
/// another language or none said.
fn said_locale(said: u32) -> Option<&'static str> {
    match said {
        1 => Some("ja"),
        2 => Some("ko"),
        4 => Some("zh-Hans"),
        5 => Some("zh-Hant"),
        6 => Some("zh-HK"),
        _ => None,
    }
}
