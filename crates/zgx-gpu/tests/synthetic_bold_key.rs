//! A synthetic bold glyph's key carries the stroke for its size
//! (`FAKE_BOLD_LEVEL`) where zgx-gpu makes its keys itself
//! (`styled_glyphs`), as cosmic-text's `physical` does: without it every
//! synthetic bold glyph was stroked as a 9 px one, 1/24 of its size where
//! Chrome's 16 px is about 1/26 and its 36 px 1/32.
use cosmic_text::{Attrs, Buffer, CacheKeyFlags, Family, Metrics, Shaping, Weight};
use std::sync::Arc;
use zgx_gpu::{GpuRenderer, text::FontData};

/// A static regular face no system has: bold asked of it is synthetic.
const SERIF: &[u8] =
    include_bytes!("../../zgx-desktop/examples/support/fonts/InstrumentSerif-Regular.ttf");

const BOLD: CacheKeyFlags = CacheKeyFlags::FAKE_BOLD.union(CacheKeyFlags::FAKE_BOLD_LEVEL);

#[test]
fn a_synthetic_bold_key_carries_its_strokes_size() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    FontData::new(SERIF.to_vec()).unwrap().install(&mut fonts);
    let font = zgx::text_layout::FontStyle {
        family: "Instrument Serif".into(),
        weight: 700,
        ..Default::default()
    };
    let text: Arc<str> = "Bold".into();
    for (size, scale) in [(16., 1.), (16., 2.), (32., 1.5)] {
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, size, &font, 1_000., 100., scale, 0.,
        )
        .expect("plain text");
        // cosmic-text's own keys for the same glyphs.
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(size, size * 1.5));
        let attrs = Attrs::new()
            .family(Family::Name("Instrument Serif"))
            .weight(Weight(700));
        buffer.set_size(Some(1_000.), Some(100.));
        buffer.set_text(&text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fonts, false);
        let theirs: Vec<CacheKeyFlags> = buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter())
            .map(|glyph| glyph.physical((0., 0.), scale).cache_key.flags & BOLD)
            .collect();
        let ours: Vec<CacheKeyFlags> = places.iter().map(|(key, ..)| key.flags & BOLD).collect();
        assert_eq!(ours.len(), text.len(), "a glyph a letter at {size} px");
        assert!(
            theirs
                .iter()
                .all(|flags| flags.contains(CacheKeyFlags::FAKE_BOLD)),
            "bold of a regular face is synthetic: {theirs:?}"
        );
        assert_eq!(ours, theirs, "{size} px at {scale}x");
    }
}
