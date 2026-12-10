//! Backdrop colour filters (CSS `backdrop-filter`'s colour functions, after
//! its blur): what lies behind a pane through each function in turn, each
//! one's colours clamped as CSS clamps them, with a blur or alone, cleared
//! again. On the wgpu path and with Metal directly.
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const SIZE: u32 = 200;
const LEFT: Color = Color(200, 120, 40, 255);
const RIGHT: Color = Color(30, 140, 220, 255);
fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = ((y * SIZE + x) * 4) as usize;
    pixels[at..at + 3].try_into().unwrap()
}
fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1)
}
fn fixed(width: f32, height: f32) -> Style {
    Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    }
}
/// `color` through `functions` as CSS applies them: each function's map,
/// then its colours clamped, in turn.
fn css(color: Color, functions: &[ColorFunction]) -> [u8; 3] {
    let mut rgb = [color.0, color.1, color.2].map(|c| c as f32 / 255.);
    for function in functions {
        rgb = function.matrix().map(|row| {
            (row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2] + row[3]).clamp(0., 1.)
        });
    }
    rgb.map(|c| (c * 255.).round() as u8)
}
/// A pane at (`x`, 10), 80 square, over the left or right half.
fn pane(scene: &mut Scene, x: f32) -> NodeId {
    let pane = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        fixed(80., 80.),
    );
    scene.set_transform(pane, Transform { x, y: 10. });
    pane
}

#[test]
fn backdrop_colors_clamp_between_functions_as_css_does() {
    let _gpu_fixture = gpu_fixture();
    // Brightness past 1 then contrast: one map (no clamp between) would
    // give the red 234 where CSS's clamp after brightness gives 217.
    let chain = [ColorFunction::Brightness(1.4), ColorFunction::Contrast(0.7)];
    let turned = [ColorFunction::HueRotate(90.), ColorFunction::Saturate(1.5)];
    assert_eq!(css(LEFT, &chain)[0], 217);
    assert_eq!(color_steps(&chain).len(), 2, "a clamp between");
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        let mut scene = Scene::new(SIZE as f32, SIZE as f32);
        let root = scene.root();
        scene.set_kind(root, NodeKind::Container(Layout::Overlay));
        scene.append(root, NodeKind::Rect(LEFT), fixed(100., 200.));
        let right = scene.append(root, NodeKind::Rect(RIGHT), fixed(100., 200.));
        scene.set_transform(right, Transform { x: 100., y: 0. });
        // Colours alone: read through a blur too narrow to change a pixel.
        let alone = pane(&mut scene, 10.);
        scene.set_backdrop_colors(alone, &chain);
        assert_eq!(scene.effects(alone).blur_radius, BACKDROP_READ);
        // After a blur, over a backdrop it can't change.
        let blurred = pane(&mut scene, 110.);
        scene.set_effects(
            blurred,
            Effects {
                blur_radius: 4.,
                ..Effects::default()
            },
        );
        scene.set_backdrop_colors(blurred, &turned);
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        #[cfg(target_os = "macos")]
        assert_eq!(gpu.debug_metal_frames() > 0, direct, "direct {direct}");
        let p = gpu.readback().unwrap();
        for (x, want) in [(50, css(LEFT, &chain)), (150, css(RIGHT, &turned))] {
            let got = pixel(&p, x, 50);
            assert!(
                near(got, want),
                "direct {direct}: {got:?} at {x}, not {want:?}"
            );
        }
        // Outside the panes, the backdrop as it is.
        assert!(near(pixel(&p, 50, 150), [200, 120, 40]));
        // Cleared: no more filter, and no blur left behind.
        scene.set_backdrop_colors(alone, &[]);
        assert_eq!(scene.effects(alone).blur_radius, 0.);
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let p = gpu.readback().unwrap();
        assert!(
            near(pixel(&p, 50, 50), [200, 120, 40]),
            "{:?}",
            pixel(&p, 50, 50)
        );
        assert!(near(pixel(&p, 150, 50), css(RIGHT, &turned)));
    }
}
