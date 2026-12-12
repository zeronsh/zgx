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
/// `color` through `effects`' filters as CSS's chain applies them:
/// brightness, contrast, then saturate, each clamped to 0..1.
fn css(effects: &Effects, color: [f32; 3]) -> [f32; 3] {
    let (b, k, s) = (effects.brightness, effects.contrast, effects.saturate);
    let x = color
        .map(|c| (c * b).clamp(0., 1.))
        .map(|c| (c * k + 0.5 - 0.5 * k).clamp(0., 1.));
    [
        [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s],
        [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s],
        [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s],
    ]
    .map(|r| (r[0] * x[0] + r[1] * x[1] + r[2] * x[2]).clamp(0., 1.))
}
/// `color` through `effects`' filters (`css`), as 8-bit channels.
fn filtered(effects: &Effects, color: [f32; 3]) -> [u8; 3] {
    css(effects, color).map(|c| (c * 255.).round() as u8)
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

#[test]
fn chains_clamp_between_steps_as_css_does() {
    let _gpu_fixture = gpu_fixture();
    let unit = |c: Color| [c.0, c.1, c.2].map(|v| f32::from(v) / 255.);
    let first = Effects {
        brightness: 1.4,
        contrast: 0.7,
        ..Default::default()
    };
    // White brightened to 1.4 clamps to 1 before contrast takes it to 0.85
    // (217); one map, unclamped between them, made it 1.13 (255).
    assert_eq!(filtered(&first, [1.; 3]), [217; 3]);
    for effects in [
        first,
        Effects {
            brightness: 1.5,
            saturate: 0.4,
            ..Default::default()
        },
        Effects {
            contrast: 2.,
            saturate: 0.3,
            ..Default::default()
        },
        Effects {
            brightness: 1.3,
            contrast: 1.6,
            saturate: 1.8,
            ..Default::default()
        },
    ] {
        let (mut scene, panel) = scene(effects);
        assert!(scene.layer_shader(panel).is_some(), "{effects:?}: a chain");
        let pixels = draw(&mut scene);
        let near =
            |got: [u8; 3], want: [u8; 3]| got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2);
        let want = filtered(&effects, over(CHIP, PANEL));
        let got = pixel(&pixels, 35, 35);
        assert!(
            near(got, want),
            "{effects:?}: over the chip {got:?}, want {want:?}"
        );
        let want = filtered(&effects, unit(PANEL));
        let got = pixel(&pixels, 65, 65);
        assert!(
            near(got, want),
            "{effects:?}: the panel {got:?}, want {want:?}"
        );
        assert_eq!(pixel(&pixels, 10, 10), [255, 255, 255]);
    }
    // A white panel: 217 as Chrome draws it, not one map's 255.
    let (mut scene, panel) = scene(first);
    scene.set_kind(
        panel,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: QuadStyle {
                fill: Color(255, 255, 255, 255),
                ..Default::default()
            },
        },
    );
    let got = pixel(&draw(&mut scene), 65, 65);
    assert!(
        got.iter().all(|c| c.abs_diff(217) <= 1),
        "white under brightness(1.4) contrast(0.7): {got:?}"
    );
}

#[test]
fn a_stepped_chain_under_a_filtered_ancestor_takes_its_filter_after() {
    let _gpu_fixture = gpu_fixture();
    let outer = Effects {
        brightness: 0.8,
        ..Default::default()
    };
    let inner = Effects {
        brightness: 1.4,
        contrast: 0.7,
        ..Default::default()
    };
    let (mut scene, panel) = scene(outer);
    let chip = scene.children(panel)[0];
    let opaque = Color(200, 40, 40, 255);
    scene.set_kind(
        chip,
        NodeKind::Quad(QuadStyle {
            fill: opaque,
            ..Default::default()
        }),
    );
    scene.set_effects(chip, inner);
    let pixels = draw(&mut scene);
    assert!(scene.is_layer(chip) && !scene.is_layer(panel));
    let unit = [opaque.0, opaque.1, opaque.2].map(|v| f32::from(v) / 255.);
    // The chip's chain, clamped between its steps, then the panel's.
    let want = filtered(&outer, css(&inner, unit));
    let got = pixel(&pixels, 35, 35);
    assert!(
        got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2),
        "over the chip {got:?}, want {want:?}"
    );
}

#[test]
fn chains_no_clamp_between_steps_changes_keep_one_map() {
    for (brightness, contrast, saturate) in [
        (2., 1., 1.),
        (0.5, 2., 1.),
        (1., 1.5, 1.),
        (0.7, 0.6, 3.),
        (1., 0.5, 2.),
        (1., 1., 0.2),
    ] {
        let effects = Effects {
            brightness,
            contrast,
            saturate,
            ..Default::default()
        };
        assert!(effects.color_matrix().is_some(), "{effects:?}");
        let (scene, panel) = scene(effects);
        assert!(scene.layer_shader(panel).is_none(), "{effects:?}");
    }
}

#[test]
fn a_chain_comes_and_goes_with_its_steps() {
    let stepped = Effects {
        brightness: 1.4,
        contrast: 0.7,
        ..Default::default()
    };
    let (mut scene, panel) = scene(Effects::default());
    assert!(scene.layer_shader(panel).is_none());
    scene.set_effects(panel, stepped);
    let chain = scene.layer_shader(panel).cloned().expect("a chain");
    // Animated, its steps follow.
    scene.set_effects(
        panel,
        Effects {
            brightness: 1.6,
            ..stepped
        },
    );
    let moved = scene.layer_shader(panel).expect("a chain");
    assert_eq!(moved.shader, chain.shader);
    assert_ne!(moved.uniforms, chain.uniforms);
    // One map again: no layer shader.
    scene.set_effects(
        panel,
        Effects {
            contrast: 1.,
            ..stepped
        },
    );
    assert!(scene.layer_shader(panel).is_none());
    assert!(!scene.has_layer_shaders());
    // Through `set_transform_and_effects` too.
    scene.set_transform_and_effects(panel, Transform { x: 3., y: 0. }, stepped);
    assert!(scene.layer_shader(panel).is_some());
    scene.set_transform_and_effects(panel, Transform::default(), Effects::default());
    assert!(!scene.has_layer_shaders());
    // Gone with its node.
    scene.set_effects(panel, stepped);
    scene.remove(panel);
    assert!(!scene.has_layer_shaders());
}

#[test]
fn a_layer_shader_given_a_stepped_node_stays_its_own() {
    let stepped = Effects {
        brightness: 1.4,
        contrast: 0.7,
        ..Default::default()
    };
    let (mut scene, panel) = scene(stepped);
    let chain = scene.layer_shader(panel).cloned().expect("a chain");
    // Its extent and uniforms, given while stepped, outlive the chain.
    scene.set_layer_extent(panel, 4., 0.);
    let uniforms = zgx::decoration::ShaderUniforms {
        time: 0.,
        params: [[0.25; 4]; 4],
    };
    scene.set_layer_uniforms(panel, uniforms);
    assert_eq!(scene.layer_shader(panel).unwrap().uniforms, chain.uniforms);
    assert_eq!(scene.layer_shader(panel).unwrap().bleed, 4.);
    // A shader of its own takes the chain's place.
    let own = zgx::decoration::FillShader::new(
        "fn layer(input: LayerInput) -> vec4<f32> { return input.color; }",
        None,
    );
    scene.set_layer_shader(panel, Some(own.clone()));
    let shown = scene.layer_shader(panel).unwrap();
    assert!(
        shown
            .shader
            .as_ref()
            .is_some_and(|s| std::sync::Arc::ptr_eq(s, &own))
    );
    assert_eq!(shown.uniforms, uniforms);
    scene.set_layer_shader(panel, None);
    assert_eq!(scene.layer_shader(panel).unwrap().shader, chain.shader);
    // Its steps gone, what it was given.
    scene.set_effects(panel, Effects::default());
    let given = scene.layer_shader(panel).unwrap();
    assert_eq!(
        (given.shader.clone(), given.uniforms, given.bleed),
        (None, uniforms, 4.)
    );
}

/// A layer shader passing its layer through unchanged.
fn plain_layer() -> std::sync::Arc<zgx::decoration::FillShader> {
    zgx::decoration::FillShader::new(
        "fn layer(input: LayerInput) -> vec4<f32> { return input.color; }",
        None,
    )
}

#[test]
fn single_filters_on_a_layer_shader_draw_as_before() {
    let _gpu_fixture = gpu_fixture();
    let unit = |c: Color| [c.0, c.1, c.2].map(|v| f32::from(v) / 255.);
    for effects in [
        Effects {
            brightness: 2.,
            ..Default::default()
        },
        Effects {
            brightness: 0.6,
            ..Default::default()
        },
        Effects {
            contrast: 1.8,
            ..Default::default()
        },
        Effects {
            saturate: 0.3,
            ..Default::default()
        },
        Effects {
            brightness: 0.8,
            contrast: 1.5,
            ..Default::default()
        },
    ] {
        let (mut scene, panel) = scene(effects);
        let shader = plain_layer();
        scene.set_layer_shader(panel, Some(shader.clone()));
        // Its own shader, its filters one map at its composite.
        let shown = scene.layer_shader(panel).unwrap();
        assert!(
            shown
                .shader
                .as_ref()
                .is_some_and(|s| std::sync::Arc::ptr_eq(s, &shader))
        );
        let pixels = draw(&mut scene);
        let want = filtered(&effects, unit(PANEL));
        let got = pixel(&pixels, 65, 65);
        assert!(
            got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2),
            "{effects:?}: the panel {got:?}, want {want:?}"
        );
    }
}

#[test]
fn a_stepped_chain_on_a_layer_shader_draws_one_map_as_before() {
    let _gpu_fixture = gpu_fixture();
    let effects = Effects {
        brightness: 1.4,
        contrast: 0.7,
        ..Default::default()
    };
    let (mut scene, panel) = scene(effects);
    scene.set_kind(
        panel,
        NodeKind::Panel {
            layout: Layout::Column,
            quad: QuadStyle {
                fill: Color(255, 255, 255, 255),
                ..Default::default()
            },
        },
    );
    scene.set_layer_shader(panel, Some(plain_layer()));
    // Its shader, then its filters as one map: white 1.13, clamped once.
    let got = pixel(&draw(&mut scene), 65, 65);
    assert_eq!(got, [255; 3]);
}
