//! Brightness, contrast and saturate filter a subtree as a group, as CSS's
//! `filter` does: what it composites to, clamped once. Past 1 they can push
//! a colour past white or black, so applied to each primitive before they
//! blend, a translucent one over another clamps apart from what lies under
//! it and their overlap shows (CSS's `brightness(2)` over a half-covered
//! chip came out 228, 167, 167 where Chrome draws 255, 190, 239): such a
//! filter paints its subtree as a layer, the filter at its composite. At 1
//! or less a filter keeps colours in range, where each primitive filtered
//! alike is exact: no layer.
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const SIZE: u32 = 100;
const PANEL: Color = Color(100, 150, 200, 255);
const CHIP: Color = Color(200, 40, 40, 128);

/// A white window holding a 60 pt panel of `PANEL`, 20 pt in, with a
/// 30 pt chip of `CHIP` over its top left quarter, the panel under
/// `effects`.
fn scene(effects: Effects) -> (Scene, NodeId) {
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    let root = scene.root();
    let fill = |fill| QuadStyle {
        fill,
        ..Default::default()
    };
    scene.set_kind(
        root,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: fill(Color(255, 255, 255, 255)),
        },
    );
    scene.set_style(
        root,
        Style {
            padding: 20.,
            ..Default::default()
        },
    );
    let panel = scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: fill(PANEL),
        },
        Style {
            width: Some(60.),
            height: Some(60.),
            ..Default::default()
        },
    );
    scene.append(
        panel,
        NodeKind::Quad(fill(CHIP)),
        Style {
            width: Some(30.),
            height: Some(30.),
            ..Default::default()
        },
    );
    scene.set_effects(panel, effects);
    (scene, panel)
}
fn draw(scene: &mut Scene) -> Vec<u8> {
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    scene.prepare_layout();
    scene.flush();
    gpu.render(scene, &[Rect::new(0., 0., SIZE as f32, SIZE as f32)])
        .unwrap();
    gpu.readback().unwrap()
}
fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = ((y * SIZE + x) * 4) as usize;
    pixels[at..at + 3].try_into().unwrap()
}
/// `color` through `effects`' filters, clamped, as 8-bit channels.
fn filtered(effects: &Effects, color: [f32; 3]) -> [u8; 3] {
    let Some(m) = effects.color_matrix() else {
        return color.map(|c| (c * 255.).round() as u8);
    };
    std::array::from_fn(|row| {
        let r = m[row];
        let value = r[0] * color[0] + r[1] * color[1] + r[2] * color[2] + r[3];
        (value.clamp(0., 1.) * 255.).round() as u8
    })
}
/// `top` over `under`, straight 8-bit channels, as 0 to 1.
fn over(top: Color, under: Color) -> [f32; 3] {
    let a = f32::from(top.3) / 255.;
    let mix = |t: u8, u: u8| (f32::from(t) * a + f32::from(u) * (1. - a)) / 255.;
    [
        mix(top.0, under.0),
        mix(top.1, under.1),
        mix(top.2, under.2),
    ]
}

#[test]
fn filters_past_one_filter_the_group() {
    let _gpu_fixture = gpu_fixture();
    let unit = |c: Color| [c.0, c.1, c.2].map(|v| f32::from(v) / 255.);
    for effects in [
        Effects {
            brightness: 2.,
            ..Default::default()
        },
        Effects {
            contrast: 2.,
            ..Default::default()
        },
        Effects {
            saturate: 3.,
            ..Default::default()
        },
        Effects {
            brightness: 1.2,
            contrast: 1.5,
            saturate: 0.5,
            ..Default::default()
        },
    ] {
        let (mut scene, panel) = scene(effects);
        let pixels = draw(&mut scene);
        assert!(scene.is_layer(panel), "{effects:?}: a layer");
        let near =
            |got: [u8; 3], want: [u8; 3]| got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2);
        // Over the chip: what the two composite to, filtered once.
        let want = filtered(&effects, over(CHIP, PANEL));
        let got = pixel(&pixels, 35, 35);
        assert!(
            near(got, want),
            "{effects:?}: over the chip {got:?}, want {want:?}"
        );
        // The panel alone.
        let want = filtered(&effects, unit(PANEL));
        let got = pixel(&pixels, 65, 65);
        assert!(
            near(got, want),
            "{effects:?}: the panel {got:?}, want {want:?}"
        );
        // Outside, untouched.
        assert_eq!(pixel(&pixels, 10, 10), [255, 255, 255]);
    }
}

#[test]
fn filters_keeping_colours_in_range_take_no_layer() {
    let _gpu_fixture = gpu_fixture();
    for effects in [
        Effects {
            brightness: 0.6,
            ..Default::default()
        },
        Effects {
            contrast: 0.5,
            saturate: 0.3,
            ..Default::default()
        },
        Effects {
            brightness: 1.,
            contrast: 1.,
            saturate: 0.,
            ..Default::default()
        },
    ] {
        let (mut scene, panel) = scene(effects);
        let pixels = draw(&mut scene);
        assert!(!scene.is_layer(panel), "{effects:?}: no layer");
        let want = filtered(&effects, over(CHIP, PANEL));
        let got = pixel(&pixels, 35, 35);
        assert!(
            got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2),
            "{effects:?}: over the chip {got:?}, want {want:?}"
        );
    }
}

#[test]
fn a_filter_brought_back_past_one_and_in_again_draws_each() {
    let _gpu_fixture = gpu_fixture();
    let (mut scene, panel) = scene(Effects::default());
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    for brightness in [1., 1.8, 0.7, 2.5, 1.] {
        let effects = Effects {
            brightness,
            ..Default::default()
        };
        scene.set_effects(panel, effects);
        scene.prepare_layout();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let want = filtered(&effects, over(CHIP, PANEL));
        let got = pixel(&pixels, 35, 35);
        assert!(
            got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2),
            "brightness {brightness}: over the chip {got:?}, want {want:?}"
        );
    }
}
