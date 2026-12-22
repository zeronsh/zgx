//! On Windows a glyph is DirectWrite's (`direct_write_glyph`), as Chrome
//! draws Windows text: unhinted, it matches swash's of the same outline at
//! the subpixel offsets text uses (as heavy within 5%, placed alike within
//! an eighth of a pixel past where DirectWrite's ClearType puts an offset:
//! down to a sixth of a pixel, so a quarter is drawn a sixth along, as
//! Chrome's is), and text's glyphs (`text::glyph_image`) are
//! DirectWrite's, given Chrome's contrast for their colour.
use cosmic_text::{CacheKey, CacheKeyFlags, FontSystem, SwashCache, SwashImage, fontdb};
use zgx_gpu::text::ChromeText;

const DEJAVU: &[u8] = include_bytes!("../../../comparisons/fonts/DejaVuSans.ttf");
const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

/// `image`'s coverage on a canvas whose top-left is (`left`, `top`) from
/// the pen (y up), `width` by `height`.
fn on_canvas(image: &SwashImage, left: i32, top: i32, width: usize, height: usize) -> Vec<f32> {
    let mut canvas = vec![0f32; width * height];
    let p = image.placement;
    for row in 0..p.height as usize {
        for column in 0..p.width as usize {
            let x = (p.left - left) as usize + column;
            let y = (top - p.top) as usize + row;
            canvas[y * width + x] = f32::from(image.data[row * p.width as usize + column]) / 255.;
        }
    }
    canvas
}

/// `a` and `b` on one canvas: the ink of each and how far apart their
/// centres are, in pixels.
fn compare(a: &SwashImage, b: &SwashImage) -> (f32, f32, f32) {
    let (p, q) = (a.placement, b.placement);
    let left = p.left.min(q.left);
    let top = p.top.max(q.top);
    let right = (p.left + p.width as i32).max(q.left + q.width as i32);
    let bottom = (p.top - p.height as i32).min(q.top - q.height as i32);
    let (width, height) = ((right - left) as usize, (top - bottom) as usize);
    let (a, b) = (
        on_canvas(a, left, top, width, height),
        on_canvas(b, left, top, width, height),
    );
    let centre = |mask: &[f32]| {
        let (mut x, mut y, mut total) = (0., 0., 0.);
        for (at, coverage) in mask.iter().enumerate() {
            x += coverage * (at % width) as f32;
            y += coverage * (at / width) as f32;
            total += coverage;
        }
        (x / total, y / total, total)
    };
    let ((ax, ay, ink_a), (bx, by, ink_b)) = (centre(&a), centre(&b));
    (ink_a, ink_b, ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt())
}

#[test]
fn direct_writes_glyphs_match_swashs_unhinted() {
    let mut db = fontdb::Database::new();
    db.load_font_data(DEJAVU.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("DejaVu Sans").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut swash = SwashCache::new();
    for size in [18., 24., 48.] {
        for x in [0., 0.25, 0.5] {
            for c in ['a', 'g', 'W', '8', '@'] {
                let (key, _, _) = CacheKey::new(
                    id,
                    charmap.map(c),
                    size,
                    (x, 0.),
                    fontdb::Weight::NORMAL,
                    0,
                    CacheKeyFlags::DISABLE_HINTING,
                );
                let what = format!("{c:?} at {size} px, x + {x}");
                let theirs = swash
                    .get_image_uncached(&mut fonts, key)
                    .expect("swash draws it");
                let ours =
                    zgx_gpu::direct_write_glyph(&mut fonts, key).expect("DirectWrite draws it");
                let (ink, ours_ink, shift) = compare(&theirs, &ours);
                assert!(ink > 1., "{what}: swash drew nothing");
                let weight = (ours_ink - ink).abs() / ink;
                assert!(weight < 0.05, "{what}: ink {ours_ink:.1} against {ink:.1}");
                let sixths = x - (x * 6.).floor() / 6.;
                // (DejaVu's `g` at 24 px lies 0.11 px from swash's at
                // every offset; the rest within 0.06 but for the sixth.)
                assert!(shift < 0.125 + sixths, "{what}: {shift:.2} px from swash's");
            }
        }
    }
}

/// Text's glyphs are DirectWrite's, hinted as Chrome asks (its grid fitting
/// on), given Chrome's contrast for their colour, black's and white's; a
/// glyph a quarter pixel along has its ink a quarter pixel along.
#[test]
fn texts_glyphs_are_direct_writes() {
    let mut db = fontdb::Database::new();
    db.load_font_data(GEIST.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("Geist").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut swash = SwashCache::new();
    let white = zgx_gpu::text::smoothing(zgx::scene::Color(255, 255, 255, 255));
    let black = zgx_gpu::text::smoothing(zgx::scene::Color(0, 0, 0, 255));
    for size in [12., 13., 26.] {
        for c in "Retained views hold".chars().filter(|c| *c != ' ') {
            let key = |x: f32| {
                CacheKey::new(
                    id,
                    charmap.map(c),
                    size,
                    (x, 0.),
                    fontdb::Weight::NORMAL,
                    0,
                    CacheKeyFlags::empty(),
                )
                .0
            };
            let what = format!("{c:?} at {size} px");
            let theirs =
                zgx_gpu::direct_write_glyph(&mut fonts, key(0.)).expect("DirectWrite draws it");
            let at = |p: cosmic_text::Placement| (p.left, p.top, p.width, p.height);
            for level in [black, white] {
                let ours = zgx_gpu::text::smoothed(key(0.), level);
                let ours = zgx_gpu::text::glyph_image(&mut swash, &mut fonts, ours).expect("drawn");
                let contrasted: Vec<u8> = (theirs.data.iter())
                    .map(|&a| zgx_gpu::text::chrome_contrast(a, level, ChromeText::Windows))
                    .collect();
                assert_eq!(
                    (at(ours.placement), &ours.data),
                    (at(theirs.placement), &contrasted),
                    "{what} at level {level}"
                );
            }
            let along = zgx_gpu::direct_write_glyph(&mut fonts, key(0.25)).expect("drawn");
            let (_, _, shift) = compare(&theirs, &along);
            assert!(
                (shift - 0.25).abs() < 0.1,
                "{what}: a quarter pixel along moved its ink {shift:.2} px"
            );
        }
    }
}

/// A glyph bold is asked of a face without one is drawn as Skia draws it:
/// its outline stroked and filled (swash's, stroked alike), not through
/// DirectWrite, which drew it as the face has it, not emboldened.
#[test]
fn a_synthetic_bold_glyph_is_swashs_stroked_outline() {
    let mut db = fontdb::Database::new();
    db.load_font_data(DEJAVU.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("DejaVu Sans").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let glyph = font.as_swash().charmap().map('H');
    let mut swash = SwashCache::new();
    let black = zgx_gpu::text::smoothing(zgx::scene::Color(0, 0, 0, 255));
    let key = |flags| {
        let key = CacheKey::new(id, glyph, 24., (0., 0.), fontdb::Weight::NORMAL, 0, flags).0;
        zgx_gpu::text::smoothed(key, black)
    };
    let bold = key(CacheKeyFlags::FAKE_BOLD);
    let ours = zgx_gpu::text::glyph_image(&mut swash, &mut fonts, bold).expect("drawn");
    let stroked = swash
        .get_image_uncached(&mut fonts, bold)
        .expect("swash draws it");
    let contrasted: Vec<u8> = (stroked.data.iter())
        .map(|&a| zgx_gpu::text::chrome_contrast(a, black, ChromeText::Windows))
        .collect();
    let at = |p: cosmic_text::Placement| (p.left, p.top, p.width, p.height);
    assert_eq!(
        (at(ours.placement), &ours.data),
        (at(stroked.placement), &contrasted),
        "swash's stroked outline, given Chrome's contrast"
    );
    let ink = |image: &SwashImage| image.data.iter().map(|&a| u32::from(a)).sum::<u32>();
    let plain = zgx_gpu::direct_write_glyph(&mut fonts, key(CacheKeyFlags::empty()))
        .expect("DirectWrite draws it");
    assert!(
        ink(&stroked) > ink(&plain) * 11 / 10,
        "emboldened: {} against {}",
        ink(&stroked),
        ink(&plain)
    );
}
