//! An installed family's face is matched to a weight as DirectWrite matches
//! it where Chrome matches installed families with DirectWrite (Windows):
//! the nearest weight, the heavier of two as near. Chrome draws `system-ui`
//! (Segoe UI) at 500 in its Semibold and at 800 in its Black, where CSS's
//! matching took its Regular and its Bold. A face the app gave from memory
//! keeps CSS's match, as a web font does in Chrome.
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, Weight, fontdb};

const FONTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../zgx-desktop/examples/support/fonts/"
);

/// Geist's Regular, SemiBold and Bold, from their files or from memory.
fn geist(from_files: bool) -> (FontSystem, [fontdb::ID; 3]) {
    let mut db = fontdb::Database::new();
    for name in ["Geist.ttf", "Geist-SemiBold.ttf", "Geist-Bold.ttf"] {
        let path = format!("{FONTS}{name}");
        if from_files {
            db.load_font_file(&path).expect("Geist");
        } else {
            db.load_font_data(std::fs::read(&path).expect("Geist"));
        }
    }
    let weight = |w| {
        db.faces()
            .find(|face| face.weight == Weight(w))
            .map(|face| face.id)
            .expect("a Geist face of the weight")
    };
    let faces = [weight(400), weight(600), weight(700)];
    (
        FontSystem::new_with_locale_and_db("en-US".into(), db),
        faces,
    )
}

/// The face `query_face` matches to `weight`, and the face shaping draws
/// text of that weight in.
fn matched(fonts: &mut FontSystem, weight: u16) -> (fontdb::ID, fontdb::ID) {
    let queried = fonts
        .query_face(Family::Name("Geist"), Weight(weight), Style::Normal)
        .expect("a Geist face");
    let mut buffer = Buffer::new(fonts, Metrics::new(15., 20.));
    let attrs = Attrs::new()
        .family(Family::Name("Geist"))
        .weight(Weight(weight));
    buffer.set_text("Weight", &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let shaped = buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .map(|glyph| glyph.font_id)
        .next()
        .expect("a glyph");
    (queried, shaped)
}

#[test]
fn an_installed_family_takes_the_nearest_weight_the_heavier_of_two() {
    let (mut fonts, [regular, semibold, bold]) = geist(true);
    fonts.set_nearest_weight(true);
    assert_eq!(
        matched(&mut fonts, 500),
        (semibold, semibold),
        "500: as near 400 and 600, the heavier"
    );
    assert_eq!(
        matched(&mut fonts, 450),
        (regular, regular),
        "450: nearer 400"
    );
    assert_eq!(matched(&mut fonts, 300), (regular, regular));
    assert_eq!(
        matched(&mut fonts, 650),
        (bold, bold),
        "650: as near 600 and 700"
    );
    assert_eq!(matched(&mut fonts, 900), (bold, bold));
    // CSS's matching where DirectWrite's is off (other platforms).
    fonts.set_nearest_weight(false);
    assert_eq!(
        matched(&mut fonts, 500),
        (regular, regular),
        "CSS: 500 looks lighter first"
    );
    assert_eq!(matched(&mut fonts, 650), (bold, bold));
}

#[test]
fn a_face_given_from_memory_keeps_css_matching() {
    let (mut fonts, [regular, _, _]) = geist(false);
    fonts.set_nearest_weight(true);
    assert_eq!(matched(&mut fonts, 500), (regular, regular));
}

#[test]
fn nearest_weight_matching_is_on_where_chrome_uses_direct_write() {
    let (mut fonts, [regular, semibold, _]) = geist(true);
    let expected = if cfg!(windows) { semibold } else { regular };
    assert_eq!(matched(&mut fonts, 500), (expected, expected));
}
