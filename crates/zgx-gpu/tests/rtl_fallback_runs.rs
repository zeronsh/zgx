//! A right-to-left word drawn in two faces (a fallback family's letters, its
//! comma or full stop in the primary font) draws its runs right to left, as
//! Chrome does: the comma after a Hebrew word on its left, a sentence's full
//! stop at its left end. Each face's run was put in the word's logical
//! order, so the punctuation stood at the word's right.
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::text::ShapedText;

const HEBREW: &[u8] = include_bytes!("fonts/FixedHebrew-subset.ttf");
const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_right_to_left_word_in_two_faces_draws_its_runs_right_to_left() {
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(GEIST.to_vec());
    db.load_font_data(HEBREW.to_vec());
    let mut fonts = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
    // Geist has no Hebrew; the Hebrew face has no comma or full stop.
    let font = FontStyle {
        family: FontFamily::Named("Geist".into()),
        fallbacks: [FontFamily::Named("Fixed Hebrew Test".into())].into(),
        ..Default::default()
    };
    let text = "שלום, שלום.";
    let laid = ShapedText::with_font(&mut fonts, text, 16., Some(400.), &font);
    let left = |at: usize| {
        let c = text[at..].chars().next().unwrap();
        let rects = laid.selection(at..at + c.len_utf8());
        rects.iter().map(|r| r.x).reduce(f32::min).expect("a rect")
    };
    let letters = |range: std::ops::Range<usize>| {
        text[range.clone()]
            .char_indices()
            .map(|(i, _)| left(range.start + i))
            .collect::<Vec<_>>()
    };
    let (first, comma) = (letters(0..8), left(8));
    let (second, stop) = (letters(10..18), left(18));
    assert!(
        first.iter().all(|&x| comma < x),
        "the comma left of its word: {comma} against {first:?}"
    );
    assert!(
        second.iter().all(|&x| stop < x) && stop < comma,
        "the full stop at the left end: {stop} against {second:?}, the comma at {comma}"
    );
    // Right to left: each letter left of the one before it.
    assert!(
        first.windows(2).all(|w| w[1] < w[0]),
        "letters right to left: {first:?}"
    );
}
