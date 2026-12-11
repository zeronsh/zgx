//! A layer drawn at the window's scale puts its texels on the window's
//! pixels: a faded group whose box starts at x.5 device pixels (10 points
//! at 1.25x, 9 at 1.5x) shows as the same rect drawn faded without a layer,
//! its edges on the pixels Chrome's are. Left where its corner fell, the
//! layer was resampled half a pixel off: its edges a pixel wide and soft
//! (Chrome parity's group_opacity and filter_blur at 1.25x and 1.5x).
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
fn fixed(width: f32, height: f32) -> Style {
    Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    }
}
/// White paper and a red square at `at` points, faded to half in a layer
/// of its own (`layered`) or by its own colour.
fn draw(scale: f32, at: f32, layered: bool) -> Vec<u8> {
    let side = (80. * scale).round() as u32;
    let mut gpu = GpuRenderer::new(side, side).unwrap();
    gpu.set_scale_factor(scale);
    let mut scene = Scene::new(80., 80.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    scene.append(
        scene.root(),
        NodeKind::Rect(Color(255, 255, 255, 255)),
        fixed(80., 80.),
    );
    let square = match layered {
        true => {
            let group = scene.append(
                scene.root(),
                NodeKind::Container(Layout::Overlay),
                fixed(40., 40.),
            );
            scene.set_isolated(group, true);
            scene.set_effects(
                group,
                Effects {
                    opacity: 0.5,
                    ..Default::default()
                },
            );
            scene.append(
                group,
                NodeKind::Rect(Color(255, 0, 0, 255)),
                fixed(40., 40.),
            );
            group
        }
        false => scene.append(
            scene.root(),
            NodeKind::Rect(Color(255, 0, 0, 128)),
            fixed(40., 40.),
        ),
    };
    scene.set_transform(square, Transform { x: at, y: at });
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    gpu.readback().unwrap()
}

#[test]
fn a_faded_group_at_half_a_device_pixel_keeps_its_edges() {
    let _fixture = gpu_fixture();
    for (scale, at) in [(1.25, 10.), (1.5, 9.), (1., 10.)] {
        let (layered, plain) = (draw(scale, at, true), draw(scale, at, false));
        let side = (80. * scale).round() as usize;
        // Half of 255 rounds either way, by GPU.
        let worst = layered
            .chunks(4)
            .zip(plain.chunks(4))
            .enumerate()
            .map(|(i, (a, b))| {
                let off = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                (off, (i % side, i / side))
            })
            .max()
            .unwrap();
        assert!(
            worst.0 <= 2,
            "{scale}x, at {at} points: {} apart at {:?}",
            worst.0,
            worst.1
        );
    }
}

/// Moved off the pixels, a kept layer moves with its texels as they are
/// rather than drawn again each frame of the move, as a magnified one does.
#[test]
fn a_kept_group_moved_by_a_fraction_keeps_its_texture() {
    let _fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(100, 100).unwrap();
    gpu.set_scale_factor(1.25);
    let mut scene = Scene::new(80., 80.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let group = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        fixed(40., 40.),
    );
    scene.set_isolated(group, true);
    scene.set_effects(
        group,
        Effects {
            opacity: 0.5,
            ..Default::default()
        },
    );
    scene.append(
        group,
        NodeKind::Rect(Color(255, 0, 0, 255)),
        fixed(40., 40.),
    );
    scene.set_transform(group, Transform { x: 10., y: 10. });
    let damage = scene.flush().damage;
    assert_eq!(gpu.render(&scene, &damage).unwrap().layer_repaints, 1);
    for x in [10.3, 11.1, 12.] {
        scene.set_transform(group, Transform { x, y: 10. });
        let damage = scene.flush().damage;
        let stats = gpu.render(&scene, &damage).unwrap();
        assert_eq!(
            (stats.layer_repaints, stats.layer_cache_hits),
            (0, 1),
            "at {x}"
        );
    }
}

/// Come to rest off the pixels, it draws again on them once, in a frame
/// that changes nothing else (`settle_damage`): then it is what a fresh
/// frame draws, and nothing more is asked for.
#[test]
fn a_group_at_rest_off_the_pixels_draws_again_on_them_once() {
    let _fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(100, 100).unwrap();
    gpu.set_scale_factor(1.25);
    let mut scene = Scene::new(80., 80.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    scene.append(
        scene.root(),
        NodeKind::Rect(Color(255, 255, 255, 255)),
        fixed(80., 80.),
    );
    let group = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        fixed(40., 40.),
    );
    scene.set_isolated(group, true);
    scene.set_effects(
        group,
        Effects {
            opacity: 0.5,
            ..Default::default()
        },
    );
    scene.append(
        group,
        NodeKind::Rect(Color(255, 0, 0, 255)),
        fixed(40., 40.),
    );
    scene.set_transform(group, Transform { x: 8., y: 8. });
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    assert!(!gpu.wants_settle(), "drawn on the pixels");
    // Moving by fractions of a pixel, then at rest at x.5 device pixels.
    for x in [8.3, 9.1, 10.] {
        scene.set_transform(group, Transform { x, y: 10. });
        let damage = scene.flush().damage;
        assert_eq!(gpu.render(&scene, &damage).unwrap().layer_repaints, 0);
    }
    assert!(gpu.wants_settle());
    let settle = gpu.settle_damage();
    assert_eq!(settle.len(), 1);
    assert!(!gpu.wants_settle(), "asked once");
    let stats = gpu.render(&scene, &settle).unwrap();
    assert_eq!(stats.layer_repaints, 1);
    assert!(!gpu.wants_settle());
    let mut fresh = GpuRenderer::new_with_context(100, 100, &gpu.context()).unwrap();
    fresh.set_scale_factor(1.25);
    fresh.render(&scene, &[scene.bounds(scene.root())]).unwrap();
    assert!(gpu.readback().unwrap() == fresh.readback().unwrap());
    // A move by whole pixels leaves it on them: nothing to settle.
    scene.set_transform(group, Transform { x: 10.8, y: 10. });
    let damage = scene.flush().damage;
    assert_eq!(gpu.render(&scene, &damage).unwrap().layer_repaints, 0);
    assert!(!gpu.wants_settle());
    // Removed while off them: asked once, then the window is idle.
    scene.set_transform(group, Transform { x: 11.1, y: 10. });
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    assert!(gpu.wants_settle());
    scene.remove(group);
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let _ = gpu.settle_damage();
    assert!(!gpu.wants_settle());
}
