//! A layer turned off the right angles rasterizes at twice its scale and
//! composites a pixel's box of it (four samples along its own axes), so
//! what it holds keeps the antialiasing it has drawn unturned, as Chrome's,
//! rasterized turned, does: resampled once at its own scale, its text was
//! antialiased twice over, blurred across two pixels.
use zgx::{compose::prelude::*, widgets::Ui};
use zgx_gpu::GpuRenderer;

const W: f32 = 80.;

/// `shape` on white at 1x, alone: its pixels' grey levels.
fn drawn(shape: View) -> Vec<u8> {
    let mut gpu = GpuRenderer::new(W as u32, W as u32).unwrap();
    gpu.set_scale_factor(1.);
    let mut ui = Ui::new(W, W);
    ui.scene.borrow_mut().set_pixel_scale(1.);
    ui.mount(div().w(W).h(W).bg(rgb(0xffffff)).child(shape));
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    gpu.readback().unwrap().chunks(4).map(|p| p[1]).collect()
}

fn circle() -> View {
    div()
        .absolute()
        .left(20.)
        .top(20.)
        .w(40.)
        .h(40.)
        .rounded(20.)
        .bg(rgb(0x000000))
}

/// A circle turned 30° is the circle: each pixel within a few levels of
/// it drawn unturned, its edge no softer.
#[test]
fn a_turned_circle_keeps_its_edge() {
    let still = drawn(circle());
    let turned = drawn(circle().rotate(30f32.to_radians()));
    let worst = still
        .iter()
        .zip(&turned)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    // Grey levels a pixel either side of the edge, on the row through its
    // middle, for the message.
    let row = |levels: &[u8]| {
        (17..24)
            .map(|x| levels[40 * W as usize + x])
            .collect::<Vec<_>>()
    };
    assert!(
        worst <= 40,
        "off by {worst}: unturned {:?}, turned {:?}",
        row(&still),
        row(&turned)
    );
}

/// A square turned 30° has edges that ramp over one pixel, as Chrome's
/// turned edges do: a pixel's cover is half plus its centre's distance
/// inside, at any angle (the composite's samples lie along the layer's own
/// axes, not the window's).
#[test]
fn a_turned_squares_edges_ramp_over_one_pixel() {
    let angle = 30f32.to_radians();
    let square = div()
        .absolute()
        .left(20.)
        .top(20.)
        .w(40.)
        .h(40.)
        .bg(rgb(0x000000))
        .rotate(angle);
    let levels = drawn(square);
    let (sin, cos) = angle.sin_cos();
    let mut worst = (0, 0, 0);
    for y in 0..W as usize {
        for x in 0..W as usize {
            // The pixel's centre in the square's own frame, from its centre.
            let (dx, dy) = (x as f32 + 0.5 - 40., y as f32 + 0.5 - 40.);
            let (u, v) = (cos * dx + sin * dy, -sin * dx + cos * dy);
            // Its corners, two edges' ramps met, aside.
            if u.abs().min(v.abs()) > 18. {
                continue;
            }
            let inside = 20. - u.abs().max(v.abs());
            let cover = (0.5 + inside).clamp(0., 1.);
            let expected = (255. * (1. - cover)).round() as u8;
            let off = levels[y * W as usize + x].abs_diff(expected);
            if off > worst.0 {
                worst = (off, x, y);
            }
        }
    }
    assert!(
        worst.0 <= 3,
        "off by {} at {:?}",
        worst.0,
        (worst.1, worst.2)
    );
}

/// Text in a layer turned off the right angles, then turned back and scaled
/// twice (rasterized at the scale it had turned), draws as text in a layer
/// only ever turned by quarters does: the texture it drew turned, finer
/// than it shows, is not kept for the same scale unturned; nor, once no
/// layer is turned (hidden a frame), are the shapes it made finer.
#[test]
fn text_turned_back_draws_as_text_never_turned_finer() {
    use zgx::scene::{Color, Effects, Layout, LocalTransform, NodeKind, Scene, Style, Transform};
    let drawn = |angle: f32| {
        let mut gpu = GpuRenderer::new(W as u32, W as u32).unwrap();
        gpu.set_scale_factor(1.);
        let mut scene = Scene::new(W, W);
        scene.set_pixel_scale(1.);
        gpu.install_text(&mut scene);
        let root = scene.root();
        scene.set_kind(root, NodeKind::Container(Layout::Overlay));
        let fixed = |width: f32, height: f32| Style {
            width: Some(width),
            height: Some(height),
            ..Default::default()
        };
        let card = scene.append(root, NodeKind::Container(Layout::Overlay), fixed(60., 30.));
        scene.set_transform(card, Transform { x: 10., y: 25. });
        let text = NodeKind::Text {
            text: "Turned back".into(),
            font_size: 13.,
            color: Color(0, 0, 0, 255),
        };
        scene.append(card, text, fixed(60., 30.));
        let mut frame = |scene: &mut Scene| {
            let damage = scene.flush().damage;
            gpu.render(scene, &damage).unwrap();
            gpu.readback().unwrap()
        };
        let turned = LocalTransform {
            rotate: angle,
            ..LocalTransform::IDENTITY
        };
        scene.set_local_transform(card, turned);
        frame(&mut scene);
        // Unturned and hidden: the frame after the last turned one still
        // draws with turned layers' code, the next without it.
        let doubled = LocalTransform {
            scale: (2., 2.),
            ..LocalTransform::IDENTITY
        };
        scene.set_local_transform(card, doubled);
        let hidden = Effects {
            opacity: 0.,
            ..Default::default()
        };
        scene.set_effects(card, hidden);
        frame(&mut scene);
        frame(&mut scene);
        scene.set_effects(card, Effects::default());
        frame(&mut scene)
    };
    let quarter = drawn(std::f32::consts::FRAC_PI_2);
    let tilted = drawn(30f32.to_radians());
    let differ = quarter
        .chunks(4)
        .zip(tilted.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differ, 0, "{differ} pixels differ");
}
