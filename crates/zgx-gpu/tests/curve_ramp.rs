//! A rounded box's curve is covered over one device pixel across its edge,
//! as Chrome's GPU raster covers a circle (`clamp(0.5 - d)`, `d` its
//! distance outside the curve in device pixels). Over the slopes' sum, as
//! `CALayer`'s (continuous corners keep it), a pixel and a half across a
//! diagonal, curves came out softer than Chrome's.
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn fixed(width: f32, height: f32) -> Style {
    Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    }
}

/// A black circle `side` points across at (10, 10) on white, drawn at
/// `scale`: RGBA, the target 60 points square.
fn circle(side: f32, scale: f32) -> Vec<u8> {
    let mut scene = Scene::new(60., 60.);
    let root = scene.root();
    scene.set_kind(root, NodeKind::Container(Layout::Overlay));
    scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: Color(255, 255, 255, 255),
                ..Default::default()
            },
        },
        fixed(60., 60.),
    );
    let id = scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: Color(0, 0, 0, 255),
                radius: side * 0.5,
                ..Default::default()
            },
        },
        fixed(side, side),
    );
    scene.set_transform(id, Transform { x: 10., y: 10. });
    scene.flush();
    let pixels = (60. * scale) as u32;
    let mut gpu = GpuRenderer::new(pixels, pixels).unwrap();
    gpu.set_scale_factor(scale);
    gpu.render(&scene, &[Rect::new(0., 0., 60., 60.)]).unwrap();
    gpu.readback().unwrap()
}

#[test]
fn a_circles_edge_ramps_over_one_device_pixel() {
    for (side, scale) in [(24., 1.), (24., 2.), (9., 2.), (40., 1.25)] {
        let ours = circle(side, scale);
        let pixels = (60. * scale) as usize;
        let centre = (10. + side * 0.5) * scale;
        let radius = side * 0.5 * scale;
        let mut worst = (0., 0, 0);
        for y in 0..pixels {
            for x in 0..pixels {
                let (dx, dy) = (x as f32 + 0.5 - centre, y as f32 + 0.5 - centre);
                let outside = (dx * dx + dy * dy).sqrt() - radius;
                // The curve's pixels, not its flat sides' (a circle has
                // none) nor the straight runs either side of an axis.
                if outside.abs() > 1. || dx.abs().min(dy.abs()) < radius * 0.3 {
                    continue;
                }
                let want = (0.5 - outside).clamp(0., 1.);
                let got = 1. - ours[(y * pixels + x) * 4] as f32 / 255.;
                let off = (got - want).abs() * 255.;
                if off > worst.0 {
                    worst = (off, x, y);
                }
            }
        }
        let (off, x, y) = worst;
        // A few levels for the rasterizer's own rounding; the slopes' sum
        // was 30 to 40 off across a diagonal.
        assert!(
            off <= 8.,
            "{side} pt circle at {scale}x: ({x}, {y}) is {off:.1} levels off one device pixel's ramp"
        );
    }
}
