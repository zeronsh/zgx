//! A colour glyph (COLR) whose layer covers a pixel in an opaque colour
//! draws that pixel opaque, in that colour: its layers composited over one
//! another divide by 255 (`zgx-swash`'s `blit`). Divided by 256, a fully
//! covered pixel came out at alpha 253, so no colour glyph (Segoe UI Emoji's,
//! every emoji on Windows) had an opaque pixel. The font is one red square
//! (`fonts/make_colr_square.py`).
use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, fontdb,
};

#[test]
fn a_colour_layer_covering_a_pixel_draws_it_opaque() {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/ZgxColrSquare.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(64., 80.));
    buffer.set_size(Some(200.), Some(100.));
    buffer.set_text(
        "\u{E000}",
        &Attrs::new().family(Family::Name("ZgxColrSquare")),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    let glyph = run
        .glyphs
        .first()
        .expect("the square")
        .physical((0., 0.), 1.);
    let image = SwashCache::new()
        .get_image_uncached(&mut fonts, glyph.cache_key)
        .expect("an image");
    assert_eq!(
        image.content,
        SwashContent::Color,
        "drawn from its colour layers"
    );
    let (w, h) = (
        image.placement.width as usize,
        image.placement.height as usize,
    );
    // Its inside, a pixel in from each edge: covered whole.
    let mut inside = 0;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let pixel = &image.data[(y * w + x) * 4..][..4];
            assert_eq!(pixel, [255, 0, 0, 255], "at ({x}, {y}) of {w} by {h}");
            inside += 1;
        }
    }
    assert!(inside > 1000, "{inside} pixels inside");
}

/// `text`'s first glyph in `ZgxColrGradient.ttf` at 64 px, as the glyph
/// cache rasterizes it (`fonts/make_colr_gradient.py`).
fn gradient_glyph(text: &str) -> cosmic_text::SwashImage {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/ZgxColrGradient.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(64., 80.));
    buffer.set_size(Some(200.), Some(100.));
    buffer.set_text(
        text,
        &Attrs::new().family(Family::Name("ZgxColrGradient")),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    let glyph = run
        .glyphs
        .first()
        .expect("the square")
        .physical((0., 0.), 1.);
    let image = SwashCache::new()
        .get_image_uncached(&mut fonts, glyph.cache_key)
        .expect("an image");
    assert_eq!(image.content, SwashContent::Color);
    // The square: 800 of 1000 units at 64 px, 51.2 px, at the pen.
    let p = image.placement;
    assert_eq!((p.left, p.top, p.width, p.height), (0, 52, 52, 52));
    image
}

/// The pixel at `(x, y)` of a colour image.
fn pixel(image: &cosmic_text::SwashImage, x: usize, y: usize) -> [u8; 4] {
    let w = image.placement.width as usize;
    <[u8; 4]>::try_from(&image.data[(y * w + x) * 4..][..4]).unwrap()
}

/// A COLR v1 glyph is drawn from its paint graph, as Chrome draws it (Skia's
/// COLRv1 painter), not from the v0 layers a font may keep beside it for
/// renderers that lack one: Segoe UI Emoji's gradients, not its flat
/// layers. The font's square is a red-to-blue gradient in v1 and green in
/// v0.
#[test]
fn a_colr_v1_glyph_is_drawn_from_its_paint_graph() {
    let image = gradient_glyph("\u{E000}");
    let (w, h) = (
        image.placement.width as usize,
        image.placement.height as usize,
    );
    // Red at its left, blue at its right, each blend between, opaque, and
    // never v0's green.
    let [r0, g0, b0, a0] = pixel(&image, 1, h / 2);
    let [r1, g1, b1, a1] = pixel(&image, w - 3, h / 2);
    assert!(
        r0 > 240 && b0 < 15 && g0 == 0 && a0 == 255,
        "left {:?}",
        [r0, g0, b0, a0]
    );
    assert!(
        b1 > 240 && r1 < 15 && g1 == 0 && a1 == 255,
        "right {:?}",
        [r1, g1, b1, a1]
    );
    for x in 1..w - 2 {
        let [r, g, b, a] = pixel(&image, x, h / 2);
        assert_eq!((g, a), (0, 255), "at {x}");
        assert!(
            (i32::from(r) + i32::from(b) - 255).abs() <= 2,
            "at {x}: {r} {b}"
        );
    }
}

/// A COLR v1 sweep gradient turns counter-clockwise from its start angle,
/// as the spec has it and Chrome draws it (a mirrored one turns into the
/// square's lower right): about the square's centre, red just above the
/// right, blue at 45 degrees, and the end's green, padded, below and to the
/// left.
#[test]
fn a_colr_v1_sweep_turns_counter_clockwise() {
    let image = gradient_glyph("\u{E001}");
    // The centre, (400, 400) of 1000 units at 64 px: 25.6 px in, and 52 -
    // 25.6 down; each point 20 px from it at an angle (y up).
    let at = |degrees: f32| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        pixel(
            &image,
            (25.6 + 20. * cos) as usize,
            (26.4 - 20. * sin) as usize,
        )
    };
    let dominant = |[r, g, b, _]: [u8; 4]| {
        let max = r.max(g).max(b);
        if max == r {
            'r'
        } else if max == g {
            'g'
        } else {
            'b'
        }
    };
    for (degrees, colour) in [
        (10., 'r'),
        (45., 'b'),
        (135., 'g'),
        (225., 'g'),
        (-45., 'g'),
    ] {
        assert_eq!(
            dominant(at(degrees)),
            colour,
            "at {degrees} degrees: {:?}",
            at(degrees)
        );
    }
}
