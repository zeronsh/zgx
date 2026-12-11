//! A face's AAT subtable caches (zgx-harfrust's `SubtableCaches`) are made
//! the first time a shape applies their table, not with the face: a face
//! whose GPOS kerns never makes its legacy `kern` table's, and one that
//! kerns by `kern` alone makes them as it first shapes and kerns as before.
use harfrust::{FontRef, ShaperData, UnicodeBuffer};

const DEJAVU: &[u8] = include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf");

/// `font` with the table `from` named `to` in its directory: unread.
fn renamed(font: &[u8], from: &[u8; 4], to: &[u8; 4]) -> Vec<u8> {
    let mut font = font.to_vec();
    let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
    let at = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&at| &font[at..at + 4] == from)
        .expect("the table");
    font[at..at + 4].copy_from_slice(to);
    font
}

/// "AV"'s advance and whether `kern`'s caches were made before and after.
fn shaped(font: &[u8]) -> (i32, bool, bool) {
    let font = FontRef::new(font).expect("a font");
    let data = ShaperData::new(&font);
    let before = data.zgx_aat_caches_made()[1];
    let shaper = data.shaper(&font).build();
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str("AV");
    buffer.guess_segment_properties();
    let glyphs = shaper.shape(buffer, &[]);
    let advance = glyphs.glyph_positions().iter().map(|p| p.x_advance).sum();
    (advance, before, data.zgx_aat_caches_made()[1])
}

#[test]
fn a_face_kerning_by_gpos_never_makes_its_kern_caches() {
    let (_, before, after) = shaped(DEJAVU);
    assert!(!before && !after, "made before {before}, after {after}");
}

#[test]
fn a_face_kerning_by_kern_makes_its_caches_as_it_first_shapes() {
    let by_kern = renamed(DEJAVU, b"GPOS", b"XPOS");
    let unkerned = renamed(&by_kern, b"kern", b"xern");
    let (kerned, before, after) = shaped(&by_kern);
    let (plain, _, _) = shaped(&unkerned);
    assert!(!before && after, "made before {before}, after {after}");
    assert!(kerned < plain, "AV kerned {kerned}, unkerned {plain}");
    // The same as GPOS kerns it.
    assert_eq!(kerned, shaped(DEJAVU).0);
}
