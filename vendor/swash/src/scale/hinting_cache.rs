use alloc::vec::Vec;
use skrifa::{
    instance::{NormalizedCoord, Size},
    outline::{HintingInstance, HintingOptions, OutlineGlyphCollection, OutlineGlyphFormat},
};

/// We keep this small to enable a simple LRU cache with a linear
/// search. Regenerating hinting data is low to medium cost so it's fine
/// to redo it occasionally.
const MAX_CACHED_HINT_INSTANCES: usize = 8;

pub(crate) struct HintingKey<'a> {
    pub id: [u64; 2],
    /// zgx: the face, for its tables (`autohints`).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub font: crate::FontRef<'a>,
    pub outlines: &'a OutlineGlyphCollection<'a>,
    pub size: Size,
    pub coords: &'a [NormalizedCoord],
}

impl<'a> HintingKey<'a> {
    fn new_instance(&self, faces: &mut Faces) -> Option<HintingInstance> {
        HintingInstance::new(self.outlines, self.size, self.coords, faces.hinting(self)).ok()
    }
}

/// skrifa's hinting for a horizontal LCD, its own choice of engine: swash's.
fn swash_hinting() -> HintingOptions {
    skrifa::outline::HintingMode::Smooth {
        lcd_subpixel: Some(skrifa::outline::LcdLayout::Horizontal),
        preserve_linear_metrics: true,
    }
    .into()
}

/// zgx: how each face is hinted. On Linux a TrueType face is hinted lightly
/// by the autohinter, as Chrome hints there under fontconfig's default
/// `hintslight` (FreeType's light target, which autohints TrueType faces
/// whatever instructions they carry): heights on whole rows, widths as
/// drawn. swash's choice (skrifa's) ran a face's instructions, or its
/// `prep` alone for one whose glyphs carry none (Geist), which moved
/// nothing. A CFF face, a tricky face, and every face elsewhere are hinted
/// as swash hints them.
///
/// The autohinter sorts a face's glyphs into styles (scripts) by walking its
/// whole character map, the same at every size and in every process: an
/// autohinted face's are this process's (`face_styles`), and kept here for
/// the last few such faces, not looked up again for each size's instance.
/// Kept apart, allocated by the first such face, so that a context hinting
/// none holds a pointer more and nothing else.
#[derive(Default)]
struct Faces(Option<alloc::boxed::Box<KeptStyles>>);

/// The styles of the last `MAX_CACHED_FACES` faces autohinted, and the entry
/// the next takes (the one kept longest).
#[derive(Default)]
struct KeptStyles {
    kept: [Option<([u64; 2], skrifa::outline::GlyphStyles)>; MAX_CACHED_FACES],
    next: usize,
}

/// How many autohinted faces' styles `Faces` keeps.
const MAX_CACHED_FACES: usize = 8;

impl Faces {
    fn hinting(&mut self, key: &HintingKey) -> HintingOptions {
        let kept = (self.0.iter().flat_map(|kept| kept.kept.iter().flatten()))
            .find(|(id, _)| *id == key.id);
        let styles = match kept {
            Some((_, styles)) => Some(styles.clone()),
            None if autohints(key) => {
                let styles = face_styles(key);
                let kept = self.0.get_or_insert_with(Default::default);
                kept.kept[kept.next] = Some((key.id, styles.clone()));
                kept.next = (kept.next + 1) % MAX_CACHED_FACES;
                Some(styles)
            }
            None => None,
        };
        match styles {
            Some(styles) => HintingOptions {
                engine: skrifa::outline::Engine::Auto(Some(styles)),
                target: skrifa::outline::Target::Smooth {
                    mode: skrifa::outline::SmoothMode::Light,
                    symmetric_rendering: true,
                    preserve_linear_metrics: true,
                },
            },
            None => swash_hinting(),
        }
    }
}

/// Whether `key`'s face is autohinted (`Faces`): on Linux, a TrueType face
/// FreeType doesn't count as tricky.
#[cfg(target_os = "linux")]
fn autohints(key: &HintingKey) -> bool {
    key.outlines.format() == Some(OutlineGlyphFormat::Glyf) && !key.outlines.require_interpreter()
}

#[cfg(not(target_os = "linux"))]
fn autohints(_: &HintingKey) -> bool {
    false
}

/// zgx: where autohinted faces' glyph styles are kept between processes, by
/// a key of the face's content (`face_key`): `load` hands what `save` was
/// given for that key, if it still has it, to its callback. A face's styles
/// cost about half a million instructions to work out (most of a
/// short-lived process's hinting), and are the same in every process.
#[doc(hidden)]
pub struct StyleStore {
    pub load: fn(&[u8; 16], &mut dyn FnMut(&[u8])),
    pub save: fn(&[u8; 16], &[u8]),
}

static STORE: core::sync::atomic::AtomicPtr<StyleStore> =
    core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

/// zgx: keeps autohinted faces' styles in `store` from now on.
#[doc(hidden)]
pub fn set_style_store(store: &'static StyleStore) {
    STORE.store(
        store as *const StyleStore as *mut StyleStore,
        core::sync::atomic::Ordering::Release,
    );
}

fn style_store() -> Option<&'static StyleStore> {
    let store = STORE.load(core::sync::atomic::Ordering::Acquire);
    // Only ever a `&'static StyleStore` (`set_style_store`).
    unsafe { store.as_ref() }
}

/// `key`'s face's styles: the ones this process already has (every scale
/// context's, the last few faces'), else the store's, else worked out and
/// given to the store.
fn face_styles(key: &HintingKey) -> skrifa::outline::GlyphStyles {
    let Some(face) = face_key(&key.font) else {
        return skrifa::outline::GlyphStyles::new(key.outlines);
    };
    #[cfg(feature = "std")]
    if let Some(styles) = PROCESS.lock().ok().and_then(|kept| {
        let kept = kept.kept.iter().flatten().find(|(id, _)| *id == face);
        kept.map(|(_, styles)| styles.clone())
    }) {
        return styles;
    }
    let styles = stored_styles(&face, key).unwrap_or_else(|| {
        let styles = skrifa::outline::GlyphStyles::new(key.outlines);
        let Some(store) = style_store() else {
            return styles;
        };
        // Kept with each style's metrics, which every process would
        // otherwise work out again for each instance.
        let styles = styles.with_metrics(key.outlines);
        (store.save)(&face, &styles.to_bytes());
        styles
    });
    #[cfg(feature = "std")]
    if let Ok(mut kept) = PROCESS.lock() {
        let next = kept.next;
        kept.kept[next] = Some((face, styles.clone()));
        kept.next = (next + 1) % MAX_CACHED_FACES;
    }
    styles
}

/// The styles of the last `MAX_CACHED_FACES` faces this process autohinted,
/// by their content (`face_key`), and the entry the next takes.
#[cfg(feature = "std")]
struct ProcessStyles {
    kept: [Option<([u8; 16], skrifa::outline::GlyphStyles)>; MAX_CACHED_FACES],
    next: usize,
}

#[cfg(feature = "std")]
static PROCESS: std::sync::Mutex<ProcessStyles> = {
    const NONE: Option<([u8; 16], skrifa::outline::GlyphStyles)> = None;
    std::sync::Mutex::new(ProcessStyles {
        kept: [NONE; MAX_CACHED_FACES],
        next: 0,
    })
};

/// `key`'s face's styles from the store, if it has styles of this face.
fn stored_styles(face: &[u8; 16], key: &HintingKey) -> Option<skrifa::outline::GlyphStyles> {
    let mut styles = None;
    (style_store()?.load)(face, &mut |bytes| {
        styles = skrifa::outline::GlyphStyles::from_bytes(key.outlines, bytes);
    });
    styles
}

/// A key of `font`'s content, read from its table directory alone: each
/// table's tag, checksum, offset and length, with `head`'s checksum
/// adjustment and dates, hashed (FNV-1a, 128 bits). The same face embedded
/// in a binary or installed has the same key; a face changed anywhere has
/// another (its tables' checksums change, or their lengths). Styles stored
/// under a key that two faces share are checked against the face they are
/// read for (`GlyphStyles::from_bytes`), so at worst one hints with the
/// other's styles.
fn face_key(font: &crate::FontRef) -> Option<[u8; 16]> {
    use crate::TableProvider;
    let start = font.offset as usize;
    let tables = u16::from_be_bytes(font.data.get(start + 4..start + 6)?.try_into().ok()?);
    let directory = font.data.get(start..start + 12 + 16 * tables as usize)?;
    let head = font
        .table_by_tag(crate::tag_from_bytes(b"head"))?
        .get(8..36)?;
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    for &byte in directory.iter().chain(head) {
        hash = (hash ^ byte as u128).wrapping_mul(0x0000000001000000000000000000013b);
    }
    Some(hash.to_le_bytes())
}

#[derive(Default)]
pub(super) struct HintingCache {
    // Split caches because the instance type can reuse internal memory when
    // reconfigured for the same format.
    glyf_entries: Vec<HintingEntry>,
    cff_entries: Vec<HintingEntry>,
    // zgx: in place of swash's third list, for outlines of formats skrifa
    // has none of (it has glyf and CFF alone), each autohinted face's
    // styles: the cache's size as it was (`_was`), so that what holds it is
    // laid out as before.
    faces: Faces,
    _was: [usize; 2],
    serial: u64,
}

impl HintingCache {
    pub(super) fn get(&mut self, key: &HintingKey) -> Option<&HintingInstance> {
        let entries = match key.outlines.format()? {
            OutlineGlyphFormat::Glyf => &mut self.glyf_entries,
            OutlineGlyphFormat::Cff | OutlineGlyphFormat::Cff2 => &mut self.cff_entries,
        };
        let (entry_ix, is_current) = find_hinting_entry(entries, key, &mut self.faces)?;
        let entry = entries.get_mut(entry_ix)?;
        self.serial += 1;
        entry.serial = self.serial;
        if !is_current {
            entry.id = key.id;
            entry.size = key.size;
            entry.coords.clear();
            entry.coords.extend_from_slice(key.coords);
            entry
                .instance
                .reconfigure(key.outlines, key.size, key.coords, self.faces.hinting(key))
                .ok()?;
        }
        Some(&entry.instance)
    }
}

struct HintingEntry {
    id: [u64; 2],
    size: Size,
    coords: Vec<NormalizedCoord>,
    instance: HintingInstance,
    serial: u64,
}

fn find_hinting_entry(
    entries: &mut Vec<HintingEntry>,
    key: &HintingKey,
    faces: &mut Faces,
) -> Option<(usize, bool)> {
    let mut found_serial = u64::MAX;
    let mut found_index = 0;
    for (ix, entry) in entries.iter().enumerate() {
        if entry.id == key.id && entry.size == key.size && entry.coords == key.coords {
            return Some((ix, true));
        }
        if entry.serial < found_serial {
            found_serial = entry.serial;
            found_index = ix;
        }
    }
    if entries.len() < MAX_CACHED_HINT_INSTANCES {
        let instance = key.new_instance(faces)?;
        let ix = entries.len();
        entries.push(HintingEntry {
            id: key.id,
            size: key.size,
            coords: key.coords.to_vec(),
            instance,
            serial: 0,
        });
        Some((ix, true))
    } else {
        Some((found_index, false))
    }
}
