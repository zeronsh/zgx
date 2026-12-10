//! A layer whose box starts between device pixels (125 pt at 1.5x is 187.5
//! px) composites on whole pixels, as Chrome's compositor snaps a layer
//! placed by a translation alone: it draws as the same box drawn without a
//! layer does, its edges on pixels, rather than its texels half a pixel off
//! them, each edge smeared over two. Moved by layout to another such place,
//! a kept layer moves with its box, on pixels still.
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const W: f32 = 200.;
const H: f32 = 80.;
const BG: Color = Color(255, 255, 255, 255);
const FILL: Color = Color(220, 40, 40, 255);
const INNER: Color = Color(40, 40, 220, 255);

/// A window of `BG` holding, `left` points in, a 40 pt box of `FILL` with
/// a 10 pt box of `INNER` in it, 5 pt in: a layer of its own when
/// `isolated`, at the window's pixel `scale`.
fn scene(scale: f32, left: f32, isolated: bool) -> (Scene, NodeId) {
    let mut scene = Scene::new(W, H);
    scene.set_pixel_scale(scale);
    let root = scene.root();
    scene.set_kind(
        root,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: QuadStyle {
                fill: BG,
                ..Default::default()
            },
        },
    );
    place(&mut scene, left);
    let card = scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: FILL,
                ..Default::default()
            },
        },
        Style {
            width: Some(40.),
            height: Some(40.),
            padding_edges: Some(Insets {
                top: 5.,
                right: 0.,
                bottom: 0.,
                left: 5.,
            }),
            ..Default::default()
        },
    );
    scene.append(
        card,
        NodeKind::Quad(QuadStyle {
            fill: INNER,
            ..Default::default()
        }),
        Style {
            width: Some(10.),
            height: Some(10.),
            ..Default::default()
        },
    );
    scene.set_isolated(card, isolated);
    (scene, card)
}
/// Its box `left` points in, 20.25 down: put there by the window's padding.
fn place(scene: &mut Scene, left: f32) {
    let root = scene.root();
    let mut style = scene.style(root);
    style.padding_edges = Some(Insets {
        top: 20.25,
        right: 0.,
        bottom: 0.,
        left,
    });
    scene.set_style(root, style);
}
fn renderer(scale: f32) -> GpuRenderer {
    let (w, h) = ((W * scale) as u32, (H * scale) as u32);
    let mut gpu = GpuRenderer::new(w, h).unwrap();
    gpu.set_scale_factor(scale);
    gpu
}
fn draw(gpu: &mut GpuRenderer, scene: &mut Scene) -> Vec<u8> {
    scene.prepare_layout();
    scene.flush();
    gpu.render(scene, &[Rect::new(0., 0., W, H)]).unwrap();
    gpu.readback().unwrap()
}
/// Pixels further than 2 levels apart in any channel, with the first.
fn differing(a: &[u8], b: &[u8], width: usize) -> (usize, Option<(usize, usize)>) {
    let mut first = None;
    let mut count = 0;
    for (i, (p, q)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
        if p.iter().zip(q).any(|(x, y)| x.abs_diff(*y) > 2) {
            count += 1;
            first.get_or_insert((i % width, i / width));
        }
    }
    (count, first)
}

#[test]
fn a_layer_between_device_pixels_composites_on_them() {
    let _gpu_fixture = gpu_fixture();
    for (scale, left) in [
        (1.5, 125.),
        (1.5, 125.25),
        (1.5, 40.5),
        (1., 30.5),
        (1., 30.25),
        (1.25, 30.2),
        (2., 30.25),
        (2., 30.75),
    ] {
        let width = (W * scale) as usize;
        let want = draw(&mut renderer(scale), &mut scene(scale, left, false).0);
        let (mut layered, card) = scene(scale, left, true);
        let got = draw(&mut renderer(scale), &mut layered);
        assert!(layered.is_layer(card), "isolated, it is a layer");
        let (count, first) = differing(&want, &got, width);
        assert_eq!(count, 0, "scale {scale}, at {left}: first at {first:?}");
    }
}

#[test]
fn a_kept_layer_moved_by_layout_between_pixels_stays_on_them() {
    let _gpu_fixture = gpu_fixture();
    let scale = 1.5;
    let width = (W * scale) as usize;
    let (mut layered, card) = scene(scale, 124., true);
    let mut gpu = renderer(scale);
    draw(&mut gpu, &mut layered);
    // Moved a third of a point (half a pixel) at a time: on a pixel, off
    // one, and back on.
    for left in [124. + 1. / 3., 124. + 2. / 3., 125., 125. + 1. / 3.] {
        place(&mut layered, left);
        layered.prepare_layout();
        let damage = layered.flush().damage;
        gpu.render(&layered, &damage).unwrap();
        let got = gpu.readback().unwrap();
        assert!(layered.is_layer(card));
        let want = draw(&mut renderer(scale), &mut scene(scale, left, false).0);
        let (count, first) = differing(&want, &got, width);
        assert_eq!(count, 0, "at {left}: first at {first:?}");
    }
}

/// A popover's arrow as `compose_popover` draws one: a square turned 45°
/// (a transformed layer) in a clip half its size, on the panel's edge
/// facing the trigger, each placed by a translation. Pointing up from the
/// top edge, or flipped, down from the bottom one.
fn arrow(scene: &mut Scene, (panel, clip, diamond): (NodeId, NodeId, NodeId), down: bool) {
    let size = 8.;
    let half = size * std::f32::consts::SQRT_2 / 2.;
    let (clip_y, square_y) = match down {
        true => (40., -half),
        false => (-size, size - half),
    };
    let panel_y = popup_rect(down).y + 10.;
    scene.set_transform(
        panel,
        Transform {
            x: 60.5,
            y: panel_y,
        },
    );
    scene.set_transform(clip, Transform { x: 30., y: clip_y });
    scene.set_transform(
        diamond,
        Transform {
            x: size - half,
            y: square_y,
        },
    );
}
/// The popup window's box for a popover pointing `down` (flipped above its
/// trigger) or up: its panel's, 10 points round, in window points.
fn popup_rect(down: bool) -> Rect {
    let y = if down { 4.25 } else { 20.25 };
    Rect::new(50.5, y, 100., 60.)
}
/// A window of `BG` holding a popover's panel of `FILL` and its arrow
/// (`arrow`): the panel, the arrow's clip and its turned square.
fn popover(scale: f32, down: bool) -> (Scene, (NodeId, NodeId, NodeId)) {
    let mut scene = Scene::new(W, H);
    scene.set_pixel_scale(scale);
    let root = scene.root();
    let fill = |fill| QuadStyle {
        fill,
        ..Default::default()
    };
    scene.set_kind(
        root,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: fill(BG),
        },
    );
    let panel = scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: fill(FILL),
        },
        Style {
            absolute: true,
            width: Some(80.),
            height: Some(40.),
            ..Default::default()
        },
    );
    let clip = scene.append(
        panel,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: QuadStyle::default(),
        },
        Style {
            absolute: true,
            clip: true,
            width: Some(16.),
            height: Some(8.),
            ..Default::default()
        },
    );
    let side = 8. * std::f32::consts::SQRT_2;
    let diamond = scene.append(
        clip,
        NodeKind::Quad(fill(FILL)),
        Style {
            absolute: true,
            width: Some(side),
            height: Some(side),
            ..Default::default()
        },
    );
    scene.set_local_transform(
        diamond,
        LocalTransform {
            rotate: std::f32::consts::FRAC_PI_4,
            ..LocalTransform::IDENTITY
        },
    );
    let ids = (panel, clip, diamond);
    arrow(&mut scene, ids, down);
    (scene, ids)
}
/// A renderer for the window, or for a popup window showing `panel`'s
/// subtree alone at its box for a popover pointing `down`.
fn shown(scale: f32, popup: Option<NodeId>, down: bool) -> GpuRenderer {
    let Some(panel) = popup else {
        return renderer(scale);
    };
    let rect = popup_rect(down);
    let (w, h) = ((rect.width * scale) as u32, (rect.height * scale) as u32);
    let mut gpu = GpuRenderer::new(w, h).unwrap();
    gpu.set_scale_factor(scale);
    gpu.set_popup(panel, rect);
    gpu
}

/// A popover's arrow, a turned layer in a clip, drawn pointing up and then
/// flipped (its panel moved above the trigger, the arrow to its bottom
/// edge), draws as one drawn flipped from the start: in the window, and in
/// a popup window of its own, which moves with it and counts its items from
/// its corner (its layer's texels, kept in window points, stayed where the
/// popup was, outside it).
#[test]
fn a_turned_layer_moved_by_its_clip_keeps_its_pixels() {
    let _gpu_fixture = gpu_fixture();
    for scale in [1., 1.5, 2.] {
        for popup in [false, true] {
            let (mut scene, ids) = popover(scale, false);
            let mut gpu = shown(scale, popup.then_some(ids.0), false);
            draw(&mut gpu, &mut scene);
            assert!(scene.is_layer(ids.2), "turned, it is a layer");
            arrow(&mut scene, ids, true);
            scene.prepare_layout();
            let damage = scene.flush().damage;
            if popup {
                // As a popup window moved draws: anew, whole.
                gpu.set_popup(ids.0, popup_rect(true));
                gpu.repaint_all();
            }
            gpu.render(&scene, &damage).unwrap();
            let got = gpu.readback().unwrap();
            let (mut fresh, _) = popover(scale, true);
            let want = draw(&mut shown(scale, popup.then_some(ids.0), true), &mut fresh);
            let width = match popup {
                true => (popup_rect(true).width * scale) as usize,
                false => (W * scale) as usize,
            };
            let (count, first) = differing(&want, &got, width);
            assert_eq!(count, 0, "at {scale}x, popup {popup}: first at {first:?}");
        }
    }
}
