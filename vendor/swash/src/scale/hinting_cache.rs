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

/// zgx: how each face is hinted. On Linux, a TrueType face whose glyphs carry
/// no instructions is hinted lightly by the autohinter, as Chrome hints it
/// there under fontconfig's default `hintslight` (FreeType's light target):
/// heights on whole rows, widths as drawn. swash's choice (skrifa's) ran
/// such a face's `prep` alone when it has one, as Geist does, which moved
/// nothing: Chrome's Linux text in Geist at 1x was 3x as far off (1.60 to
/// 0.55 of 255 a channel, `scripts/parity/run.py`). A face whose glyphs
/// carry instructions snaps by them, as before, and so does every other
/// face elsewhere (swash's own).
///
/// The autohinter sorts a face's glyphs into styles (scripts) by walking its
/// whole character map, the same at every size: an autohinted face's are
/// worked out once and kept, for the last few such faces, not again for
/// each size's instance. Kept apart, allocated by the first such face, so
/// that a context hinting none holds a pointer more and nothing else.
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
                let styles = skrifa::outline::GlyphStyles::new(key.outlines);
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
/// whose glyphs carry no instructions (maxp's `maxSizeOfInstructions` 0),
/// not one FreeType counts as tricky.
#[cfg(target_os = "linux")]
fn autohints(key: &HintingKey) -> bool {
    use crate::TableProvider;
    let maxp = key.font.table_by_tag(crate::tag_from_bytes(b"maxp"));
    let instructions = maxp
        .and_then(|maxp| maxp.get(26..28))
        .map(|b| u16::from_be_bytes([b[0], b[1]]));
    key.outlines.format() == Some(OutlineGlyphFormat::Glyf)
        && instructions == Some(0)
        && !key.outlines.require_interpreter()
}

#[cfg(not(target_os = "linux"))]
fn autohints(_: &HintingKey) -> bool {
    false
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
