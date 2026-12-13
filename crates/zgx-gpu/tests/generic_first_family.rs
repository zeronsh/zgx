//! Text in a generic family with fallbacks draws what the generic family's
//! face has in it, as Chrome draws it: the database's sans-serif may name
//! a family not installed (macOS's), which shaping replaces, and the
//! fallbacks took everything they had (a Hebrew face the digits and spaces
//! of the system font's text).
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle};

const HEBREW: &[u8] = include_bytes!("fonts/FixedHebrew-subset.ttf");
const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_generic_family_keeps_what_its_face_has() {
    let gpu = zgx_gpu::GpuRenderer::new(16, 16).expect("a GPU adapter");
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(GEIST.to_vec());
    db.load_font_data(HEBREW.to_vec());
    let mut fonts = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
    // Not installed, as on macOS.
    fonts.db_mut().set_sans_serif_family("Open Sans");
    let cache = gpu.text_cache();
    let mut cache = cache.borrow_mut();
    let font = FontStyle {
        family: FontFamily::SansSerif,
        fallbacks: [FontFamily::Named("Fixed Hebrew Test".into())].into(),
        ..Default::default()
    };
    let text: Arc<str> = "שלום שלום".into();
    let (places, ..) = zgx_gpu::plain_glyph_places(
        &mut fonts, &mut cache, &text, 16., &font, 1_000., 100., 1., 0.,
    )
    .expect("plain text");
    let name = |id| {
        fonts
            .db()
            .face(id)
            .map_or(String::new(), |face| face.families[0].0.clone())
    };
    let drawn: Vec<String> = places.iter().map(|p| name(p.0.font_id)).collect();
    assert_eq!(drawn.len(), 9, "{drawn:?}");
    assert_eq!(
        drawn.iter().filter(|n| *n == "Fixed Hebrew Test").count(),
        8,
        "the letters in the Hebrew face, the space in sans-serif's: {drawn:?}"
    );
}
