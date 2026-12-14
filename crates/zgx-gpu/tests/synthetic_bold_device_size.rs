//! Synthetic bold is stroked by its share of the size at the device's
//! scale, as Chrome strokes it: Blink lays the page out at the device's
//! scale (zoom for device scale factor), so Skia's text size for a 14 px
//! font at 2x is 28 px, stroked by 28 px's share (1/24 at 9 px to 1/32 at
//! 36). Each stem's growth against Chrome's own, at three sizes and two
//! scales: the share at the size before the scale grew a 24 px stem 1.78
//! device pixels at 2x, where Chrome's grows 1.48.
//!
//! Synthetic bold of synthetic italic is stroked after the slant, as Skia
//! strokes the outline its scaler gave, already slanted
//! (`SkScalerContext::internalGetPath`): a slanted stem grows by the stroke
//! across it, so a row through it by the stroke over the slant's cosine.
//! Emboldened before the slant, zgx's 24 px stems grew 1.32 device pixels
//! along a row at 2x, where Chrome's grow 1.56.
#![cfg(not(target_os = "macos"))]
use zgx::compose::prelude::*;
use zgx::scene::Color;
use zgx::widgets::Ui;
use zgx_gpu::{GpuRenderer, text::FontData};

/// A family of one regular face: bold asked of it is synthetic.
const GEIST_SINGLE: &[u8] = include_bytes!("fonts/GeistSingle-subset.ttf");

/// How much wider an "l" at 700 is than at 400 across the row through its
/// middle, in device pixels, in Chrome 158 headless on Linux (CI's image):
/// size, scale, growth.
const CHROME: [(f32, f32, f32); 6] = [
    (14., 1.5, 0.820),
    (14., 2., 0.961),
    (24., 1.5, 1.114),
    (24., 2., 1.482),
    (36., 1.5, 1.698),
    (36., 2., 2.251),
];

/// As `CHROME`, of an "l" in synthetic italic too.
const CHROME_ITALIC: [(f32, f32, f32); 9] = [
    (14., 1., 0.549),
    (24., 1., 0.890),
    (36., 1., 1.145),
    (14., 1.5, 0.843),
    (24., 1.5, 1.145),
    (36., 1.5, 1.729),
    (14., 2., 0.992),
    (24., 2., 1.557),
    (36., 2., 2.314),
];

/// An "l" in the fixture face at `size` and `weight`, `italic` or not,
/// black on white at `scale`: its ink across the row through its middle, in
/// device pixels.
fn stem(size: f32, weight: u16, italic: bool, scale: f32) -> f32 {
    let (w, h) = (60., 60.);
    let (dw, dh) = ((w * scale) as u32, (h * scale) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    FontData::new(GEIST_SINGLE.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let family = {
        let fonts = gpu.text_system();
        let fonts = fonts.borrow();
        let face = fonts
            .db()
            .faces()
            .find(|face| face.families.iter().any(|(name, _)| name.contains("Geist")))
            .expect("the fixture face");
        face.families[0].0.clone()
    };
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let _handle = ui.mount(
        div().w(w).h(h).bg(Color(255, 255, 255, 255)).child(
            text("l")
                .absolute()
                .left(10.)
                .top(5.)
                .font_family(family)
                .font_weight(weight)
                .italic(italic)
                .text_size(size)
                .text_color(Color(0, 0, 0, 255)),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let ink = |x: u32, y: u32| 1. - f32::from(pixels[((y * dw + x) * 4) as usize]) / 255.;
    let rows: Vec<u32> = (0..dh)
        .filter(|&y| (0..dw).any(|x| ink(x, y) > 0.5))
        .collect();
    assert!(
        !rows.is_empty(),
        "an l drawn at {size} px, {weight}, {scale}x"
    );
    let y = (rows[0] + rows[rows.len() - 1]) / 2;
    (0..dw).map(|x| ink(x, y)).sum()
}

#[test]
fn synthetic_bold_is_stroked_by_its_share_of_the_size_at_the_devices_scale() {
    for (size, scale, chrome) in CHROME {
        let growth = stem(size, 700, false, scale) - stem(size, 400, false, scale);
        assert!(
            (growth - chrome).abs() < 0.15,
            "an l at {size} px, {scale}x grows {growth:.3} device pixels at 700, \
             {chrome:.3} in Chrome"
        );
    }
}

#[test]
fn synthetic_bold_of_synthetic_italic_is_stroked_after_the_slant() {
    for (size, scale, chrome) in CHROME_ITALIC {
        let growth = stem(size, 700, true, scale) - stem(size, 400, true, scale);
        assert!(
            (growth - chrome).abs() < 0.1,
            "an italic l at {size} px, {scale}x grows {growth:.3} device pixels at 700, \
             {chrome:.3} in Chrome"
        );
    }
}
