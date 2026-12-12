//! Bold asked of a face with only a regular (Arial Unicode MS) is
//! synthesized as Chrome does on macOS: Skia strokes each outline by its
//! size times 1/24 at 9 px to 1/32 at 36, in a line between
//! (`SkScalerContextRec::useStrokeForFakeBold`), so each stem grows by that
//! width, half on each side, where it was, and the advances stay. zgx drew
//! weight 700 there as 400.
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
    let (w, h) = (40., 30.);
    let (dw, dh) = ((w * SCALE) as u32, (h * SCALE) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(SCALE);
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(SCALE);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let _handle = ui.mount(
        div().w(w).h(h).bg(Color(255, 255, 255, 255)).child(
            text("ll")
                .absolute()
                .left(8.)
                .top(4.)
                .font_family(FACE)
                .font_weight(weight)
                .text_size(SIZE)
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
    // The stroke's width at 16 px, at 2x.
    let t = (SIZE - 9.) / 27.;
    let stroke = SIZE * (1. / 24. + t * (1. / 32. - 1. / 24.)) * SCALE;
    for ((width, centre), (bold_width, bold_centre)) in regular.iter().zip(&bold) {
        assert!(
            (bold_width - width - stroke).abs() < 0.2,
            "a stem {width:.2} device pixels wide at 400 is {bold_width:.2} at 700, \
             {stroke:.2} wider in Chrome"
        );
        assert!(
            (bold_centre - centre).abs() < 0.15,
            "centred where it was: {centre:.2} at 400, {bold_centre:.2} at 700"
        );
    }
}

/// A synthetic bold glyph under a transform (a turned or scaled text's,
/// drawn in device space) is stroked as it is upright: Skia strokes it in
/// the glyph's own space before the matrix takes it. Turned a quarter, it
/// is as heavy as upright and gains what upright bold gains, its width the
/// upright's height; scaled twice, it is four times as heavy. zgx drew it
/// at the regular weight. (Windows draws turned text through DirectWrite.)
#[cfg(not(target_os = "windows"))]
#[test]
fn bold_under_a_transform_is_stroked_as_upright() {
    use cosmic_text::{CacheKey, CacheKeyFlags, FontSystem, SwashCache, SwashImage, fontdb};
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("../../../comparisons/fonts/DejaVuSans.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("DejaVu Sans").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let glyph = font.as_swash().charmap().map('l');
    let key = |flags: CacheKeyFlags| {
        let flags = flags | CacheKeyFlags::DISABLE_HINTING;
        CacheKey::new(id, glyph, SIZE, (0., 0.), fontdb::Weight::NORMAL, 0, flags).0
    };
    let regular = key(CacheKeyFlags::empty());
    let bold = key(CacheKeyFlags::FAKE_BOLD.with_fake_bold_level(SIZE));
    let ink = |image: &SwashImage| image.data.iter().map(|&a| f32::from(a)).sum::<f32>() / 255.;
    let mut swash = SwashCache::new();
    let mut upright = |key| swash.get_image_uncached(&mut fonts, key).expect("drawn");
    let (upright_regular, upright_bold) = (upright(regular), upright(bold));
    let mut turned = |key, matrix| {
        zgx_gpu::text::glyph_image_transformed(&mut swash, &mut fonts, key, matrix, (0., 0.))
            .expect("drawn")
    };
    // A quarter turn clockwise on screen (y down).
    let quarter = [0., 1., -1., 0.];
    let (turned_regular, turned_bold) = (turned(regular, quarter), turned(bold, quarter));
    let gained = ink(&upright_bold) - ink(&upright_regular);
    assert!(gained > 1., "upright bold gains ink: {gained:.2} pixels");
    let turned_gained = ink(&turned_bold) - ink(&turned_regular);
    assert!(
        (turned_gained - gained).abs() < 0.1 * gained,
        "turned a quarter, bold gains {turned_gained:.2} pixels of ink, {gained:.2} upright"
    );
    assert!(
        (ink(&turned_bold) / ink(&upright_bold) - 1.).abs() < 0.03,
        "turned a quarter, bold is as heavy: {:.2} pixels of ink, {:.2} upright",
        ink(&turned_bold),
        ink(&upright_bold)
    );
    assert!(
        turned_bold
            .placement
            .width
            .abs_diff(upright_bold.placement.height)
            <= 1,
        "turned a quarter, bold is as wide as it is tall upright: {} and {}",
        turned_bold.placement.width,
        upright_bold.placement.height
    );
    // Scaled twice: its stroke too, as the glyph's own.
    let doubled = turned(bold, [2., 0., 0., 2.]);
    assert!(
        (ink(&doubled) / (4. * ink(&upright_bold)) - 1.).abs() < 0.04,
        "scaled twice, bold is four times as heavy: {:.2} pixels of ink, {:.2} upright",
        ink(&doubled),
        ink(&upright_bold)
    );
}
