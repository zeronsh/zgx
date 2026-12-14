//! A rounded corner's edge is antialiased over a device pixel along its
//! normal, as Chrome's (Skia's analytic round rect) is: a pixel is covered
//! by its centre's signed distance to the box, in device pixels, from a
//! half outside to a half inside. Core Animation's band is the slopes' sum,
//! √2 wider at the diagonal; zgx kept it until route B (look like Chrome),
//! when circles stood 0.23 off Chrome's at 1x and 0.01 with this edge.
//! (Continuous corners, Apple's curve, keep CA's: `continuous_corners`.)
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

/// Within a level of the distance's cover on macOS, where Metal draws it;
/// elsewhere (llvmpipe, WARP) within three, so that the slopes' sum (up to
/// 37 levels off round the diagonal) still fails.
const TOLERANCE: u8 = if cfg!(target_os = "macos") { 1 } else { 3 };

fn fixed(width: f32, height: f32) -> Style {
    Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    }
}

/// A white box (80×80 at (10, 10), corners 15) on black, drawn at 2x: RGBA,
/// 200×200.
fn draw(direct: bool) -> Vec<u8> {
    let mut scene = Scene::new(100., 100.);
    let root = scene.root();
    scene.set_kind(root, NodeKind::Container(Layout::Overlay));
    scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: Color(0, 0, 0, 255),
                ..Default::default()
            },
        },
        fixed(100., 100.),
    );
    let id = scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: Color(255, 255, 255, 255),
                radius: 15.,
                ..Default::default()
            },
        },
        fixed(80., 80.),
    );
    scene.set_transform(id, Transform { x: 10., y: 10. });
    scene.flush();
    let mut gpu = GpuRenderer::new(200, 200).unwrap();
    gpu.set_scale_factor(2.);
    gpu.set_direct_metal(direct);
    gpu.render(&scene, &[Rect::new(0., 0., 100., 100.)])
        .unwrap();
    gpu.readback().unwrap()
}

/// The box's signed distance at `(x, y)`, logical pixels: negative inside.
fn distance(x: f64, y: f64) -> f64 {
    let (centre, half, radius) = (50., 40., 15.);
    let qx = (x - centre).abs() - (half - radius);
    let qy = (y - centre).abs() - (half - radius);
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - radius
}

#[test]
fn a_rounded_corners_edge_spans_a_device_pixel_along_its_normal() {
    for direct in [true, false] {
        let ours = draw(direct);
        // Every corner (the four quarter-circles and the edges beside them).
        let mut worst = (0, 0, 0, 0);
        for (x0, y0) in [(16, 16), (148, 16), (16, 148), (148, 148)] {
            for y in y0..y0 + 36 {
                for x in x0..x0 + 36 {
                    let d = distance((x as f64 + 0.5) / 2., (y as f64 + 0.5) / 2.) * 2.;
                    let cover = (255. * (0.5 - d).clamp(0., 1.)).round() as u8;
                    let at = (y * 200 + x) * 4;
                    let off = ours[at].abs_diff(cover);
                    if off > worst.0 {
                        worst = (off, x, y, ours[at]);
                    }
                }
            }
        }
        let (off, x, y, value) = worst;
        assert!(
            off <= TOLERANCE,
            "direct {direct}: ({x}, {y}) is {value}, {off} levels off its distance's cover"
        );
    }
}
