//! Text a font's fallback family draws (CSS's `font-family` list past its
//! first) keeps the first family's baseline at a set line height: Blink's
//! line box takes only the primary font's ascent and descent
//! (`InlineBoxState::ComputeTextMetrics`). zgx placed the line by the faces
//! drawn, so Latin from Geist, deeper than the kana face it follows, lifted
//! the kana's baseline, as Arial Hebrew's descent lifted Chrome parity's
//! Hebrew lines a pixel above Chrome's.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle, LineHeight};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
const KANA: &[u8] = include_bytes!("fonts/ZgxKana.ttf");
const HEBREW: &[u8] = include_bytes!("fonts/FixedHebrew-subset.ttf");

#[test]
fn a_fallback_familys_text_keeps_the_first_familys_baseline() {
    let gpu = zgx_gpu::GpuRenderer::new(16, 16).expect("a GPU adapter");
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(GEIST.to_vec());
    db.load_font_data(KANA.to_vec());
    let mut fonts = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
    let cache = gpu.text_cache();
    let mut cache = cache.borrow_mut();
    let font = FontStyle {
        family: FontFamily::Named("ZgxKana".into()),
        fallbacks: Arc::new([FontFamily::Named("Geist".into())]),
        line_height: LineHeight::px(40.),
        ..Default::default()
    };
    for scale in [1., 2.] {
        let mut baseline = |text: &str| {
            let text: zgx::TextStr = text.into();
            let (places, ..) = zgx_gpu::plain_glyph_places(
                &mut fonts, &mut cache, &text, 32., &font, 1_000., 100., scale, 0.,
            )
            .expect("plain text");
            let last = fonts.db().face(places[places.len() - 1].0.font_id).unwrap();
            (places[0].2, last.families[0].0.clone())
        };
        let (own, _) = baseline("いう");
        let (mixed, fallback) = baseline("いうab");
        assert_eq!(fallback, "Geist", "Latin from the fallback family");
        assert_eq!(
            mixed, own,
            "kana beside Geist's Latin at {scale}x, on the kana face's baseline"
        );
    }
}

/// The fallback family's first text, before any of its faces is kept for
/// the family's next runs, keeps the first family's baseline too: the first
/// Arabic word of Chrome parity's Arabic lines, in Geeza Pro, lifted them a
/// pixel above Chrome's by Geeza Pro's deeper descent.
#[test]
fn a_fallback_familys_first_text_keeps_the_first_familys_baseline() {
    let gpu = zgx_gpu::GpuRenderer::new(16, 16).expect("a GPU adapter");
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(KANA.to_vec());
    db.load_font_data(HEBREW.to_vec());
    let mut fonts = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
    let cache = gpu.text_cache();
    let mut cache = cache.borrow_mut();
    let font = FontStyle {
        family: FontFamily::Named("ZgxKana".into()),
        fallbacks: Arc::new([FontFamily::Named("Fixed Hebrew Test".into())]),
        line_height: LineHeight::px(40.),
        ..Default::default()
    };
    let mut baseline = |text: &str| {
        let text: zgx::TextStr = text.into();
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, 32., &font, 1_000., 100., 1., 0.,
        )
        .expect("plain text");
        let first = fonts.db().face(places[0].0.font_id).unwrap();
        (places[0].2, first.families[0].0.clone())
    };
    let (own, _) = baseline("いう");
    // Hebrew, deeper than the kana face, from the fallback family.
    let (mixed, fallback) = baseline("שלום いう");
    assert_eq!(
        fallback, "Fixed Hebrew Test",
        "Hebrew from the fallback family"
    );
    assert_eq!(
        mixed, own,
        "Hebrew beside the kana, on the kana face's baseline"
    );
}
