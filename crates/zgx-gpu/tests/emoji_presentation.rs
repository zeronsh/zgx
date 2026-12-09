//! A character shown as an emoji by default (Unicode's Emoji_Presentation:
//! 😀, ✅, a flag) draws in the emoji font even where the face asked for has
//! a glyph of its own, as Chrome draws it: on Linux DejaVu Sans drew 😀 in
//! black where Chrome took Noto Color Emoji. U+FE0E after it asks for text,
//! and keeps the face's glyph; so does a character shown as text by default
//! (↔), and, with no colour face installed, the emoji itself. The colour
//! face is `fonts/make_colr_square.py`'s ZgxColrEmoji.
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, fontdb};

const DEJAVU: &[u8] = include_bytes!("../../../comparisons/fonts/DejaVuSans.ttf");
const EMOJI: &[u8] = include_bytes!("fonts/ZgxColrEmoji.ttf");

fn fonts(faces: &[&[u8]]) -> FontSystem {
    let mut db = fontdb::Database::new();
    for bytes in faces {
        db.load_font_data(bytes.to_vec());
    }
    FontSystem::new_with_locale_and_db("en-US".into(), db)
}

/// Each cluster of `text` in DejaVu Sans, with the PostScript name of the
/// face it is drawn from.
fn drawn_in(fonts: &mut FontSystem, text: &str) -> Vec<(String, String)> {
    let mut buffer = Buffer::new(fonts, Metrics::new(20., 24.));
    let attrs = Attrs::new().family(Family::Name("DejaVu Sans"));
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let mut found = Vec::new();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let face = fonts.db().face(glyph.font_id).expect("a face");
            found.push((
                text[glyph.start..glyph.end].to_string(),
                face.post_script_name.clone(),
            ));
        }
    }
    found
}

fn face_of(glyphs: &[(String, String)], cluster: &str) -> String {
    glyphs
        .iter()
        .find(|(text, _)| text == cluster)
        .map(|(_, face)| face.clone())
        .unwrap_or_else(|| panic!("{cluster} drawn: {glyphs:?}"))
}

#[test]
fn an_emoji_by_default_draws_in_the_colour_face_over_the_faces_own() {
    let mut fonts = fonts(&[DEJAVU, EMOJI]);
    let glyphs = drawn_in(&mut fonts, "smile 😀 ok ↔ done");
    assert_eq!(face_of(&glyphs, "😀"), "ZgxColrEmoji-Regular");
    assert_eq!(
        face_of(&glyphs, "s"),
        "DejaVuSans",
        "the word keeps its face"
    );
    assert_eq!(
        face_of(&glyphs, "↔"),
        "DejaVuSans",
        "text by default: the face's own"
    );

    let glyphs = drawn_in(&mut fonts, "smile 😀\u{FE0E} ok");
    assert_eq!(
        face_of(&glyphs, "😀\u{FE0E}"),
        "DejaVuSans",
        "U+FE0E asks for text"
    );
    let glyphs = drawn_in(&mut fonts, "back ↔\u{FE0F} ok");
    assert_eq!(
        face_of(&glyphs, "↔\u{FE0F}"),
        "ZgxColrEmoji-Regular",
        "U+FE0F asks for an emoji"
    );
}

#[test]
fn with_no_colour_face_an_emoji_keeps_the_faces_glyph() {
    let mut fonts = fonts(&[DEJAVU]);
    let glyphs = drawn_in(&mut fonts, "smile 😀 ok");
    assert_eq!(face_of(&glyphs, "😀"), "DejaVuSans");
}
