//! Synthetic bold is stroked for the text's size in device pixels, as
//! Chrome's Skia strokes it: the scale is in the text size it rasterizes at
//! (`SkScalerContextRec::useStrokeForFakeBold` takes 1/24 of it at 9 px to
//! 1/32 at 36). A glyph laid out at its CSS size and drawn at a scale
//! (`LayoutGlyph::physical`) took the size before the scale, so at 2x its
//! bold had 5% more ink than Chrome's.
#![cfg(all(unix, not(target_vendor = "apple")))]
use cosmic_text::{
    Attrs, Buffer, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent,
    Weight, fontdb,
};

/// On Linux "S" in Geist Single (one face, so bold is synthetic) at 14 px and
/// 2x has Chrome's ink: Chrome 158's headless shell drew it in CI's Linux
/// image (text_synthetic) with 168.8 pixels' coverage. Stroked as 14 px
/// text rather than as the 28 px it is drawn at, zgx's had 178.7, 6% more.
#[test]
fn bold_at_2x_is_stroked_for_its_size_in_device_pixels() {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/GeistSingle-subset.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(14., 20.));
    buffer.set_size(Some(200.), Some(100.));
    let attrs = Attrs::new()
        .family(Family::Name("Geist Single"))
        .weight(Weight(700));
    buffer.set_text("S", &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    let key = run.glyphs[0].physical((0., 0.), 2.).cache_key;
    assert!(key.flags.contains(CacheKeyFlags::FAKE_BOLD));
    // As zgx-gpu keys the glyphs it draws itself (`styled_glyphs`).
    assert_eq!(run.glyphs[0].key_flags(2.), key.flags);
    let image = SwashCache::new()
        .get_image_uncached(&mut fonts, key)
        .expect("an image");
    assert_eq!(image.content, SwashContent::Mask);
    let coverage = image.data.iter().map(|&a| f32::from(a)).sum::<f32>() / 255.;
    assert!(
        (coverage - 168.8).abs() < 2.,
        "the bold S's coverage at 2x is {coverage:.1} pixels, Chrome's 168.8"
    );
}
