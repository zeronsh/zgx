//! A character presented as emoji with nothing after it saying so (😀,
//! ✅, a flag: Unicode's Emoji_Presentation) is drawn as Chrome draws it:
//! from the text's own face or the system's sans-serif face if they have it
//! (Chrome's family list ends in system-ui; DejaVu Sans has 😀, in black),
//! and past them from a face with colour glyphs, even where a face before
//! it in the fallback has an outline (zgx drew ✅ in black, Chrome in Noto
//! Color Emoji's colours). With U+FE0F after it, the colour face always;
//! with U+FE0E, the outline; with no colour face, the outline, never a
//! missing glyph.
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};

/// A font system of only the fixture faces named (tests/fonts), `system`
/// its sans-serif face.
fn fonts(names: &[&str], system: &str) -> FontSystem {
    let mut db = cosmic_text::fontdb::Database::new();
    for name in names {
        let path = format!("{}/tests/fonts/{name}.ttf", env!("CARGO_MANIFEST_DIR"));
        db.load_font_data(std::fs::read(path).expect("fixture font"));
    }
    db.set_sans_serif_family(system);
    FontSystem::new_with_locale_and_db("en-US".into(), db)
}

/// Each character of `text` in `family`, with the family of the face
/// shaping it.
fn faces(fonts: &mut FontSystem, family: &str, text: &str) -> Vec<(char, String)> {
    let mut buffer = Buffer::new(fonts, Metrics::new(16., 20.));
    let attrs = Attrs::new().family(Family::Name(family));
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let mut out = Vec::new();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let c = text[glyph.start..].chars().next().unwrap();
            let face = fonts.db().face(glyph.font_id).expect("a face");
            assert_ne!(glyph.glyph_id, 0, "{c:?} drawn as a missing glyph");
            out.push((c, face.families[0].0.clone()));
        }
    }
    out
}

fn of(pairs: &[(char, &str)]) -> Vec<(char, String)> {
    pairs.iter().map(|&(c, f)| (c, f.to_owned())).collect()
}

const ALL: [&str; 3] = ["ZgxEmojiLetters", "ZgxEmojiOutline", "ZgxEmojiColor"];

#[test]
fn past_its_own_and_the_system_face_an_emoji_is_drawn_from_the_colour_face() {
    let mut fonts = fonts(&ALL, "ZgxEmojiLetters");
    assert_eq!(
        faces(&mut fonts, "ZgxEmojiLetters", "A😀✅"),
        of(&[
            ('A', "ZgxEmojiLetters"),
            ('😀', "ZgxEmojiColor"),
            ('✅', "ZgxEmojiColor"),
        ])
    );
}

#[test]
fn a_text_s_own_face_keeps_its_emoji_unless_asked_for_colour() {
    let mut fonts = fonts(&ALL, "ZgxEmojiLetters");
    assert_eq!(
        faces(&mut fonts, "ZgxEmojiOutline", "A😀"),
        of(&[('A', "ZgxEmojiOutline"), ('😀', "ZgxEmojiOutline")])
    );
    let found = faces(&mut fonts, "ZgxEmojiOutline", "😀\u{FE0F}");
    assert_eq!(found[0], ('😀', "ZgxEmojiColor".to_owned()));
}

#[test]
fn the_system_face_keeps_its_emoji_as_chrome_s_system_ui() {
    let mut fonts = fonts(&ALL, "ZgxEmojiOutline");
    assert_eq!(
        faces(&mut fonts, "ZgxEmojiLetters", "A😀"),
        of(&[('A', "ZgxEmojiLetters"), ('😀', "ZgxEmojiOutline")])
    );
}

#[test]
fn an_emoji_asked_for_as_text_keeps_its_outline() {
    let mut fonts = fonts(&ALL, "ZgxEmojiLetters");
    let found = faces(&mut fonts, "ZgxEmojiLetters", "😀\u{FE0E}");
    assert_eq!(found[0], ('😀', "ZgxEmojiOutline".to_owned()));
}

#[test]
fn with_no_colour_face_an_emoji_keeps_its_outline() {
    let mut fonts = fonts(&["ZgxEmojiLetters", "ZgxEmojiOutline"], "ZgxEmojiLetters");
    assert_eq!(
        faces(&mut fonts, "ZgxEmojiLetters", "A😀"),
        of(&[('A', "ZgxEmojiLetters"), ('😀', "ZgxEmojiOutline")])
    );
}
