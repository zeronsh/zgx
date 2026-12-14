//! Bold asked of a face with only a regular (Arial Unicode MS) is
//! synthesized as Chrome does on macOS: Skia strokes each outline by its
//! size times 1/24 at 9 px to 1/32 at 36, in a line between
//! (`SkScalerContextRec::useStrokeForFakeBold`), so each stem grows by that
//! width, half on each side, where it was, and the advances stay. zgx drew
//! weight 700 there as 400. Chrome fills the stroked path with Skia, with
//! none of font smoothing's thickening, where Core Text draws the regular.
//!
//! On Linux, by Blink's rules there (fontconfig's faces: DejaVu Sans, and
//! Droid Sans Fallback with a regular alone, as CI's image has them): a
//! family's own face is emboldened only past 200 more than its weight, a
//! fallback's from 600 when it isn't bold, and the stroke follows the size
//! after the scale, which Blink zooms the font by.
use zgx::compose::prelude::*;
use zgx::scene::Color;
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const FACE: &str = "Arial Unicode MS";
const SCALE: f32 = 2.;
const SIZE: f32 = 16.;

/// "ll" in `FACE` at `weight`, black on white at 2x: each stem's coverage
/// across the row through its middle, in device pixels, and its centre.
fn stems(weight: u16) -> Vec<(f32, f32)> {
    stems_of(FACE, "ll", weight, SIZE, SCALE)
}

/// `text` in `family` at `weight` and `size`, black on white at `scale`:
/// each stem's coverage across the row through its middle, in device
/// pixels, and its centre.
fn stems_of(
    family: &'static str,
    text_: &'static str,
    weight: u16,
    size: f32,
    scale: f32,
) -> Vec<(f32, f32)> {
    let (w, h) = (40., 30.);
    let (dw, dh) = ((w * scale) as u32, (h * scale) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let _handle = ui.mount(
        div().w(w).h(h).bg(Color(255, 255, 255, 255)).child(
            text(text_)
                .absolute()
                .left(8.)
                .top(4.)
                .font_family(family)
                .font_weight(weight)
                .text_size(size)
                .text_color(Color(0, 0, 0, 255)),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    // The row through the stems' middle: the lowest of the rows with ink,
    // up by half their height.
    let ink = |x: u32, y: u32| 1. - f32::from(pixels[((y * dw + x) * 4) as usize]) / 255.;
    let rows: Vec<u32> = (0..dh)
        .filter(|&y| (0..dw).any(|x| ink(x, y) > 0.5))
        .collect();
    let y = (rows[0] + rows[rows.len() - 1]) / 2;
    let mut found = Vec::new();
    let mut x = 0;
    while x < dw {
        if ink(x, y) > 0.01 {
            let (mut sum, mut moment) = (0., 0.);
            while x < dw && ink(x, y) > 0.01 {
                sum += ink(x, y);
                moment += ink(x, y) * (x as f32 + 0.5);
                x += 1;
            }
            found.push((sum, moment / sum));
        }
        x += 1;
    }
    found
}

#[test]
fn bold_of_a_regular_face_is_stroked_as_chrome_strokes_it() {
    if !cosmic_text::FontSystem::new()
        .db()
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name == FACE))
    {
        return;
    }
    let regular = stems(400);
    let bold = stems(700);
    assert_eq!(regular.len(), 2, "two stems: {regular:?}");
    assert_eq!(bold.len(), 2, "two stems: {bold:?}");
    // The stroke's width at 16 px at 2x: Skia's at 32 px, the size after
    // the scale, as Blink zooms the font by it (1.05 device pixels; 1.25 at
    // the size before it). On macOS less the thickening font smoothing gives
    // the regular, Core Text's drawing (0.0058 of the size in device pixels
    // each side, for black): Chrome fills the bold's stroked path itself,
    // with none.
    let size = SIZE * SCALE;
    let t = ((size - 9.) / 27.).clamp(0., 1.);
    let stroke = size * (1. / 24. + t * (1. / 32. - 1. / 24.));
    let smoothing = if cfg!(target_os = "macos") {
        2. * 0.0058 * size
    } else {
        0.
    };
    let wider = stroke - smoothing;
    for ((width, centre), (bold_width, bold_centre)) in regular.iter().zip(&bold) {
        assert!(
            (bold_width - width - wider).abs() < 0.1,
            "a stem {width:.2} device pixels wide at 400 is {bold_width:.2} at 700, \
             {wider:.2} wider in Chrome"
        );
        assert!(
            (bold_centre - centre).abs() < 0.15,
            "centred where it was: {centre:.2} at 400, {bold_centre:.2} at 700"
        );
    }
}

/// A synthetic bold glyph is filled as Chrome fills it on macOS: Skia's
/// analytic coverage of its stroked outline (`aaa`), not zeno's, with
/// neither font smoothing's dilation nor a mask gamma. Chrome 158 drew
/// Geist Single's "4" at 24 px, 700, at 1x (text_synthetic's "Bold 24")
/// with 64 along its bar's top row and 192 along its bottom, where the bar
/// is alone; zeno's were 38 and 186.
#[test]
#[cfg(target_os = "macos")]
fn a_synthetic_bold_glyph_is_filled_as_skia_fills_it() {
    use cosmic_text::{
        Attrs, Buffer, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
        fontdb,
    };
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/GeistSingle-subset.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(24., 32.));
    buffer.set_size(Some(200.), Some(100.));
    let attrs = Attrs::new()
        .family(Family::Name("Geist Single"))
        .weight(Weight(700));
    buffer.set_text("4", &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    let mut key = run.glyphs[0].physical((0., 0.), 1.).cache_key;
    assert!(key.flags.contains(CacheKeyFlags::FAKE_BOLD));
    // From its unhinted outline, as Chrome strokes Core Text's path.
    key.flags |= CacheKeyFlags::DISABLE_HINTING;
    let image = SwashCache::new()
        .get_image_uncached(&mut fonts, key)
        .expect("an image");
    let rows: Vec<&[u8]> = image
        .data
        .chunks_exact(image.placement.width as usize)
        .collect();
    // The bar: the rows whole across the most columns.
    let whole = |row: &[u8]| row.iter().filter(|&&a| a == 255).count();
    let most = rows.iter().map(|row| whole(row)).max().unwrap_or(0);
    let bar: Vec<usize> = (0..rows.len())
        .filter(|&y| whole(rows[y]) == most)
        .collect();
    let (above, below) = (rows[bar[0] - 1], rows[bar[bar.len() - 1] + 1]);
    let count = |row: &[u8], a: u8| row.iter().filter(|&&b| b == a).count();
    assert!(
        count(above, 64) >= 4 && count(below, 192) >= 8,
        "the bar's edges are Chrome's 64 and 192: {above:?} above it, {below:?} below"
    );
}

/// The families of the installed faces that have `c`.
#[cfg(not(any(target_vendor = "apple", windows)))]
fn families_with(c: char) -> Vec<String> {
    let mut fonts = cosmic_text::FontSystem::new();
    let faces: Vec<_> = fonts
        .db()
        .faces()
        .map(|face| (face.id, face.families.first().map(|(name, _)| name.clone())))
        .collect();
    let mut found = Vec::new();
    for (id, family) in faces {
        let has = fonts
            .get_font(id, cosmic_text::Weight::NORMAL)
            .is_some_and(|font| font.as_swash().charmap().map(c) != 0);
        if has && let Some(family) = family {
            found.push(family);
        }
    }
    found
}

/// Skia's stroke for synthetic bold at `size` pixels, as Skia is given it.
#[cfg(not(any(target_vendor = "apple", windows)))]
fn stroke(size: f32) -> f32 {
    let t = ((size - 9.) / 27.).clamp(0., 1.);
    size * (1. / 24. + t * (1. / 32. - 1. / 24.))
}

/// Each stem of `bold` against `regular`'s, `grown` device pixels wider.
#[cfg(not(any(target_vendor = "apple", windows)))]
fn grown_by(regular: &[(f32, f32)], bold: &[(f32, f32)], grown: f32, what: &str) {
    assert_eq!(
        regular.len(),
        bold.len(),
        "{what}: stems {regular:?} and {bold:?}"
    );
    assert!(!regular.is_empty(), "{what}: no stems");
    for ((width, _), (bold_width, _)) in regular.iter().zip(bold) {
        assert!(
            (bold_width - width - grown).abs() < 0.12,
            "{what}: a stem {width:.2} device pixels wide is {bold_width:.2}, \
             {grown:.2} wider in Chrome"
        );
    }
}

#[test]
#[cfg(not(any(target_vendor = "apple", windows)))]
fn bold_on_linux_follows_blinks_rules_there() {
    const CJK: &str = "Droid Sans Fallback";
    const LATIN: &str = "DejaVu Sans";
    // As CI's image has it: Droid Sans Fallback the only face with the
    // character (another, with a bold of its own, would be the fallback).
    let with = families_with('丨');
    if with.is_empty()
        || with.iter().any(|family| family != CJK)
        || families_with('l').iter().all(|f| f != LATIN)
    {
        return;
    }
    // 12 px at 3x: Skia is given 36 px, where the stroke is 1.13 device
    // pixels; 1.46 at the size before the scale.
    let (size, scale) = (12., 3.);
    let grown = stroke(size * scale);
    // "丨" (one vertical stroke), which DejaVu Sans hasn't, in Droid Sans
    // Fallback's regular as its own family's face: 600 stays regular (not
    // past 400 + 200), 700 is emboldened.
    let own = |weight| stems_of(CJK, "丨", weight, size, scale);
    let regular = own(400);
    grown_by(&regular, &own(600), 0., "600 of its own regular");
    grown_by(&regular, &own(700), grown, "700 of its own regular");
    // As a fallback from DejaVu Sans: emboldened from 600, not at 500.
    let fallback = |weight| stems_of(LATIN, "丨", weight, size, scale);
    grown_by(&regular, &fallback(500), 0., "a fallback's at 500");
    grown_by(&regular, &fallback(600), grown, "a fallback's at 600");
}
