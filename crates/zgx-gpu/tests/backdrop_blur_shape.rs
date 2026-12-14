//! A backdrop blur keeps a Gaussian's shape as Chrome's does: shrunk no
//! further than Skia shrinks (sigma at most 4 texels: half size for an
//! 8 px blur), it is a Gaussian of the stripes behind it within 2 levels
//! (0.8 measured), where shrunk to a quarter (sigma 2 texels) it was 2.6
//! off, its peaks and troughs flatter (`blur_edges`' glass, a third of its
//! pixels more than 2 levels from Chrome's).
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

const SIZE: (u32, u32) = (240, 40);
const SIGMA: f64 = 8.;

/// Black stripes 16 px wide every 32 on white.
fn black(x: i64) -> bool {
    x.rem_euclid(32) < 16
}

#[test]
fn a_backdrop_blur_is_a_gaussian_of_what_lies_behind_it() {
    let mut gpu = GpuRenderer::new(SIZE.0, SIZE.1).unwrap();
    let mut scene = Scene::new(SIZE.0 as f32, SIZE.1 as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let sized = |w: f32| Style {
        width: Some(w),
        height: Some(SIZE.1 as f32),
        absolute: true,
        ..Default::default()
    };
    let root = scene.root();
    scene.append(
        root,
        NodeKind::Rect(Color(255, 255, 255, 255)),
        sized(SIZE.0 as f32),
    );
    for x in (0..SIZE.0).step_by(32) {
        let stripe = scene.append(root, NodeKind::Rect(Color(0, 0, 0, 255)), sized(16.));
        scene.set_transform(stripe, Transform { x: x as f32, y: 0. });
    }
    let glass = scene.append(
        root,
        NodeKind::Rect(Color(0, 0, 0, 0)),
        sized(SIZE.0 as f32),
    );
    scene.set_effects(
        glass,
        Effects {
            blur_radius: SIGMA as f32,
            ..Default::default()
        },
    );
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let row = SIZE.1 / 2;
    let at = |x: u32| pixels[((row * SIZE.0 + x) * 4) as usize] as f64;
    let reach = (4. * SIGMA).ceil() as i64;
    let expected = |x: i64| {
        let (mut sum, mut total) = (0., 0.);
        for k in -reach..=reach {
            let w = (-((k * k) as f64) / (2. * SIGMA * SIGMA)).exp();
            sum += w * if black(x + k) { 0. } else { 255. };
            total += w;
        }
        sum / total
    };
    // Away from the glass's edges (where it mirrors), every column.
    let worst = (48..SIZE.0 - 48)
        .map(|x| (x, (at(x) - expected(x as i64)).abs()))
        .fold((0, 0.), |a, b| if b.1 > a.1 { b } else { a });
    assert!(
        worst.1 <= 2.,
        "column {}: {} where a Gaussian of the stripes is {:.1}",
        worst.0,
        at(worst.0),
        expected(worst.0 as i64)
    );
}
