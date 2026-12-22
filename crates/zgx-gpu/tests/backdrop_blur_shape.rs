//! A backdrop blur keeps a Gaussian's shape as Chrome's does: shrunk no
//! further than Skia shrinks (sigma at most 4 texels: half size for an
//! 8 px blur), it is a Gaussian of the stripes behind it within 2 levels
//! (0.8 measured), where shrunk to a quarter (sigma 2 texels) it was 2.6
//! off, its peaks and troughs flatter (`blur_edges`' glass, a third of its
//! pixels more than 2 levels from Chrome's). And it shrinks to Skia's
//! texels: a glass 130 px wide blurs at 66 texels, each 130/66 px.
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

/// A glass 130 px wide (an odd 65 at half the size) over the stripes, a
/// 6 px blur: as Skia blurs a mirrored backdrop (`FilterResult::rescale`),
/// rounded out about its centre to 66 texels, each one bilinear sample of
/// the stripes, blurred at sigma 6 * 66/130 texels mirrored at their
/// edges, and sampled back up bilinearly: within 1.5 levels of that in
/// every column. Shrunk to 65 texels of exactly 2 px, the blur came out
/// the Gaussian itself, up to 4 levels from Chrome's (`backdrop_blur`'s
/// glass, 5% of its pixels more than 2 levels off).
#[test]
fn a_backdrop_blur_shrinks_to_skias_texels() {
    const LEFT: u32 = 20;
    const WIDTH: u32 = 130;
    const BLUR: f64 = 6.;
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
    let glass = scene.append(root, NodeKind::Rect(Color(0, 0, 0, 0)), sized(WIDTH as f32));
    scene.set_transform(
        glass,
        Transform {
            x: LEFT as f32,
            y: 0.,
        },
    );
    scene.set_effects(
        glass,
        Effects {
            blur_radius: BLUR as f32,
            ..Default::default()
        },
    );
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let row = SIZE.1 / 2;
    let at = |x: u32| pixels[((row * SIZE.0 + x) * 4) as usize] as f64;
    // Skia's, along the row (the stripes are the same down every column).
    let width = WIDTH as i64;
    let mirror = |x: i64, n: i64| {
        let m = if x < 0 { -1 - x } else { x };
        (if m >= n { 2 * n - 1 - m } else { m }).clamp(0, n - 1)
    };
    let behind = |x: i64| match black(LEFT as i64 + mirror(x, width)) {
        true => 0.,
        false => 255.,
    };
    let bilinear = |f: &dyn Fn(i64) -> f64, p: f64| {
        let q = p - 0.5;
        let i = q.floor();
        let t = q - i;
        f(i as i64) * (1. - t) + f(i as i64 + 1) * t
    };
    let texels = 66;
    let step = WIDTH as f64 / texels as f64;
    let shrunk: Vec<f64> = (0..texels)
        .map(|i| bilinear(&behind, (i as f64 + 0.5) * step))
        .collect();
    let sigma = BLUR / step;
    let reach = (3. * sigma).ceil() as i64;
    let blurred: Vec<f64> = (0..texels)
        .map(|i| {
            let (mut sum, mut total) = (0., 0.);
            for k in -reach..=reach {
                let w = (-((k * k) as f64) / (2. * sigma * sigma)).exp();
                sum += w * shrunk[mirror(i + k, texels) as usize];
                total += w;
            }
            sum / total
        })
        .collect();
    let expected = |x: u32| {
        let t = ((x - LEFT) as f64 + 0.5) / step - 0.5;
        let t = t.clamp(0., (texels - 1) as f64);
        let i = (t.floor() as usize).min(texels as usize - 2);
        blurred[i] + (blurred[i + 1] - blurred[i]) * (t - i as f64)
    };
    let worst = (LEFT..LEFT + WIDTH)
        .map(|x| (x, (at(x) - expected(x)).abs()))
        .fold((0, 0.), |a, b| if b.1 > a.1 { b } else { a });
    assert!(
        worst.1 <= 1.5,
        "column {}: {} where Skia's blur is {:.1}",
        worst.0,
        at(worst.0),
        expected(worst.0)
    );
}
