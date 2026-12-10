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
        // Texels 2.5 pixels wide: held at the first's middle and before
        // it, filtered between them as Chrome's are, clear past the image.
        assert_eq!(pixel(&p, 80, 100), [255, 0, 0, 255]);
        let half = pixel(&p, 83, 100);
        assert!(half[3].abs_diff(140) <= 2 && half[0] == half[3], "{half:?}");
        let ramp: Vec<u8> = (80..90).map(|x| pixel(&p, x, 100)[3]).collect();
        assert!(ramp.windows(2).all(|w| w[0] >= w[1]), "{ramp:?}");
        assert!(ramp[2] > ramp[3] && ramp[3] > ramp[5], "{ramp:?}");
        assert_eq!(pixel(&p, 89, 100), [0; 4]);
        assert_eq!(pixel(&p, 100, 100), [0; 4]);
        // Sliding the band composites again from the same layer.
        scene.set_mask_offset(label, (20., 0.));
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!((stats.layer_repaints, stats.layer_cache_hits), (0, 1));
        assert_eq!(stats.effect_passes, 1);
        assert_eq!(pixel(&p, 81, 100), [0; 4]);
        assert_eq!(pixel(&p, 100, 100), [255, 0, 0, 255]);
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

/// A mask sized and placed in its box (`Scene::set_mask_layout`, CSS's
/// `mask-size` and `mask-position`): fitting in it, covering it, a
/// fraction of it, at fractions of the room to spare, following the box
/// as it resizes; its own size and offset aside.
#[test]
fn masks_size_and_place_themselves_in_their_box() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        // An 80 × 40 box at (40, 80), a square opaque mask over it.
        let label = rect(&mut scene, 40., 80., (80., 40.), RED);
        scene.set_mask(
            label,
            Some(ImageMask {
                image: mask_image(&[255]),
                offset: (0., 0.),
                size: (4., 4.),
            }),
        );
        let row =
            |p: &[u8]| -> Vec<bool> { (40..120).map(|x| pixel(p, x, 100)[3] > 128).collect() };
        let shown = |row: &[bool]| -> (usize, usize) {
            let first = row.iter().position(|on| *on).unwrap_or(80);
            let last = row.iter().rposition(|on| *on).map_or(0, |x| x + 1);
            (first, last)
        };
        let mut layout = |size, position| {
            scene.set_mask_layout(
                label,
                Some(MaskLayout {
                    size,
                    position,
                    ..Default::default()
                }),
            );
            let (_, p) = render(&mut gpu, &mut scene);
            shown(&row(&p))
        };
        // Fitting: 40 square, at the right.
        assert_eq!(
            layout(MaskSize::Contain, Some((1., 0.))),
            (40, 80),
            "direct={direct}"
        );
        // Covering: 80 square, all of it.
        assert_eq!(
            layout(MaskSize::Cover, Some((0.5, 0.5))),
            (0, 80),
            "direct={direct}"
        );
        // A quarter as wide, centred: 20 from 30.
        let quarter = MaskSize::Fraction(0.25, 1.);
        assert_eq!(
            layout(quarter, Some((0.5, 0.))),
            (30, 50),
            "direct={direct}"
        );
        // Its own size (4 square), at the left: no more.
        assert_eq!(
            layout(MaskSize::Given, Some((0., 0.5))),
            (0, 4),
            "direct={direct}"
        );
        // Its size and offset as the mask gives them once unset.
        scene.set_mask_layout(label, None);
        scene.set_mask_offset(label, (10., 18.));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(shown(&row(&p)), (10, 14), "direct={direct}");
        // Following the box: grown to 120 wide, the quarter is 30 from 45.
        scene.set_mask_layout(
            label,
            Some(MaskLayout {
                size: quarter,
                position: Some((0.5, 0.)),
                ..Default::default()
            }),
        );
        let mut style = scene.style(label);
        style.width = Some(120.);
        scene.set_style(label, style);
        let (_, p) = render(&mut gpu, &mut scene);
        let wide: Vec<bool> = (40..160).map(|x| pixel(&p, x, 100)[3] > 128).collect();
        assert_eq!(shown(&wide), (45, 75), "direct={direct}");
    }
}

/// A tiling mask (`MaskLayout::repeat`, CSS's `mask-repeat`) repeats from
/// where it lies, filtered across its seams, all the way across the box;
/// and shows nothing outside the box, where its tiles would reach a blur's
/// spread.
#[test]
fn tiling_masks_repeat_across_their_box_and_stop_at_it() {
    use zgx::decoration::ImageRepeat;
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let label = rect(&mut scene, 40., 80., (80., 40.), RED);
        // Stripes: an opaque texel and a clear one, 10 px a pair, across.
        scene.set_mask(
            label,
            Some(ImageMask {
                image: mask_image(&[255, 0]),
                offset: (0., 0.),
                size: (10., 40.),
            }),
        );
        let tiled = |repeat| {
            Some(MaskLayout {
                repeat,
                ..Default::default()
            })
        };
        scene.set_mask_layout(label, tiled(ImageRepeat::RepeatX));
        let (_, p) = render(&mut gpu, &mut scene);
        for x in (42..120).step_by(10) {
            let (on, off) = (pixel(&p, x, 100)[3], pixel(&p, x + 5, 100)[3]);
            assert!(on >= 250 && off <= 5, "x {x}: {on}, {off}; direct={direct}");
        }
        // Either side of a seam (50 px in), filtered across it: 0.4 and
        // 0.6 of the way from the clear texel to the opaque one.
        let seam = (pixel(&p, 89, 100)[3], pixel(&p, 90, 100)[3]);
        assert!(
            (90..=115).contains(&seam.0) && (140..=165).contains(&seam.1),
            "seam {seam:?}; direct={direct}"
        );
        // Once, the first pair alone.
        scene.set_mask_layout(label, tiled(ImageRepeat::NoRepeat));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 52, 100)[3], 0, "direct={direct}");
        assert!(pixel(&p, 42, 100)[3] >= 250, "direct={direct}");
        // Blurred, its spread reaches above the box, where a tile down
        // from 10 px above would show it: the box stops it.
        scene.set_effects(
            label,
            Effects {
                filter_blur: 3.,
                ..Default::default()
            },
        );
        scene.set_mask(
            label,
            Some(ImageMask {
                image: mask_image(&[255]),
                offset: (0., 0.),
                size: (80., 10.),
            }),
        );
        scene.set_mask_layout(label, tiled(ImageRepeat::NoRepeat));
        scene.set_mask_offset(label, (0., -10.));
        let (_, p) = render(&mut gpu, &mut scene);
        assert!(pixel(&p, 80, 78)[3] > 40, "spread; direct={direct}");
        assert_eq!(pixel(&p, 80, 100)[3], 0, "once; direct={direct}");
        scene.set_mask_layout(label, tiled(ImageRepeat::RepeatY));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 80, 78), [0; 4], "outside; direct={direct}");
        assert!(pixel(&p, 80, 100)[3] >= 250, "inside; direct={direct}");
        assert!(pixel(&p, 80, 118)[3] > 100, "bottom; direct={direct}");
        assert_eq!(pixel(&p, 80, 121), [0; 4], "below; direct={direct}");
    }
}

/// A mask read by luminance (`MaskMode::Luminance`, CSS's `mask-mode`)
/// shows by its colours' luminance times their alpha: black hides, white
/// shows, grey half; by alpha, opaque texels of any colour show whole. A
/// gradient mask's colours count too, its stops mixed premultiplied.
#[test]
fn luminance_masks_show_by_their_colours() {
    use zgx::canvas::GradientStop;
    use zgx::decoration::Gradient;
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let label = rect(&mut scene, 40., 80., (80., 40.), RED);
        // Black, white, grey (sRGB 128) and white at half alpha, 20 px each.
        let texels = [
            [0, 0, 0, 255],
            [255; 4],
            [128, 128, 128, 255],
            [255, 255, 255, 128],
        ];
        let image = zgx::image::ImageData::new(4, 1, texels.concat()).unwrap();
        scene.set_mask(
            label,
            Some(ImageMask {
                image: Arc::new(image),
                offset: (0., 0.),
                size: (80., 40.),
            }),
        );
        let mode = |mode| {
            Some(MaskLayout {
                mode,
                ..Default::default()
            })
        };
        let alphas = |p: &[u8]| [50, 70, 90, 110].map(|x| pixel(p, x, 100)[3]);
        // Pixel middles lie a fortieth of a texel past the texels': within
        // that much of their neighbours, filtered.
        let near =
            |got: [u8; 4], want: [u8; 4]| got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 8);
        scene.set_mask_layout(label, mode(MaskMode::Luminance));
        let (_, p) = render(&mut gpu, &mut scene);
        let got = alphas(&p);
        assert!(
            near(got, [0, 255, 128, 128]),
            "luminance {got:?}; direct={direct}"
        );
        scene.set_mask_layout(label, mode(MaskMode::Alpha));
        let (_, p) = render(&mut gpu, &mut scene);
        let got = alphas(&p);
        assert!(
            near(got, [255, 255, 255, 128]),
            "alpha {got:?}; direct={direct}"
        );
        // Opaque black to white, left to right.
        let stops = [(0., Color(0, 0, 0, 255)), (1., Color(255, 255, 255, 255))]
            .map(|(offset, color)| GradientStop { offset, color });
        scene.set_mask(label, None);
        scene.set_mask_gradient(
            label,
            Some(Gradient::Linear {
                angle: 0.,
                stops: Arc::new(stops),
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        let got = alphas(&p);
        assert!(
            got.iter().all(|a| *a >= 253),
            "gradient by alpha {got:?}; direct={direct}"
        );
        scene.set_mask_layout(label, mode(MaskMode::Luminance));
        let (_, p) = render(&mut gpu, &mut scene);
        let got = alphas(&p);
        assert!(
            near(got, [33, 97, 161, 225]),
            "gradient {got:?}; direct={direct}"
        );
        // From `transparent`, mixed premultiplied as CSS's stops are: white
        // fading in, by luminance as by alpha (mixed straight, grey fading
        // in, it would show a quarter of the way at the middle).
        let stops = [(0., Color(0, 0, 0, 0)), (1., Color(255, 255, 255, 255))]
            .map(|(offset, color)| GradientStop { offset, color });
        scene.set_mask_gradient(
            label,
            Some(Gradient::Linear {
                angle: 0.,
                stops: Arc::new(stops),
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        let got = alphas(&p);
        assert!(
            near(got, [33, 97, 161, 225]),
            "from transparent {got:?}; direct={direct}"
        );
    }
}

/// A mask of several layers (CSS's comma-separated `mask` with
/// `mask-composite`): a left half over a whole box, composited each way,
/// shows the node where the composite does; a layer's luminance counts.
#[test]
fn mask_layers_composite_over_each_other() {
    use zgx::scene::{MaskBox, MaskComposite, MaskImage, MaskLayer, MaskSize};
    let _gpu_fixture = gpu_fixture();
    let solid = |rgba: [u8; 4]| {
        MaskImage::Image(Arc::new(
            zgx::image::ImageData::new(1, 1, rgba.to_vec()).unwrap(),
        ))
    };
    let left = MaskLayout {
        size: MaskSize::Fraction(0.5, 1.),
        position: Some((0., 0.)),
        ..Default::default()
    };
    let whole = MaskLayout {
        size: MaskSize::Fraction(1., 1.),
        ..Default::default()
    };
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let label = rect(&mut scene, 40., 80., (80., 40.), RED);
        for (composite, mode, want) in [
            (MaskComposite::Add, MaskMode::Alpha, [255, 128]),
            (MaskComposite::Subtract, MaskMode::Alpha, [127, 0]),
            (MaskComposite::Intersect, MaskMode::Alpha, [128, 0]),
            (MaskComposite::Exclude, MaskMode::Alpha, [127, 128]),
            // Opaque grey (sRGB 128) by its luminance: half, where by its
            // alpha it'd show whole.
            (MaskComposite::Add, MaskMode::Luminance, [255, 128]),
        ] {
            let below = match mode {
                MaskMode::Alpha => solid([0, 0, 0, 128]),
                MaskMode::Luminance => solid([128, 128, 128, 255]),
            };
            let layers = [
                MaskLayer {
                    image: solid([0, 0, 0, 255]),
                    layout: left,
                    composite,
                    origin: MaskBox::Border,
                    clip: MaskBox::Border,
                },
                MaskLayer {
                    image: below,
                    layout: MaskLayout { mode, ..whole },
                    composite: MaskComposite::Add,
                    origin: MaskBox::Border,
                    clip: MaskBox::Border,
                },
            ];
            scene.set_mask_layers(label, Some(layers.into()));
            let (_, p) = render(&mut gpu, &mut scene);
            let got = [60, 100].map(|x| pixel(&p, x, 100)[3]);
            let near = got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2);
            assert!(
                near,
                "{composite:?} {mode:?}: {got:?}, not {want:?}; direct={direct}"
            );
        }
        scene.set_mask_layers(label, None);
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100)[3], 255, "unmasked; direct={direct}");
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
