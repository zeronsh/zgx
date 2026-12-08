//! Corners fitted as CSS fits them: where a side's two radii overflow it,
//! all are scaled by one factor, the least of a side's length over its two
//! radii, so one may reach past the box's middle (a dome: 100 by 60 rounded
//! 60 on top draws 50 there, as Chrome does, not 30). Such boxes draw with
//! the corners module, on macOS with Metal directly too; the rest as they
//! did. Clips hold each corner to half the box.
use zgx::compose::prelude::*;
use zgx::decoration::Corners;
use zgx::scene::{Color, Insets, Rect};
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const W: f32 = 240.;
const H: f32 = 120.;
const BLUE: Color = Color(37, 99, 235, 255);

fn shape(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> View {
    div()
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .h(h)
        .bg(BLUE)
        .rounded_corners(Corners {
            top_left: r[0],
            top_right: r[1],
            bottom_right: r[2],
            bottom_left: r[3],
        })
}

/// The frame, RGBA, at 1x; drawn twice, so a module compiled off the first
/// frame draws the second.
fn frame() -> Vec<u8> {
    let mut gpu = GpuRenderer::new(W as u32, H as u32).expect("a GPU adapter");
    let mut ui = Ui::new(W, H);
    let _handle = ui.mount(
        div()
            .w(W)
            .h(H)
            .bg(Color(255, 255, 255, 255))
            // A dome: 60 on top of a box 60 high, fitted to 50.
            .child(shape(10., 10., 100., 60., [60., 60., 0., 0.]))
            // A leaf: opposite corners overlapping, as they stand.
            .child(shape(130., 10., 100., 100., [80., 10., 80., 10.])),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    for _ in 0..50 {
        gpu.render(&ui.scene.borrow(), &[Rect::new(0., 0., W, H)])
            .unwrap();
    }
    // On macOS a frame holding such a box stays on the direct Metal path,
    // with the corners module's pipeline compiled for it.
    #[cfg(target_os = "macos")]
    {
        let direct = gpu.debug_metal_frames();
        gpu.render(&ui.scene.borrow(), &[Rect::new(0., 0., W, H)])
            .unwrap();
        assert_eq!(
            gpu.debug_metal_frames(),
            direct + 1,
            "drawn with Metal directly"
        );
    }
    gpu.readback().unwrap()
}

/// A box whose corners stay within half of it draws with Metal directly,
/// as before.
#[cfg(target_os = "macos")]
#[test]
fn corners_within_the_middle_keep_the_direct_metal_path() {
    let mut gpu = GpuRenderer::new(W as u32, H as u32).expect("a GPU adapter");
    let mut ui = Ui::new(W, H);
    let _handle = ui.mount(
        div()
            .w(W)
            .h(H)
            .child(shape(10., 10., 100., 60., [20., 4., 20., 4.])),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let direct = gpu.debug_metal_frames();
    gpu.render(&ui.scene.borrow(), &[Rect::new(0., 0., W, H)])
        .unwrap();
    assert_eq!(
        gpu.debug_metal_frames(),
        direct + 1,
        "drawn with Metal directly"
    );
}

fn blue(pixels: &[u8], x: f32, y: f32) -> bool {
    let at = ((y as usize) * W as usize + x as usize) * 4;
    pixels[at + 2] > 200 && pixels[at] < 100
}

#[test]
fn corners_reach_past_the_middle_as_css_fits_them() {
    let pixels = frame();
    // Direct3D 11 (`ZGX_D3D11`) draws the corners module's boxes circular,
    // each corner held to half the box, and records them left out
    // (`d3d11_left_out`): no curve past the middle to hold there.
    #[cfg(d3d11)]
    if GpuRenderer::debug_d3d11_left_out().contains(&"continuous corners (drawn circular)") {
        eprintln!("skipped: Direct3D 11 holds corners to half the box (d3d11_left_out)");
        return;
    }
    // The dome's top-left corner, centred (60, 60) at 50: (20, 20) is 56
    // from it, outside (held to 30, centred (40, 40), it was inside).
    assert!(!blue(&pixels, 20., 20.), "outside the dome's curve");
    assert!(blue(&pixels, 15., 50.), "inside it, 45 from the centre");
    assert!(blue(&pixels, 60., 12.), "its top, the middle");
    // The bottom corners are square.
    assert!(blue(&pixels, 10., 69.) && blue(&pixels, 109., 69.));
    // The leaf's top-left corner, centred (210, 90) at 80: (150, 30) is 85
    // from it, outside (held to 50, it was inside).
    assert!(!blue(&pixels, 150., 30.), "outside the leaf's curve");
    assert!(blue(&pixels, 180., 60.), "the leaf's middle");
    // Its small corners, 10: (227, 13) is past the top-right's curve.
    assert!(!blue(&pixels, 228., 11.), "outside the small corner");
    assert!(blue(&pixels, 220., 20.), "within it");
}

/// A dome's border keeps its width round the curve: its inside rounded by
/// the outer corner less the border, as CSS's padding edge, about the outer
/// corner's centre though it reaches past the inside box (110 by 50 rounded
/// 60 on top: 50 outside, 47 inside a box 44 high, where held to 44 the
/// border thinned to under 2 px along the curve; Chrome's stays 3).
#[test]
fn a_domes_border_keeps_its_width_round_the_curve() {
    let (scale, w, h) = (2usize, 140usize, 80usize);
    let mut gpu = GpuRenderer::new((w * scale) as u32, (h * scale) as u32).expect("a GPU adapter");
    gpu.set_scale_factor(scale as f32);
    let mut ui = Ui::new(w as f32, h as f32);
    let _handle = ui.mount(
        div()
            .w(w as f32)
            .h(h as f32)
            .bg(Color(255, 255, 255, 255))
            .child(
                shape(15., 15., 110., 50., [60., 60., 0., 0.])
                    .bg(Color(255, 255, 255, 255))
                    .border_color(Color(255, 0, 0, 255))
                    .border_edges(Insets {
                        top: 3.,
                        right: 3.,
                        bottom: 3.,
                        left: 3.,
                    }),
            ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    for _ in 0..50 {
        gpu.render(&ui.scene.borrow(), &[Rect::new(0., 0., w as f32, h as f32)])
            .unwrap();
    }
    let pixels = gpu.readback().unwrap();
    // (Recorded by a frame drawn: `corners_reach_past_the_middle_as_css_fits_them`.)
    #[cfg(d3d11)]
    if GpuRenderer::debug_d3d11_left_out().contains(&"continuous corners (drawn circular)") {
        eprintln!("skipped: Direct3D 11 holds corners to half the box (d3d11_left_out)");
        return;
    }
    // How red each device pixel is (its border's share), summed along each
    // top corner's diagonal from 43 to 53 from the corner's centre, a
    // twentieth of a pixel a step: the border's width there.
    let red = |x: f32, y: f32| {
        let at = ((y * scale as f32) as usize * w * scale + (x * scale as f32) as usize) * 4;
        1. - f32::from(pixels[at + 1]) / 255.
    };
    for (centre, toward) in [((65., 65.), (-1., -1.)), ((75., 65.), (1., -1.))] {
        let step = 0.05;
        let width: f32 = (0..200)
            .map(|i| {
                let d = 43. + i as f32 * step;
                let along = d / std::f32::consts::SQRT_2;
                red(centre.0 + toward.0 * along, centre.1 + toward.1 * along) * step
            })
            .sum();
        assert!(
            (width - 3.).abs() < 0.5,
            "the border {width:.2} wide along the curve, as on its sides 3"
        );
    }
}
