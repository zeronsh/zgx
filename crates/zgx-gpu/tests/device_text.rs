//! Text under a turned or unevenly scaled transform, still, draws as
//! Chrome's does: its glyphs' outlines taken through the transform onto the
//! window's pixels, over its layer, which no longer holds it. Moving, it
//! stays in the layer, resampled with it; and so does text something in
//! the layer paints over.
use zgx::scene::{Color, Layout, LocalTransform, NodeId, NodeKind, Scene, Style, Transform};
use zgx_gpu::GpuRenderer;

const W: f32 = 120.;

/// A window of white at 1x with a 100 by 40 card at (10, 40) holding a
/// line of black text, and `over` it, a box of `cover`'s colour on its
/// text if any.
struct Card {
    gpu: GpuRenderer,
    scene: Scene,
    card: NodeId,
    /// White on white at the window's corner, away from the card, changed
    /// to make a frame with nothing else changed.
    tick: NodeId,
}
impl Card {
    fn new(cover: Option<Color>) -> Self {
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
        let white = Color(255, 255, 255, 255);
        scene.append(root, NodeKind::Rect(white), fixed(W, W));
        let card = scene.append(root, NodeKind::Container(Layout::Overlay), fixed(100., 40.));
        scene.set_transform(card, Transform { x: 10., y: 40. });
        let text = NodeKind::Text {
            text: "Ag 42 Hm".into(),
            font_size: 16.,
            color: Color(0, 0, 0, 255),
        };
        scene.append(card, text, fixed(100., 40.));
        if let Some(color) = cover {
            scene.append(card, NodeKind::Rect(color), fixed(100., 40.));
        }
        let tick = scene.append(root, NodeKind::Rect(white), fixed(1., 1.));
        Self {
            gpu,
            scene,
            card,
            tick,
        }
    }
    fn turn(&mut self, local: LocalTransform) -> Vec<u8> {
        self.scene.set_local_transform(self.card, local);
        self.frame()
    }
    /// A frame with nothing in the window changed: as a window draws one
    /// after a transform comes to rest.
    fn hold(&mut self) -> Vec<u8> {
        let level = match self.scene.kind(self.tick) {
            NodeKind::Rect(Color(_, _, _, a)) => a ^ 1,
            _ => 255,
        };
        self.scene
            .set_kind(self.tick, NodeKind::Rect(Color(255, 255, 255, level)));
        self.frame()
    }
    /// A frame, where it is damaged: its grey levels, the same as the
    /// whole window drawn again.
    fn frame(&mut self) -> Vec<u8> {
        let damage = self.scene.flush().damage;
        self.gpu.render(&self.scene, &damage).unwrap();
        let levels: Vec<u8> = (self.gpu.readback().unwrap().chunks(4))
            .map(|p| p[1])
            .collect();
        let all = [zgx::scene::Rect::new(0., 0., W, W)];
        self.gpu.render(&self.scene, &all).unwrap();
        let whole: Vec<u8> = (self.gpu.readback().unwrap().chunks(4))
            .map(|p| p[1])
            .collect();
        assert_eq!(levels, whole, "drawn where damaged, unlike drawn whole");
        levels
    }
}
fn turned(degrees: f32) -> LocalTransform {
    LocalTransform {
        rotate: degrees.to_radians(),
        ..LocalTransform::IDENTITY
    }
}
/// Its ink: how much darker than white it is, in all.
fn ink(levels: &[u8]) -> u32 {
    levels.iter().map(|level| u32::from(255 - level)).sum()
}

/// Turned 30° and still, the text draws once, as much ink as upright (a
/// turn keeps areas), on the window's pixels: each glyph its outline
/// turned, so a stem's middle is as dark as upright, not softened by a
/// layer's resampling. On macOS its glyphs are Core Text's turned, as
/// Chrome's are, which smooths them less than upright: this card's line
/// keeps 94% of its ink in Chrome (0.9406, GPU raster and software
/// alike), and so in zgx. On Windows its upright glyphs are DirectWrite's
/// and its turned ones swash's outlines (Chrome turns them through
/// DirectWrite): the line has 7% more ink turned (1.072, windows-d3d11).
#[test]
fn a_still_turned_text_draws_once_with_its_glyphs_turned() {
    let mut card = Card::new(None);
    let upright = card.frame();
    let turned_30 = card.turn(turned(30.));
    let (a, b) = (ink(&upright) as f32, ink(&turned_30) as f32);
    let (kept, within) = match (cfg!(target_os = "macos"), cfg!(target_os = "windows")) {
        (true, _) => (0.9406, 0.02),
        (_, true) => (1.072, 0.04),
        _ => (1., 0.04),
    };
    assert!(
        (b / a - kept).abs() < within,
        "ink upright {a}, turned {b}: {} of it, not {kept}",
        b / a
    );
    // Its darkest pixels as dark as upright's: the stems' cores fully inked.
    let solid = |levels: &[u8]| levels.iter().filter(|level| **level < 16).count();
    assert!(
        solid(&turned_30) * 2 >= solid(&upright),
        "solid pixels upright {}, turned {}",
        solid(&upright),
        solid(&turned_30)
    );
}

/// While it turns it draws in its layer, and once still again, as it drew
/// still: the same pixels as a card turned there from the start.
#[test]
fn a_turning_text_draws_in_its_layer_and_still_again_on_the_window() {
    let mut card = Card::new(None);
    card.frame();
    let still = card.turn(turned(30.));
    card.turn(turned(31.));
    let moving = card.turn(turned(30.));
    assert_ne!(still, moving, "moving, drawn in its layer");
    let again = card.hold();
    assert_eq!(still, again, "still again, on the window");
    let mut fresh = Card::new(None);
    fresh.frame();
    assert_eq!(fresh.turn(turned(30.)), still);
}

/// Scaled unevenly, a text's glyphs are its outlines narrowed: half as wide,
/// about half the ink (more on macOS, whose smoothing thickens strokes by as
/// much at any width).
#[test]
fn an_unevenly_scaled_text_draws_its_glyphs_narrowed() {
    let mut card = Card::new(None);
    let upright = card.frame();
    let narrow = card.turn(LocalTransform {
        scale: (0.5, 1.),
        ..LocalTransform::IDENTITY
    });
    let (a, b) = (ink(&upright) as f32, ink(&narrow) as f32);
    assert!(
        (0.47..0.58).contains(&(b / a)),
        "ink upright {a}, narrowed {b}"
    );
}

/// Mirrored, a text is its upright glyphs flipped, as Skia draws them
/// (hinted at their scale, then flipped), not its outlines taken through
/// the flip, unhinted: each row of pixels as inked as upright's, the line
/// no lower.
#[test]
fn a_mirrored_text_is_its_upright_glyphs_flipped() {
    // A scale of -1, and the same mirror as a half turn and a flip upside
    // down (as a canvas's text mapped by a mirror arrives).
    let half_turn = LocalTransform {
        scale: (1., -1.),
        ..turned(180.)
    };
    let flip = LocalTransform {
        scale: (-1., 1.),
        ..LocalTransform::IDENTITY
    };
    for mirror in [flip, half_turn] {
        let mut card = Card::new(None);
        let upright = card.frame();
        let mirrored = card.turn(mirror);
        let rows = |levels: &[u8]| -> Vec<u32> { levels.chunks(W as usize).map(ink).collect() };
        let (a, b) = (rows(&upright), rows(&mirrored));
        for (y, (a, b)) in a.iter().zip(&b).enumerate() {
            assert!(
                a.abs_diff(*b) <= a / 50 + 8,
                "{mirror:?}, row {y}: upright {a}, mirrored {b}"
            );
        }
    }
}

/// A box in the layer painted over its text keeps it hidden: the text
/// stays in the layer, under the box, rather than drawn over it.
#[test]
fn text_painted_over_in_its_layer_stays_under() {
    let white = Color(255, 255, 255, 255);
    let mut covered = Card::new(Some(white));
    covered.frame();
    let levels = covered.turn(turned(30.));
    assert_eq!(ink(&levels), 0, "the text showed over the box");
}

/// A text turned by itself (the layer's own node, with nothing else in it)
/// draws once, on the window, as one in a turned box does.
#[test]
fn a_text_turned_by_itself_draws_once() {
    let draw = |local: LocalTransform| {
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
        scene.append(root, NodeKind::Rect(Color(255, 255, 255, 255)), fixed(W, W));
        let text = NodeKind::Text {
            text: "Ag 42 Hm".into(),
            font_size: 16.,
            color: Color(0, 0, 0, 255),
        };
        let label = scene.append(root, text, fixed(100., 40.));
        scene.set_transform(label, Transform { x: 10., y: 40. });
        scene.set_local_transform(label, local);
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        (gpu.readback().unwrap().chunks(4))
            .map(|p| p[1])
            .collect::<Vec<u8>>()
    };
    let mut card = Card::new(None);
    card.frame();
    let in_a_box = card.turn(turned(30.));
    let alone = draw(turned(30.));
    let (a, b) = (ink(&in_a_box) as f32, ink(&alone) as f32);
    assert!((b / a - 1.).abs() < 0.01, "ink in a box {a}, alone {b}");
    assert_eq!(alone, in_a_box);
}

/// Turned a quarter at 1.25x, a line 6 points down its box (7.5 device
/// pixels) has its baseline on a whole pixel of the box's space, as Chrome
/// puts a turned line's row (the box's centre, which it turns about, on a
/// whole device pixel, so its space's pixels are the window's): its H's
/// feet, now its leftmost columns, end on a whole one: the column past them
/// holds a sliver of a stem's ink (an unhinted outline's edge: a tenth),
/// or none. Laid on the half pixel, it holds half and more (0.6).
#[test]
fn a_turned_line_stands_on_a_whole_pixel() {
    let scale = 1.25;
    let side = (W * scale) as u32;
    let mut gpu = GpuRenderer::new(side, side).unwrap();
    gpu.set_scale_factor(scale);
    let mut scene = Scene::new(W, W);
    scene.set_pixel_scale(scale);
    gpu.install_text(&mut scene);
    let root = scene.root();
    scene.set_kind(root, NodeKind::Container(Layout::Overlay));
    let fixed = |width: f32, height: f32| Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    };
    scene.append(root, NodeKind::Rect(Color(255, 255, 255, 255)), fixed(W, W));
    // 96 by 40 at (8, 40): its centre (56, 60), device (70, 75).
    let card = scene.append(
        root,
        NodeKind::Container(Layout::Overlay),
        Style {
            padding_edges: Some(zgx::scene::Insets {
                top: 6.,
                right: 0.,
                bottom: 0.,
                left: 4.,
            }),
            ..fixed(96., 40.)
        },
    );
    scene.set_transform(card, Transform { x: 8., y: 40. });
    let text = NodeKind::Text {
        text: "HHHHHH".into(),
        font_size: 14.,
        color: Color(0, 0, 0, 255),
    };
    scene.append(card, text, fixed(92., 30.));
    scene.set_local_transform(card, turned(90.));
    let tick = scene.append(
        root,
        NodeKind::Rect(Color(255, 255, 255, 255)),
        fixed(1., 1.),
    );
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    // Held still a frame: drawn on the window's pixels, not in its layer.
    scene.set_kind(tick, NodeKind::Rect(Color(255, 255, 255, 254)));
    scene.flush();
    gpu.render(&scene, &[zgx::scene::Rect::new(0., 0., W, W)])
        .unwrap();
    let levels: Vec<u8> = (gpu.readback().unwrap().chunks(4)).map(|p| p[1]).collect();
    let width = side as usize;
    let columns: Vec<u32> = (0..width)
        .map(|x| {
            let column: Vec<u8> = (0..width).map(|y| levels[y * width + x]).collect();
            ink(&column)
        })
        .collect();
    let inked: Vec<usize> = (0..width).filter(|&x| columns[x] > 0).collect();
    let (foot, top) = (inked[0], *inked.last().unwrap());
    // A stem's column: the H's between its feet and its crossbar.
    let stem = columns[foot + 2];
    let edge = columns[foot];
    assert!(
        edge * 5 <= stem || edge * 10 >= stem * 9,
        "the column past the feet ({foot}) holds {edge} of a stem's {stem}, columns {foot}..={top}: {:?}",
        &columns[foot..=top]
    );
}
