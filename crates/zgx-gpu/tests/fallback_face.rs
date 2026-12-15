//! A glyph drawn in a face the fallback found by character, past the
//! text's own face and the system's sans-serif face, says so
//! (`CacheKeyFlags::FALLBACK`): on Linux Chrome draws such a face as it draws
//! a web font, hinted at every scale (Droid Sans Fallback's CJK in CI's
//! image), where a system face found by its family is unhinted above 1x.
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};

/// A font system of the fixture faces named (tests/fonts), the first's
/// family its sans-serif one, and the families of each, in order: ZgxKana
/// has 今 but not 车, ZgxHans 车 (`fonts/make_kana_han.py`).
fn fonts(names: &[&str]) -> (FontSystem, Vec<String>) {
    let mut db = cosmic_text::fontdb::Database::new();
    let mut families = Vec::new();
    for name in names {
        let path = format!("{}/tests/fonts/{name}.ttf", env!("CARGO_MANIFEST_DIR"));
        let before = db.len();
        db.load_font_data(std::fs::read(path).expect("fixture font"));
        let face = db.faces().nth(before).expect("a face");
        families.push(face.families[0].0.clone());
    }
    db.set_sans_serif_family(families[0].clone());
    (
        FontSystem::new_with_locale_and_db("en-US".into(), db),
        families,
    )
}

/// Each character of `text` in `family`, with whether its glyph is the
/// fallback's.
fn marked(fonts: &mut FontSystem, family: &str, text: &str) -> Vec<(char, bool)> {
    let mut buffer = Buffer::new(fonts, Metrics::new(16., 20.));
    let attrs = Attrs::new().family(Family::Name(family));
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let mut out = Vec::new();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let c = text[glyph.start..].chars().next().unwrap();
            assert_ne!(glyph.glyph_id, 0, "{c:?} drawn as a missing glyph");
            out.push((
                c,
                glyph
                    .cache_key_flags
                    .contains(cosmic_text::CacheKeyFlags::FALLBACK),
            ));
        }
    }
    out
}

#[test]
fn a_face_found_by_character_past_the_system_face_is_the_fallbacks() {
    let (mut fonts, families) = fonts(&["ZgxKana", "ZgxHans"]);
    assert_eq!(
        marked(&mut fonts, &families[0], "今车"),
        [('今', false), ('车', true)]
    );
}

#[test]
fn the_system_face_found_for_a_character_is_not_the_fallbacks() {
    let (mut fonts, families) = fonts(&["ZgxKana", "ZgxHans"]);
    assert_eq!(
        marked(&mut fonts, &families[1], "车今"),
        [('车', false), ('今', false)]
    );
}
