//! What layers hold once a window is at rest (`GpuRenderer::trim`, then
//! `trim_layers`): a group faded to opaque flattens and lets its texture go
//! the frame it does, with nothing left to draw after; a layer scrolled away,
//! moved out of the window or scaled back to none lets its texture go at
//! rest, and draws again, as it was, when it shows again; a layer that shows
//! keeps its texture, however the last frame's damage missed it, and the
//! next frame draws over it with no repaint, until the window has been at
//! rest a long while (`rest_layers`, with the host's 30 s `trim_atlas`): then
//! it goes too, and the next frame reaching it draws it again.
use zgx::scene::*;
use zgx_gpu::{GpuRenderer, GpuStats};

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const W: f32 = 300.;
const H: f32 = 200.;

fn placed(left: f32, top: f32, size: f32) -> Style {
    Style {
        absolute: true,
        width: Some(size),
        height: Some(size),
        margin: Insets {
            left,
            top,
            ..Insets::default()
        },
        ..Style::default()
    }
}
fn faded(opacity: f32) -> Effects {
    Effects {
        opacity,
        ..Effects::default()
    }
}
/// A window holding, in `parent` (its root when `None`), a card of two
/// overlapping squares at `opacity`: a group, a layer, below 1.
fn window(opacity: f32) -> (Scene, NodeId) {
    let mut scene = Scene::new(W, H);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let root = scene.root();
    let card = card(&mut scene, root, opacity);
    (scene, card)
}
fn card(scene: &mut Scene, parent: NodeId, opacity: f32) -> NodeId {
    let card = scene.append(
        parent,
        NodeKind::Container(Layout::Overlay),
        placed(20., 20., 120.),
    );
    let red = NodeKind::Rect(Color(220, 38, 38, 255));
    scene.append(card, red, placed(0., 0., 80.));
    let blue = NodeKind::Rect(Color(37, 99, 235, 255));
    scene.append(card, blue, placed(40., 40., 80.));
    scene.set_effects(card, faded(opacity));
    card
}
fn renderer() -> GpuRenderer {
    GpuRenderer::new(W as u32, H as u32).unwrap()
}
fn frame(gpu: &mut GpuRenderer, scene: &mut Scene) -> GpuStats {
    scene.prepare_layout();
    let damage = scene.flush().damage;
    gpu.render(scene, &damage).unwrap()
}
/// The window at rest: what the host does once frames stop.
fn rest(gpu: &mut GpuRenderer, scene: &Scene) {
    gpu.trim();
    gpu.trim_layers(scene);
}
fn textures(gpu: &GpuRenderer) -> (usize, usize) {
    let stats = gpu.debug_cache_stats();
    (stats.layer_textures, stats.layer_bytes)
}
/// `scene` drawn whole by a renderer of its own.
fn fresh(scene: &Scene) -> Vec<u8> {
    let mut gpu = renderer();
    gpu.render(scene, &[Rect::new(0., 0., W, H)]).unwrap();
    gpu.readback().unwrap()
}

#[test]
fn a_group_faded_to_opaque_lets_its_texture_go_and_draws_nothing_more() {
    let _fixture = gpu_fixture();
    let (mut scene, card) = window(0.);
    let mut gpu = renderer();
    frame(&mut gpu, &mut scene);
    for step in 1..=10 {
        scene.set_effects(card, faded(step as f32 / 10.));
        frame(&mut gpu, &mut scene);
        if step < 10 {
            assert!(scene.is_layer(card), "a group at {step}");
            assert_eq!(textures(&gpu).0, 1, "drawn as one at {step}");
        }
    }
    assert!(!scene.is_layer(card), "opaque, no group");
    assert_eq!(textures(&gpu), (0, 0), "its texture gone as it flattens");
    // At rest: nothing changed, nothing drawn.
    let stats = frame(&mut gpu, &mut scene);
    assert_eq!((stats.draw_calls, stats.layer_repaints), (0, 0));
    assert_eq!(gpu.readback().unwrap(), fresh(&scene));
}

#[test]
fn a_layer_scrolled_away_lets_its_texture_go_at_rest_and_draws_again_shown() {
    let _fixture = gpu_fixture();
    let mut scene = Scene::new(W, H);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let list = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        Style {
            clip: true,
            ..placed(0., 0., 200.)
        },
    );
    let content = scene.append(
        list,
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    scene.set_scroll_copy(content, true);
    let card = card(&mut scene, content, 0.5);
    let mut gpu = renderer();
    frame(&mut gpu, &mut scene);
    let (count, bytes) = textures(&gpu);
    assert_eq!(count, 1);
    assert!(bytes > 0);
    for step in 1..=10 {
        scene.set_transform(
            content,
            Transform {
                x: 0.,
                y: -40. * step as f32,
            },
        );
        frame(&mut gpu, &mut scene);
    }
    assert!(scene.is_layer(card), "still a group");
    assert_eq!(textures(&gpu).0, 1, "kept while frames come");
    rest(&mut gpu, &scene);
    assert_eq!(textures(&gpu), (0, 0), "let go at rest");
    // Back in view: drawn again, as it was.
    scene.set_transform(content, Transform { x: 0., y: 0. });
    assert_eq!(frame(&mut gpu, &mut scene).layer_repaints, 1);
    assert_eq!(gpu.readback().unwrap(), fresh(&scene));
}

#[test]
fn layers_out_of_the_window_or_unscaled_let_their_textures_go_at_rest() {
    let _fixture = gpu_fixture();
    // Moved out of the window.
    let (mut scene, card) = window(0.5);
    let mut gpu = renderer();
    frame(&mut gpu, &mut scene);
    scene.set_transform(card, Transform { x: 400., y: 0. });
    frame(&mut gpu, &mut scene);
    assert_eq!(textures(&gpu).0, 1);
    rest(&mut gpu, &scene);
    assert_eq!(textures(&gpu), (0, 0), "out of the window");
    scene.set_transform(card, Transform { x: 0., y: 0. });
    assert_eq!(frame(&mut gpu, &mut scene).layer_repaints, 1);
    assert_eq!(gpu.readback().unwrap(), fresh(&scene));
    // Scaled in to none: no layer, its texture parked till rest.
    let (mut scene, card) = window(1.);
    let mut gpu = renderer();
    for step in 0..=10 {
        let scale = 0.5 + step as f32 / 20.;
        let local = LocalTransform {
            scale: (scale, scale),
            ..LocalTransform::default()
        };
        scene.set_local_transform(card, local);
        frame(&mut gpu, &mut scene);
    }
    assert!(!scene.is_layer(card));
    rest(&mut gpu, &scene);
    assert_eq!(textures(&gpu), (0, 0), "scaled back to none");
}

#[test]
fn a_layer_that_shows_keeps_its_texture_at_rest() {
    let _fixture = gpu_fixture();
    let (mut scene, card) = window(0.5);
    let root = scene.root();
    let dot = scene.append(
        root,
        NodeKind::Rect(Color(0, 0, 0, 255)),
        placed(250., 150., 10.),
    );
    let mut gpu = renderer();
    frame(&mut gpu, &mut scene);
    let held = textures(&gpu);
    assert_eq!(held.0, 1);
    // The last frame before rest damages only elsewhere.
    scene.set_kind(dot, NodeKind::Rect(Color(9, 9, 9, 255)));
    assert_eq!(frame(&mut gpu, &mut scene).layer_repaints, 0);
    rest(&mut gpu, &scene);
    assert!(scene.is_layer(card));
    assert_eq!(textures(&gpu), held, "it shows: kept");
    // Drawn over after rest: composited from what it kept.
    scene.set_kind(dot, NodeKind::Rect(Color(0, 0, 0, 255)));
    assert_eq!(frame(&mut gpu, &mut scene).layer_repaints, 0);
    assert_eq!(gpu.readback().unwrap(), fresh(&scene));
}

#[test]
fn a_layer_that_shows_lets_its_texture_go_at_rest_a_long_while_and_draws_again() {
    let _fixture = gpu_fixture();
    let (mut scene, card) = window(0.5);
    let root = scene.root();
    // Under the card's corner: damaging it reaches part of the card.
    let dot = scene.append(
        root,
        NodeKind::Rect(Color(0, 0, 0, 255)),
        placed(130., 130., 20.),
    );
    let mut gpu = renderer();
    frame(&mut gpu, &mut scene);
    assert!(gpu.holds_layers());
    rest(&mut gpu, &scene);
    assert_eq!(textures(&gpu).0, 1, "at 1.5 s, kept: it shows");
    // At 30 s (the host's `trim_atlas`): it goes too.
    gpu.trim_atlas();
    gpu.rest_layers();
    assert_eq!(textures(&gpu), (0, 0));
    assert!(!gpu.holds_layers());
    // Nothing changed, nothing drawn.
    let stats = frame(&mut gpu, &mut scene);
    assert_eq!((stats.draw_calls, stats.layer_repaints), (0, 0));
    // A frame reaching it draws it again, the window as a fresh one draws it.
    scene.set_kind(dot, NodeKind::Rect(Color(9, 90, 9, 255)));
    assert_eq!(frame(&mut gpu, &mut scene).layer_repaints, 1);
    assert!(scene.is_layer(card));
    assert_eq!(gpu.readback().unwrap(), fresh(&scene));
}
