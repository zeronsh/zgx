//! Clip insets (CSS `clip-path: inset(..)`): a node and its descendants
//! paint inside its box inset by pixels or percentages of its live size,
//! negative insets reaching past it, rounded alike when it clips with
//! rounded corners; animating it composites again without repainting
//! layers. On the wgpu path and with Metal directly.
use zgx::layout::Length::{Percent, Px};
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const SIZE: u32 = 200;
const RED: [u8; 4] = [255, 0, 0, 255];
const CLEAR: [u8; 4] = [0; 4];
fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * SIZE + x) * 4) as usize;
    pixels[at..at + 4].try_into().unwrap()
}
fn fixed(width: f32, height: f32) -> Style {
    Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    }
}
/// A 100 × 100 panel at (50, 50) (rounded `radius`, clipping when it is),
/// holding a red rect that fills it.
fn card(scene: &mut Scene, radius: f32) -> NodeId {
    let root = scene.root();
    let id = scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                radius,
                ..Default::default()
            },
        },
        Style {
            clip: radius > 0.,
            ..fixed(100., 100.)
        },
    );
    scene.set_transform(id, Transform { x: 50., y: 50. });
    scene.append(id, NodeKind::Rect(Color(255, 0, 0, 255)), fixed(100., 100.));
    id
}
fn scene() -> Scene {
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    scene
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
fn insets_close_a_box_by_percent_as_it_animates() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let id = card(&mut scene, 0.);
        render(&mut gpu, &mut scene);
        // Closing to its top edge: inset(0 0 b% 0), b 0 → 100.
        for bottom in [0.25, 0.5, 1.] {
            scene.set_clip_inset(
                id,
                Some(ClipInset {
                    top: Px(0.),
                    right: Px(0.),
                    bottom: Percent(bottom),
                    left: Px(0.),
                }),
            );
            let (stats, p) = render(&mut gpu, &mut scene);
            assert_eq!(stats.layer_repaints, 0, "direct {direct}");
            let edge = 50 + (100. * (1. - bottom)) as u32;
            if bottom < 1. {
                assert_eq!(pixel(&p, 100, edge - 2), RED, "bottom {bottom}");
            }
            assert_eq!(pixel(&p, 100, edge + 1), CLEAR, "bottom {bottom}");
        }
        // Negative insets reach past the box: nothing is cut.
        scene.set_clip_inset(id, Some(ClipInset::px(-20., -20., -20., -20.)));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 51, 51), RED);
        assert_eq!(pixel(&p, 148, 148), RED);
        // Following the live size: grown, the half inset grows with it.
        scene.set_clip_inset(
            id,
            Some(ClipInset {
                top: Percent(0.5),
                ..ClipInset::default()
            }),
        );
        let mut style = scene.style(id);
        style.height = Some(140.);
        scene.set_style(id, style);
        let child = scene.children(id)[0];
        let mut style = scene.style(child);
        style.height = Some(140.);
        scene.set_style(child, style);
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 115), CLEAR);
        assert_eq!(pixel(&p, 100, 125), RED);
    }
}

#[test]
fn insets_round_with_their_box_and_clip_layers_without_repainting_them() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        // A rounded clipping card inset 20 px all round: the inset box gets
        // the card's 15 px corners.
        let mut scene = scene();
        let id = card(&mut scene, 15.);
        scene.set_clip_inset(id, Some(ClipInset::px(20., 20., 20., 20.)));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), RED, "direct {direct}");
        assert_eq!(pixel(&p, 65, 100), CLEAR);
        assert_eq!(
            pixel(&p, 72, 72),
            CLEAR,
            "the inset box's corner is rounded"
        );
        assert_eq!(pixel(&p, 80, 80), RED);
        // A blurred node: animating its inset composites its cached
        // blur again, cut, without blurring or painting anew.
        let mut scene = self::scene();
        let id = card(&mut scene, 0.);
        scene.set_filter_blur(id, 2.);
        render(&mut gpu, &mut scene);
        for left in [10., 30., 50.] {
            scene.set_clip_inset(id, Some(ClipInset::px(0., 0., 0., left)));
            let (stats, p) = render(&mut gpu, &mut scene);
            assert_eq!((stats.layer_repaints, stats.effect_passes), (0, 0));
            let edge = 50 + left as u32;
            assert_eq!(pixel(&p, edge - 2, 100), CLEAR, "left {left}");
            assert_eq!(pixel(&p, edge + 10, 100), RED, "left {left}");
        }
        // A rotated layer clips in its own space.
        let mut scene = self::scene();
        let id = card(&mut scene, 0.);
        scene.set_local_transform(
            id,
            LocalTransform {
                rotate: std::f32::consts::FRAC_PI_2,
                ..LocalTransform::IDENTITY
            },
        );
        scene.set_clip_inset(id, Some(ClipInset::px(0., 0., 50., 0.)));
        let (_, p) = render(&mut gpu, &mut scene);
        // A quarter turn clockwise: its top half shows on the right.
        assert_eq!(pixel(&p, 120, 100), RED);
        assert_eq!(pixel(&p, 80, 100), CLEAR);
    }
}

/// An inset edge between device pixels cuts as CSS's `clip-path` does,
/// antialiased: the pixel it halves shows half, while edges on pixels stay
/// sharp; a layer it clips is cut alike.
#[test]
fn inset_edges_between_pixels_cover_their_pixel_partly() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let id = card(&mut scene, 0.);
        // Its bottom edge at 50 + 100 - 6.5 = 143.5, its right at 140.
        scene.set_clip_inset(id, Some(ClipInset::px(0., 10., 6.5, 0.)));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 142), RED, "direct {direct}");
        let half = pixel(&p, 100, 143);
        assert!(
            half[0].abs_diff(128) <= 2 && half[3] == half[0],
            "direct {direct}: {half:?}"
        );
        assert_eq!(pixel(&p, 100, 144), CLEAR, "direct {direct}");
        assert_eq!(pixel(&p, 139, 100), RED, "direct {direct}");
        assert_eq!(pixel(&p, 140, 100), CLEAR, "direct {direct}");
        // Isolated, its cached pixels are cut at its composite, alike.
        scene.set_isolated(id, true);
        let (_, p) = render(&mut gpu, &mut scene);
        let half = pixel(&p, 100, 143);
        assert!(
            half[0].abs_diff(128) <= 2,
            "direct {direct}: layer {half:?}"
        );
    }
}

/// A circle clip shape (CSS `clip-path: circle()`) cuts the box and what it
/// holds to the circle, its edge antialiased; as a layer, its composite
/// too. Hit tests find nothing outside it, nor anything it holds there.
#[test]
fn circles_cut_a_box_and_what_it_holds_and_take_the_pointer_inside() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let card = card(&mut scene, 0.);
        let circle = |radius| ClipShape::Circle {
            radius,
            at: (Percent(0.5), Percent(0.5)),
        };
        scene.set_clip_shape(card, Some(circle(ShapeRadius::ClosestSide)));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 52, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 56, 56), CLEAR, "direct={direct}");
        assert_eq!(pixel(&p, 143, 143), CLEAR, "direct={direct}");
        // 50.2 from the centre: a fifth of the pixel covered, about.
        let edge = pixel(&p, 135, 135)[3];
        assert!((20..=110).contains(&edge), "edge {edge}; direct={direct}");
        let child = scene.children(card)[0];
        assert_eq!(scene.hit_test(100., 100.), Some(child));
        assert_eq!(scene.hit_test(56., 56.), Some(scene.root()));
        // A quarter of the diagonal over √2 (25 px), at the top left.
        scene.set_clip_shape(
            card,
            Some(ClipShape::Circle {
                radius: ShapeRadius::Length(Percent(0.25)),
                at: (Px(25.), Px(25.)),
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 75, 75), RED, "direct={direct}");
        assert_eq!(pixel(&p, 75, 52), RED, "direct={direct}");
        assert_eq!(pixel(&p, 100, 100), CLEAR, "direct={direct}");
        // A layer: cut as it composites.
        scene.set_clip_shape(card, Some(circle(ShapeRadius::FarthestSide)));
        scene.set_effects(
            card,
            Effects {
                opacity: 0.5,
                ..Default::default()
            },
        );
        let (_, p) = render(&mut gpu, &mut scene);
        let half = pixel(&p, 100, 100)[3];
        assert!((120..=135).contains(&half), "half {half}; direct={direct}");
        // Farthest side: 50 too, in a square box.
        assert_eq!(pixel(&p, 56, 56), CLEAR, "direct={direct}");
        // Unset, the box shows whole.
        scene.set_clip_shape(card, None);
        scene.set_effects(card, Effects::default());
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 56, 56), RED, "direct={direct}");
        assert_eq!(scene.clip_shape(card), None);
    }
}

/// An inset clip shape (CSS `clip-path: inset(… round …)`) cuts the box
/// and what it holds to the inset box, its corners rounded by radii of its
/// own (not the box's), each corner its own and drawn in together where
/// they'd overlap, as CSS draws in border radii. Hit tests find nothing in
/// a corner past its arc.
#[test]
fn rounded_insets_cut_by_their_own_radii_drawn_in_where_they_overlap() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let card = card(&mut scene, 0.);
        let inset = |by: f32, radii| ClipShape::Inset {
            inset: ClipInset::px(by, by, by, by),
            radii,
        };
        // 10 in, 20 round: the box from 60 to 140, its corners' centres
        // 20 in from there.
        scene.set_clip_shape(card, Some(inset(10., [Px(20.); 4])));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 61, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 58, 100), CLEAR, "direct={direct}");
        assert_eq!(pixel(&p, 70, 70), RED, "direct={direct}");
        assert_eq!(pixel(&p, 63, 63), CLEAR, "direct={direct}");
        assert_eq!(pixel(&p, 137, 137), CLEAR, "direct={direct}");
        let child = scene.children(card)[0];
        assert_eq!(scene.hit_test(100., 100.), Some(child));
        assert_eq!(scene.hit_test(63., 63.), Some(scene.root()));
        assert_eq!(scene.hit_test(70., 70.), Some(child));
        // One corner round, the rest square.
        scene.set_clip_shape(card, Some(inset(0., [Px(0.), Px(30.), Px(0.), Px(0.)])));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 51, 51), RED, "direct={direct}");
        assert_eq!(pixel(&p, 148, 148), RED, "direct={direct}");
        assert_eq!(pixel(&p, 148, 51), CLEAR, "direct={direct}");
        // 80 a corner in a box 100 wide: drawn in to 50, a circle.
        scene.set_clip_shape(card, Some(inset(0., [Px(80.); 4])));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 52, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 56, 56), CLEAR, "direct={direct}");
        assert_eq!(pixel(&p, 66, 66), RED, "direct={direct}");
        // Half the inset box: a circle too.
        scene.set_clip_shape(card, Some(inset(10., [Percent(0.5); 4])));
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 62, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 65, 65), CLEAR, "direct={direct}");
        assert_eq!(scene.hit_test(65., 65.), Some(scene.root()));
    }
}

/// A clip shape's lengths of another box (CSS `clip-path`'s geometry box):
/// a circle to the nearest side of the content box is the padding in from
/// the border box's; of the margin box, the margins out. Hit tests follow.
#[test]
fn shapes_take_their_lengths_of_the_box_they_name() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let root = scene.root();
        // 100 square with 10 of padding, holding red all over its box.
        let card = scene.append(
            root,
            NodeKind::Panel {
                layout: Layout::Overlay,
                quad: QuadStyle::default(),
            },
            Style {
                padding: 10.,
                margin: Insets::all(10.),
                ..fixed(100., 100.)
            },
        );
        scene.set_transform(card, Transform { x: 40., y: 40. });
        let red = scene.append(
            card,
            NodeKind::Rect(Color(255, 0, 0, 255)),
            Style {
                absolute: true,
                ..fixed(100., 100.)
            },
        );
        scene.set_transform(red, Transform { x: -10., y: -10. });
        scene.flush();
        let b = scene.bounds(card);
        let (cx, cy) = (b.x + b.width / 2., b.y + b.height / 2.);
        // A pixel `d` from the middle along a diagonal.
        let at = |d: f32| {
            let k = d / std::f32::consts::SQRT_2;
            ((cx + k) as u32, (cy + k) as u32)
        };
        let shape = ClipShape::Circle {
            radius: ShapeRadius::ClosestSide,
            at: (Percent(0.5), Percent(0.5)),
        };
        scene.set_clip_shape(card, Some(shape));
        for (reference, radius) in [
            (ShapeBox::Content, 40.),
            (ShapeBox::Border, 50.),
            (ShapeBox::Margin, 60.),
        ] {
            scene.set_clip_shape_box(card, reference);
            let (_, p) = render(&mut gpu, &mut scene);
            let (inside, outside) = (at(radius - 3.), at(radius + 3.));
            let label = format!("{reference:?}; direct={direct}");
            assert_eq!(pixel(&p, inside.0, inside.1), RED, "{label}");
            assert_eq!(pixel(&p, outside.0, outside.1)[3], 0, "{label}");
            let k = (radius + 3.) / std::f32::consts::SQRT_2;
            assert_ne!(
                scene.hit_test(cx + k, cy + k),
                Some(red),
                "hit outside; {label}"
            );
            let k = (radius - 3.) / std::f32::consts::SQRT_2;
            assert_eq!(
                scene.hit_test(cx + k, cy + k),
                Some(red),
                "hit inside; {label}"
            );
        }
    }
}

/// An ellipse clip shape (CSS `clip-path: ellipse()`) cuts the box and what
/// it holds by a mask of its coverage, its edge antialiased; a mask the
/// node has of its own is multiplied in, and shows whole again once the
/// shape goes. Hit tests find nothing outside it.
#[test]
fn ellipses_cut_by_their_coverage_and_keep_the_nodes_own_mask() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        scene.set_pixel_scale(1.);
        let card = card(&mut scene, 0.);
        // 50 across and 25 down, about (100, 100).
        scene.set_clip_shape(
            card,
            Some(ClipShape::Ellipse {
                radii: (
                    ShapeRadius::Length(Percent(0.5)),
                    ShapeRadius::Length(Percent(0.25)),
                ),
                at: (Percent(0.5), Percent(0.5)),
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 52, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 100, 76), RED, "direct={direct}");
        assert_eq!(pixel(&p, 100, 72), CLEAR, "direct={direct}");
        assert_eq!(pixel(&p, 60, 60), CLEAR, "direct={direct}");
        // Along its edge, pixels partly covered.
        let partial = (125..150)
            .filter(|x| (20..235).contains(&pixel(&p, *x, 117)[3]))
            .count();
        assert!(partial >= 1, "direct={direct}");
        let child = scene.children(card)[0];
        assert_eq!(scene.hit_test(100., 100.), Some(child));
        assert_eq!(scene.hit_test(140., 120.), Some(scene.root()));
        // Its own mask, the left half: both.
        let half = std::sync::Arc::new(
            zgx::image::ImageData::new(2, 1, vec![255, 255, 255, 255, 0, 0, 0, 0]).unwrap(),
        );
        scene.set_mask(
            card,
            Some(ImageMask {
                image: half,
                offset: (0., 0.),
                size: (100., 100.),
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 60, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 140, 100), CLEAR, "direct={direct}");
        assert_eq!(pixel(&p, 60, 60), CLEAR, "direct={direct}");
        assert_eq!(scene.own_mask(card).map(|m| m.size), Some((100., 100.)));
        // The shape gone, its own mask shows whole.
        scene.set_clip_shape(card, None);
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 60, 60), RED, "direct={direct}");
        assert_eq!(pixel(&p, 140, 100), CLEAR, "direct={direct}");
    }
}
/// A polygon clip shape (CSS `clip-path: polygon()`) cuts by its coverage
/// too; where it crosses itself, the even-odd rule leaves out what is wound
/// twice and the nonzero one keeps it. Hit tests follow the same rule.
#[test]
fn polygons_cut_by_their_coverage_and_fill_by_their_rule() {
    let _gpu_fixture = gpu_fixture();
    let pct = |x: f32, y: f32| (Percent(x / 100.), Percent(y / 100.));
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        scene.set_pixel_scale(1.);
        let card = card(&mut scene, 0.);
        // A triangle: its apex at the top's middle.
        let triangle = [pct(50., 0.), pct(100., 100.), pct(0., 100.)];
        scene.set_clip_shape(
            card,
            Some(ClipShape::Polygon {
                points: triangle.into(),
                even_odd: false,
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 140), RED, "direct={direct}");
        assert_eq!(pixel(&p, 100, 56), RED, "direct={direct}");
        assert_eq!(pixel(&p, 75, 90), CLEAR, "direct={direct}");
        assert_eq!(pixel(&p, 140, 60), CLEAR, "direct={direct}");
        // Along its sides, pixels partly covered.
        let partial = (50..100)
            .filter(|x| (20..235).contains(&pixel(&p, *x, 101)[3]))
            .count();
        assert!(partial >= 1, "direct={direct}");
        let child = scene.children(card)[0];
        assert_eq!(scene.hit_test(100., 140.), Some(child));
        assert_eq!(scene.hit_test(70., 80.), Some(scene.root()));
        // A star drawn in one stroke: its middle is wound twice.
        let star: std::sync::Arc<[_]> = [
            pct(50., 0.),
            pct(79., 90.),
            pct(2., 35.),
            pct(98., 35.),
            pct(21., 90.),
        ]
        .into();
        for even_odd in [false, true] {
            scene.set_clip_shape(
                card,
                Some(ClipShape::Polygon {
                    points: star.clone(),
                    even_odd,
                }),
            );
            let (_, p) = render(&mut gpu, &mut scene);
            let middle = if even_odd { CLEAR } else { RED };
            assert_eq!(pixel(&p, 100, 110), middle, "direct={direct} {even_odd}");
            assert_eq!(pixel(&p, 100, 60), RED, "direct={direct} {even_odd}");
            assert_eq!(pixel(&p, 100, 145), CLEAR, "direct={direct} {even_odd}");
            let hit = if even_odd { scene.root() } else { child };
            assert_eq!(scene.hit_test(100., 110.), Some(hit));
        }
    }
}
/// A path clip shape (CSS `clip-path: path()`) cuts by its coverage, its
/// curves and arcs flattened finely enough at the scale; a second subpath
/// the same way round is a hole by the even-odd rule alone. Hit tests
/// follow the rule.
#[test]
fn paths_cut_by_their_coverage_their_subpaths_by_their_rule() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        scene.set_pixel_scale(1.);
        let card = card(&mut scene, 0.);
        let child = scene.children(card)[0];
        // A circle of two arcs, 50 about the box's middle.
        let round =
            zgx::canvas::Path::from_svg("M50 0 A50 50 0 0 1 50 100 A50 50 0 0 1 50 0Z").unwrap();
        scene.set_clip_shape(
            card,
            Some(ClipShape::Path {
                path: round,
                even_odd: false,
            }),
        );
        let (_, p) = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 100), RED, "direct={direct}");
        assert_eq!(pixel(&p, 100, 52), RED, "direct={direct}");
        assert_eq!(pixel(&p, 56, 56), CLEAR, "direct={direct}");
        let partial = (125..150)
            .filter(|x| (20..235).contains(&pixel(&p, *x, 135)[3]))
            .count();
        assert!(partial >= 1, "direct={direct}");
        assert_eq!(scene.hit_test(56., 56.), Some(scene.root()));
        // A square with a square inside it, drawn the same way round.
        let framed = zgx::canvas::Path::from_svg("M0 0H100V100H0Z M25 25H75V75H25Z").unwrap();
        for even_odd in [false, true] {
            scene.set_clip_shape(
                card,
                Some(ClipShape::Path {
                    path: framed.clone(),
                    even_odd,
                }),
            );
            let (_, p) = render(&mut gpu, &mut scene);
            let hole = if even_odd { CLEAR } else { RED };
            assert_eq!(pixel(&p, 100, 100), hole, "direct={direct} {even_odd}");
            assert_eq!(pixel(&p, 60, 60), RED, "direct={direct} {even_odd}");
            let hit = if even_odd { scene.root() } else { child };
            assert_eq!(scene.hit_test(100., 100.), Some(hit));
            assert_eq!(scene.hit_test(60., 60.), Some(child));
        }
    }
}
