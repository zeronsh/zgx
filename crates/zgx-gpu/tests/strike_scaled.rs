//! A colour strike's bitmap (CBDT, as Noto Color Emoji has its emoji) is
//! scaled on Linux as Chrome's Skia scales it there: by the size over the
//! strike's, its bearing and size kept fractional and the pen's subpixel
//! place added, a pixel drawn where its centre falls in the rect that makes.
//! zgx scaled it to whole pixels, its bearing and size truncated and the
//! subpixel place dropped: colour emoji sat up to a pixel left of and below
//! Chrome's. The font is a 50 by 40 red square in a strike at 100 ppem, its
//! bearing 7 right and 33 up (`fonts/make_strike_square.py`).
#![cfg(not(any(target_vendor = "apple", windows)))]
use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, fontdb,
};

const PPEM: f32 = 100.;
/// The square's size and bearing in the strike, in its pixels.
const W: f32 = 50.;
const H: f32 = 40.;
const LEFT: f32 = 7.;
const TOP: f32 = 33.;

/// The square at `size` pixels for a pen `fraction` of a pixel right of a
/// whole one: the device columns and rows it covers (y down from the
/// baseline), and whether each covered pixel is opaque red.
fn covered(size: f32, fraction: f32) -> (Vec<i32>, Vec<i32>, bool) {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/ZgxStrikeSquare.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(size, size * 1.25));
    buffer.set_size(Some(200.), Some(200.));
    buffer.set_text(
        "\u{E000}",
        &Attrs::new().family(Family::Name("ZgxStrikeSquare")),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    let glyph = run.glyphs.first().expect("the square");
    assert_eq!(glyph.x, 0., "the pen at 0");
    let physical = glyph.physical((fraction, 0.), 1.);
    assert_eq!(physical.x, 0, "a whole pixel and the fraction");
    let image = SwashCache::new()
        .get_image_uncached(&mut fonts, physical.cache_key)
        .expect("an image");
    assert_eq!(image.content, SwashContent::Color, "drawn from its strike");
    let p = image.placement;
    let (w, h) = (p.width as usize, p.height as usize);
    let at = |x: usize, y: usize| &image.data[(y * w + x) * 4..][..4];
    let columns = (0..w)
        .filter(|&x| (0..h).any(|y| at(x, y)[3] > 0))
        .map(|x| p.left + x as i32)
        .collect();
    let rows = (0..h)
        .filter(|&y| (0..w).any(|x| at(x, y)[3] > 0))
        .map(|y| y as i32 - p.top)
        .collect();
    let red = (0..h).all(|y| (0..w).all(|x| at(x, y)[3] == 0 || at(x, y) == [255, 0, 0, 255]));
    (columns, rows, red)
}

/// The whole pixels whose centres fall in `start..start + length`.
fn centred_in(start: f32, length: f32) -> Vec<i32> {
    let first = (start - 0.5).ceil() as i32;
    (first..)
        .take_while(|&i| (i as f32 + 0.5) < start + length)
        .collect()
}

#[test]
fn a_colour_strike_is_scaled_to_its_exact_rect() {
    // 33 px (a third of the strike), 16 (mipmapped thrice), 64; the pen at
    // whole pixels and between them, as subpixel bins place it.
    for (size, fraction) in [(33., 0.), (33., 0.25), (16., 0.5), (64., 0.75)] {
        let scale = size / PPEM;
        let (columns, rows, red) = covered(size, fraction);
        assert_eq!(
            columns,
            centred_in(fraction + LEFT * scale, W * scale),
            "columns at {size} px, the pen {fraction} right"
        );
        assert_eq!(
            rows,
            centred_in(-TOP * scale, H * scale),
            "rows at {size} px, the pen {fraction} right"
        );
        assert!(red, "opaque red throughout at {size} px");
    }
}

/// The pen after `count` squares (`square`, the character it maps) of
/// `family` at `size` px.
fn advanced(family: &str, font: &'static [u8], square: char, size: f32, count: usize) -> f32 {
    let mut db = fontdb::Database::new();
    db.load_font_data(font.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(size, size * 1.25));
    buffer.set_size(Some(400.), Some(200.));
    let text = square.to_string().repeat(count + 1);
    buffer.set_text(
        &text,
        &Attrs::new().family(Family::Name(family)),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    run.glyphs[count].x
}

/// A face of bitmap strikes alone (Noto Color Emoji's CBDT, no outlines)
/// advances its glyphs by the strike's widths over its size, as Chrome's
/// FreeType path does on Linux: Noto's emoji 39.93 px wide at 32 px, not
/// its `hmtx`'s 39.84, which put every emoji after the first a tenth of a
/// pixel left of Chrome's. A face with outlines keeps its `hmtx`. Both
/// fonts are the strike's square, `hmtx` 640 of 1000; ZgxStrikeOnly's strike
/// says 66 at 100 ppem, and maps it to an emoji, 😀
/// (`fonts/make_strike_square.py --strike-only`).
#[test]
fn a_face_of_strikes_alone_advances_by_its_strike() {
    for size in [16., 33., 64.] {
        let only = advanced(
            "ZgxStrikeOnly",
            include_bytes!("fonts/ZgxStrikeOnly.ttf"),
            '\u{1F600}',
            size,
            3,
        );
        assert!(
            (only - 3. * 0.66 * size).abs() < 1e-3,
            "{only} at {size} px: three strike advances"
        );
        let square = advanced(
            "ZgxStrikeSquare",
            include_bytes!("fonts/ZgxStrikeSquare.ttf"),
            '\u{E000}',
            size,
            3,
        );
        assert!(
            (square - 3. * 0.64 * size).abs() < 1e-3,
            "{square} at {size} px: three hmtx advances"
        );
    }
}
