//! A shadow with no blur is its box offset and antialiased, as Chrome
//! fills it: an offset of 2 points at 1.25x or 1.75x puts its far edges
//! half a device pixel in, and that pixel is half covered, not whole or
//! bare.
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

/// A white window holding a white 40 by 32 box at 20, 20 with a black
/// shadow 2 points right and down, unblurred: what its right edge and
/// bottom edge cover, device pixel by pixel, along the box's middle.
fn shadow_edges(scale: f32) -> (Vec<u8>, Vec<u8>) {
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
    let width = w as usize;
    let at = |x: usize, y: usize| pixels[(y * width + x) * 4];
    let (x, y) = ((40. * scale) as usize, (35. * scale) as usize);
    let across = (0..w as usize).map(|x| at(x, y)).collect();
    let down = (0..h as usize).map(|y| at(x, y)).collect();
    (across, down)
}

#[test]
fn an_unblurred_shadows_edge_between_pixels_is_antialiased() {
    let _gpu_fixture = gpu_fixture();
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        let (across, down) = shadow_edges(scale);
        // Its far edges: the box's (60 points across, 52 down) and the
        // offset's 2, in device pixels.
        for (side, line, end) in [("right", &across, 60.), ("bottom", &down, 52.)] {
            let edge = (end + 2.) * scale;
            let pixel = edge.floor() as usize;
            // From the box's edge, what the shadow covers whole is black.
            let from = (end * scale) as usize;
            for (at, &value) in line.iter().enumerate().take(pixel).skip(from) {
                assert!(value <= 2, "scale {scale}, {side}: pixel {at} is {value}");
            }
            if edge.fract() == 0. {
                assert!(line[pixel] >= 253, "scale {scale}, {side}: {}", line[pixel]);
            } else {
                // Half a pixel in: half covered, as Chrome's is.
                let value = line[pixel];
                assert!(
                    (100..=155).contains(&value),
                    "scale {scale}, {side}: pixel {pixel} is {value}"
                );
                assert!(line[pixel + 1] >= 253, "scale {scale}, {side}");
            }
        }
    }
}

/// A white pill (80 by 70, corners 35) at 15, 10 in a white window, ringed
/// by an unblurred black shadow spread 4 points: its device pixels' red, row
/// by row.
fn ringed_pill(scale: f32) -> (usize, Vec<u8>) {
    let (w, h) = (120., 100.);
    let mut scene = Scene::new(w, h);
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
                radius: 35.,
                shadow: Some(BoxShadow {
                    color: Color(0, 0, 0, 255),
                    offset: Transform { x: 0., y: 0. },
                    blur_radius: 0.,
                    spread: 4.,
                }),
                ..Default::default()
            },
        },
        Style {
            width: Some(80.),
            height: Some(70.),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x: 15., y: 10. });
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let mut gpu = GpuRenderer::new(pw, ph).unwrap();
    gpu.set_scale_factor(scale);
    scene.prepare_layout();
    scene.flush();
    gpu.render(&scene, &[Rect::new(0., 0., w, h)]).unwrap();
    let pixels = gpu.readback().unwrap();
    (pw as usize, pixels.chunks(4).map(|p| p[0]).collect())
}

/// Device pixels from a pill's corner, with Chrome's coverage of each (of 255).
type ChromeCovers = &'static [((i32, i32), u8)];

/// A rounded shadow's ring is the lines Chrome's raster (Skia) makes of its
/// curve, a little inside the circle, so its curve's edge pixels cover what
/// Chrome's do: read from Chrome's own picture of such a ring (a white one
/// spread 4 round a 35 px pill at the same place on the pixel grid), where
/// the circle covered more than twice as much.
#[test]
fn a_rounded_unblurred_shadows_curve_covers_as_chromes_does() {
    let _gpu_fixture = gpu_fixture();
    let chrome: [(f32, ChromeCovers); 2] = [
        (
            1.,
            &[
                ((4, 10), 28),
                ((16, 0), 29),
                ((5, 9), 58),
                ((0, 16), 30),
                ((69, 65), 25),
            ],
        ),
        (
            2.,
            &[
                ((30, 2), 21),
                ((24, 6), 42),
                ((32, 1), 55),
                ((6, 24), 54),
                ((135, 133), 50),
            ],
        ),
    ];
    for (scale, pixels) in chrome {
        let (width, red) = ringed_pill(scale);
        let corner = ((15. * scale) as i32, (10. * scale) as i32);
        for &((x, y), cover) in pixels {
            let at = ((corner.1 + y) as usize) * width + (corner.0 + x) as usize;
            let drawn = 255 - i32::from(red[at]);
            assert!(
                (drawn - i32::from(cover)).abs() <= 10,
                "scale {scale}: pixel {x}, {y} covers {drawn}, Chrome's {cover}"
            );
        }
    }
}
