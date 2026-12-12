pub mod layout;
pub mod layout_common;
pub mod layout_kerx_table;
pub mod layout_morx_table;
pub mod layout_trak_table;
pub mod map;

use crate::hb::aat::layout_kerx_table::KerxSubtableCache;
use crate::hb::aat::layout_morx_table::MorxSubtableCache;
use crate::hb::kerning::KernSubtableCache;
use crate::hb::tables::TableRanges;
use alloc::vec::Vec;
use read_fonts::{
    tables::{ankr::Ankr, feat::Feat, kern::Kern, kerx::Kerx, morx::Morx, trak::Trak},
    FontRef, TableProvider,
};

/// zgx: a face's AAT subtable caches. Each table's are made the first time a
/// shape applies it, not with the face: a face whose plans never apply a
/// table (most have GPOS, so their `kern` goes unread) never makes its
/// caches, and making them walks every glyph the table names (a CJK
/// face's `kern`, hundreds of thousands of set insertions).
#[derive(Default)]
pub struct AatCache {
    pub morx: SubtableCaches<MorxSubtableCache>,
    pub kern: SubtableCaches<KernSubtableCache>,
    pub kerx: SubtableCaches<KerxSubtableCache>,
}

impl AatCache {
    #[allow(unused)]
    pub fn new(font: &FontRef) -> Self {
        let num_glyphs = || {
            font.maxp()
                .map(|maxp| maxp.num_glyphs() as u32)
                .unwrap_or_default()
        };
        Self {
            morx: SubtableCaches::new(|| {
                font.morx()
                    .map(|morx| morx_caches(&morx, num_glyphs()))
                    .unwrap_or_default()
            }),
            kern: SubtableCaches::new(|| {
                font.kern()
                    .map(|kern| kern_caches(&kern, num_glyphs()))
                    .unwrap_or_default()
            }),
            kerx: SubtableCaches::new(|| {
                font.kerx()
                    .map(|kerx| kerx_caches(&kerx, num_glyphs()))
                    .unwrap_or_default()
            }),
        }
    }
}

/// One table's subtable caches, made at most once: with `std`, the first
/// time they are read; without, with the face.
pub struct SubtableCaches<T> {
    #[cfg(feature = "std")]
    made: std::sync::OnceLock<Vec<T>>,
    #[cfg(not(feature = "std"))]
    made: Vec<T>,
}

impl<T> Default for SubtableCaches<T> {
    fn default() -> Self {
        Self {
            made: Default::default(),
        }
    }
}

impl<T> SubtableCaches<T> {
    fn new(make: impl FnOnce() -> Vec<T>) -> Self {
        #[cfg(feature = "std")]
        {
            let _ = make;
            Self::default()
        }
        #[cfg(not(feature = "std"))]
        {
            Self { made: make() }
        }
    }

    /// Whether they are made.
    pub fn made(&self) -> bool {
        #[cfg(feature = "std")]
        {
            self.made.get().is_some()
        }
        #[cfg(not(feature = "std"))]
        {
            true
        }
    }

    /// The caches, made by `make` if they are not yet.
    pub fn get(&self, make: impl FnOnce() -> Vec<T>) -> &[T] {
        #[cfg(feature = "std")]
        {
            self.made.get_or_init(make)
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = make;
            &self.made
        }
    }
}

/// Each of `morx`'s subtables' cache, in order.
pub fn morx_caches(morx: &Morx, num_glyphs: u32) -> Vec<MorxSubtableCache> {
    let mut caches = Vec::new();
    for chain in morx.chains().iter() {
        let Ok(chain) = chain else {
            continue;
        };
        for subtable in chain.subtables().iter() {
            let Ok(subtable) = subtable else {
                continue;
            };
            caches.push(MorxSubtableCache::new(&subtable, num_glyphs));
        }
    }
    caches
}

/// Each of `kern`'s subtables' cache, in order.
pub fn kern_caches(kern: &Kern, num_glyphs: u32) -> Vec<KernSubtableCache> {
    let mut caches = Vec::new();
    for subtable in kern.subtables() {
        let Ok(subtable) = subtable else {
            continue;
        };
        caches.push(KernSubtableCache::new(&subtable, num_glyphs));
    }
    caches
}

/// Each of `kerx`'s subtables' cache, in order.
pub fn kerx_caches(kerx: &Kerx, num_glyphs: u32) -> Vec<KerxSubtableCache> {
    let mut caches = Vec::new();
    for subtable in kerx.subtables().iter() {
        let Ok(subtable) = subtable else {
            continue;
        };
        caches.push(KerxSubtableCache::new(&subtable, num_glyphs));
    }
    caches
}

#[derive(Clone, Default)]
pub struct AatTables<'a> {
    pub morx: Option<(Morx<'a>, &'a SubtableCaches<MorxSubtableCache>)>,
    pub ankr: Option<Ankr<'a>>,
    pub kern: Option<(Kern<'a>, &'a SubtableCaches<KernSubtableCache>)>,
    pub kerx: Option<(Kerx<'a>, &'a SubtableCaches<KerxSubtableCache>)>,
    pub trak: Option<Trak<'a>>,
    pub feat: Option<Feat<'a>>,
    /// The face's glyphs, which its subtable caches are made for.
    pub num_glyphs: u32,
}

impl<'a> AatTables<'a> {
    pub fn new(font: &FontRef<'a>, cache: &'a AatCache, table_ranges: &TableRanges) -> Self {
        let morx = table_ranges
            .morx
            .resolve_table(font)
            .map(|table| (table, &cache.morx));
        let ankr = table_ranges.ankr.resolve_table(font);
        let kern = table_ranges
            .kern
            .resolve_table(font)
            .map(|table| (table, &cache.kern));
        let kerx = table_ranges
            .kerx
            .resolve_table(font)
            .map(|table| (table, &cache.kerx));
        let trak = table_ranges.trak.resolve_table(font);
        let feat = table_ranges.feat.resolve_table(font);
        Self {
            morx,
            ankr,
            kern,
            kerx,
            trak,
            feat,
            num_glyphs: table_ranges.num_glyphs,
        }
    }
}
