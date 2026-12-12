//! A box whose edge lies between device pixels covers the pixel it
//! touches in part, on both sides, as Skia's coverage does: moved by a
//! fraction of a pixel, or scaled in a layer whose texels its edges fall
//! between. Its quad ended where the box does, so the far side's pixel,
//! its centre past that edge, was never drawn.
use zgx::{compose::prelude::*, widgets::Ui};
use zgx_gpu::GpuRenderer;

const W: f32 = 64.;

/// Row 30 of `shape` drawn alone on white at 1x.
fn row(shape: View) -> Vec<[u8; 3]> {
    let mut gpu = GpuRenderer::new(W as u32, W as u32).unwrap();
    gpu.set_scale_factor(1.);
    let mut ui = Ui::new(W, W);
    ui.scene.borrow_mut().set_pixel_scale(1.);
    ui.mount(div().w(W).h(W).bg(rgb(0xffffff)).child(shape));
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    (0..W as usize)
        .map(|x| {
            let at = (30 * W as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
        .collect()
}

/// About half red: the pixel a red edge halves.
fn half(p: [u8; 3]) -> bool {
    p[0] == 255 && (100..=160).contains(&p[1]) && p[1].abs_diff(p[2]) <= 2
}

/// A red box 40 across at x 10, rounded 4, moved half a pixel right: it
/// covers 10.5 to 50.5, so pixels 10 and 50 are half red, 11 and 49 whole.
#[test]
fn a_box_moved_half_a_pixel_covers_half_of_each_side_pixel() {
    let line = row(div()
        .absolute()
        .left(10.)
        .top(10.)
        .w(40.)
        .h(40.)
        .rounded(4.)
        .bg(rgb(0xff0000))
        .translate(0.5, 0.));
    let red = [255, 0, 0];
    let white = [255, 255, 255];
    assert_eq!(line[9], white, "{line:?}");
    assert!(half(line[10]), "pixel 10 is half covered: {line:?}");
    assert_eq!(line[11], red, "{line:?}");
    assert_eq!(line[49], red, "{line:?}");
    assert!(half(line[50]), "pixel 50 is half covered: {line:?}");
    assert_eq!(line[51], white, "{line:?}");
}

/// A red box 30 across at x 10, scaled by 1.25 from its top-left and
/// still (a layer at its scale, its texels on pixels): it covers 10 to
/// 47.5, so pixel 47 is half red.
#[test]
fn a_scaled_box_covers_half_of_the_pixel_its_edge_halves() {
    let line = row(div()
        .absolute()
        .left(10.)
        .top(10.)
        .w(30.)
        .h(30.)
        .bg(rgb(0xff0000))
        .rounded(4.)
        .transform_origin(0., 0.)
        .scale(1.25));
    let red = [255, 0, 0];
    let white = [255, 255, 255];
    assert_eq!(line[9], white, "{line:?}");
    assert_eq!(line[10], red, "{line:?}");
    assert_eq!(line[46], red, "{line:?}");
    assert!(half(line[47]), "pixel 47 is half covered: {line:?}");
    assert_eq!(line[48], white, "{line:?}");
}
