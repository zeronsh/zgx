//! Text in a generic family with fallbacks draws what the generic family's
//! face has in it, as Chrome draws it: the database's sans-serif may name
//! a family not installed (macOS's), which shaping replaces, and the
//! fallbacks took everything they had (a Hebrew face the digits and spaces
//! of the system font's text).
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
    let text: zgx::TextStr = "שלום שלום".into();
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

/// On Windows CSS's generic families are the faces Chrome draws them in
/// there (Chrome 157 on windows-latest, `CSS.getPlatformFontsForNode`):
/// `serif` Times New Roman and `monospace` Consolas (zgx drew Cascadia
/// Mono where installed). zgx's sans-serif, the interface
/// face (CSS's `system-ui`), stays Segoe UI. A named family's characters it
/// lacks take CSS's `sans-serif` next, Arial, as a page writing
/// `font-family: Geist, sans-serif` has them in Chrome: Hebrew after Geist
/// was Segoe UI's, 4 px wider at 14 px than Chrome's (parity's
/// `text_mixed_sizes`).
#[cfg(windows)]
#[test]
fn generic_families_are_chromes_on_windows() {
    let gpu = zgx_gpu::GpuRenderer::new(16, 16).expect("a GPU adapter");
    zgx_gpu::text::FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let mut faces = |family: FontFamily, text: &str| -> Vec<String> {
        let font = FontStyle {
            family,
            ..Default::default()
        };
        let text: zgx::TextStr = text.into();
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, 14., &font, 1_000., 100., 1., 0.,
        )
        .expect("plain text");
        let mut names: Vec<String> = places
            .iter()
            .filter_map(|p| fonts.db().face(p.0.font_id))
            .map(|face| face.families[0].0.clone())
            .collect();
        names.dedup();
        names
    };
    assert_eq!(faces(FontFamily::Serif, "Quartz"), ["Times New Roman"]);
    assert_eq!(faces(FontFamily::Monospace, "Quartz"), ["Consolas"]);
    let ui = faces(FontFamily::SansSerif, "Quartz");
    assert!(ui[0].starts_with("Segoe UI"), "the interface face: {ui:?}");
    assert_eq!(
        faces(FontFamily::Named("Geist".into()), "Small שלום"),
        ["Geist", "Arial"],
        "Geist's text, then its Hebrew in CSS's sans-serif"
    );
}

/// Serif text on macOS is drawn in Times, as Chrome draws CSS's `serif`
/// there (its default serif font): zgx's serif family was DejaVu Serif,
/// which no Mac has, and its text fell back to the interface's sans face.
/// The last glyph's pen x of 13 px "Sphinx of black quartz 0123", as
/// Chrome 158 places it (pens snap to whole device pixels; in the sans face
/// it was 20 px further).
#[cfg(target_os = "macos")]
#[test]
fn serif_text_is_times_on_macos() {
    let gpu = zgx_gpu::GpuRenderer::new(16, 16).expect("a GPU adapter");
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let font = FontStyle {
        family: FontFamily::Serif,
        ..Default::default()
    };
    let text: zgx::TextStr = "Sphinx of black quartz 0123".into();
    let (places, ..) =
        zgx_gpu::plain_glyph_places(&mut fonts, &mut cache, &text, 13., &font, 1_000., 100., 1., 0.)
            .expect("plain text");
    let face = fonts
        .db()
        .face(places[0].0.font_id)
        .map_or(String::new(), |face| face.families[0].0.clone());
    assert_eq!(face, "Times");
    let (_, last, _) = places[places.len() - 1];
    assert!(
        (last - 140.797).abs() < 1.,
        "last glyph at {last}, Chrome's at 140.797"
    );
}
