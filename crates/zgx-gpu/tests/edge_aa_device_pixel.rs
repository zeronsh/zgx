//! A box's edge antialiases over one device pixel at any scale, as Skia's
//! analytic coverage does: on a 3x screen (or in a layer magnified past
//! 2x) an edge on whole device pixels is sharp, not spread over half a
//! logical pixel, a pixel and a half, as when its ramp's floor was 0.5
//! logical pixels.
use zgx::{compose::prelude::*, widgets::Ui};
use zgx_gpu::GpuRenderer;

const W: f32 = 60.;
const SCALE: f32 = 3.;

/// A box filled red at (10, 10), 40 by 40 and rounded 6, and a ring
/// (a border alone, 1 wide) at the same place, each drawn on a 3x screen:
/// their straight edges lie on device pixels 30 and 150, so the pixels
/// either side of each are whole.
#[test]
fn a_box_edge_on_device_pixels_is_sharp_at_three_times() {
    for ring in [false, true] {
        let size = (W * SCALE) as u32;
        let mut gpu = GpuRenderer::new(size, size).unwrap();
        gpu.set_scale_factor(SCALE);
        let mut ui = Ui::new(W, W);
        ui.scene.borrow_mut().set_pixel_scale(SCALE);
        let shape = div()
            .absolute()
            .left(10.)
            .top(10.)
            .w(40.)
            .h(40.)
            .rounded(6.);
        let shape = match ring {
            true => shape.border(1.).border_color(rgb(0xff0000)),
            false => shape.bg(rgb(0xff0000)),
        };
        ui.mount(div().w(W).h(W).bg(rgb(0xffffff)).child(shape));
        ui.prepare_frame();
        let damage = ui.scene.borrow_mut().flush().damage;
        gpu.render(&ui.scene.borrow(), &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let pixel = |x: usize, y: usize| {
            let at = (y * size as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        };
        let name = if ring { "ring" } else { "box" };
        let red = [255, 0, 0];
        let white = [255, 255, 255];
        let row: Vec<[u8; 3]> = (27..153).map(|x| pixel(x, 90)).collect();
        let column: Vec<[u8; 3]> = (27..153).map(|y| pixel(90, y)).collect();
        for (line, along) in [(&row, "row 90"), (&column, "column 90")] {
            let at = |p: usize| line[p - 27];
            assert_eq!(at(29), white, "{name}, {along}: 29 is outside: {line:?}");
            assert_eq!(at(30), red, "{name}, {along}: 30 is inside: {line:?}");
            assert_eq!(at(149), red, "{name}, {along}: 149 is inside: {line:?}");
            assert_eq!(at(150), white, "{name}, {along}: 150 is outside: {line:?}");
            if ring {
                // Its border 3 device pixels wide, 30 to 33: 33 is inside it.
                assert_eq!(at(32), red, "{name}, {along}: 32 is the border: {line:?}");
                assert_eq!(at(33), white, "{name}, {along}: 33 is inside: {line:?}");
                assert_eq!(at(146), white, "{name}, {along}: 146 is inside: {line:?}");
                assert_eq!(at(147), red, "{name}, {along}: 147 is the border: {line:?}");
            }
        }
    }
}

/// A sharp box shadow's edge antialiases over one device pixel as the box's
/// own does (Chrome's too), not a step on whichever side of a pixel's
/// centre it falls: a white box at (10, 10), 30 by 30, its black shadow
/// moved 0.375 right, at 1x and 2x. Its right edge at 40.375 covers 3/8 of
/// pixel 40 at 1x, and at 2x 3/4 of device pixel 80 and none of 81.
#[test]
fn a_sharp_shadow_edge_antialiases_over_a_device_pixel() {
    for (scale, expected) in [(1., [(40, 159)]), (2., [(80, 64)])] {
        let size = (W * scale) as u32;
        let mut gpu = GpuRenderer::new(size, size).unwrap();
        gpu.set_scale_factor(scale);
        let mut ui = Ui::new(W, W);
        ui.scene.borrow_mut().set_pixel_scale(scale);
        let shape = div()
            .absolute()
            .left(10.)
            .top(10.)
            .w(30.)
            .h(30.)
            .bg(rgb(0xffffff))
            .shadow(zgx::scene::BoxShadow {
                color: zgx::scene::Color(0, 0, 0, 255),
                offset: zgx::scene::Transform { x: 0.375, y: 0. },
                blur_radius: 0.,
                spread: 0.,
            });
        ui.mount(div().w(W).h(W).bg(rgb(0xffffff)).child(shape));
        ui.prepare_frame();
        let damage = ui.scene.borrow_mut().flush().damage;
        gpu.render(&ui.scene.borrow(), &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        // (Direct3D 11 draws the corners module's quads with draw.hlsl's
        // shader, `d3d11_left_out`: a step.)
        #[cfg(d3d11)]
        if GpuRenderer::debug_d3d11_left_out().contains(&"continuous corners (drawn circular)") {
            eprintln!("skipped: Direct3D 11 draws sharp shadows stepped (d3d11_left_out)");
            return;
        }
        let y = (25. * scale) as usize;
        let grey = |x: usize| pixels[(y * size as usize + x) * 4 + 1];
        let row: Vec<u8> = (0..size as usize).map(grey).collect();
        for (x, value) in expected {
            assert!(
                grey(x).abs_diff(value) <= 6,
                "{scale}x: pixel {x} {} for {value}: {row:?}",
                grey(x)
            );
            assert_eq!(grey(x + 1), 255, "{scale}x: clear past it: {row:?}");
        }
    }
}
