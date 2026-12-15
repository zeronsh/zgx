//! A text's shadow is its glyphs again, moved by its offset from where the
//! glyphs are placed: a centred or right-aligned text's shadow lies under
//! its glyphs, not at its box's left, and at a fractional scale it is moved
//! from the glyphs' own pixel, not its box's rounded edge.
use zgx::{compose::prelude::*, scene::Color, text_layout::TextAlign, widgets::Ui};
use zgx_gpu::GpuRenderer;

/// How far right of a 30 px "Hard"'s black ink, in device pixels, its red
/// shadow `(x, 40, blur)` lies at `scale`: the text left at 10.8 (past the
/// middle between device pixels at 1x and 1.25x) in a box 300 wide, aligned
/// `align`. Each ink's middle is its columns weighed by coverage; the
/// shadow is 40 down, clear of the glyphs, so both are whole.
fn shadow_right(scale: f32, align: TextAlign, x: f32, blur: f32) -> f32 {
    let (w, h) = (320., 100.);
    let (dw, dh) = ((w * scale) as u32, (h * scale) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    ui.mount(
        div().w(w).h(h).bg(Color(255, 255, 255, 255)).child(
            text("Hard")
                .absolute()
                .left(10.8)
                .top(4.)
                .w(300.)
                .text_size(30.)
                .text_align(align)
                .text_color(Color(0, 0, 0, 255))
                .text_shadow(x, 40., blur, Color(255, 0, 0, 255)),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let (mut dark, mut red) = ((0., 0.), (0., 0.));
    for py in 0..dh {
        for px in 0..dw {
            let p = &pixels[((py * dw + px) * 4) as usize..][..3];
            let column = px as f32 + 0.5;
            // Black over white lowers red; red over white keeps it.
            let (r, g) = (255. - f32::from(p[0]), 255. - f32::from(p[1]));
            let (ink, shadow) = (r, g - r);
            dark = (dark.0 + column * ink, dark.1 + ink);
            red = (red.0 + column * shadow, red.1 + shadow);
        }
    }
    assert!(dark.1 > 1000. && red.1 > 1000., "drawn: {dark:?} {red:?}");
    red.0 / red.1 - dark.0 / dark.1
}

/// The cases, aligned each of `aligns` and sharp or blurred, whose shadow
/// at `scale` lies outside `within` of its glyphs: (align, blur, how far).
fn off(
    scale: f32,
    aligns: &[TextAlign],
    x: f32,
    within: std::ops::Range<f32>,
) -> Vec<(TextAlign, f32, f32)> {
    let cases = aligns.iter().flat_map(|&align| [(align, 0.), (align, 4.)]);
    cases
        .map(|(align, blur)| (align, blur, shadow_right(scale, align, x, blur)))
        .filter(|(_, _, right)| !within.contains(right))
        .collect()
}

#[test]
fn an_aligned_texts_shadow_lies_under_its_glyphs() {
    let aligns = [TextAlign::Left, TextAlign::Center, TextAlign::Right];
    let off = off(1., &aligns, 3., 2.8..3.2);
    assert!(
        off.is_empty(),
        "(align, blur, px right of its glyphs): {off:?}"
    );
}

#[test]
fn at_a_fractional_scale_a_shadow_moves_from_its_glyphs_pixel() {
    // At 1.25x a 2 px offset is 2.5 device pixels, which Chrome draws its
    // shadow along; moved on whole pixels, it is 2 or 3 along, not more.
    let off = off(1.25, &[TextAlign::Left, TextAlign::Center], 2., 1.9..3.1);
    assert!(
        off.is_empty(),
        "(align, blur, px right of its glyphs): {off:?}"
    );
}

/// Chrome 158's shadows on Linux (headless shell, greyscale text, this
/// test's "Hard"): (scale, x offset, blur, device px right of its glyphs).
/// A shadow lies its offset times the scale from its glyphs, a fraction of
/// a pixel included: its glyphs are drawn again at their own quarters.
const CHROME: [(f32, f32, f32, f32); 12] = [
    (1.25, 1., 0., 1.269),
    (1.25, 1., 4., 1.263),
    (1.25, 3., 0., 3.767),
    (1.25, 3., 4., 3.754),
    (1.5, 1., 0., 1.541),
    (1.5, 1., 4., 1.522),
    (1.5, 2., 0., 3.040),
    (1.5, 2., 4., 3.052),
    (1.5, 3., 0., 4.541),
    (1.5, 3., 4., 4.522),
    (2., 1., 0., 2.029),
    (2., 1., 4., 1.998),
];

#[test]
fn a_shadow_lies_a_fraction_of_a_pixel_off_as_chromes() {
    let off: Vec<_> = CHROME
        .iter()
        .map(|&(scale, x, blur, chrome)| {
            let right = shadow_right(scale, TextAlign::Left, x, blur);
            (scale, x, blur, right, chrome)
        })
        .filter(|&(.., right, chrome)| (right - chrome).abs() > 0.15)
        .collect();
    assert!(off.is_empty(), "(scale, x, blur, zgx, Chrome): {off:?}");
}
