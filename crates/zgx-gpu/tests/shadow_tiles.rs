//! Shadows' corner tiles (draw.wgsl's tiled shadow) live in the glyph
//! atlas: each made once for its corners and blur, 2n × 2n texels of four
//! bytes, n as fine as the blur needs. A page's shadows are whole on its
//! first frame; a blur animated frame by frame makes no more than that
//! frame may, and an atlas grown for them is given back at rest as a page's
//! glyphs are.
use std::sync::Arc;
use zgx::decoration::{Corners, Decoration};
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn shadowed(blur: f32) -> NodeKind {
    rounded_shadowed(blur, 16.)
}

fn rounded_shadowed(blur: f32, radius: f32) -> NodeKind {
    NodeKind::Panel {
        layout: Layout::Overlay,
        quad: QuadStyle {
            fill: Color(255, 255, 255, 255),
            shadow: Some(BoxShadow {
                color: Color(0, 0, 0, 255),
                offset: Transform { x: 0., y: 0. },
                blur_radius: blur,
                spread: 0.,
            }),
            decoration: Some(Arc::new(Decoration {
                corners: Some(Corners {
                    top_left: radius,
                    top_right: radius,
                    bottom_right: radius,
                    bottom_left: radius,
                }),
                ..Default::default()
            })),
            ..Default::default()
        },
    }
}

/// Boxes 160 by 110 with shadows of `blurs`, four to a row, placed over
/// one another's layout (an overlay root), so none is shrunk.
fn boxes(scene: &mut Scene, blurs: &[f32]) -> Vec<NodeId> {
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    blurs
        .iter()
        .enumerate()
        .map(|(i, &blur)| {
            let node = scene.append(
                scene.root(),
                shadowed(blur),
                Style {
                    width: Some(160.),
                    height: Some(110.),
                    ..Default::default()
                },
            );
            let (x, y) = ((i % 4) as f32 * 220. + 40., (i / 4) as f32 * 170. + 40.);
            scene.set_transform(node, Transform { x, y });
            node
        })
        .collect()
}

fn draw(scene: &mut Scene, gpu: &mut GpuRenderer) {
    let report = scene.flush();
    gpu.render(scene, &report.damage).unwrap();
}

#[test]
fn a_blur_animated_frame_by_frame_takes_a_quarter_of_the_atlas_at_most() {
    let mut scene = Scene::new(400., 300.);
    let mut gpu = GpuRenderer::new(400, 300).expect("a GPU adapter");
    let node = boxes(&mut scene, &[8.])[0];
    draw(&mut scene, &mut gpu);
    assert_eq!(gpu.debug_shadow_tiles().0, 1, "a tile for the shadow");
    // A new blur each frame: new tiles up to a quarter of the atlas (512
    // texels a side: 256 KB of 1 MB), then the erfc's cover. Never so many
    // that the atlas starts over (fewer tiles than a frame before).
    let mut tiles = 1;
    for frame in 1..40 {
        scene.set_kind(node, shadowed(8. + frame as f32 * 0.1));
        draw(&mut scene, &mut gpu);
        let (now, bytes) = gpu.debug_shadow_tiles();
        assert!(now >= tiles, "frame {frame}: the atlas started over");
        assert!(bytes <= 512 * 512, "frame {frame}: {bytes} bytes of tiles");
        tiles = now;
    }
    assert!(tiles < 10, "{tiles} tiles");
    // A frame wanting none, and the next new blur has its tile again.
    scene.set_kind(node, shadowed(8.));
    draw(&mut scene, &mut gpu);
    scene.set_kind(node, shadowed(5.));
    draw(&mut scene, &mut gpu);
    assert_eq!(gpu.debug_shadow_tiles().0, tiles + 1);
}

/// A still page with more large shadows than a frame's credit of new tiles
/// has them all over the frames after: each frame refusing one asks for
/// another (`images_decoded`, as a host's wake answers), drawn whole, which
/// makes those its last refused,
/// until none is left on the erfc's cover; and the atlas never grows.
#[test]
fn still_shadows_past_a_frames_credit_have_their_tiles_the_frames_after() {
    let mut scene = Scene::new(900., 550.);
    let mut gpu = GpuRenderer::new(900, 550).expect("a GPU adapter");
    // Twelve blurs, each its own 56-texel tile (115 × 115 with its gutter):
    // five to a frame's credit (259 × 259).
    let blurs: Vec<f32> = (0..12).map(|i| 30. + i as f32).collect();
    boxes(&mut scene, &blurs);
    draw(&mut scene, &mut gpu);
    let first = gpu.debug_shadow_tiles().0;
    assert!(
        first < 12,
        "{first} tiles: the first frame's credit held them all"
    );
    let mut frames = 0;
    while gpu.images_decoded() {
        frames += 1;
        assert!(frames <= 4, "still asking after {frames} frames");
        gpu.render(&scene, &[Rect::new(0., 0., 900., 550.)])
            .unwrap();
    }
    assert_eq!(gpu.debug_shadow_tiles().0, 12, "after {frames} frames");
    assert!(frames >= 2, "{frames} frames");
    assert!(!gpu.atlas_grown());
}

/// A page's shadows, as an app's cards and menus have them (blurs of 2 to
/// 16, rounded 4 to 16, each its own tile), are whole on the first frame it
/// shows: their tiles are as fine as their blurs need and fit its credit,
/// none left to the erfc's cover (up to 55/(r/σ) levels off at a corner) to
/// change a frame later.
#[test]
fn a_pages_shadows_are_exact_on_its_first_frame() {
    let (w, h) = (900u32, 400u32);
    let cards = [
        (2., 4.),
        (3., 6.),
        (4., 8.),
        (6., 8.),
        (8., 12.),
        (10., 12.),
        (12., 16.),
        (16., 16.),
    ];
    let mut scene = Scene::new(w as f32, h as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    for (i, &(blur, radius)) in cards.iter().enumerate() {
        let node = scene.append(
            scene.root(),
            rounded_shadowed(blur, radius),
            Style {
                width: Some(160.),
                height: Some(110.),
                ..Default::default()
            },
        );
        let (x, y) = ((i % 4) as f32 * 220. + 40., (i / 4) as f32 * 190. + 40.);
        scene.set_transform(node, Transform { x, y });
    }
    let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
    draw(&mut scene, &mut gpu);
    assert!(!gpu.images_decoded(), "a shadow left for a later frame");
    assert_eq!(gpu.debug_shadow_tiles().0, cards.len());
    let first = gpu.readback().unwrap();
    // The page drawn again whole, its tiles kept: the same pixels.
    gpu.render(&scene, &[Rect::new(0., 0., w as f32, h as f32)])
        .unwrap();
    assert!(first == gpu.readback().unwrap(), "the first frame changed");
}

#[test]
fn shadow_tiles_never_grow_the_atlas() {
    let mut scene = Scene::new(900., 700.);
    let mut gpu = GpuRenderer::new(900, 700).expect("a GPU adapter");
    let bystander = scene.append(
        scene.root(),
        NodeKind::Rect(Color(9, 9, 9, 255)),
        Style::default(),
    );
    // Twelve shadows at a time, new each round, a frame wanting no tile
    // between rounds: tiles fill the atlas, which starts over for them, but
    // never grows (its GPU memory stays its first megabyte).
    let mut drawn = Vec::new();
    let mut most = 0;
    for round in 0..12 {
        for node in drawn.drain(..) {
            scene.remove(node);
        }
        let blurs: Vec<f32> = (0..12)
            .map(|i| 6. + round as f32 + i as f32 * 0.08)
            .collect();
        drawn = boxes(&mut scene, &blurs);
        draw(&mut scene, &mut gpu);
        most = most.max(gpu.debug_shadow_tiles().0);
        assert!(!gpu.atlas_grown(), "round {round}");
        scene.set_kind(bystander, NodeKind::Rect(Color(round, 9, 9, 255)));
        draw(&mut scene, &mut gpu);
    }
    assert!(most > 0, "tiles made");
    // At rest, with no shadows: still its first size.
    for node in drawn.drain(..) {
        scene.remove(node);
    }
    draw(&mut scene, &mut gpu);
    gpu.trim();
    scene.rest();
    gpu.trim_atlas();
    assert!(!gpu.atlas_grown());
}

#[test]
fn buttons_of_one_height_share_a_shadow_tile_whatever_their_width() {
    let mut scene = Scene::new(900., 700.);
    let mut gpu = GpuRenderer::new(900, 700).expect("a GPU adapter");
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    // Boxes 20 high, rounded 4, too short for a corner's tile beside a
    // sigma of 8 (64 wanted: four sigmas, twice): each wants a tile of the
    // whole box. Twelve widths, all long enough for a corner's tile, take
    // one; a box narrower than that, one of its own.
    fn button(scene: &mut Scene, width: f32, i: usize) {
        let node = scene.append(
            scene.root(),
            rounded_shadowed(8., 4.),
            Style {
                width: Some(width),
                height: Some(20.),
                ..Default::default()
            },
        );
        let (x, y) = ((i % 3) as f32 * 290. + 20., (i / 3) as f32 * 60. + 20.);
        scene.set_transform(node, Transform { x, y });
    }
    for i in 0..12 {
        button(&mut scene, 70. + i as f32 * 17.5, i);
    }
    draw(&mut scene, &mut gpu);
    assert_eq!(gpu.debug_shadow_tiles().0, 1, "one tile for every width");
    button(&mut scene, 24., 12);
    draw(&mut scene, &mut gpu);
    assert_eq!(gpu.debug_shadow_tiles().0, 2, "a narrow box's own");
}
