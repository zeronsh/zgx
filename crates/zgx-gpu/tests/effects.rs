//! Layer effects: a content blur (`Effects::filter_blur`) spreads a cached
//! layer past its bounds, a mask (`Scene::set_mask`) hides it by an image's
//! alpha, and animating either composites again without repainting the
//! layer, on the wgpu path and with Metal directly.
use std::sync::Arc;
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const SIZE: u32 = 200;
const RED: Color = Color(255, 0, 0, 255);
fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * SIZE + x) * 4) as usize;
    pixels[at..at + 4].try_into().unwrap()
}
fn scene() -> Scene {
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    scene
}
/// An opaque `color` rect of `size` at (`x`, `y`).
fn rect(scene: &mut Scene, x: f32, y: f32, size: (f32, f32), color: Color) -> NodeId {
    let id = scene.append(
        scene.root(),
        NodeKind::Rect(color),
        Style {
            width: Some(size.0),
            height: Some(size.1),
            ..Default::default()
        },
    );
    scene.set_transform(id, Transform { x, y });
    id
}
/// Render the flushed frame, then check it against a full repaint.
fn render(gpu: &mut GpuRenderer, scene: &mut Scene) -> (zgx_gpu::GpuStats, Vec<u8>) {
    let damage = scene.flush().damage;
    let stats = gpu.render(scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    gpu.render(scene, &[Rect::new(0., 0., SIZE as f32, SIZE as f32)])
        .unwrap();
    assert_eq!(
        pixels,
        gpu.readback().unwrap(),
        "incremental frame differs from full"
    );
    (stats, pixels)
}
fn renderers() -> impl Iterator<Item = (bool, GpuRenderer)> {
    [true, false].into_iter().map(|direct| {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        (direct, gpu)
    })
}

#[test]
fn content_blur_spreads_past_the_bounds_and_animates_without_repainting() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let square = rect(&mut scene, 80., 80., (40., 40.), RED);
        let (_, sharp) = render(&mut gpu, &mut scene);
        scene.set_filter_blur(square, 4.);
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 1, "direct={direct}");
        assert_eq!(stats.effect_passes, 2, "direct={direct}");
        // Opaque in the middle, soft at the edge, spilling outside it...
        assert!(pixel(&p, 100, 100)[3] > 250, "{:?}", pixel(&p, 100, 100));
        let edge = pixel(&p, 80, 100)[3];
        assert!((100..160).contains(&edge), "edge alpha {edge}");
        let outside = pixel(&p, 75, 100)[3];
        assert!((5..60).contains(&outside), "outside alpha {outside}");
        assert!(pixel(&p, 100, 125)[3] > 0 && pixel(&p, 125, 100)[3] > 0);
        // ...symmetrically, and no further than three sigma.
        assert!(pixel(&p, 124, 100)[3].abs_diff(pixel(&p, 75, 100)[3]) <= 2);
        assert_eq!(pixel(&p, 66, 100), [0; 4]);
        // Premultiplied red throughout.
        let [r, g, b, a] = pixel(&p, 77, 100);
        assert!((r as i32 - a as i32).abs() <= 1 && g == 0 && b == 0);
        // A new sigma composites again from the same layer pixels, its
        // passes drawn with Metal directly where enabled.
        scene.set_filter_blur(square, 2.);
        let metal = gpu.debug_metal_frames();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        if cfg!(target_os = "macos") {
            assert_eq!(gpu.debug_metal_frames() - metal, u64::from(direct));
        }
        scene.set_filter_blur(square, 3.);
        render(&mut gpu, &mut scene);
        scene.set_filter_blur(square, 2.);
        let (stats, narrower) = render(&mut gpu, &mut scene);
        assert_eq!((stats.layer_repaints, stats.layer_cache_hits), (0, 1));
        assert_eq!(stats.effect_passes, 2);
        assert!(pixel(&narrower, 75, 100)[3] < outside);
        // Idle frames redraw nothing; damage elsewhere leaves the slot be.
        let other = rect(&mut scene, 0., 0., (10., 10.), RED);
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!(stats.effect_passes, 0);
        scene.set_kind(other, NodeKind::Rect(Color(0, 0, 255, 255)));
        // Damage overlapping the blur composites it again, unchanged.
        scene.set_transform(other, Transform { x: 70., y: 95. });
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!((stats.effect_passes, stats.layer_repaints), (0, 0));
        scene.remove(other);
        render(&mut gpu, &mut scene);
        // Back at 0 it draws exactly as it did unblurred.
        scene.set_filter_blur(square, 0.);
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.effect_passes, 0);
        assert_eq!(p, sharp, "direct={direct}");
        if direct && cfg!(target_os = "macos") {
            assert!(gpu.debug_metal_frames() > 0, "never drew with Metal");
        }
    }
}

#[test]
fn opacity_applies_to_the_blurred_result_and_transforms_compose() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let square = rect(&mut scene, 80., 80., (40., 40.), RED);
        scene.set_filter_blur(square, 3.);
        let (_, opaque) = render(&mut gpu, &mut scene);
        scene.set_effects(
            square,
            Effects {
                opacity: 0.5,
                filter_blur: 3.,
                ..Effects::default()
            },
        );
        let (stats, half) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 0);
        for (x, y) in [(100, 100), (80, 100), (74, 100), (100, 116)] {
            let (full, half) = (pixel(&opaque, x, y)[3], pixel(&half, x, y)[3]);
            assert!(
                (half as i32 - (full as i32 + 1) / 2).abs() <= 1,
                "direct={direct} ({x}, {y}): {full} → {half}"
            );
        }
        // Scaled twice about its centre, the blur scales with it: the soft
        // edge lands 20 px out, as wide as twice the sigma.
        scene.set_effects(
            square,
            Effects {
                filter_blur: 3.,
                ..Effects::default()
            },
        );
        scene.set_local_transform(
            square,
            LocalTransform {
                scale: (2., 2.),
                ..LocalTransform::IDENTITY
            },
        );
        let (_, p) = render(&mut gpu, &mut scene);
        let edge = pixel(&p, 60, 100)[3];
        assert!((100..160).contains(&edge), "scaled edge alpha {edge}");
        assert!(pixel(&p, 52, 100)[3] > 0);
        assert_eq!(pixel(&p, 40, 100), [0; 4]);
    }
}

#[test]
fn wide_blurs_and_many_blurred_words_share_two_passes() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let words: Vec<NodeId> = (0..24)
            .map(|i| {
                let (x, y) = ((i % 6) as f32 * 30. + 10., (i / 6) as f32 * 40. + 20.);
                rect(&mut scene, x, y, (20., 10.), RED)
            })
            .collect();
        render(&mut gpu, &mut scene);
        for step in 1..=4 {
            for word in &words {
                scene.set_effects(
                    *word,
                    Effects {
                        opacity: step as f32 / 4.,
                        filter_blur: 2. / step as f32,
                        ..Effects::default()
                    },
                );
            }
            let (stats, p) = render(&mut gpu, &mut scene);
            assert_eq!(stats.effect_passes, 2, "direct={direct} step {step}");
            assert!(pixel(&p, 20, 25)[3] > 0);
        }
        // A wide blur averages down: still Gaussian, opaque over three
        // sigma in, half at the edge, smooth, reaching three sigma out.
        let mut scene = self::scene();
        let panel = rect(&mut scene, 60., 60., (80., 80.), RED);
        scene.set_filter_blur(panel, 12.);
        let (_, p) = render(&mut gpu, &mut scene);
        let centre = pixel(&p, 100, 100)[3];
        assert!(centre >= 252, "centre alpha {centre}");
        let edge = pixel(&p, 60, 100)[3];
        assert!((115..140).contains(&edge), "edge alpha {edge}");
        assert!(pixel(&p, 40, 100)[3] > 0);
        assert_eq!(pixel(&p, 20, 100), [0; 4]);
        let row: Vec<u8> = (30..70).map(|x| pixel(&p, x, 100)[3]).collect();
        assert!(
            row.windows(2).all(|w| w[0] <= w[1] && w[1] - w[0] <= 12),
            "{row:?}"
        );
    }
}

#[test]
fn blurs_nest_inside_layers_and_blurred_rows() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let row = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Overlay),
            Style {
                width: Some(100.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(row, Transform { x: 50., y: 80. });
        let word = scene.append(
            row,
            NodeKind::Rect(RED),
            Style {
                width: Some(20.),
                height: Some(20.),
                ..Default::default()
            },
        );
        scene.set_transform(word, Transform { x: 40., y: 0. });
        // A word fading in inside a row faded as a group.
        scene.set_isolated(row, true);
        scene.set_effects(
            row,
            Effects {
                opacity: 0.999,
                ..Effects::default()
            },
        );
        scene.set_filter_blur(word, 3.);
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(
            (stats.layer_repaints, stats.effect_passes),
            (2, 2),
            "direct={direct}"
        );
        // The word's blur reaches past it, and past the row's own box.
        assert!(pixel(&p, 87, 90)[3] > 0);
        assert!(pixel(&p, 100, 76)[3] > 0);
        // Changing the word's sigma repaints the row's texture, not the
        // word's, and the row composites as it is.
        scene.set_filter_blur(word, 1.);
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!((stats.layer_repaints, stats.layer_cache_hits), (1, 1));
        // The whole row crossfading with a blur of its own on top.
        scene.set_effects(
            row,
            Effects {
                opacity: 0.5,
                filter_blur: 4.,
                ..Effects::default()
            },
        );
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 0);
        let centre = pixel(&p, 100, 90)[3];
        assert!(centre < 128 && centre > 60, "centre alpha {centre}");
        assert!(pixel(&p, 82, 90)[3] > 0);
        assert_eq!(pixel(&p, 60, 90), [0; 4]);
    }
}

/// A `width` × 1 mask image whose texels' alphas are `alphas`.
fn mask_image(alphas: &[u8]) -> Arc<zgx::image::ImageData> {
    let pixels: Vec<u8> = alphas.iter().flat_map(|a| [255, 255, 255, *a]).collect();
    Arc::new(zgx::image::ImageData::new(alphas.len() as u32, 1, pixels).unwrap())
}

#[test]
fn masks_hide_by_alpha_and_slide_without_repainting() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let label = rect(&mut scene, 80., 80., (40., 40.), RED);
        render(&mut gpu, &mut scene);
        // A band 10 px wide: opaque, half and clear texels.
        scene.set_mask(
            label,
            Some(ImageMask {
                image: mask_image(&[255, 128, 0, 0]),
                offset: (0., 0.),
                size: (10., 40.),
            }),
        );
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 1, "direct={direct}");
        assert_eq!(stats.effect_passes, 1);
        assert_eq!(pixel(&p, 81, 100), [255, 0, 0, 255]);
        let half = pixel(&p, 83, 100);
        assert!(half[3].abs_diff(128) <= 1 && half[0] == half[3], "{half:?}");
        // Nearest: no ramp between texels; past the image, nothing.
        assert_eq!(pixel(&p, 86, 100), [0; 4]);
        assert_eq!(pixel(&p, 100, 100), [0; 4]);
        // Sliding the band composites again from the same layer.
        scene.set_mask_offset(label, (20., 0.));
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!((stats.layer_repaints, stats.layer_cache_hits), (0, 1));
        assert_eq!(stats.effect_passes, 1);
        assert_eq!(pixel(&p, 81, 100), [0; 4]);
        assert_eq!(pixel(&p, 101, 100), [255, 0, 0, 255]);
        // Blurred first, then masked, then faded.
        scene.set_effects(
            label,
            Effects {
                opacity: 0.5,
                filter_blur: 2.,
                ..Effects::default()
            },
        );
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!((stats.layer_repaints, stats.effect_passes), (0, 2));
        let inside = pixel(&p, 101, 100)[3];
        assert!((100..=128).contains(&inside), "masked blur {inside}");
        // The mask cuts the blur's spread above the box too.
        assert_eq!(pixel(&p, 101, 77), [0; 4]);
        assert_eq!(pixel(&p, 90, 100), [0; 4]);
        // Unmasked and unblurred, the label shows whole again.
        scene.set_effects(label, Effects::default());
        scene.set_mask(label, None);
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 81, 100), [255, 0, 0, 255]);
        assert_eq!(pixel(&p, 118, 118), [255, 0, 0, 255]);
    }
}

#[test]
fn blurs_match_a_gaussian_at_every_width() {
    let _gpu_fixture = gpu_fixture();
    // Full size up to sigma 4 px, averaged down (to an eighth at 30) past.
    for sigma in [1., 3., 4., 12., 30.] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        let mut scene = scene();
        let panel = rect(&mut scene, 60., 60., (80., 80.), RED);
        scene.set_filter_blur(panel, sigma);
        let (_, p) = render(&mut gpu, &mut scene);
        // The 80 px square convolved with the Gaussian, along its middle row.
        let phi = |x: f32| 0.5 * (1. + erf(x / std::f32::consts::SQRT_2));
        let across = phi(40. / sigma) - phi(-40. / sigma);
        for x in 0..SIZE {
            let at = x as f32 + 0.5;
            let expected = 255. * (phi((at - 60.) / sigma) - phi((at - 140.) / sigma)) * across;
            let alpha = pixel(&p, x, 100)[3] as f32;
            assert!(
                (alpha - expected).abs() <= 3.,
                "sigma {sigma} at x {x}: {alpha} for {expected}"
            );
        }
    }
}
/// Abramowitz and Stegun 7.1.26: within 1.5e-7.
fn erf(x: f32) -> f32 {
    let t = 1. / (1. + 0.327_591_1 * x.abs());
    let poly = ((((1.061_405_4 * t - 1.453_152_1) * t + 1.421_413_8) * t - 0.284_496_74) * t
        + 0.254_829_6)
        * t;
    (1. - poly * (-x * x).exp()).copysign(x)
}

/// A gradient mask in a popup's window lies over its node there too: the
/// popup's renderer draws its items from the popup's corner, and the mask
/// is placed from the same one, not from the window's.
#[test]
fn a_gradient_mask_in_a_popups_window_lies_over_its_node() {
    use zgx::canvas::GradientStop;
    use zgx::decoration::Gradient;
    let _gpu_fixture = gpu_fixture();
    let mut scene = Scene::new(400., 400.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let popup = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        Style {
            width: Some(120.),
            height: Some(120.),
            ..Default::default()
        },
    );
    scene.set_transform(popup, Transform { x: 240., y: 260. });
    scene.set_popup(popup, true);
    let node = scene.append(
        popup,
        NodeKind::Rect(Color(255, 255, 255, 255)),
        Style {
            width: Some(100.),
            height: Some(100.),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x: 10., y: 10. });
    let stop = |offset, alpha| GradientStop {
        offset,
        color: Color(0, 0, 0, alpha),
    };
    scene.set_mask_gradient(
        node,
        Some(Gradient::Linear {
            angle: 0.,
            stops: vec![stop(0., 0), stop(1., 255)].into(),
        }),
    );
    let damage = scene.flush().damage;
    let mut gpu = GpuRenderer::new(120, 120).unwrap();
    gpu.set_popup(popup, Rect::new(240., 260., 120., 120.));
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let row: Vec<u8> = (10..110)
        .step_by(10)
        .map(|x| pixels[(60 * 120 + x) * 4 + 3])
        .collect();
    assert!(row.windows(2).all(|w| w[0] <= w[1]), "brightening: {row:?}");
    assert!(row[0] < 20 && row[9] > 220, "{row:?}");
}

/// A gradient mask (`Scene::set_mask_gradient`) shows a white box over
/// black through the gradient's alpha: left to right, it brightens across
/// the box; radial, it's brightest in the middle and dark at the corners.
#[test]
fn gradient_masks_show_the_box_through_the_gradient() {
    use zgx::canvas::GradientStop;
    use zgx::decoration::{Gradient, RadialStops};
    let _gpu_fixture = gpu_fixture();
    let stop = |offset, alpha| GradientStop {
        offset,
        color: Color(0, 0, 0, alpha),
    };
    let draw = |gradient: Gradient| {
        let mut scene = Scene::new(120., 120.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        scene.append(
            scene.root(),
            NodeKind::Rect(Color(0, 0, 0, 255)),
            Style {
                width: Some(120.),
                height: Some(120.),
                ..Default::default()
            },
        );
        let node = scene.append(
            scene.root(),
            NodeKind::Rect(Color(255, 255, 255, 255)),
            Style {
                width: Some(100.),
                height: Some(100.),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 10., y: 10. });
        scene.set_mask_gradient(node, Some(gradient));
        let mut gpu = GpuRenderer::new(120, 120).unwrap();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        gpu.readback().unwrap()
    };
    let at = |pixels: &[u8], x: usize, y: usize| pixels[(y * 120 + x) * 4];
    let linear = draw(Gradient::Linear {
        angle: 0.,
        stops: vec![stop(0., 0), stop(1., 255)].into(),
    });
    let row: Vec<u8> = (10..110).step_by(10).map(|x| at(&linear, x, 60)).collect();
    assert!(row.windows(2).all(|w| w[0] <= w[1]), "brightening: {row:?}");
    assert!(row[0] < 20 && row[9] > 220, "{row:?}");
    let radial = draw(Gradient::Radial {
        center: (0.5, 0.5),
        radius: 1.,
        stops: RadialStops::from([stop(0., 255), stop(1., 0)]),
    });
    let (middle, corner) = (at(&radial, 60, 60), at(&radial, 12, 12));
    assert!(
        middle > 240 && corner < 30,
        "middle {middle}, corner {corner}"
    );
}
/// A drop shadow (`Scene::set_drop_shadow`) follows what casts it by its
/// alpha, not its box: an image opaque on its left half casts a shadow of
/// that half alone, moved and in the shadow's colour; blurred, it softens
/// past its edges; moved, it composites again without repainting the
/// layer; removed, the frame is as it was.
#[test]
fn drop_shadows_follow_the_alpha_of_what_casts_them() {
    let _gpu_fixture = gpu_fixture();
    let half = Arc::new(
        zgx::image::ImageData::new(
            4,
            1,
            vec![
                255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
        )
        .unwrap(),
    );
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let image = scene.append(
            scene.root(),
            NodeKind::Image(half.clone()),
            Style {
                width: Some(80.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(image, Transform { x: 40., y: 20. });
        let (_, before) = render(&mut gpu, &mut scene);
        let green = Color(0, 255, 0, 255);
        let shadow = |x: f32, y: f32, blur: f32| DropShadow {
            offset: Transform { x, y },
            blur,
            color: green,
        };
        scene.set_drop_shadow(image, Some(shadow(0., 60., 0.)));
        let (stats, p) = render(&mut gpu, &mut scene);
        assert!(stats.effect_passes >= 1, "direct={direct}");
        // The image as it was; under its opaque half, its shadow in green;
        // under its clear half, nothing.
        assert_eq!(pixel(&p, 50, 40), pixel(&before, 50, 40), "direct={direct}");
        assert_eq!(pixel(&p, 50, 100), [0, 255, 0, 255], "direct={direct}");
        assert_eq!(pixel(&p, 110, 100)[3], 0, "direct={direct}: past its alpha");
        // Moved: composited again, the layer kept.
        scene.set_drop_shadow(image, Some(shadow(0., 70., 0.)));
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 0, "direct={direct}");
        assert_eq!(
            pixel(&p, 50, 85)[3],
            0,
            "direct={direct}: gone from where it was"
        );
        assert_eq!(pixel(&p, 50, 110), [0, 255, 0, 255], "direct={direct}");
        // Blurred: soft at its edge, spilling past it.
        scene.set_drop_shadow(image, Some(shadow(0., 60., 4.)));
        let (_, p) = render(&mut gpu, &mut scene);
        let edge = pixel(&p, 80, 100)[3];
        assert!((60..200).contains(&edge), "direct={direct}: edge {edge}");
        assert!(pixel(&p, 84, 100)[3] > 0, "direct={direct}: spills");
        // Gone: as before.
        scene.set_drop_shadow(image, None);
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(p, before, "direct={direct}");
    }
}
/// A blurred layer's drop shadow lies where an unblurred one's would, moved
/// from the layer's box, not from its blurred content's (which reaches past
/// it): CSS's `blur(4px) drop-shadow(0 60px 0 …)` is as wide as the image's
/// opaque half, softened by the blur alone.
#[test]
fn a_blurred_layers_drop_shadow_lies_under_its_box() {
    let _gpu_fixture = gpu_fixture();
    let half = Arc::new(
        zgx::image::ImageData::new(
            4,
            1,
            vec![
                255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
        )
        .unwrap(),
    );
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let image = scene.append(
            scene.root(),
            NodeKind::Image(half.clone()),
            Style {
                width: Some(80.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(image, Transform { x: 40., y: 20. });
        scene.set_filter_blur(image, 4.);
        scene.set_drop_shadow(
            image,
            Some(DropShadow {
                offset: Transform { x: 0., y: 60. },
                blur: 0.,
                color: Color(0, 255, 0, 255),
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        // Its middle green; its left edge (x 40) soft, half there; three
        // deviations past it, all but nothing. (Moved from the blurred
        // content's bounds, it reached 12 points further left and up.)
        assert!(pixel(&p, 60, 100)[1] > 240, "direct={direct}");
        let edge = pixel(&p, 40, 100)[3];
        assert!((90..170).contains(&edge), "direct={direct}: edge {edge}");
        assert!(pixel(&p, 28, 100)[3] < 8, "direct={direct}: past its edge");
        // Its top (y 80) half there, and above it (past the image's own
        // blur, all but gone by y 72), nothing.
        let top = pixel(&p, 60, 80)[3];
        assert!((90..170).contains(&top), "direct={direct}: top {top}");
        assert!(pixel(&p, 60, 70)[3] < 8, "direct={direct}: above its top");
    }
}

/// Opacity fades a drop-shadowed node and its shadow as one group, as CSS's
/// `opacity` does: where the node covers its own shadow, the shadow doesn't
/// show through it; beside it, the shadow fades with it. Fading on costs
/// composites alone: no repaint, no effect pass.
#[test]
fn opacity_fades_a_drop_shadow_and_its_caster_as_one() {
    let _gpu_fixture = gpu_fixture();
    let white = Color(255, 255, 255, 255);
    let opacity = |opacity: f32| Effects {
        opacity,
        ..Effects::default()
    };
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        rect(&mut scene, 0., 0., (SIZE as f32, SIZE as f32), white);
        let square = rect(&mut scene, 80., 80., (40., 40.), RED);
        scene.set_drop_shadow(
            square,
            Some(DropShadow {
                offset: Transform { x: 10., y: 10. },
                blur: 0.,
                color: Color(0, 255, 0, 255),
            }),
        );
        scene.set_effects(square, opacity(0.5));
        let (_, p) = render(&mut gpu, &mut scene);
        let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
        // Over its shadow: the square alone, half over white.
        let over = pixel(&p, 115, 115);
        assert!(
            near(over, [255, 128, 128, 255]),
            "direct={direct}: {over:?}"
        );
        // Beside it: the square, and its shadow, each half over white.
        let square_alone = pixel(&p, 85, 85);
        assert!(
            near(square_alone, [255, 128, 128, 255]),
            "direct={direct}: {square_alone:?}"
        );
        let shadow_alone = pixel(&p, 125, 125);
        assert!(
            near(shadow_alone, [128, 255, 128, 255]),
            "direct={direct}: {shadow_alone:?}"
        );
        // Fading on: composited again, its layer and slots kept.
        scene.set_effects(square, opacity(0.25));
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 0, "direct={direct}");
        assert_eq!(stats.effect_passes, 0, "direct={direct}");
        let over = pixel(&p, 115, 115);
        assert!(
            near(over, [255, 191, 191, 255]),
            "direct={direct}: {over:?}"
        );
        // Its content's copy beside its shadow's slot while faded...
        assert_eq!(effect_atlas(&gpu).map(|(slots, _)| slots), Some(2));
        // ...and opaque again, drawn as with no opacity at all, the copy
        // released: the shadow's slot alone.
        scene.set_effects(square, opacity(1.));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 115, 115), [255, 0, 0, 255], "direct={direct}");
        assert_eq!(pixel(&p, 125, 125), [0, 255, 0, 255], "direct={direct}");
        assert_eq!(effect_atlas(&gpu).map(|(slots, _)| slots), Some(1));
    }
}
/// The effect atlas's slots and bytes, as the memory report has them.
fn effect_atlas(gpu: &GpuRenderer) -> Option<(usize, usize)> {
    let mut report = zgx::memory::Report::default();
    gpu.memory(&mut report);
    let line = report
        .lines
        .iter()
        .find(|line| line.name == "effect atlas (slots)")?;
    Some((line.entries?, line.bytes?))
}
/// A faded layer's copy of its content large enough to grow the effect
/// atlas: released once the layer is opaque again, the atlas shrinks back
/// to what its shadow's slot (blurred, averaged down) needs.
#[test]
fn a_faded_layers_content_copy_goes_and_the_atlas_shrinks_back() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(2 * SIZE, 2 * SIZE).unwrap();
        gpu.set_direct_metal(direct);
        gpu.set_scale_factor(2.);
        let mut scene = scene();
        let square = rect(&mut scene, 10., 10., (180., 180.), RED);
        scene.set_drop_shadow(
            square,
            Some(DropShadow {
                offset: Transform { x: 0., y: 4. },
                blur: 16.,
                color: Color(0, 0, 0, 128),
            }),
        );
        let mut draw = |scene: &mut Scene| {
            let damage = scene.flush().damage;
            gpu.render(scene, &damage).unwrap();
            effect_atlas(&gpu).expect("an effect atlas")
        };
        let (_, resting) = draw(&mut scene);
        scene.set_effects(
            square,
            Effects {
                opacity: 0.5,
                ..Effects::default()
            },
        );
        let (slots, fading) = draw(&mut scene);
        assert_eq!(slots, 2, "direct={direct}");
        assert!(fading > resting, "direct={direct}: {fading} for its copy");
        scene.set_effects(square, Effects::default());
        let (slots, after) = draw(&mut scene);
        assert_eq!(slots, 1, "direct={direct}");
        assert_eq!(after, resting, "direct={direct}: back to {resting}");
    }
}

/// A drop shadow lies on whole device pixels from what casts it, its offset
/// rounded down as Chrome's is: 3 points at 1.25x are 3 pixels, not 3.75
/// (a column a quarter covered before it), and -3 are -4.
#[test]
fn a_drop_shadows_offset_rounds_down_to_device_pixels() {
    let _gpu_fixture = gpu_fixture();
    let scale = 1.25;
    let side = (SIZE as f32 * scale) as u32;
    for (direct, mut gpu) in renderers() {
        for (offset, from) in [(3., 53), (-3., 46)] {
            let mut scene = scene();
            scene.set_pixel_scale(scale);
            // A 40-point square 40 points in: pixels 50 to 100 across.
            let caster = rect(&mut scene, 40., 20., (40., 40.), RED);
            scene.set_drop_shadow(
                caster,
                Some(DropShadow {
                    offset: Transform { x: offset, y: 60. },
                    blur: 0.,
                    color: Color(0, 255, 0, 255),
                }),
            );
            gpu.resize(side, side);
            gpu.set_scale_factor(scale);
            scene.flush();
            gpu.render(&scene, &[Rect::new(0., 0., SIZE as f32, SIZE as f32)])
                .unwrap();
            let p = gpu.readback().unwrap();
            // Rows 100 to 150 are the shadow's, across 50 pixels from `from`.
            let row: Vec<u8> = (from - 2..from + 53)
                .map(|x| p[((120 * side + x) * 4 + 1) as usize])
                .collect();
            let expected: Vec<u8> = (from - 2..from + 53)
                .map(|x| match (from..from + 50).contains(&x) {
                    true => 255,
                    false => 0,
                })
                .collect();
            // Within 2 of it: Direct3D 11 leaves 1 past an edge on a pixel.
            let near = row.iter().zip(&expected).all(|(a, e)| a.abs_diff(*e) <= 2);
            assert!(
                near,
                "direct={direct}, offset {offset}: {row:?}, not {expected:?}"
            );
        }
    }
}

/// A drop-shadowed caster half out of its clip, then, in one frame, its
/// child resized (its ink worked out again) and the caster moved wholly out
/// of the clip: its shadow, still inside, still draws (the paint walk culls
/// by ink, which reaches the shadow at every flush).
#[test]
fn a_shadow_inside_its_clip_draws_while_its_caster_leaves() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let clip = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Overlay),
            Style {
                width: Some(100.),
                height: Some(100.),
                clip: true,
                ..Default::default()
            },
        );
        let caster = scene.append(
            clip,
            NodeKind::Container(Layout::Overlay),
            Style {
                width: Some(40.),
                height: Some(40.),
                ..Default::default()
            },
        );
        let square = scene.append(
            caster,
            NodeKind::Rect(RED),
            Style {
                width: Some(40.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(caster, Transform { x: 80., y: 10. });
        scene.set_drop_shadow(
            caster,
            Some(DropShadow {
                offset: Transform { x: -60., y: 0. },
                blur: 0.,
                color: Color(0, 255, 0, 255),
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(
            pixel(&p, 90, 20),
            [255, 0, 0, 255],
            "direct={direct}: half in"
        );
        assert_eq!(
            pixel(&p, 30, 20),
            [0, 255, 0, 255],
            "direct={direct}: its shadow"
        );
        // One frame: the child smaller, the caster out of the clip.
        scene.set_style(
            square,
            Style {
                width: Some(30.),
                height: Some(30.),
                ..Default::default()
            },
        );
        scene.set_transform(caster, Transform { x: 110., y: 10. });
        let (_, p) = render(&mut gpu, &mut scene);
        // The caster's square at 110..140 is clipped away; its shadow at
        // 50..80 is inside.
        assert_eq!(
            pixel(&p, 65, 20),
            [0, 255, 0, 255],
            "direct={direct}: still drawn"
        );
        assert_eq!(
            pixel(&p, 30, 20)[3],
            0,
            "direct={direct}: gone from where it was"
        );
        assert_eq!(pixel(&p, 105, 20)[3], 0, "direct={direct}: clipped");
    }
}

#[test]
fn a_blur_planned_in_a_frame_drawn_again_for_its_glyphs_is_drawn() {
    let _gpu_fixture = gpu_fixture();
    // Words larger than the glyph atlas holds at first: the frame fails, the
    // atlas grows and the frame is drawn again. The blur it had planned must
    // be drawn too, not left as its slot was.
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        for (i, word) in ["Quartz", "jumping", "WAXY", "zebras", "BLOCK", "vexing"]
            .iter()
            .enumerate()
        {
            let id = scene.append(
                scene.root(),
                NodeKind::Text {
                    text: (*word).into(),
                    color: Color(0, 0, 255, 255),
                    font_size: 150.,
                },
                Style::default(),
            );
            scene.set_transform(
                id,
                Transform {
                    x: (i % 2) as f32 * -60. - 20.,
                    y: (i / 2) as f32 * 60. - 40.,
                },
            );
        }
        let square = rect(&mut scene, 80., 80., (40., 40.), RED);
        scene.set_filter_blur(square, 4.);
        let fonts = gpu.text_system();
        scene.set_text_measurer(move |text: &str, size: f32, width: Option<f32>| {
            zgx_gpu::measure_text(&mut fonts.borrow_mut(), text, size, width)
        });
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let first = gpu.readback().unwrap();
        assert!(
            pixel(&first, 100, 100)[0] > 250,
            "direct={direct}: the blurred square isn't there: {:?}",
            pixel(&first, 100, 100)
        );
        assert!(
            pixel(&first, 75, 100)[0] > 0,
            "direct={direct}: nor its blur"
        );
    }
}

/// A container of `size` at the window's corner, painted as a layer.
fn group(scene: &mut Scene, parent: NodeId, size: (f32, f32)) -> NodeId {
    let id = scene.append(
        parent,
        NodeKind::Container(Layout::Overlay),
        Style {
            width: Some(size.0),
            height: Some(size.1),
            ..Default::default()
        },
    );
    scene.set_isolated(id, true);
    id
}

#[test]
fn a_layer_drawn_again_for_the_budget_draws_its_blurred_layers_first() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let root = scene.root();
        // Two layers taking most of the 64 MB budget, then a third that no
        // longer fits it: it draws again, coarser, in the room left.
        for _ in 0..2 {
            let large = group(&mut scene, root, (3000., 2500.));
            scene.append(
                large,
                NodeKind::Rect(Color(0, 0, 40, 255)),
                Style {
                    width: Some(3000.),
                    height: Some(2500.),
                    ..Default::default()
                },
            );
        }
        let card = group(&mut scene, root, (2000., 2000.));
        // Inside it, a blurred layer waiting on a picture, so drawn again
        // with the card (`LayerCache::incomplete`).
        let blurred = group(&mut scene, card, (100., 100.));
        scene.set_transform(blurred, Transform { x: 50., y: 50. });
        scene.append(
            blurred,
            NodeKind::Rect(RED),
            Style {
                width: Some(100.),
                height: Some(100.),
                ..Default::default()
            },
        );
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(400, 400, image::Rgba([0, 255, 0, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let picture = zgx_gpu::assets::decode_image_kept(Arc::from(png)).unwrap();
        scene.append(
            blurred,
            NodeKind::Image(picture),
            Style {
                width: Some(10.),
                height: Some(10.),
                ..Default::default()
            },
        );
        scene.set_filter_blur(blurred, 4.);
        // The card's second drawing draws its blurred layer's slot before
        // compositing it (its first planned it, then gave it up), and no
        // draw of a layer takes a slot planned for the card's.
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        assert!(
            gpu.debug_cache_stats().layers_coarser > 0,
            "direct={direct}"
        );
        let centre = pixel(&gpu.readback().unwrap(), 100, 100);
        assert!(
            centre[0] > 200 && centre[2] < 60,
            "direct={direct}: {centre:?}"
        );
    }
}

/// A text in a half opaque layer (a disabled field) is drawn on the row it
/// is outside one, as Chrome's: its place in the layer's points, a
/// subtraction, was 8.399998 for 8.4, 10.499997 pixels at 1.25x, and
/// rounded a row above the window's 79.5 until text rows were rounded as a
/// LayoutUnit is (`device_pixel`).
#[test]
fn a_text_on_a_half_pixel_keeps_its_row() {
    let _gpu = gpu_fixture();
    const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
    let scale = 1.25;
    let (w, h) = (300, 125);
    let first_ink = |top: f32, opacity: f32| -> usize {
        let mut gpu = GpuRenderer::new(w, h).unwrap();
        gpu.set_scale_factor(scale);
        zgx_gpu::text::FontData::new(GEIST.to_vec())
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut());
        let mut scene = Scene::new(240., 100.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        scene.set_pixel_scale(scale);
        gpu.install_text(&mut scene);
        scene.append(
            scene.root(),
            NodeKind::Rect(Color(255, 255, 255, 255)),
            Style {
                width: Some(240.),
                height: Some(100.),
                ..Default::default()
            },
        );
        let field = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Overlay),
            Style {
                width: Some(220.),
                height: Some(38.4),
                ..Default::default()
            },
        );
        scene.set_transform(field, Transform { x: 8.8, y: top });
        scene.set_effects(
            field,
            Effects {
                opacity,
                ..Default::default()
            },
        );
        scene.append(
            field,
            NodeKind::Rect(Color(240, 240, 240, 255)),
            Style {
                width: Some(220.),
                height: Some(38.4),
                ..Default::default()
            },
        );
        let text = scene.append(
            field,
            NodeKind::Text {
                text: "Disabled".into(),
                font_size: 16.,
                color: Color(0, 0, 0, 255),
            },
            Style {
                width: Some(200.),
                ..Default::default()
            },
        );
        scene.set_transform(text, Transform { x: 9.6, y: 8.4 });
        scene.set_font(
            text,
            zgx::text_layout::FontStyle {
                family: zgx::text_layout::FontFamily::Named("Geist".into()),
                ..Default::default()
            },
        );
        let d = scene.flush().damage;
        gpu.render(&scene, &d).unwrap();
        let pixels = gpu.readback().unwrap();
        (0..h as usize)
            .find(|&y| (20..250).any(|x| pixels[(y * w as usize + x) * 4] < 200))
            .expect("the text's ink")
    };
    // The layer on whole pixels a pixel apart, the text 10.5 pixels into
    // it: some take the subtraction's loss.
    let rows: Vec<(usize, usize)> = (0..20)
        .map(|k| {
            let top = 40. + k as f32 * 0.8;
            (first_ink(top, 0.5), first_ink(top, 1.))
        })
        .collect();
    let off: Vec<_> = rows
        .iter()
        .filter(|(layer, window)| layer != window)
        .collect();
    assert!(off.is_empty(), "rows in a layer and out of one: {off:?}");
}
