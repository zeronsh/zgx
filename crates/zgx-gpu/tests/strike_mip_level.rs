//! A colour strike drawn smaller is scaled on Linux from the mipmap level
//! Chrome's Skia takes (`SkMipmapAccessor`, `kNearest`): log2 of the
//! downscale less half a level, rounded, which is log2 floored. zgx rounded
//! it without that half, so between a whole level and the next half one it
//! took a level smaller than Chrome's: Noto Color Emoji (109 ppem) at 16 and
//! 32 px came out blurrier. The font is a 64 by 64 strike at 100 ppem whose
//! first 13 columns are opaque red (`fonts/make_strike_edge.py`): its edge
//! falls inside both 4- and 8-pixel blocks, so each level puts a different
//! alpha on the column it crosses.
#![cfg(not(any(target_vendor = "apple", windows)))]
use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, fontdb,
};

/// The alpha of each column the glyph covers at `size` pixels, on its
/// middle row, from the pen (at a whole pixel) on.
fn columns(size: f32) -> Vec<u8> {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/ZgxStrikeEdge.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(size, size * 1.25));
    buffer.set_size(Some(200.), Some(200.));
    buffer.set_text(
        "\u{E000}",
        &Attrs::new().family(Family::Name("ZgxStrikeEdge")),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    let glyph = run.glyphs.first().expect("the edge");
    let physical = glyph.physical((0., 0.), 1.);
    let image = SwashCache::new()
        .get_image_uncached(&mut fonts, physical.cache_key)
        .expect("an image");
    assert_eq!(image.content, SwashContent::Color, "drawn from its strike");
    let p = image.placement;
    let (w, h) = (p.width as usize, p.height as usize);
    let row = h / 2;
    let mut alphas: Vec<u8> = (0..w).map(|x| image.data[(row * w + x) * 4 + 3]).collect();
    // From the pen: columns left of it would be the bearing's (none here).
    assert_eq!(p.left, 0, "its bearing is 0 at {size} px");
    while alphas.last() == Some(&0) {
        alphas.pop();
    }
    alphas
}

#[test]
fn a_colour_strike_is_scaled_from_chromes_mipmap_level() {
    // Chrome 158's headless shell on Linux (CI's image), red over white, the
    // pen on a whole pixel: alpha 255 less the green it leaves. At 16 px
    // (0.16 of the strike, log2 2.64) Chrome halves the strike twice, at 33
    // px (log2 1.60) once; zgx halved it three times and twice (at 16 px
    // 255, 191, 87). Within a level of Chrome's: its alpha is read back
    // through blending over white.
    let found: Vec<_> = [
        (16., vec![255, 255, 39]),
        (33., vec![255, 255, 255, 255, 87]),
    ]
    .into_iter()
    .map(|(size, chrome)| (size, columns(size), chrome))
    .collect();
    for (size, zgx, chrome) in &found {
        let near =
            zgx.len() == chrome.len() && zgx.iter().zip(chrome).all(|(z, c)| z.abs_diff(*c) <= 1);
        assert!(near, "the edge's columns at {size} px: {found:?}");
    }
}
