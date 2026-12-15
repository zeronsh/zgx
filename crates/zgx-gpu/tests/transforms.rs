//! Local transforms (scale, rotation, skew) composite cached layers under a
//! matrix: pixels land where the transform puts them, and transform-only
//! changes repaint no layer content.
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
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
fn rotated(radians: f32) -> LocalTransform {
    LocalTransform {
        rotate: radians,
        ..LocalTransform::IDENTITY
    }
}
fn scaled(factor: f32) -> LocalTransform {
    LocalTransform {
        scale: (factor, factor),
        ..LocalTransform::IDENTITY
    }
}
const SIZE: u32 = 200;
fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * SIZE + x) * 4) as usize;
    pixels[at..at + 4].try_into().unwrap()
}
fn scene() -> Scene {
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    scene
}
/// An opaque `color` rect of `width` × `height` at (`x`, `y`).
fn rect(
    scene: &mut Scene,
    parent: NodeId,
    x: f32,
    y: f32,
    size: (f32, f32),
    color: Color,
) -> NodeId {
    let id = scene.append(parent, NodeKind::Rect(color), fixed(size.0, size.1));
    scene.set_transform(id, Transform { x, y });
    id
}
const RED: Color = Color(255, 0, 0, 255);
const BLUE: Color = Color(0, 0, 255, 255);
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

#[test]
fn rotated_square_lands_rotated_with_smooth_edges() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        let mut scene = scene();
        let root = scene.root();
        let square = rect(&mut scene, root, 70., 70., (60., 60.), RED);
        render(&mut gpu, &mut scene);
        scene.set_local_transform(square, rotated(FRAC_PI_4));
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 1);
        assert_eq!(pixel(&p, 100, 100), [255, 0, 0, 255]);
        // The diamond reaches 42 px from its centre: above the laid-out box...
        assert_eq!(pixel(&p, 100, 62), [255, 0, 0, 255]);
        // ...but not into its corners.
        assert_eq!(pixel(&p, 73, 73), [0; 4]);
        assert_eq!(pixel(&p, 127, 127), [0; 4]);
        // Edges are antialiased rather than stair-stepped.
        let row: Vec<u8> = (50..70).map(|x| pixel(&p, x, 100)[3]).collect();
        assert!(
            row.iter().any(|a| *a > 20 && *a < 235),
            "hard edge: {row:?}"
        );
        assert_eq!(row.first(), Some(&0));
        assert_eq!(row.last(), Some(&255));
    }
}

#[test]
fn scale_and_skew_place_pixels_by_their_matrix() {
    let _gpu_fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut scene = scene();
    let root = scene.root();
    let small = rect(&mut scene, root, 30., 30., (20., 20.), RED);
    let sheared = rect(&mut scene, root, 100., 100., (40., 40.), BLUE);
    scene.set_local_transform(small, scaled(2.));
    scene.set_local_transform(
        sheared,
        LocalTransform {
            skew: (FRAC_PI_4, 0.),
            ..LocalTransform::IDENTITY
        },
    );
    let (_, p) = render(&mut gpu, &mut scene);
    // Twice the size about its centre (40, 40): 20..60.
    assert_eq!(pixel(&p, 22, 22), [255, 0, 0, 255]);
    assert_eq!(pixel(&p, 57, 40), [255, 0, 0, 255]);
    assert_eq!(pixel(&p, 18, 40), [0; 4]);
    // Skewed about (120, 120): row y = 135 spans x 115..155.
    assert_eq!(pixel(&p, 150, 135), [0, 0, 255, 255]);
    assert_eq!(pixel(&p, 105, 135), [0; 4]);
    // Row y = 105 spans x 85..125.
    assert_eq!(pixel(&p, 88, 105), [0, 0, 255, 255]);
    assert_eq!(pixel(&p, 135, 105), [0; 4]);
}

#[test]
fn nested_transforms_compose_and_clip_inside_the_rotation() {
    let _gpu_fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut scene = scene();
    let root = scene.root();
    let panel = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(100., 100.),
    );
    scene.set_local_transform(
        panel,
        LocalTransform {
            scale: (2., 2.),
            origin: (0., 0.),
            ..LocalTransform::IDENTITY
        },
    );
    let card = rect(&mut scene, panel, 20., 20., (20., 20.), RED);
    scene.set_local_transform(card, rotated(FRAC_PI_4));
    let (stats, p) = render(&mut gpu, &mut scene);
    assert_eq!(stats.layer_repaints, 2);
    // The card's centre (30, 30) shows at (60, 60), its diamond 28 px out.
    assert_eq!(pixel(&p, 60, 60), [255, 0, 0, 255]);
    assert_eq!(pixel(&p, 60, 36), [255, 0, 0, 255]);
    assert_eq!(pixel(&p, 42, 42), [0; 4]);
    // Rotating the inner card repaints the panel's texture, not the card's.
    scene.set_local_transform(card, rotated(0.));
    let (stats, p) = render(&mut gpu, &mut scene);
    assert_eq!((stats.layer_repaints, stats.layer_cache_hits), (1, 0));
    assert_eq!(pixel(&p, 42, 42), [255, 0, 0, 255]);

    // A clipping card rotated a quarter turn clips its overflow to its
    // rotated box.
    let mut scene = self::scene();
    let root = scene.root();
    let clip = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        Style {
            clip: true,
            ..fixed(40., 40.)
        },
    );
    scene.set_transform(clip, Transform { x: 100., y: 100. });
    rect(&mut scene, clip, 0., 0., (80., 10.), BLUE);
    scene.set_local_transform(clip, rotated(FRAC_PI_2));
    let (_, p) = render(&mut gpu, &mut scene);
    // Rotated about (120, 120): the row runs down x 130..140, y 100..140.
    assert_eq!(pixel(&p, 135, 105), [0, 0, 255, 255]);
    assert_eq!(pixel(&p, 135, 138), [0, 0, 255, 255]);
    assert_eq!(pixel(&p, 135, 150), [0; 4]);
    assert_eq!(pixel(&p, 105, 105), [0; 4]);
}

#[test]
fn group_opacity_applies_once_to_a_rotated_layer() {
    let _gpu_fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut scene = scene();
    let root = scene.root();
    let group = scene.append(root, NodeKind::Container(Layout::Overlay), fixed(40., 40.));
    scene.set_transform(group, Transform { x: 80., y: 80. });
    rect(&mut scene, group, 0., 0., (40., 40.), RED);
    rect(&mut scene, group, 0., 0., (40., 40.), BLUE);
    scene.set_effects(
        group,
        Effects {
            opacity: 0.5,
            ..Default::default()
        },
    );
    scene.set_local_transform(group, rotated(FRAC_PI_4));
    let (_, p) = render(&mut gpu, &mut scene);
    // Blue over red, then halved once: no red shows through.
    // Half of 255 rounds either way, by GPU.
    let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    assert!(
        near(pixel(&p, 100, 100), [0, 0, 128, 128]),
        "{:?}",
        pixel(&p, 100, 100)
    );
    assert!(
        near(pixel(&p, 100, 75), [0, 0, 128, 128]),
        "{:?}",
        pixel(&p, 100, 75)
    );
}

#[test]
fn transform_only_frames_composite_cached_layers_without_repainting() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        let mut scene = scene();
        let root = scene.root();
        // Four labelled cards, far enough apart to damage separately.
        let cards: Vec<NodeId> = [(10., 10.), (110., 10.), (10., 110.), (110., 110.)]
            .into_iter()
            .map(|(x, y)| {
                let card =
                    scene.append(root, NodeKind::Container(Layout::Overlay), fixed(50., 30.));
                scene.set_transform(card, Transform { x, y });
                rect(&mut scene, card, 0., 0., (50., 30.), RED);
                scene.append(
                    card,
                    NodeKind::Text {
                        text: "card".into(),
                        color: Color(255, 255, 255, 255),
                        font_size: 12.,
                    },
                    fixed(50., 30.),
                );
                card
            })
            .collect();
        for card in &cards {
            scene.set_local_transform(*card, rotated(0.1));
        }
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 4);
        // Turned and still, their texts drew on the window (`device_text`);
        // moving, they go back into their layers, drawn once more.
        for card in &cards {
            scene.set_local_transform(*card, rotated(0.2));
        }
        assert_eq!(render(&mut gpu, &mut scene).0.layer_repaints, 4);
        let allocated = gpu.debug_cache_stats().layer_bytes;
        for frame in 1..=5 {
            for card in &cards {
                scene.set_local_transform(*card, rotated(0.1 + frame as f32 * 0.2));
            }
            let metal = gpu.debug_metal_frames();
            let (stats, _) = render(&mut gpu, &mut scene);
            // Where the adapter takes the direct Metal path (unified memory),
            // a transform-only frame takes it too.
            if direct && metal > 0 {
                assert!(gpu.debug_metal_frames() > metal);
            }
            if !direct {
                assert_eq!(gpu.debug_metal_frames(), 0);
            }
            assert_eq!(stats.layer_repaints, 0, "direct={direct}");
            assert_eq!(stats.layer_cache_hits, 4);
            assert_eq!(stats.layer_texture_allocations, 0);
            assert_eq!(stats.shaped_nodes, 0);
            assert_eq!(stats.glyph_uploads, 0);
            // One pass of four composites: no content is drawn again.
            assert_eq!(stats.render_passes, 1);
            assert_eq!(stats.instances, 4, "direct={direct}");
        }
        assert_eq!(gpu.debug_cache_stats().layer_bytes, allocated);
        // Back through identity and out again: the texture is kept. (The
        // other three, still now, draw their texts on the window: drawn once
        // more without them.)
        scene.set_local_transform(cards[0], LocalTransform::IDENTITY);
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 3);
        assert_eq!(gpu.debug_cache_stats().layer_textures, 4);
        scene.set_local_transform(cards[0], rotated(0.3));
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 0);
        assert_eq!(stats.layer_texture_allocations, 0);
    }
}

#[test]
fn raster_scale_rerenders_only_when_it_changes() {
    let _gpu_fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut scene = scene();
    let root = scene.root();
    let card = scene.append(root, NodeKind::Container(Layout::Overlay), fixed(100., 50.));
    scene.set_transform(card, Transform { x: 50., y: 75. });
    scene.append(
        card,
        NodeKind::Text {
            text: "zoom".into(),
            color: Color(255, 255, 255, 255),
            font_size: 12.,
        },
        fixed(100., 50.),
    );
    let tick = rect(&mut scene, root, 0., 0., (1., 1.), Color(0, 0, 0, 0));
    // A right angle: rasterized at its scale (off one, twice as fine).
    scene.set_local_transform(card, rotated(FRAC_PI_2));
    assert_eq!(render(&mut gpu, &mut scene).0.layer_repaints, 1);
    let bytes = gpu.debug_cache_stats().layer_bytes;
    // (scale, repaints). Smaller than laid out: √2 steps, three quarters
    // of a step of hysteresis. Larger, moving: the raster it has while it
    // is fine enough, else the next √2 step above (room to grow into).
    // (Its text, drawn on the window while it held still at a right
    // angle, goes back into the layer as it moves: drawn once more.)
    let steps = [
        (0.9, 1),
        (0.8, 0),
        (0.6, 1),
        (0.55, 0),
        (0.65, 0),
        (0.45, 1),
        (0.6, 0),
        (0.8, 1),
        (1.0, 1),
        (1.005, 0),
        (1.1, 1),
        (1.1, 0),
        (1.25, 0),
        (1.4, 0),
        (2.5, 1),
        (2.5, 0),
    ];
    for (factor, repaints) in steps {
        scene.set_local_transform(
            card,
            LocalTransform {
                rotate: FRAC_PI_2,
                ..scaled(factor)
            },
        );
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, repaints, "scale {factor}");
        // Its frame drawn once: the new scale's transform damaged it whole.
        if factor > 1. && repaints == 1 {
            assert_eq!(stats.layer_cache_hits, 0, "scale {factor}");
        }
    }
    // Held a frame, at its scale exactly; held on, kept.
    assert_eq!(hold(&mut gpu, &mut scene, tick).layer_repaints, 1);
    assert_eq!(hold(&mut gpu, &mut scene, tick).layer_repaints, 0);
    // Turned off the right angles at scale 1: twice as fine, which the
    // 2.5x raster held still is, though drawn once more: its text goes on
    // the pixels it shows on now (`LayerCache::fine`).
    scene.set_local_transform(card, rotated(0.2));
    assert_eq!(render(&mut gpu, &mut scene).0.layer_repaints, 1);
    // Off the right angles, rotation and skew at scale 1 never re-render.
    for angle in [0.5, 1.0, 2.0, 3.0] {
        scene.set_local_transform(
            card,
            LocalTransform {
                rotate: angle,
                skew: (angle * 0.1, 0.),
                ..LocalTransform::IDENTITY
            },
        );
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 0);
        assert_eq!(stats.layer_texture_allocations, 0);
    }
    // Magnified 3×, the layer renders finer than the window: more texels
    // (at 1× it may keep a texture a larger step allocated).
    scene.set_local_transform(card, scaled(3.));
    assert_eq!(render(&mut gpu, &mut scene).0.layer_repaints, 1);
    assert!(gpu.debug_cache_stats().layer_bytes > 4 * bytes);
}

/// Red pixels in column `x`.
fn column(pixels: &[u8], x: u32) -> u32 {
    (0..SIZE)
        .filter(|y| pixel(pixels, x, *y) == [255, 0, 0, 255])
        .count() as u32
}

#[test]
fn a_tilt_in_perspective_shows_the_nearer_side_larger() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        let mut scene = scene();
        let root = scene.root();
        let card = rect(&mut scene, root, 50., 50., (100., 100.), RED);
        render(&mut gpu, &mut scene);
        // Turned 30° about its vertical axis, seen from 300 points: its right
        // side goes away (shorter), its left comes nearer (taller).
        let tilt = LocalTransform {
            rotate_y: 30f32.to_radians(),
            perspective: 300.,
            ..LocalTransform::IDENTITY
        };
        scene.set_local_transform(card, tilt);
        let (stats, p) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, 1, "direct {direct}");
        let matrix = tilt.projective(Rect::new(50., 50., 100., 100.));
        let (left, top) = matrix.point(50., 50.);
        let (right, top_right) = matrix.point(150., 50.);
        assert!(top < 50. && top_right > 50., "{top} {top_right}");
        let (near, far) = (
            column(&p, left.ceil() as u32 + 2),
            column(&p, right.floor() as u32 - 2),
        );
        assert!(
            near > 100 && far < 100 && near > far + 10,
            "direct {direct}: {near} {far}"
        );
        // Its centre stays, and what it no longer covers is clear.
        assert_eq!(pixel(&p, 100, 100), [255, 0, 0, 255]);
        assert_eq!(pixel(&p, right.ceil() as u32 + 2, 100), [0; 4]);
        // Hits follow the projection: inside the tilted card, not past it.
        assert_eq!(scene.hit_test(left + 3., 100.), Some(card));
        assert_ne!(scene.hit_test(right + 3., 100.), Some(card));

        // Without perspective the tilt only narrows it, both sides alike.
        scene.set_local_transform(
            card,
            LocalTransform {
                perspective: 0.,
                ..tilt
            },
        );
        let (_, p) = render(&mut gpu, &mut scene);
        let half = 50. * 30f32.to_radians().cos();
        let (l, r) = (
            (100. - half).ceil() as u32 + 1,
            (100. + half).floor() as u32 - 1,
        );
        assert_eq!(column(&p, l), 100);
        assert_eq!(column(&p, r), 100);
        assert_eq!(pixel(&p, (100. + half).ceil() as u32 + 1, 100), [0; 4]);
    }
}

/// A tilted layer's edges cover each pixel they cross as far as the box
/// reaches into it, as Skia covers a quad's edges (by the pixel centre's
/// distance from the edge, in device pixels, plus half): the far side's
/// as the near side's, in perspective or not. Its texels' own filtering
/// covered them otherwise (the far edge a third of what it reaches).
#[test]
fn a_tilted_layers_edges_cover_pixels_as_far_as_they_reach() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        for perspective in [300., 0.] {
            let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
            gpu.set_direct_metal(direct);
            let mut scene = scene();
            let root = scene.root();
            let card = rect(&mut scene, root, 50., 50., (100., 100.), RED);
            render(&mut gpu, &mut scene);
            let tilt = LocalTransform {
                rotate_y: 40f32.to_radians(),
                perspective,
                ..LocalTransform::IDENTITY
            };
            scene.set_local_transform(card, tilt);
            let (_, p) = render(&mut gpu, &mut scene);
            // Turned about its vertical axis, its sides stay upright: on
            // the middle row, each crosses one pixel.
            let matrix = tilt.projective(Rect::new(50., 50., 100., 100.));
            let (left, _) = matrix.point(50., 100.);
            let (right, _) = matrix.point(150., 100.);
            for (x, cover) in [
                (left.floor(), 1. - left.fract()),
                (right.floor(), right.fract()),
            ] {
                let alpha = pixel(&p, x as u32, 100)[3];
                let expected = cover * 255.;
                assert!(
                    (f32::from(alpha) - expected).abs() <= 8.,
                    "direct {direct}, perspective {perspective}: pixel {x} {alpha}, not {expected}"
                );
            }
        }
    }
}

/// So are a layer's that a CSS transform turns in perspective, its map
/// alone saying it is transformed: its sides cross the middle row where
/// its map puts them, each pixel covered as far as the box reaches in.
#[test]
fn a_css_turned_layers_edges_cover_pixels_as_far_as_they_reach() {
    let _gpu_fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut scene = scene();
    let root = scene.root();
    let card = rect(&mut scene, root, 50., 50., (100., 100.), RED);
    scene.set_css_transform(
        card,
        Some(std::sync::Arc::new(zgx::css_transform::CssTransform {
            transform: zgx::css_transform::parse_transform("perspective(300px) rotateY(40deg)"),
            ..Default::default()
        })),
    );
    let (_, p) = render(&mut gpu, &mut scene);
    let (left, right) = {
        let items = scene.layer_items(None);
        let item = items.iter().find(|item| item.id == card).expect("painted");
        let map = item.projective().expect("mapped");
        (map.point(50., 100.).0, map.point(150., 100.).0)
    };
    for (x, cover) in [
        (left.floor(), 1. - left.fract()),
        (right.floor(), right.fract()),
    ] {
        let alpha = pixel(&p, x as u32, 100)[3];
        let expected = cover * 255.;
        assert!(
            (f32::from(alpha) - expected).abs() <= 8.,
            "pixel {x} {alpha}, not {expected} (edges at {left}, {right})"
        );
    }
}

/// A `size` × `size` window, cleared to transparent, at device scale 1.
fn window(size: u32) -> (GpuRenderer, Scene) {
    let gpu = GpuRenderer::new(size, size).unwrap();
    let mut scene = Scene::new(size as f32, size as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    (gpu, scene)
}
fn alphas(pixels: &[u8]) -> Vec<u8> {
    pixels.chunks(4).map(|p| p[3]).collect()
}
/// Pixels neither clear nor covered: what antialiasing and resampling smear.
fn partial(alphas: &[u8]) -> usize {
    alphas.iter().filter(|a| **a > 24 && **a < 231).count()
}
/// White text of `font_size` in a `width` × `height` box at (`x`, `y`).
fn label(scene: &mut Scene, x: f32, y: f32, size: (f32, f32), font_size: f32) -> NodeId {
    let root = scene.root();
    let card = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(size.0, size.1),
    );
    scene.set_transform(card, Transform { x, y });
    scene.append(
        card,
        NodeKind::Text {
            text: "zag".into(),
            color: Color(255, 255, 255, 255),
            font_size,
        },
        fixed(size.0, size.1),
    );
    card
}

#[test]
fn a_magnified_layer_rasterizes_at_the_scale_it_shows() {
    let _gpu_fixture = gpu_fixture();
    const WINDOW: u32 = 400;
    // Text 8× magnified about its corner, and the same text on a display
    // of 8× density: pixel for pixel alike, not a small raster stretched.
    let (mut gpu, mut scene) = window(WINDOW);
    let card = label(&mut scene, 20., 20., (40., 20.), 12.);
    scene.set_local_transform(
        card,
        LocalTransform {
            origin: (0., 0.),
            ..scaled(8.)
        },
    );
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let magnified = alphas(&gpu.readback().unwrap());
    let mut gpu = GpuRenderer::new(WINDOW, WINDOW).unwrap();
    gpu.set_scale_factor(8.);
    let mut scene = Scene::new(WINDOW as f32 / 8., WINDOW as f32 / 8.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    label(&mut scene, 2.5, 2.5, (40., 20.), 12.);
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let native = alphas(&gpu.readback().unwrap());
    let covered = native.iter().filter(|a| **a > 127).count();
    assert!(covered > 2000, "{covered}");
    let differ = magnified
        .iter()
        .zip(&native)
        .filter(|(a, b)| a.abs_diff(**b) > 48)
        .count();
    // Stretched, every edge smears over a band several pixels wide.
    assert!(
        differ * 50 < covered,
        "{differ} of {covered} pixels differ; partial {} vs {}",
        partial(&magnified),
        partial(&native)
    );
}

#[test]
fn a_pushed_in_line_keeps_its_hard_edges() {
    let _gpu_fixture = gpu_fixture();
    const WINDOW: u32 = 400;
    // A one-point line under a push, slight or deep, stays as hard-edged as
    // drawn: as wide as the scale makes it, a pixel of coverage each side.
    // At 20× the stage is past the budget whole: what shows of it is drawn.
    let (mut gpu, mut scene) = window(WINDOW);
    let root = scene.root();
    let stage = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(WINDOW as f32, WINDOW as f32),
    );
    rect(&mut scene, stage, 0., 195., (WINDOW as f32, 1.), RED);
    rect(&mut scene, stage, 195., 0., (1., WINDOW as f32), RED);
    // Something else changing: a frame after the push, the line holds.
    let tick = rect(&mut scene, root, 0., 0., (1., 1.), Color(0, 0, 0, 0));
    for push in [1.07, 1.0731, 2.5, 2.4567, 20.] {
        scene.set_local_transform(stage, scaled(push));
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        hold(&mut gpu, &mut scene, tick);
        let p = gpu.readback().unwrap();
        // Rows across the horizontal line, columns across the vertical one.
        let (at, _) = scaled(push)
            .projective(Rect::new(0., 0., WINDOW as f32, WINDOW as f32))
            .point(195., 195.);
        let near = (at.floor() as u32).saturating_sub(3)..((at + push).ceil() as u32 + 3);
        let row: Vec<u8> = near
            .clone()
            .map(|y| pixel_in(&p, WINDOW, 40, y)[3])
            .collect();
        let col: Vec<u8> = near.map(|x| pixel_in(&p, WINDOW, x, 40)[3]).collect();
        for profile in [row, col] {
            let soft = partial(&profile);
            assert!(soft <= 2, "scale {push}: {profile:?}");
            let full = profile.iter().filter(|a| **a >= 231).count() as f32;
            assert!((full - push).abs() <= 1., "scale {push}: {profile:?}");
        }
    }
}
/// A frame with `tick` changed and nothing else, drawn whole (as a video's
/// are): what moved last frame holds still in this one.
fn hold(gpu: &mut GpuRenderer, scene: &mut Scene, tick: NodeId) -> zgx_gpu::GpuStats {
    let level = match scene.kind(tick) {
        NodeKind::Rect(Color(_, _, _, a)) => a ^ 1,
        _ => 0,
    };
    scene.set_kind(tick, NodeKind::Rect(Color(0, 0, 0, level)));
    scene.flush();
    gpu.render(scene, &[Rect::new(0., 0., 4096., 4096.)])
        .unwrap()
}
fn pixel_in(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    pixels[at..at + 4].try_into().unwrap()
}

#[test]
fn a_deep_push_draws_what_shows_and_keeps_it_while_that_holds() {
    let _gpu_fixture = gpu_fixture();
    const WINDOW: u32 = 400;
    let (mut gpu, mut scene) = window(WINDOW);
    let root = scene.root();
    let stage = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(WINDOW as f32, WINDOW as f32),
    );
    rect(&mut scene, stage, 0., 195., (WINDOW as f32, 1.), RED);
    let frame = |gpu: &mut GpuRenderer, scene: &mut Scene| {
        let damage = scene.flush().damage;
        gpu.render(scene, &damage).unwrap()
    };
    frame(&mut gpu, &mut scene);
    // 20×: whole, the stage would take 256 MB; what shows takes the window.
    scene.set_local_transform(stage, scaled(20.));
    assert_eq!(frame(&mut gpu, &mut scene).layer_repaints, 1);
    let cache = gpu.debug_cache_stats();
    assert_eq!(cache.layers_coarser, 0);
    assert!(cache.layer_bytes < 4 * 4 * (WINDOW * WINDOW) as usize);
    // Panned a little, it shows from what was drawn around the view...
    scene.set_transform(stage, Transform { x: 30., y: -30. });
    let stats = frame(&mut gpu, &mut scene);
    assert_eq!((stats.layer_repaints, stats.layer_cache_hits), (0, 1));
    // ...and far, it draws what shows there.
    scene.set_transform(stage, Transform { x: 300., y: 0. });
    assert_eq!(frame(&mut gpu, &mut scene).layer_repaints, 1);
    let p = gpu.readback().unwrap();
    // Its line still where the push puts it, a hard 20 pixels.
    let (_, y) = scaled(20.)
        .projective(Rect::new(0., 0., WINDOW as f32, WINDOW as f32))
        .point(0., 195.);
    let col: Vec<u8> = (y as u32 - 2..y as u32 + 22)
        .map(|y| pixel_in(&p, WINDOW, 200, y)[3])
        .collect();
    assert_eq!(col.iter().filter(|a| **a == 255).count(), 20, "{col:?}");
    assert_eq!(partial(&col), 0, "{col:?}");
}

/// What shows comes down through a layer that isn't magnified itself: one
/// magnified inside it, past its budget whole, draws what the window shows of
/// the two, not all that the layer around it holds.
#[test]
fn a_deep_push_inside_a_plain_layer_draws_what_the_window_shows() {
    let _gpu_fixture = gpu_fixture();
    const WINDOW: u32 = 400;
    const WRAP: f32 = 1000.;
    let (mut gpu, mut scene) = window(WINDOW);
    let root = scene.root();
    let wrap = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        Style {
            clip: true,
            ..fixed(WRAP, WRAP)
        },
    );
    scene.set_isolated(wrap, true);
    let stage = scene.append(
        wrap,
        NodeKind::Container(Layout::Overlay),
        fixed(WRAP, WRAP),
    );
    // At 20× about the stage's centre, y = 485 lands at 200 in the window.
    rect(&mut scene, stage, 0., 485., (WRAP, 1.), RED);
    scene.flush();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    scene.set_local_transform(stage, scaled(20.));
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let cache = gpu.debug_cache_stats();
    assert_eq!(cache.layers_coarser, 0);
    // The plain layer's own 4 MB, and for the stage the window's 400 square
    // and room around it (not the 1000 square the plain layer holds, 9 MB).
    assert!(
        cache.layer_bytes < 8 << 20,
        "{} bytes of layers",
        cache.layer_bytes
    );
    let p = gpu.readback().unwrap();
    let col: Vec<u8> = (190..230)
        .map(|y| pixel_in(&p, WINDOW, 200, y)[3])
        .collect();
    assert_eq!(col.iter().filter(|a| **a > 100).count(), 20, "{col:?}");
}

#[test]
fn a_glyph_magnified_past_the_atlas_still_draws() {
    let _gpu_fixture = gpu_fixture();
    const WINDOW: u32 = 400;
    let (mut gpu, mut scene) = window(WINDOW);
    let root = scene.root();
    let stage = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(WINDOW as f32, WINDOW as f32),
    );
    let label = scene.append(
        stage,
        NodeKind::Text {
            text: "l".into(),
            color: Color(255, 255, 255, 255),
            font_size: 40.,
        },
        fixed(40., 60.),
    );
    scene.set_transform(label, Transform { x: 190., y: 170. });
    let frame = |gpu: &mut GpuRenderer, scene: &mut Scene| {
        let damage = scene.flush().damage;
        let stats = gpu.render(scene, &damage).unwrap();
        (stats, gpu.readback().unwrap())
    };
    let (_, p) = frame(&mut gpu, &mut scene);
    // The stem's middle, where the push goes in.
    let ink: Vec<u32> = (0..WINDOW)
        .filter(|x| (0..WINDOW).any(|y| pixel_in(&p, WINDOW, *x, y)[3] > 128))
        .collect();
    let stem = (ink[0] + ink[ink.len() - 1]) as f32 / 2. + 0.5;
    // 40 points at 80× is a glyph of 3,200 pixels, past what the atlas
    // rasterizes: the layer draws again no finer than the glyph fits, and
    // the stem still covers the middle of the window, not a gap. Deeper,
    // that raster serves on; back within the atlas, it is exact again.
    for (push, repaints) in [(80., 2), (85., 0), (30., 1), (90., 1)] {
        scene.set_local_transform(
            stage,
            LocalTransform {
                origin: (stem / WINDOW as f32, 0.5),
                ..scaled(push)
            },
        );
        let (stats, p) = frame(&mut gpu, &mut scene);
        assert_eq!(gpu.take_issues(), Vec::<String>::new());
        assert_eq!(stats.layer_repaints, repaints, "scale {push}");
        assert_eq!(pixel_in(&p, WINDOW, 200, 200)[3], 255, "scale {push}");
        assert_eq!(gpu.debug_cache_stats().layers_coarser, 0);
    }
}

const PARAGRAPH: (u32, u32) = (400, 240);
/// A paragraph in a 300 × 150 box, and a node beside it in the box that
/// can change each frame, as a film's content does (its layer then drawn
/// again every frame).
fn paragraph(scene: &mut Scene) -> (NodeId, NodeId) {
    let root = scene.root();
    let card = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(300., 150.),
    );
    scene.append(
        card,
        NodeKind::Text {
            text: "The quick brown fox jumps over the lazy dog. Pack my box with five \
                   dozen liquor jugs. How vexingly quick daft zebras jump! Sphinx of \
                   black quartz, judge my vow."
                .into(),
            color: Color(255, 255, 255, 255),
            font_size: 13.,
        },
        fixed(300., 150.),
    );
    let blink = scene.append(card, NodeKind::Rect(Color(0, 0, 0, 255)), fixed(2., 2.));
    scene.set_transform(blink, Transform { x: 0., y: 146. });
    (card, blink)
}
/// The paragraph's box corner at `corner` and scaled `scale` about it.
fn place(scene: &mut Scene, card: NodeId, (corner, scale): ((f32, f32), f32)) {
    scene.set_transform(
        card,
        Transform {
            x: corner.0,
            y: corner.1,
        },
    );
    scene.set_local_transform(
        card,
        LocalTransform {
            scale: (scale, scale),
            origin: (0., 0.),
            ..LocalTransform::IDENTITY
        },
    );
}
/// How much a moving paragraph's frames differ from each other once the
/// motion is taken out: each pixel of a frame against the last frame's at
/// the same point of the paragraph (bilinearly between its pixels), root
/// mean square over the pixels either shows ink in, in levels of 255.
/// `at(frame)`: its corner and scale. A picture moved rigidly scores above
/// zero too (resampled twice): about 11 panned, 30 zoomed, for this one
/// drawn 4× and box-filtered, or composited from a √2 raster.
fn wobble(at: impl Fn(u32) -> ((f32, f32), f32), frames: u32) -> f32 {
    let (width, height) = PARAGRAPH;
    let mut gpu = GpuRenderer::new(width, height).unwrap();
    let mut scene = Scene::new(width as f32, height as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let (card, blink) = paragraph(&mut scene);
    let gray = |p: &[u8], x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            return 0.;
        }
        f32::from(p[((y as u32 * width + x as u32) * 4) as usize])
    };
    let mut last: Option<(Vec<u8>, (f32, f32), f32)> = None;
    let (mut sum, mut count) = (0f64, 0u64);
    for frame in 0..frames {
        let (corner, scale) = at(frame);
        place(&mut scene, card, (corner, scale));
        scene.set_kind(blink, NodeKind::Rect(Color((frame % 2) as u8, 0, 0, 255)));
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let p = gpu.readback().unwrap();
        if let Some((before, was, was_scale)) = &last {
            for y in 0..height as i32 {
                for x in 0..width as i32 {
                    // The paragraph's point under this pixel's middle, and
                    // where the last frame showed it.
                    let px = (x as f32 + 0.5 - corner.0) / scale;
                    let py = (y as f32 + 0.5 - corner.1) / scale;
                    let (bx, by) = (was.0 + px * was_scale - 0.5, was.1 + py * was_scale - 0.5);
                    let (x0, y0) = (bx.floor(), by.floor());
                    let (fx, fy) = (bx - x0, by - y0);
                    let (x0, y0) = (x0 as i32, y0 as i32);
                    let then = gray(before, x0, y0) * (1. - fx) * (1. - fy)
                        + gray(before, x0 + 1, y0) * fx * (1. - fy)
                        + gray(before, x0, y0 + 1) * (1. - fx) * fy
                        + gray(before, x0 + 1, y0 + 1) * fx * fy;
                    let now = gray(&p, x, y);
                    if now > 8. || then > 8. {
                        sum += f64::from((now - then) * (now - then));
                        count += 1;
                    }
                }
            }
        }
        last = Some((p, corner, scale));
    }
    (sum / count.max(1) as f64).sqrt() as f32
}

#[test]
fn text_under_a_moving_transform_moves_as_one_picture() {
    let _gpu_fixture = gpu_fixture();
    // Zoomed slowly from 1 to 1.3 over 60 frames, panned a tenth of a pixel
    // a frame, and both, its content changing all the while. Drawn afresh
    // at each frame's scale, its glyphs and lines landed on other pixels
    // each frame: 70, 44 and 77. As one picture: within the floor above.
    let zoom = |f: u32| ((20., 20.), 1. + 0.3 * f as f32 / 60.);
    let pan = |f: u32| ((20.3 + 0.1 * f as f32, 20.), 1.15);
    let both = |f: u32| ((20.3 + 0.1 * f as f32, 20.), 1. + 0.3 * f as f32 / 60.);
    let measured = [wobble(zoom, 61), wobble(pan, 61), wobble(both, 61)];
    assert!(
        measured[0] < 34. && measured[1] < 14. && measured[2] < 35.,
        "zoom, pan, both: {measured:?}"
    );

    // Come to rest, it is drawn at its scale exactly: as sharp as a
    // paragraph shown there from the start.
    let (width, height) = PARAGRAPH;
    let whole = [Rect::new(0., 0., width as f32, height as f32)];
    let mut gpu = GpuRenderer::new(width, height).unwrap();
    let mut scene = Scene::new(width as f32, height as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let (card, blink) = paragraph(&mut scene);
    for frame in 0..=60 {
        place(&mut scene, card, both(frame));
        scene.flush();
        gpu.render(&scene, &whole).unwrap();
    }
    scene.set_kind(blink, NodeKind::Rect(Color(1, 0, 0, 255)));
    scene.flush();
    let stats = gpu.render(&scene, &whole).unwrap();
    assert_eq!(stats.layer_repaints, 1);
    let rest = gpu.readback().unwrap();
    let mut fresh = GpuRenderer::new(width, height).unwrap();
    let mut scene = Scene::new(width as f32, height as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let (card, blink) = paragraph(&mut scene);
    scene.set_kind(blink, NodeKind::Rect(Color(1, 0, 0, 255)));
    place(&mut scene, card, both(60));
    scene.flush();
    fresh.render(&scene, &whole).unwrap();
    let first = fresh.readback().unwrap();
    let differ = rest
        .iter()
        .zip(&first)
        .filter(|(a, b)| a.abs_diff(**b) > 1)
        .count();
    let most = rest.iter().zip(&first).map(|(a, b)| a.abs_diff(*b)).max();
    assert_eq!(differ, 0, "{differ} channels differ, by up to {most:?}");
}

#[test]
fn a_moving_layer_waiting_on_a_picture_draws_each_frame_once() {
    let _gpu_fixture = gpu_fixture();
    // A magnified board drifting by fractions of a point, waiting on a
    // picture all the while: drawn again every frame, and again within the
    // frame when its corner moves (`layer_shifted`). Its texel grid where
    // it was, its corner never moves: each frame draws it once at most,
    // however long it drifts. (Worked out again from where it last landed, the
    // corner wandered by a texel between a frame's drawings, which drew it
    // again, and in a long render without end.)
    const WINDOW: u32 = 300;
    let (mut gpu, mut scene) = window(WINDOW);
    let root = scene.root();
    let board = scene.append(root, NodeKind::Container(Layout::Overlay), fixed(120., 80.));
    rect(&mut scene, board, 0., 0., (120., 80.), RED);
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(400, 400, image::Rgba([0, 0, 255, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let picture = zgx_gpu::assets::decode_image_kept(std::sync::Arc::from(png)).unwrap();
    let held = scene.append(board, NodeKind::Image(picture), fixed(20., 20.));
    scene.set_transform(held, Transform { x: 10., y: 10. });
    let whole = [Rect::new(0., 0., WINDOW as f32, WINDOW as f32)];
    for frame in 0..600 {
        let t = frame as f32;
        scene.set_transform(
            board,
            Transform {
                x: 37.3 + t * 0.0137,
                y: 41.7 + t * 0.0291,
            },
        );
        scene.set_local_transform(
            board,
            LocalTransform {
                scale: (1.9 + t * 1e-4, 1.9 + t * 1e-4),
                ..LocalTransform::IDENTITY
            },
        );
        scene.flush();
        let stats = gpu.render(&scene, &whole).unwrap();
        // (None, once the picture is in.)
        assert!(stats.layer_repaints <= 1, "frame {frame}: {stats:?}");
    }
}

#[test]
fn layers_not_drawn_give_way_to_a_moving_layer_and_its_new_text() {
    let _gpu_fixture = gpu_fixture();
    // Layers drawn once and hidden since (still layers, their textures
    // kept) holding all of the 64 MB budget; then a magnified board in
    // motion, blurred a little (so not drawn in part), a word appearing in
    // it midway. The hidden layers give way: the board is drawn at its
    // scale, its word there the frame it appears.
    const WINDOW: u32 = 400;
    let (mut gpu, mut scene) = window(WINDOW);
    let root = scene.root();
    let whole = [Rect::new(0., 0., WINDOW as f32, WINDOW as f32)];
    let old: Vec<NodeId> = (0..16)
        .map(|_| {
            let id = scene.append(
                root,
                NodeKind::Container(Layout::Overlay),
                fixed(1000., 1000.),
            );
            scene.set_isolated(id, true);
            rect(&mut scene, id, 0., 0., (1000., 1000.), Color(0, 0, 30, 255));
            id
        })
        .collect();
    scene.flush();
    gpu.render(&scene, &whole).unwrap();
    for id in &old {
        scene.set_effects(
            *id,
            Effects {
                opacity: 0.,
                ..Default::default()
            },
        );
    }
    let board = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(600., 400.),
    );
    scene.set_effects(
        board,
        Effects {
            filter_blur: 0.25,
            ..Default::default()
        },
    );
    let word = scene.append(
        board,
        NodeKind::Text {
            text: "Hello".into(),
            color: Color(255, 255, 255, 255),
            font_size: 30.,
        },
        fixed(600., 400.),
    );
    scene.set_effects(
        word,
        Effects {
            opacity: 0.,
            ..Default::default()
        },
    );
    for frame in 0..20 {
        let s = 1.3 + frame as f32 * 0.01;
        scene.set_local_transform(
            board,
            LocalTransform {
                scale: (s, s),
                origin: (0., 0.),
                ..LocalTransform::IDENTITY
            },
        );
        if frame == 10 {
            scene.set_effects(word, Effects::default());
        }
        scene.flush();
        gpu.render(&scene, &whole).unwrap();
        let p = gpu.readback().unwrap();
        let ink = p.chunks(4).filter(|c| c[0] > 160).count();
        assert_eq!(ink > 200, frame >= 10, "frame {frame}: {ink} pixels of ink");
        assert_eq!(gpu.debug_cache_stats().layers_coarser, 0, "frame {frame}");
    }
}

/// A card's two faces back to back, each with its back hidden, as CSS's
/// `backface-visibility: hidden`: the one facing the eye shows and takes the
/// pointer, the one turned away shows nothing of itself or what it holds;
/// turned half a turn more, the other. Without it, a face turned away
/// shows, mirrored, as Chrome's does.
#[test]
fn a_face_turned_away_with_its_back_hidden_shows_nothing() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        let mut scene = scene();
        let root = scene.root();
        // Each face a box holding its colour, so what it holds goes with it.
        let face = |scene: &mut Scene, color| {
            let face = scene.append(
                root,
                NodeKind::Container(Layout::Overlay),
                fixed(100., 100.),
            );
            scene.set_transform(face, Transform { x: 50., y: 50. });
            scene.append(face, NodeKind::Rect(color), fixed(100., 100.));
            face
        };
        let front = face(&mut scene, RED);
        let back = face(&mut scene, BLUE);
        let turned = |turns: f32| LocalTransform {
            rotate_y: turns * std::f32::consts::PI,
            perspective: 400.,
            ..LocalTransform::IDENTITY
        };
        scene.set_backface_hidden(front, true);
        scene.set_backface_hidden(back, true);
        scene.set_local_transform(front, turned(0.));
        scene.set_local_transform(back, turned(1.));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), [255, 0, 0, 255], "direct {direct}");
        assert_eq!(pixel(&p, 60, 60), [255, 0, 0, 255], "direct {direct}");
        let hit = scene.hit_test(100., 100.);
        assert!(hit == Some(front) || scene.ancestors(hit.unwrap()).any(|a| a == front));
        // Half a turn more: the back faces the eye.
        scene.set_local_transform(front, turned(1.));
        scene.set_local_transform(back, turned(2.));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), [0, 0, 255, 255], "direct {direct}");
        assert_eq!(pixel(&p, 60, 60), [0, 0, 255, 255], "direct {direct}");
        let hit = scene.hit_test(100., 100.);
        assert!(hit == Some(back) || scene.ancestors(hit.unwrap()).any(|a| a == back));
        // The back alone, turned away: nothing there, nor a hit.
        scene.set_local_transform(back, turned(1.));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), [0; 4], "direct {direct}");
        let hit = scene.hit_test(100., 100.);
        assert!(hit.is_none_or(|hit| hit == root), "{hit:?}");
        // Its back shown (CSS's default): there, mirrored.
        scene.set_backface_hidden(back, false);
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), [0, 0, 255, 255], "direct {direct}");
    }
}

/// A card turned past a quarter about its vertical axis, seen from its
/// parent's perspective (CSS's `perspective` on the parent): its plane runs
/// back behind the eye at the window's origin, though the card itself is
/// in front, so its divisor's constant is negative. It shows where Chrome
/// puts it (its corners worked out in 4×4 matrices), its near side the
/// taller; with its back hidden it still shows (its face is to the eye),
/// and turned the other way it shows nothing and isn't hit.
#[test]
fn a_child_turned_past_a_quarter_shows_where_its_parents_eye_sees_it() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        let mut scene = scene();
        let root = scene.root();
        // Seen from 100 points in front of (200, 100).
        scene.set_child_perspective(root, Some((100., (1., 0.5))));
        let card = rect(&mut scene, root, 100., 70., (60., 60.), RED);
        let turned = |degrees: f32| LocalTransform {
            rotate_y: degrees.to_radians(),
            ..LocalTransform::IDENTITY
        };
        scene.set_local_transform(card, turned(100.));
        let (_, p) = render(&mut gpu, &mut scene);
        // Corners (108.0, 57.4), (141.9, 76.8), (141.9, 123.2), (108.0, 142.6).
        assert_eq!(pixel(&p, 125, 100), [255, 0, 0, 255], "direct {direct}");
        assert_eq!(pixel(&p, 105, 100), [0; 4], "direct {direct}");
        assert_eq!(pixel(&p, 145, 100), [0; 4], "direct {direct}");
        let (near, far) = (column(&p, 110), column(&p, 140));
        assert!(
            (80..=86).contains(&near) && (44..=50).contains(&far),
            "direct {direct}: {near} {far}"
        );
        assert_eq!(scene.hit_test(125., 100.), Some(card));

        scene.set_backface_hidden(card, true);
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(
            pixel(&p, 125, 100),
            [255, 0, 0, 255],
            "its face is to the eye"
        );
        // Turned the other way, its back is: nothing of it shows or hits.
        scene.set_local_transform(card, turned(-100.));
        let (_, p) = render(&mut gpu, &mut scene);
        assert!((0..SIZE).all(|x| column(&p, x) == 0), "direct {direct}");
        assert_ne!(scene.hit_test(125., 100.), Some(card));
        // Shown again as it turns back.
        scene.set_backface_hidden(card, false);
        let (_, p) = render(&mut gpu, &mut scene);
        assert!(column(&p, 125) > 40, "direct {direct}");
    }
}

/// Two faces back to back in a box keeping them in 3D (`set_preserve_3d`),
/// each hiding its back: turned a little, the front shows; turned past a
/// quarter, the back, as a card flips. Neither is drawn flat on the box,
/// where both would face the eye.
#[test]
fn faces_kept_in_3d_show_one_at_a_time_as_their_box_turns() {
    let _gpu_fixture = gpu_fixture();
    for direct in [true, false] {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        let mut scene = scene();
        let root = scene.root();
        scene.set_child_perspective(root, Some((300., (0.5, 0.5))));
        let card = scene.append(root, NodeKind::Container(Layout::Overlay), fixed(100., 80.));
        scene.set_transform(card, Transform { x: 50., y: 60. });
        scene.set_preserve_3d(card, true);
        let front = rect(&mut scene, card, 0., 0., (100., 80.), RED);
        let back = rect(&mut scene, card, 0., 0., (100., 80.), BLUE);
        scene.set_local_transform(
            back,
            LocalTransform {
                rotate_y: std::f32::consts::PI,
                ..LocalTransform::IDENTITY
            },
        );
        scene.set_backface_hidden(front, true);
        scene.set_backface_hidden(back, true);
        for (degrees, shown, hit) in [(20f32, RED, front), (160., BLUE, back)] {
            scene.set_local_transform(
                card,
                LocalTransform {
                    rotate_y: degrees.to_radians(),
                    ..LocalTransform::IDENTITY
                },
            );
            let (_, p) = render(&mut gpu, &mut scene);
            let Color(r, g, b, a) = shown;
            assert_eq!(
                pixel(&p, 100, 100),
                [r, g, b, a],
                "direct {direct}, {degrees}"
            );
            assert_eq!(scene.hit_test(100., 100.), Some(hit), "{degrees}");
        }
    }
}

/// A layer shown smaller, still, rasterizes at the scale it shows at, its
/// texels on the window's pixels, as Chrome draws it: a box whose edges
/// land on whole pixels keeps them hard, though the layer's corner lands
/// on a half pixel (0.55 about the centre: 22.5). Rasterized at the √2
/// step below (0.5) and sampled up, or half a texel off, they smear.
#[test]
fn a_still_shrunk_layer_keeps_its_edges_hard() {
    let _gpu_fixture = gpu_fixture();
    for (scale, (from, to)) in [(0.55, (28, 72)), (0.7, (22, 78)), (0.9, (14, 86))] {
        let (mut gpu, mut scene) = window(SIZE);
        let root = scene.root();
        let stage = scene.append(
            root,
            NodeKind::Container(Layout::Overlay),
            fixed(100., 100.),
        );
        rect(&mut scene, stage, 10., 10., (80., 80.), RED);
        scene.set_local_transform(stage, scaled(scale));
        let (_, p) = render(&mut gpu, &mut scene);
        let a = alphas(&p);
        let row: Vec<u8> = (from - 3..to + 3)
            .map(|x| a[(50 * SIZE + x) as usize])
            .collect();
        assert_eq!(partial(&a), 0, "scale {scale}: {row:?}");
        let covered = a.iter().filter(|a| **a >= 231).count();
        assert_eq!(
            covered,
            ((to - from) * (to - from)) as usize,
            "scale {scale}"
        );
    }
}

/// A still, shrunk layer's edges between pixels are covered once, by its
/// raster (at its scale, on the window's pixels): its composite edges it
/// at its content's enclosing texels, as Chrome's compositor does, not at
/// its box's edges again, which halved them (0.55 about the centre takes
/// the box's left edge at 11 to 28.55: 45% of pixel 28 covered).
#[test]
fn a_still_shrunk_layers_edges_are_covered_once() {
    use zgx::{compose::prelude::*, widgets::Ui};
    let _gpu_fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut ui = Ui::new(SIZE as f32, SIZE as f32);
    // Rounded: its edges where they fall, not snapped to the raster's
    // pixels as a plain rect's are. Scaled itself, so its box is what its
    // layer paints.
    let shape = div()
        .absolute()
        .left(11.)
        .top(11.)
        .w(78.)
        .h(78.)
        .rounded(6.)
        .bg(rgb(0xff0000))
        .scale_xy(0.55, 0.55);
    ui.mount(div().w(100.).h(100.).child(shape));
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let a = alphas(&gpu.readback().unwrap());
    let row: Vec<u8> = (26..32).map(|x| a[(50 * SIZE + x) as usize]).collect();
    // 45% of 255, give or take the raster's own filtering (covered twice,
    // 86).
    assert!(row[2].abs_diff(115) <= 12, "{row:?}");
    assert!(row[3] >= 250, "{row:?}");
}

/// Text in a still layer shown smaller has its baseline where Chrome's
/// goes: laid out on a whole pixel at the window's scale, then scaled and
/// put on a pixel, not laid out on a pixel of the smaller scale (18
/// points at 0.9 on a display of 2×: a pixel higher). The window's scale
/// as it is: 16 point Geist's normal line is 31 pixels at 1.5×, with no
/// leading over its ascent and descent there, but a pixel less above its
/// baseline at 1.35 over 0.9 in f32 (1.4999999), floored. Lower in its
/// box, its top between pixels of the smaller scale, the baseline is
/// rounded with that fraction, once, as Chrome puts the glyphs on a pixel
/// of the layer: not each rounded apart (a pixel low at 1.5x and 0.9).
#[test]
fn text_shown_smaller_keeps_its_baseline_where_it_is_laid_out() {
    let _gpu_fixture = gpu_fixture();
    const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
    // The last row its glyphs ink at `window`, drawn at `shown` about its
    // box's corner, in Geist or the default face.
    let last_row = |window: f32, shown: f32, size: f32, geist: bool, inset: f32| {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_scale_factor(window);
        let mut scene = Scene::new(SIZE as f32 / window, SIZE as f32 / window);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        // As a window's host does: its lines' normal height in its pixels.
        scene.set_pixel_scale(window);
        let card = label(&mut scene, 10., 10., (60., 24.), size);
        let text = scene.children(card)[0];
        // Down in its box by layout, as a padded label's text is.
        let mut style = scene.style(text).clone();
        style.margin.top = inset;
        scene.set_style(text, style);
        scene.set_kind(
            text,
            NodeKind::Text {
                text: "HH".into(),
                color: Color(255, 255, 255, 255),
                font_size: size,
            },
        );
        if geist {
            zgx_gpu::text::FontData::new(GEIST.to_vec())
                .unwrap()
                .install(&mut gpu.text_system().borrow_mut());
            scene.set_font(
                text,
                zgx::text_layout::FontStyle {
                    family: zgx::text_layout::FontFamily::Named("Geist".into()),
                    ..Default::default()
                },
            );
        }
        if shown != 1. {
            scene.set_local_transform(
                card,
                LocalTransform {
                    origin: (0., 0.),
                    ..scaled(shown)
                },
            );
        }
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let a = alphas(&gpu.readback().unwrap());
        (0..SIZE)
            .rev()
            .find(|y| (0..SIZE).any(|x| a[(y * SIZE + x) as usize] > 127))
            .expect("inked")
    };
    // Those where the roundings part, at each of a few places down in
    // its box. A place where the baseline falls on a half exactly (35 at
    // 0.9) goes as f32 rounds the product, in Chrome as here: none here.
    for (window, size, shown, geist) in [
        (2., 18., 0.9, false),
        (2., 18., 0.7, false),
        (2., 12., 0.8, false),
        (1.5, 16., 0.9, true),
        (1.5, 16., 0.7, true),
    ] {
        // (On whole pixels of the window: its top a fraction there is
        // scaled with that fraction, not snapped first.)
        for inset in [0., 2., 4., 6.] {
            // Its box's corner at 10 points; its baseline the row after its
            // ink.
            let corner = 10. * window;
            let laid = last_row(window, 1., size, geist, inset) + 1 - corner as u32;
            let exact = corner + laid as f32 * shown;
            if (exact.fract() - 0.5).abs() < 0.01 {
                continue;
            }
            assert_eq!(
                last_row(window, shown, size, geist, inset),
                exact.round() as u32 - 1,
                "{size} at {shown} at {window}x, {inset} down: laid out {laid} below its box"
            );
        }
    }
}

/// A box moved toward the eye in perspective (`translateZ`) rasterizes as
/// Chrome's composited layer does: at the scale it shows at (1.25), its
/// texels counted from its own corner, not put on the window's pixels.
/// So two halves that abut at its middle (texel 37.5) each cover half of
/// the texel they share, and the ground shows a little through it, as it
/// does in Chrome; on the window's pixels they met edge to edge.
#[test]
fn a_box_moved_forward_in_depth_keeps_its_texels_from_its_corner() {
    use zgx::{compose::prelude::*, style::Styles, widgets::Ui};
    let _gpu_fixture = gpu_fixture();
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let mut ui = Ui::new(SIZE as f32, SIZE as f32);
    let half = || div().w(30.).h(40.).bg(rgb(0xff0000));
    ui.mount(
        div().w(SIZE as f32).h(SIZE as f32).child(
            div()
                .absolute()
                .left(70.)
                .top(80.)
                .w(60.)
                .h(40.)
                .flex_row()
                .style(Styles::new().css_transform("perspective(200px) translateZ(40px)"))
                .child(half())
                .child(half()),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let a = alphas(&gpu.readback().unwrap());
    let row: Vec<u8> = (96..104).map(|x| a[(100 * SIZE + x) as usize]).collect();
    assert!(row.iter().any(|a| *a < 250), "{row:?}");
    assert!(row.iter().all(|a| *a > 128), "{row:?}");
}

/// Shrinking, a layer keeps to √2 steps, drawn once per step it crosses;
/// held still, it is drawn once more at its scale exactly, then kept.
#[test]
fn a_shrinking_layer_keeps_to_steps_until_it_holds() {
    let _gpu_fixture = gpu_fixture();
    let (mut gpu, mut scene) = window(SIZE);
    let root = scene.root();
    let stage = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        fixed(100., 100.),
    );
    rect(&mut scene, stage, 10., 10., (80., 80.), RED);
    let tick = rect(&mut scene, root, 150., 150., (1., 1.), Color(0, 0, 0, 0));
    // (scale, repaints): the first at its scale; then moving, its step's
    // raster (0.707), kept while it moves within it.
    for (scale, repaints) in [(0.7, 1), (0.69, 1), (0.68, 0), (0.66, 0)] {
        scene.set_local_transform(stage, scaled(scale));
        let (stats, _) = render(&mut gpu, &mut scene);
        assert_eq!(stats.layer_repaints, repaints, "scale {scale}");
    }
    assert_eq!(hold(&mut gpu, &mut scene, tick).layer_repaints, 1);
    assert_eq!(hold(&mut gpu, &mut scene, tick).layer_repaints, 0);
}
