//! zgx-gpu places each glyph it draws with `LayoutGlyph::physical_at`,
//! `physical` at no offset worked out without calls into libm (x86-64's
//! baseline called `fmaf` and `truncf` for every glyph): the same key and
//! place, wherever a glyph lies.
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};

/// A glyph of a fixture face, as shaping lays it out.
fn a_glyph() -> cosmic_text::LayoutGlyph {
    let mut db = cosmic_text::fontdb::Database::new();
    let path = format!("{}/tests/fonts/ZgxEvery.ttf", env!("CARGO_MANIFEST_DIR"));
    db.load_font_data(std::fs::read(path).expect("fixture font"));
    let family = db.faces().next().expect("a face").families[0].0.clone();
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(13., 16.));
    let attrs = Attrs::new().family(Family::Name(&family));
    buffer.set_text("A", &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts, false);
    buffer.layout_runs().next().expect("a run").glyphs[0].clone()
}

/// Between pixels and on them, before the origin and far past it, offset
/// by its shaping and not, at every common scale, and synthetic bold (its
/// key with its stroke's size, `FAKE_BOLD_LEVEL`) or not.
#[test]
fn physical_at_is_physical_at_no_offset() {
    let mut glyph = a_glyph();
    for (scale, bold) in [1., 1.25, 1.5, 2., 3., 0.8]
        .into_iter()
        .flat_map(|scale| [(scale, false), (scale, true)])
    {
        glyph
            .cache_key_flags
            .set(cosmic_text::CacheKeyFlags::FAKE_BOLD, bold);
        for i in -2000..2000 {
            for (x_offset, y_offset) in [(0., 0.), (0.013, -0.21), (-0.4, 0.37)] {
                glyph.x = i as f32 * 0.137;
                glyph.y = i as f32 * -0.291 + 0.5;
                glyph.x_offset = x_offset;
                glyph.y_offset = y_offset;
                let want = glyph.physical((0., 0.), scale);
                let got = glyph.physical_at(scale);
                assert_eq!(
                    (got.cache_key, got.x, got.y),
                    (want.cache_key, want.x, want.y),
                    "x {} y {} offsets {x_offset} {y_offset} at {scale}, bold {bold}",
                    glyph.x,
                    glyph.y
                );
            }
        }
    }
    let bold = glyph.physical_at(1.).cache_key.flags;
    assert!(
        bold.intersects(cosmic_text::CacheKeyFlags::FAKE_BOLD_LEVEL),
        "{bold:?}"
    );
    // Far past the origin, where a float is whole already.
    glyph.y = 9.0e6;
    let (got, want) = (glyph.physical_at(1.), glyph.physical((0., 0.), 1.));
    assert_eq!((got.cache_key, got.y), (want.cache_key, want.y));
}
