//! A layer (a node composited through a layer shader, as CSS's colour
//! filters are) laid out between device pixels lands where its box is
//! painted without one: on the pixels Blink snaps the box to, at 1.25x and
//! 1.75x as at 1x, not half a pixel off and resampled.
use zgx::decoration::{ShaderUniforms, color_filter_shader};
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const W: f32 = 120.;
const H: f32 = 80.;
const PAPER: Color = Color(255, 255, 255, 255);

/// A white window holding, 10 points in (by its padding), a 60 by 40 box
/// of a red and a blue half, through the identity colour filter when
/// `filtered`: the window's pixels.
fn draw(scale: f32, filtered: bool) -> Vec<u8> {
    let mut scene = Scene::new(W, H);
    scene.set_pixel_scale(scale);
    let root = scene.root();
    scene.set_kind(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: PAPER,
                ..Default::default()
            },
        },
    );
    let mut style = scene.style(root);
    style.padding_edges = Some(Insets {
        top: 10.,
        right: 0.,
        bottom: 0.,
        left: 10.,
    });
    scene.set_style(root, style);
    let card = scene.append(
        root,
        NodeKind::Container(Layout::Row),
        Style {
            width: Some(60.),
            height: Some(40.),
            ..Default::default()
        },
    );
    for color in [Color(220, 38, 38, 255), Color(37, 99, 235, 255)] {
        scene.append(
            card,
            NodeKind::Rect(color),
            Style {
                width: Some(30.),
                height: Some(40.),
                ..Default::default()
            },
        );
    }
    if filtered {
        scene.set_layer_shader(card, Some(color_filter_shader()));
        scene.set_layer_uniforms(
            card,
            ShaderUniforms {
                time: 0.,
                params: [
                    [1., 0., 0., 0.],
                    [0., 1., 0., 0.],
                    [0., 0., 1., 0.],
                    [0.; 4],
                ],
            },
        );
    }
    let (w, h) = ((W * scale) as u32, (H * scale) as u32);
    let mut gpu = GpuRenderer::new(w, h).unwrap();
    gpu.set_scale_factor(scale);
    scene.prepare_layout();
    scene.flush();
    gpu.render(&scene, &[Rect::new(0., 0., W, H)]).unwrap();
    gpu.readback().unwrap()
}

#[test]
fn a_filtered_layer_between_pixels_lands_where_its_box_paints() {
    let _gpu_fixture = gpu_fixture();
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        let (plain, filtered) = (draw(scale, false), draw(scale, true));
        let width = (W * scale) as usize;
        let differs: Vec<(usize, usize, u8, u8)> = (0..plain.len() / 4)
            .filter(|&i| {
                plain[i * 4..i * 4 + 3]
                    .iter()
                    .zip(&filtered[i * 4..i * 4 + 3])
                    .any(|(a, b)| a.abs_diff(*b) > 2)
            })
            .map(|i| (i % width, i / width, plain[i * 4], filtered[i * 4]))
            .collect();
        assert!(
            differs.is_empty(),
            "scale {scale}: {} pixels differ, first {:?}",
            differs.len(),
            &differs[..differs.len().min(6)]
        );
    }
}
