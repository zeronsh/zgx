//! A right-to-left word drawn in two faces (Hebrew in its own, the "." it
//! lacks in the next family) keeps its visual order: the "." at the word's
//! left, where Chrome draws it. zgx laid the faces' runs left to right, the
//! "." between the word and the one before it.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::{GpuRenderer, text::FontData};

const HEBREW: &[u8] = include_bytes!("fonts/FixedHebrew-subset.ttf");
const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_right_to_left_words_runs_keep_its_order() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    for font in [HEBREW, GEIST] {
        FontData::new(font.to_vec())
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut());
    }
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let font = FontStyle {
        family: FontFamily::Named("Fixed Hebrew Test".into()),
        fallbacks: [FontFamily::Named("Geist".into())].into(),
        ..Default::default()
    };
    let text: Arc<str> = "שלום שלום.".into();
    let (places, ..) = zgx_gpu::plain_glyph_places(
        &mut fonts, &mut cache, &text, 16., &font, 1_000., 100., 1., 0.,
    )
    .expect("plain text");
    let faces =
        |key: &cosmic_text::CacheKey| places.iter().filter(|p| p.0.font_id == key.font_id).count();
    let stop: Vec<f32> = places
        .iter()
        .filter(|p| faces(&p.0) == 1)
        .map(|p| p.1)
        .collect();
    assert_eq!(stop.len(), 1, "one glyph in Geist, the \".\": {places:?}");
    let hebrew: Vec<f32> = places
        .iter()
        .filter(|p| faces(&p.0) > 1)
        .map(|p| p.1)
        .collect();
    assert_eq!(hebrew.len(), 9, "eight letters and a space: {places:?}");
    let left = hebrew.iter().copied().fold(f32::INFINITY, f32::min);
    assert!(
        stop[0] < left,
        "the \".\" at {}, left of every letter (the leftmost at {left})",
        stop[0]
    );
}
