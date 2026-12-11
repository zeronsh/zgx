//! A shadow with no blur is its box offset and antialiased, as Chrome
//! fills it: an offset of 2 points at 1.25x or 1.75x puts its far edges
//! half a device pixel in, and that pixel is half covered, not whole or
//! bare. Rounded, its curves are antialiased too.
use std::sync::Arc;
use zgx::decoration::{Corners, Decoration};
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
const WHITE: Color = Color(255, 255, 255, 255);

/// A white window holding a white 40 by 32 box at 20, 20, its corners
/// `radius` round, with a black shadow 2 points right and down, unblurred:
/// the window's pixels (red alone) and its width in pixels.
fn shadowed(scale: f32, radius: f32) -> (Vec<u8>, usize) {
    let mut scene = Scene::new(W, H);
    scene.set_pixel_scale(scale);
    let root = scene.root();
    scene.set_kind(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: WHITE,
                ..Default::default()
            },
        },
    );
    let node = scene.append(
        root,
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: WHITE,
                shadow: Some(BoxShadow {
                    color: Color(0, 0, 0, 255),
                    offset: Transform { x: 2., y: 2. },
                    blur_radius: 0.,
                    spread: 0.,
                }),
                decoration: Some(Arc::new(Decoration {
                    corners: Some(Corners {
                        top_left: radius,
                        top_right: radius,
                        bottom_right: radius,
                        bottom_left: radius,
                    }),
                    ..Default::default()
                })),
                ..Default::default()
            },
        },
        Style {
            width: Some(40.),
            height: Some(32.),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x: 20., y: 20. });
    let (w, h) = ((W * scale) as u32, (H * scale) as u32);
    let mut gpu = GpuRenderer::new(w, h).unwrap();
    gpu.set_scale_factor(scale);
    scene.prepare_layout();
    scene.flush();
    gpu.render(&scene, &[Rect::new(0., 0., W, H)]).unwrap();
    let pixels = gpu.readback().unwrap();
    (pixels.iter().step_by(4).copied().collect(), w as usize)
}

/// What the shadow's right edge and bottom edge cover, device pixel by
/// pixel, along the box's middle.
fn shadow_edges(scale: f32, radius: f32) -> (Vec<u8>, Vec<u8>) {
    let (pixels, width) = shadowed(scale, radius);
    let at = |x: usize, y: usize| pixels[y * width + x];
    let (x, y) = ((40. * scale) as usize, (35. * scale) as usize);
    let across = (0..width).map(|x| at(x, y)).collect();
    let down = (0..pixels.len() / width).map(|y| at(x, y)).collect();
    (across, down)
}

#[test]
fn an_unblurred_shadows_edge_between_pixels_is_antialiased() {
    let _gpu_fixture = gpu_fixture();
    for (scale, radius) in [1., 1.25, 1.5, 1.75, 2.]
        .into_iter()
        .flat_map(|scale| [(scale, 0.), (scale, 8.)])
    {
        let (across, down) = shadow_edges(scale, radius);
        // Its far edges: the box's (60 points across, 52 down) and the
        // offset's 2, in device pixels.
        for (side, line, end) in [("right", &across, 60.), ("bottom", &down, 52.)] {
            let edge = (end + 2.) * scale;
            let pixel = edge.floor() as usize;
            // From the box's edge, what the shadow covers whole is black (a
            // rounded one's tile, read bilinear between texels a quarter of
            // a pixel apart, within a 16th where its edge's ramp ends).
            let from = (end * scale) as usize;
            for (at, &value) in line.iter().enumerate().take(pixel).skip(from) {
                let most = if radius > 0. && at + 1 == pixel {
                    16
                } else {
                    2
                };
                assert!(
                    value <= most,
                    "scale {scale}, radius {radius}, {side}: pixel {at} is {value}"
                );
            }
            if edge.fract() == 0. {
                assert!(
                    line[pixel] >= 253,
                    "scale {scale}, radius {radius}, {side}: {}",
                    line[pixel]
                );
            } else {
                // Half a pixel in: half covered, as Chrome's is.
                let value = line[pixel];
                assert!(
                    (100..=155).contains(&value),
                    "scale {scale}, radius {radius}, {side}: pixel {pixel} is {value}"
                );
                assert!(
                    line[pixel + 1] >= 253,
                    "scale {scale}, radius {radius}, {side}"
                );
            }
        }
    }
}

#[test]
fn an_unblurred_shadows_rounded_corner_is_antialiased() {
    let _gpu_fixture = gpu_fixture();
    for scale in [1., 1.25, 1.75, 2.] {
        // Its bottom right corner, 8 points round, beyond the box's: pixels
        // its curve passes through partly covered, as Chrome's are (a blur
        // of nothing covered each wholly or not at all). Only pixels well
        // outside the box: its own curve is antialiased over the shadow.
        let (pixels, width) = shadowed(scale, 8.);
        let outside_box = |x: usize, y: usize| {
            let (px, py) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let (qx, qy) = (px - 52., py - 44.);
            let past = match qx > 0. && qy > 0. {
                true => qx.hypot(qy) - 8.,
                false => (px - 60.).max(py - 52.),
            };
            past > 1.5 / scale
        };
        let (from, to) = ((54. * scale) as usize, (62. * scale).ceil() as usize);
        let (top, bottom) = ((46. * scale) as usize, (54. * scale).ceil() as usize);
        let partial = (top..bottom)
            .flat_map(|y| (from..to).map(move |x| (x, y)))
            .filter(|&(x, y)| outside_box(x, y) && (20..=235).contains(&pixels[y * width + x]))
            .count();
        assert!(
            partial >= 4,
            "scale {scale}: {partial} pixels partly covered"
        );
    }
}
