//! A line drawn in a fallback face sits on its family's baseline, as
//! Chrome's does at a set line height: Blink's line box takes the primary
//! font's ascent and descent (`InlineBoxState::ComputeTextMetrics`)
//! whatever faces draw the text. zgx placed it by the faces drawn, so kana
//! in Geist's fallback sat lower than Geist's own text, and a CJK, Hebrew or
//! emoji face's deeper descent put a line a pixel or two high.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle, LineHeight};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
const KANA: &[u8] = include_bytes!("fonts/ZgxKana.ttf");

#[test]
fn a_fallback_faces_line_keeps_its_familys_baseline() {
    let gpu = zgx_gpu::GpuRenderer::new(16, 16).expect("a GPU adapter");
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(GEIST.to_vec());
    db.load_font_data(KANA.to_vec());
    let mut fonts = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
    let cache = gpu.text_cache();
    let mut cache = cache.borrow_mut();
    let font = FontStyle {
        family: FontFamily::Named("Geist".into()),
        line_height: LineHeight::px(20.),
        ..Default::default()
    };
    for scale in [1., 2.] {
        let mut baseline = |text: &str| {
            let text: Arc<str> = text.into();
            let (places, ..) = zgx_gpu::plain_glyph_places(
                &mut fonts, &mut cache, &text, 16., &font, 1_000., 100., scale, 0.,
            )
            .expect("plain text");
            let face = fonts.db().face(places[0].0.font_id).unwrap();
            (places[0].2, face.families[0].0.clone())
        };
        let (own, own_face) = baseline("Geist");
        let (kana, kana_face) = baseline("いう");
        assert_eq!(
            (own_face.as_str(), kana_face.as_str()),
            ("Geist", "ZgxKana")
        );
        assert_eq!(
            kana, own,
            "kana in Geist's fallback at {scale}x, on Geist's baseline"
        );
    }
}

/// A family with no face installed (macOS's sans-serif names one it lacks)
/// starts a run from its scripts' fallback: CJK, Hebrew and emoji there sit
/// on the baseline of the face the family takes first, as its Latin text
/// does. Their faces' deeper descents put them a device pixel high.
#[cfg(target_os = "macos")]
#[test]
fn a_family_with_no_face_keeps_its_first_faces_baseline() {
    let gpu = zgx_gpu::GpuRenderer::new(16, 16).expect("a GPU adapter");
    let mut fonts = cosmic_text::FontSystem::new();
    let cache = gpu.text_cache();
    let mut cache = cache.borrow_mut();
    let font = FontStyle {
        family: FontFamily::SansSerif,
        line_height: LineHeight::px(20.),
        ..Default::default()
    };
    for scale in [1., 2.] {
        let mut baseline = |text: &str| {
            let text: Arc<str> = text.into();
            let (places, ..) = zgx_gpu::plain_glyph_places(
                &mut fonts, &mut cache, &text, 16., &font, 1_000., 100., scale, 0.,
            )
            .expect("plain text");
            let face = fonts.db().face(places[0].0.font_id).unwrap();
            (places[0].2, face.families[0].0.clone())
        };
        let (own, own_face) = baseline("Hello");
        for text in ["日本語", "שלום", "😀"] {
            let (other, other_face) = baseline(text);
            assert_ne!(
                own_face, other_face,
                "{text} drawn by its scripts' fallback"
            );
            assert_eq!(
                other, own,
                "{text} ({other_face}) in sans-serif at {scale}x, on {own_face}'s baseline"
            );
        }
    }
}
