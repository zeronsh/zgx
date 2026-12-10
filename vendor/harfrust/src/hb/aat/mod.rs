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

#[derive(Default)]
pub struct AatCache {
    pub morx: Vec<MorxSubtableCache>,
    /// zgx: the `kern` table's subtables' caches, made when a plan first
    /// kerns by it (`kern_subtables`), not as the face loads: a face with
    /// GPOS kerning as well (DejaVu Sans, most of Linux's text) never does,
    /// and the caches' glyph sets cost a face some 350,000 instructions.
    #[cfg(feature = "std")]
    kern: std::sync::OnceLock<Vec<KernSubtableCache>>,
    #[cfg(not(feature = "std"))]
    kern: Vec<KernSubtableCache>,
    pub kerx: Vec<KerxSubtableCache>,
    num_glyphs: u32,
}

/// Each of `kern`'s subtables' cache.
fn kern_caches(kern: &Kern, num_glyphs: u32) -> Vec<KernSubtableCache> {
    let mut caches = Vec::new();
    for subtable in kern.subtables() {
        let Ok(subtable) = subtable else {
            continue;
        };
        caches.push(KernSubtableCache::new(&subtable, num_glyphs));
    }
    caches
}

impl AatCache {
    #[allow(unused)]
    pub fn new(font: &FontRef) -> Self {
        let mut cache = Self::default();
        let num_glyphs = font
            .maxp()
            .map(|maxp| maxp.num_glyphs() as u32)
            .unwrap_or_default();
        if let Ok(morx) = font.morx() {
            let chains = morx.chains();
            for chain in morx.chains().iter() {
                let Ok(chain) = chain else {
                    continue;
                };
                for subtable in chain.subtables().iter() {
                    let Ok(subtable) = subtable else {
                        continue;
                    };
                    cache
                        .morx
                        .push(MorxSubtableCache::new(&subtable, num_glyphs));
                }
            }
        }
        #[cfg(not(feature = "std"))]
        if let Ok(kern) = font.kern() {
            cache.kern = kern_caches(&kern, num_glyphs);
        }
        cache.num_glyphs = num_glyphs;
        if let Ok(kerx) = font.kerx() {
            for subtable in kerx.subtables().iter() {
                let Ok(subtable) = subtable else {
                    continue;
                };
                cache
                    .kerx
                    .push(KerxSubtableCache::new(&subtable, num_glyphs));
            }
        }
        cache
    }

    /// zgx: `kern`'s subtables' caches (the face's `kern` table), made the
    /// first time they're asked for.
    pub(crate) fn kern_subtables(&self, kern: &Kern) -> &[KernSubtableCache] {
        #[cfg(feature = "std")]
        return self.kern.get_or_init(|| kern_caches(kern, self.num_glyphs));
        #[cfg(not(feature = "std"))]
        {
            let _ = kern;
            &self.kern
        }
    }
}

#[derive(Clone, Default)]
pub struct AatTables<'a> {
    pub morx: Option<(Morx<'a>, &'a [MorxSubtableCache])>,
    pub ankr: Option<Ankr<'a>>,
    pub kern: Option<(Kern<'a>, &'a AatCache)>,
    pub kerx: Option<(Kerx<'a>, &'a [KerxSubtableCache])>,
    pub trak: Option<Trak<'a>>,
    pub feat: Option<Feat<'a>>,
}

impl<'a> AatTables<'a> {
    pub fn new(font: &FontRef<'a>, cache: &'a AatCache, table_ranges: &TableRanges) -> Self {
        let morx = table_ranges
            .morx
            .resolve_table(font)
            .map(|table| (table, cache.morx.as_slice()));
        let ankr = table_ranges.ankr.resolve_table(font);
        let kern = table_ranges
            .kern
            .resolve_table(font)
            .map(|table| (table, cache));
        let kerx = table_ranges
            .kerx
            .resolve_table(font)
            .map(|table| (table, cache.kerx.as_slice()));
        let trak = table_ranges.trak.resolve_table(font);
        let feat = table_ranges.feat.resolve_table(font);
        Self {
            morx,
            ankr,
            kern,
            kerx,
            trak,
            feat,
        }
    }
}
