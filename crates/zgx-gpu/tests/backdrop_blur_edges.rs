//! A backdrop blur mirrors its backdrop at the edges of the area it blurs,
//! as Chrome's does, wherever those fall on the coarse grid it blurs at: a
//! 130 px area under a 6 px blur runs at a quarter size, 32.5 texels, and
//! its last column is as a Gaussian mirrored at the area's edge makes it
//! (within 4 levels), not at the edge of the half texel past it (24 off).
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

const SIZE: (u32, u32) = (200, 40);
const GLASS: (f32, f32) = (20., 150.);
const SIGMA: f64 = 6.;

/// Black stripes 12 px wide every 24 on white: one ends 6 px past the
/// glass's right edge, so what lies past it differs from its mirror image.
fn black(x: u32) -> bool {
    x % 24 < 12
}

#[test]
fn a_backdrop_blur_mirrors_at_its_area_edges() {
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
    scene.append(root, NodeKind::Rect(Color(255, 255, 255, 255)), sized(200.));
    for x in (0..SIZE.0).step_by(24) {
        let stripe = scene.append(root, NodeKind::Rect(Color(0, 0, 0, 255)), sized(12.));
        scene.set_transform(stripe, Transform { x: x as f32, y: 0. });
    }
    let glass = scene.append(
        root,
        NodeKind::Rect(Color(0, 0, 0, 0)),
        sized(GLASS.1 - GLASS.0),
    );
    scene.set_transform(glass, Transform { x: GLASS.0, y: 0. });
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
    // An exact Gaussian along the row, mirrored at the area's edges.
    let (lo, hi) = (GLASS.0 as i64, GLASS.1 as i64);
    let mirror = |x: i64| match x {
        x if x < lo => 2 * lo - 1 - x,
        x if x >= hi => 2 * hi - 1 - x,
        x => x,
    };
    let reach = (4. * SIGMA).ceil() as i64;
    let expected = |x: i64| {
        let (mut sum, mut total) = (0., 0.);
        for k in -reach..=reach {
            let w = (-((k * k) as f64) / (2. * SIGMA * SIGMA)).exp();
            sum += w * if black(mirror(x + k) as u32) {
                0.
            } else {
                255.
            };
            total += w;
        }
        sum / total
    };
    let off = |x: u32| (at(x) - expected(x as i64)).abs();
    for x in (lo as u32..lo as u32 + 8).chain(hi as u32 - 8..hi as u32) {
        assert!(
            off(x) <= 6.,
            "column {x}: {} where a Gaussian mirrored at the area's edges is {:.1}",
            at(x),
            expected(x as i64)
        );
    }
    let mean = (lo as u32..hi as u32).map(off).sum::<f64>() / (hi - lo) as f64;
    assert!(mean < 2.5, "the blurred row strays {mean:.2} on average");
    // Past the glass, the backdrop as it is.
    assert_eq!((at(hi as u32), at(lo as u32 - 1)), (0., 255.));
}
