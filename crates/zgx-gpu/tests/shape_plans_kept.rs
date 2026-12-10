//! Shape plans are kept for more than six faces and scripts at once
//! (zgx-cosmic-text's `ShapeBuffer`): text in seven scripts shaped again,
//! in new words, makes no plan it made before. With six kept in the order
//! they were made, cycling through seven made every one again.
use cosmic_text::{Attrs, AttrsList, BufferLine, FontSystem, LineEnding, Shaping, fontdb};

const DEJAVU: &[u8] = include_bytes!("../../zgx-desktop/assets/DejaVuSans.ttf");

fn shape(fonts: &mut FontSystem, text: &str) {
    let attrs = Attrs::new();
    let mut line = BufferLine::new(
        text,
        LineEnding::None,
        AttrsList::new(&attrs),
        Shaping::Advanced,
    );
    line.shape(fonts, 8);
}

#[test]
fn seven_scripts_shaped_again_make_no_plan() {
    let mut db = fontdb::Database::new();
    db.load_font_data(DEJAVU.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    // Latin, Cyrillic, Greek, Armenian, Georgian, Hebrew and Arabic.
    shape(&mut fonts, "Hello Привет Γειά Բարեւ გამარჯობა שלום مرحبا");
    let made = fonts.zgx_shape_plans_made();
    assert!(made >= 7, "{made} plans for seven scripts");
    for words in [
        "World Мир Κόσμος Աշխարհ მსოფლიო עולם عالم",
        "Again Снова Ξανά Կրկին ისევ שוב مجددا",
    ] {
        shape(&mut fonts, words);
    }
    assert_eq!(fonts.zgx_shape_plans_made(), made);
}
