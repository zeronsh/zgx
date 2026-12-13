//! The box model in pixels, on the wgpu path and with Metal directly: a
//! border inside its box with the content inside it (border-box), an
//! overlay centring its child, and an absolute box placed against a
//! relative ancestor's padding box.
use std::sync::Arc;
use zgx::decoration::Decoration;
use zgx::layout::{EdgeLengths, LayoutOptions, Length};
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn gpu_fixture() -> std::sync::MutexGuard<'static, ()> {
    static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    DEVICE_TEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
const SIZE: u32 = 200;
const WHITE: [u8; 4] = [255; 4];
const DARK: [u8; 4] = [20, 20, 20, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
fn color([r, g, b, a]: [u8; 4]) -> Color {
    Color(r, g, b, a)
}
fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * SIZE + x) * 4) as usize;
    pixels[at..at + 4].try_into().unwrap()
}
fn fixed(width: f32, height: f32) -> Style {
    Style {
        width: Some(width),
        height: Some(height),
        ..Default::default()
    }
}
/// A dark panel with a white border of `sides`.
fn panel(layout: Layout, sides: Insets) -> NodeKind {
    NodeKind::Panel {
        layout,
        quad: QuadStyle {
            fill: color(DARK),
            border_color: color(WHITE),
            decoration: Some(Arc::new(Decoration {
                border_widths: Some(sides),
                ..Default::default()
            })),
            ..Default::default()
        },
    }
}
fn scene() -> Scene {
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    scene
}
/// Render the flushed frame, then check it against a full repaint.
fn render(gpu: &mut GpuRenderer, scene: &mut Scene) -> Vec<u8> {
    let damage = scene.flush().damage;
    gpu.render(scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    gpu.render(scene, &[Rect::new(0., 0., SIZE as f32, SIZE as f32)])
        .unwrap();
    assert_eq!(
        pixels,
        gpu.readback().unwrap(),
        "incremental frame differs from full"
    );
    pixels
}
fn renderers() -> impl Iterator<Item = (bool, GpuRenderer)> {
    [true, false].into_iter().map(|direct| {
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_direct_metal(direct);
        (direct, gpu)
    })
}
fn filling() -> Style {
    Style {
        width_percent: Some(1.),
        height_percent: Some(1.),
        ..Default::default()
    }
}

#[test]
fn content_fills_inside_the_border_not_under_it() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let sides = Insets {
            top: 4.,
            right: 8.,
            bottom: 2.,
            left: 6.,
        };
        let frame = scene.append(scene.root(), panel(Layout::Column, sides), fixed(120., 80.));
        scene.set_transform(frame, Transform { x: 40., y: 40. });
        scene.append(frame, NodeKind::Rect(color(RED)), filling());
        let p = render(&mut gpu, &mut scene);
        let case = format!("direct {direct}");
        // Each side's border shows; the fill starts and ends inside them.
        assert_eq!(pixel(&p, 100, 41), WHITE, "{case} top");
        assert_eq!(pixel(&p, 100, 44), RED, "{case} below top");
        assert_eq!(pixel(&p, 45, 80), WHITE, "{case} left");
        assert_eq!(pixel(&p, 46, 80), RED, "{case} right of left");
        assert_eq!(pixel(&p, 152, 80), WHITE, "{case} right");
        assert_eq!(pixel(&p, 151, 80), RED, "{case} left of right");
        assert_eq!(pixel(&p, 100, 118), WHITE, "{case} bottom");
        assert_eq!(pixel(&p, 100, 117), RED, "{case} above bottom");
        // Thicker, the content moves in with it.
        let sides = Insets::all(10.);
        scene.set_kind(frame, panel(Layout::Column, sides));
        let p = render(&mut gpu, &mut scene);
        assert_eq!(pixel(&p, 100, 48), WHITE, "{case} thick");
        assert_eq!(pixel(&p, 100, 50), RED, "{case} thick inside");
    }
}

#[test]
fn an_overlay_centres_its_child_both_ways() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let tile = scene.append(
            scene.root(),
            panel(Layout::Overlay, Insets::all(2.)),
            Style {
                align: Align::Center,
                justify: Justify::Center,
                ..fixed(100., 60.)
            },
        );
        scene.set_transform(tile, Transform { x: 50., y: 70. });
        scene.append(tile, NodeKind::Rect(color(RED)), fixed(20., 20.));
        let p = render(&mut gpu, &mut scene);
        let case = format!("direct {direct}");
        // (90, 90) to (110, 110).
        assert_eq!(pixel(&p, 91, 91), RED, "{case}");
        assert_eq!(pixel(&p, 108, 108), RED, "{case}");
        assert_eq!(pixel(&p, 88, 100), DARK, "{case}");
        assert_eq!(pixel(&p, 100, 75), DARK, "{case}");
    }
}

#[test]
fn an_absolute_box_sits_in_its_relative_ancestors_corner() {
    let _gpu_fixture = gpu_fixture();
    for (direct, mut gpu) in renderers() {
        let mut scene = scene();
        let card = scene.append(
            scene.root(),
            panel(Layout::Column, Insets::all(3.)),
            Style {
                relative: true,
                padding: 12.,
                ..fixed(120., 100.)
            },
        );
        scene.set_transform(card, Transform { x: 40., y: 40. });
        let inner = scene.append(card, NodeKind::Container(Layout::Column), Style::default());
        scene.append(
            inner,
            NodeKind::Rect(color(RED)),
            Style {
                absolute: true,
                layout_options: Some(Arc::new(LayoutOptions {
                    inset: EdgeLengths {
                        right: Some(Length::Px(0.)),
                        bottom: Some(Length::Px(0.)),
                        ..Default::default()
                    },
                    ..Default::default()
                })),
                ..fixed(10., 10.)
            },
        );
        let p = render(&mut gpu, &mut scene);
        let case = format!("direct {direct}");
        // Inside the border, ignoring the padding: (147, 127) to (157, 137).
        assert_eq!(pixel(&p, 156, 136), RED, "{case}");
        assert_eq!(pixel(&p, 148, 128), RED, "{case}");
        assert_eq!(pixel(&p, 158, 138), WHITE, "{case} border");
        assert_eq!(pixel(&p, 145, 125), DARK, "{case} outside it");
    }
}

/// A gradient lies over the padding box and repeats under the border, as
/// CSS's does: a 10-point border shows the next tile's end on each side,
/// and an opaque border leaves the whole gradient inside it.
#[test]
fn a_gradient_spans_the_padding_box() {
    let _gpu_fixture = gpu_fixture();
    let blue = Color(0, 0, 255, 255);
    let boxed = |border: Color| {
        let mut scene = Scene::new(SIZE as f32, SIZE as f32);
        let mut quad = QuadStyle {
            border_width: 10.,
            border_color: border,
            decoration: Some(Arc::new(Decoration {
                background: Some(zgx::decoration::Background::Linear {
                    angle: std::f32::consts::FRAC_PI_2,
                    stops: Arc::from([
                        zgx::canvas::GradientStop {
                            offset: 0.,
                            color: color(RED),
                        },
                        zgx::canvas::GradientStop {
                            offset: 1.,
                            color: blue,
                        },
                    ]),
                }),
                ..Default::default()
            })),
            ..Default::default()
        };
        // As styles lay it (`bg_gradient` on a bordered box).
        quad.decoration =
            zgx::decoration::css_layers(&quad, &Default::default(), None, None, Insets::default());
        assert!(quad.decoration.is_some(), "laid as CSS's");
        scene.append(
            scene.root(),
            NodeKind::Quad(quad),
            Style {
                margin: Insets {
                    left: 50.,
                    top: 50.,
                    ..Default::default()
                },
                ..fixed(100., 100.)
            },
        );
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        render(&mut gpu, &mut scene)
    };
    // The box is (50, 50) to (150, 150), its padding box (60, 60) to
    // (140, 140): red at y = 60, blue at y = 140.
    let p = boxed(Color(0, 0, 0, 0));
    let [r, _, b, _] = pixel(&p, 100, 55);
    assert!(
        b > 200 && r < 55,
        "under the top border, the tile above's end: {r} {b}"
    );
    let [r, _, b, _] = pixel(&p, 100, 145);
    assert!(
        r > 200 && b < 55,
        "under the bottom border, the tile below's start: {r} {b}"
    );
    let p = boxed(color(DARK));
    assert_eq!(pixel(&p, 100, 55), DARK, "the border over it");
    let [r, _, b, _] = pixel(&p, 100, 61);
    assert!(r >= 245 && b <= 10, "the padding box's top, red: {r} {b}");
    let [r, _, b, _] = pixel(&p, 100, 138);
    assert!(b >= 245 && r <= 10, "its bottom, blue: {r} {b}");
}
/// A background cut to the padding or content box, and a gradient laid
/// over the content box and repeated out to the clip, as CSS's
/// `background-clip` and `background-origin` (as styles lay them).
#[test]
fn a_background_takes_its_clip_and_origin() {
    use zgx::decoration::{Background, BackgroundBox};
    let _gpu_fixture = gpu_fixture();
    let draw =
        |background: Option<Background>,
         border: f32,
         (clip, origin, padding): (Option<BackgroundBox>, Option<BackgroundBox>, f32)| {
            let mut scene = Scene::new(SIZE as f32, SIZE as f32);
            let mut quad = QuadStyle {
                fill: color(RED),
                border_width: border,
                border_color: Color(0, 0, 0, 0),
                decoration: Some(Arc::new(Decoration {
                    background,
                    ..Default::default()
                })),
                ..Default::default()
            };
            let css = zgx::decoration::CssBackground {
                clip,
                origin,
                ..Default::default()
            };
            quad.decoration =
                zgx::decoration::css_layers(&quad, &css, None, None, Insets::all(padding));
            assert!(quad.decoration.is_some(), "laid as CSS's");
            scene.append(
                scene.root(),
                NodeKind::Quad(quad),
                Style {
                    margin: Insets {
                        left: 50.,
                        top: 50.,
                        ..Default::default()
                    },
                    ..fixed(100., 100.)
                },
            );
            let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
            render(&mut gpu, &mut scene)
        };
    let red = |p: &[u8], y| pixel(p, 100, y) == RED;
    // The box is (50, 50) to (150, 150), a transparent 10-point border.
    let p = draw(None, 10., (Some(BackgroundBox::Padding), None, 0.));
    assert!(
        !red(&p, 55),
        "cut from under the border: {:?}",
        pixel(&p, 100, 55)
    );
    assert!(red(&p, 62), "inside it");
    let p = draw(None, 10., (Some(BackgroundBox::Content), None, 10.));
    assert!(
        !red(&p, 65),
        "cut from the padding: {:?}",
        pixel(&p, 100, 65)
    );
    assert!(red(&p, 72), "inside it");
    // A red-to-blue gradient over the content box, (70, 70) to (130, 130)
    // inside 20 points of padding, repeated out to the border box.
    let gradient = Background::Linear {
        angle: std::f32::consts::FRAC_PI_2,
        stops: Arc::from([
            zgx::canvas::GradientStop {
                offset: 0.,
                color: color(RED),
            },
            zgx::canvas::GradientStop {
                offset: 1.,
                color: Color(0, 0, 255, 255),
            },
        ]),
    };
    let p = draw(
        Some(gradient),
        0.,
        (None, Some(BackgroundBox::Content), 20.),
    );
    let [r, _, b, _] = pixel(&p, 100, 71);
    assert!(r >= 245 && b <= 10, "the content box's top, red: {r} {b}");
    let [r, _, b, _] = pixel(&p, 100, 128);
    assert!(b >= 235 && r <= 20, "its bottom, blue: {r} {b}");
    let [r, _, b, _] = pixel(&p, 100, 60);
    assert!(
        b > 150 && r < 105,
        "in the padding above, the tile above's end: {r} {b}"
    );
}
/// A background laid over the window (CSS's `background-attachment:
/// fixed`) is placed in the window, not in its box: its origin box is the
/// viewport. Cut to its box all the same.
#[test]
fn a_fixed_background_lies_over_the_window() {
    use zgx::decoration::{
        Background, BackgroundAttachment, BackgroundPosition, BackgroundRepeat, BackgroundSize,
        CssBackground,
    };
    let _gpu_fixture = gpu_fixture();
    let draw = |attachment: BackgroundAttachment| {
        let mut scene = Scene::new(SIZE as f32, SIZE as f32);
        let mut quad = QuadStyle {
            fill: color(DARK),
            decoration: Some(Arc::new(Decoration {
                background: Some(Background::Linear {
                    angle: 0.,
                    stops: Arc::from([0., 1.].map(|offset| zgx::canvas::GradientStop {
                        offset,
                        color: color(RED),
                    })),
                }),
                ..Default::default()
            })),
            ..Default::default()
        };
        let css = CssBackground {
            size: BackgroundSize::parse("20px 20px"),
            position: BackgroundPosition::parse("60px 60px"),
            repeat: BackgroundRepeat::parse("no-repeat"),
            attachment: Some(attachment),
            ..Default::default()
        };
        quad.decoration = zgx::decoration::css_layers(&quad, &css, None, None, Insets::default());
        scene.append(
            scene.root(),
            NodeKind::Quad(quad),
            Style {
                margin: Insets {
                    left: 50.,
                    top: 50.,
                    ..Default::default()
                },
                ..fixed(100., 100.)
            },
        );
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        render(&mut gpu, &mut scene)
    };
    // The box is (50, 50) to (150, 150); the tile 60 points in from the
    // window's corner, or from the box's.
    let p = draw(BackgroundAttachment::Fixed);
    assert_eq!(pixel(&p, 70, 70), RED, "60 in from the window's corner");
    assert_eq!(pixel(&p, 120, 120), DARK, "not from the box's");
    let p = draw(BackgroundAttachment::Scroll);
    assert_eq!(pixel(&p, 70, 70), DARK);
    assert_eq!(pixel(&p, 120, 120), RED, "60 in from the box's corner");
}
/// A background's tiles sized, placed and repeated as CSS's
/// `background-size`, `background-position` and `background-repeat` lay
/// them: a gradient's in a corner, an image's spaced to the edges, and
/// rounded to a whole number, kept in proportion.
#[test]
fn a_background_lies_in_sized_placed_repeated_tiles() {
    use zgx::decoration::{
        Background, BackgroundPosition, BackgroundRepeat, BackgroundSize, CssBackground,
    };
    let _gpu_fixture = gpu_fixture();
    let draw = |background: Background, (size, position, repeat): (&str, &str, &str)| {
        let mut scene = Scene::new(SIZE as f32, SIZE as f32);
        let mut quad = QuadStyle {
            fill: color(DARK),
            decoration: Some(Arc::new(Decoration {
                background: Some(background),
                ..Default::default()
            })),
            ..Default::default()
        };
        let css = CssBackground {
            size: BackgroundSize::parse(size),
            position: BackgroundPosition::parse(position),
            repeat: BackgroundRepeat::parse(repeat),
            ..Default::default()
        };
        quad.decoration = zgx::decoration::css_layers(&quad, &css, None, None, Insets::default());
        scene.append(
            scene.root(),
            NodeKind::Quad(quad),
            Style {
                margin: Insets {
                    left: 50.,
                    top: 50.,
                    ..Default::default()
                },
                ..fixed(100., 100.)
            },
        );
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        render(&mut gpu, &mut scene)
    };
    // The box is (50, 50) to (150, 150). A red gradient, 20 points square,
    // once in the bottom right corner.
    let red = Background::Linear {
        angle: 0.,
        stops: Arc::from([0., 1.].map(|offset| zgx::canvas::GradientStop {
            offset,
            color: color(RED),
        })),
    };
    let p = draw(red, ("20px 20px", "right bottom", "no-repeat"));
    assert_eq!(pixel(&p, 140, 140), RED, "in the corner");
    assert_eq!(pixel(&p, 125, 140), DARK, "left of it");
    assert_eq!(pixel(&p, 140, 125), DARK, "above it");
    // A blue image 30 points square: three fit across, spread out to the
    // edges five points apart (0, 35, 70), once down, in the middle (35 to
    // 65).
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let image = Arc::new(zgx::image::ImageData::new(30, 30, BLUE.repeat(900)).unwrap());
    let p = draw(
        Background::Image {
            image: image.clone(),
            fit: zgx::style::ObjectFit::None,
        },
        ("auto", "center", "space no-repeat"),
    );
    for x in [60, 100, 140] {
        assert_eq!(pixel(&p, x, 100), BLUE, "a tile at {x}");
    }
    for x in [82, 117] {
        assert_eq!(pixel(&p, x, 100), DARK, "a gap at {x}");
    }
    assert_eq!(pixel(&p, 100, 70), DARK, "once down");
    // Rounded across to three 33.3 points wide, and down in proportion:
    // 33.3 to 66.7 in the middle, not 35 to 65.
    let p = draw(
        Background::Image {
            image,
            fit: zgx::style::ObjectFit::None,
        },
        ("auto", "center", "round no-repeat"),
    );
    assert_eq!(pixel(&p, 100, 84), BLUE, "the rounded tile's top");
    assert_eq!(pixel(&p, 100, 115), BLUE, "its bottom");
    assert_eq!(pixel(&p, 100, 81), DARK, "above it");
    assert_eq!(pixel(&p, 51, 100), BLUE, "tiles out to the edge");
    // Tiles 12.5 points square from 0.3 points in: their edges inside
    // pixels, drawn as one pattern, so no seam shows the ground.
    let solid = Arc::new(zgx::image::ImageData::new(30, 30, BLUE.repeat(900)).unwrap());
    let p = draw(
        Background::Image {
            image: solid,
            fit: zgx::style::ObjectFit::None,
        },
        ("12.5px", "0.3px 0.3px", "repeat"),
    );
    for y in 50..150 {
        for x in 50..150 {
            assert_eq!(pixel(&p, x, y), BLUE, "a seam at {x}, {y}");
        }
    }
}

/// Two background layers, the first on top: a red tile in the middle over
/// a blue gradient filling the box, over the box's colour.
#[test]
fn background_layers_lie_first_on_top() {
    use zgx::decoration::{BackgroundPosition, BackgroundRepeat, BackgroundSize, CssBackground};
    use zgx::decoration::{LayerPaint, LayerStyle};
    let _gpu_fixture = gpu_fixture();
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let solid = |c| LayerPaint::Linear {
        angle: 0.,
        stops: Arc::from([0., 1.].map(|offset| zgx::canvas::GradientStop {
            offset,
            color: color(c),
        })),
    };
    let layers = [
        LayerStyle {
            paint: solid(RED),
            css: CssBackground {
                size: BackgroundSize::parse("20px 20px"),
                position: BackgroundPosition::parse("center"),
                repeat: BackgroundRepeat::parse("no-repeat"),
                ..Default::default()
            },
        },
        LayerStyle {
            paint: solid(BLUE),
            css: CssBackground {
                size: BackgroundSize::parse("100% 50%"),
                repeat: BackgroundRepeat::parse("no-repeat"),
                ..Default::default()
            },
        },
    ];
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    let mut quad = QuadStyle {
        fill: color(DARK),
        decoration: Some(Arc::new(Decoration::default())),
        ..Default::default()
    };
    quad.decoration = zgx::decoration::css_layers(
        &quad,
        &Default::default(),
        Some(&layers),
        None,
        Insets::default(),
    );
    scene.append(
        scene.root(),
        NodeKind::Quad(quad),
        Style {
            margin: Insets {
                left: 50.,
                top: 50.,
                ..Default::default()
            },
            ..fixed(100., 100.)
        },
    );
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let p = render(&mut gpu, &mut scene);
    // The box is (50, 50) to (150, 150): blue over its top half, the red
    // tile (90, 90) to (110, 110) over both, its colour below.
    assert_eq!(pixel(&p, 100, 95), RED, "the top layer, over the blue");
    assert_eq!(pixel(&p, 100, 105), RED, "and over the colour");
    assert_eq!(pixel(&p, 60, 60), BLUE, "the second layer");
    assert_eq!(pixel(&p, 60, 140), DARK, "the box's colour under both");
}
/// A box 100 by 101 with background layers `layers`, at (50, 50), rendered.
fn layered(layers: &[zgx::decoration::LayerStyle]) -> Vec<u8> {
    let _gpu_fixture = gpu_fixture();
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    let mut quad = QuadStyle {
        fill: color(DARK),
        decoration: Some(Arc::new(Decoration::default())),
        ..Default::default()
    };
    quad.decoration = zgx::decoration::css_layers(
        &quad,
        &Default::default(),
        Some(layers),
        None,
        Insets::default(),
    );
    scene.append(
        scene.root(),
        NodeKind::Quad(quad),
        Style {
            margin: Insets {
                left: 50.,
                top: 50.,
                ..Default::default()
            },
            ..fixed(100., 101.)
        },
    );
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    render(&mut gpu, &mut scene)
}
/// An image laid out with `space` lies as Chrome's picture shader lays it:
/// a tile and its gap drawn into whole pixels (31 px and 3.5 into 35, the
/// image stretched to 31.45), repeated and sampled linearly, so a tile's
/// end spreads over two pixels (0.76 and 0.24 of the last two), not ends
/// sharp on its own.
#[test]
fn spaced_image_tiles_end_as_chromes_picture_shader_ends_them() {
    use zgx::decoration::{BackgroundPosition, BackgroundRepeat, BackgroundSize, CssBackground};
    let white = zgx::image::ImageData::new(8, 8, vec![255; 8 * 8 * 4]).unwrap();
    let layers = [zgx::decoration::LayerStyle {
        paint: zgx::decoration::LayerPaint::Image(Arc::new(white)),
        css: CssBackground {
            size: BackgroundSize::parse("31px 31px"),
            position: BackgroundPosition::parse("0 0"),
            repeat: BackgroundRepeat::parse("space no-repeat"),
            ..Default::default()
        },
    }];
    let p = layered(&layers);
    // White over the box's colour: how much of each pixel the tile covers.
    let cover = |x: u32| f32::from(pixel(&p, x, 60)[0] - DARK[0]) / f32::from(255 - DARK[0]);
    // The first tile from x = 50, the second from 84.5.
    assert!(cover(79) > 0.97, "a tile's middle: {}", cover(79));
    assert!(
        (cover(80) - 0.758).abs() < 0.03,
        "its last pixel: {}",
        cover(80)
    );
    assert!((cover(81) - 0.244).abs() < 0.03, "the next: {}", cover(81));
    assert!(cover(83) < 0.03, "its gap: {}", cover(83));
}
/// One colour, `c`, as a layer's gradient.
fn solid_layer(c: [u8; 4]) -> zgx::decoration::LayerPaint {
    zgx::decoration::LayerPaint::Linear {
        angle: 0.,
        stops: Arc::from([0., 1.].map(|offset| zgx::canvas::GradientStop {
            offset,
            color: color(c),
        })),
    }
}
/// A tile laid once lies on whole pixels, as Chrome snaps it: centred in a
/// box 101 high, at 41 not 40.5.
#[test]
fn a_background_tile_laid_once_lies_on_whole_pixels() {
    use zgx::decoration::{BackgroundPosition, BackgroundRepeat, BackgroundSize, CssBackground};
    let p = layered(&[zgx::decoration::LayerStyle {
        paint: solid_layer(RED),
        css: CssBackground {
            size: BackgroundSize::parse("20px 20px"),
            position: BackgroundPosition::parse("center"),
            repeat: BackgroundRepeat::parse("no-repeat"),
            ..Default::default()
        },
    }]);
    // (50, 50) + (40, 41): the tile (90, 91) to (110, 111).
    assert_eq!(pixel(&p, 100, 90), DARK, "the row above it, untouched");
    assert_eq!(pixel(&p, 100, 91), RED, "its first row, whole");
    assert_eq!(pixel(&p, 100, 110), RED, "its last row, whole");
    assert_eq!(pixel(&p, 100, 111), DARK, "the row below it");
}
/// A border image cut in nine: a 3 by 3 image, red corners, green edges and
/// a blue middle, cut a pixel in, over a box (50, 50) 100 square with a
/// 10-point border: corners in the border's corners, edges along it, the
/// middle (`fill`) over the box inside, and without `fill` the box's colour
/// there. The border's colour isn't drawn.
#[test]
fn a_border_image_lies_in_nine_pieces() {
    use zgx::decoration::{BorderImageSlice, CssBorderImage, LayerPaint};
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    let image = {
        let mut pixels = Vec::new();
        for y in 0..3 {
            for x in 0..3 {
                pixels.extend(match (x == 1, y == 1) {
                    (true, true) => BLUE,
                    (false, false) => RED,
                    _ => GREEN,
                });
            }
        }
        Arc::new(zgx::image::ImageData::new(3, 3, pixels).unwrap())
    };
    let framed_at = |slice: &str, width: &str, scale: f32, (at, height): (f32, f32)| {
        let _gpu_fixture = gpu_fixture();
        let mut scene = Scene::new(SIZE as f32 / scale, SIZE as f32 / scale);
        // As a window's host does: boxes on whole device pixels.
        scene.set_pixel_scale(scale);
        // `at` on a whole device pixel.
        let on_pixel = (at * scale).round() / scale;
        let mut quad = QuadStyle {
            fill: color(DARK),
            border_width: 10.,
            border_color: color(RED),
            decoration: Some(Arc::new(Decoration::default())),
            ..Default::default()
        };
        let css = CssBorderImage {
            slice: BorderImageSlice::parse(slice),
            width: zgx::decoration::BorderImageWidth::parse(width),
            ..Default::default()
        };
        let border_image = Some(css.with(LayerPaint::Image(image.clone())));
        quad.decoration = zgx::decoration::css_layers(
            &quad,
            &Default::default(),
            None,
            border_image,
            Insets::default(),
        );
        scene.append(
            scene.root(),
            NodeKind::Quad(quad),
            Style {
                margin: Insets {
                    left: on_pixel,
                    top: on_pixel,
                    ..Default::default()
                },
                ..fixed(100., height)
            },
        );
        let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
        gpu.set_scale_factor(scale);
        render(&mut gpu, &mut scene)
    };
    let framed = |slice: &str| framed_at(slice, "1", 1., (50., 100.));
    let p = framed("1 fill");
    assert_eq!(pixel(&p, 55, 55), RED, "the top-left corner");
    assert_eq!(pixel(&p, 144, 144), RED, "the bottom-right corner");
    assert_eq!(pixel(&p, 100, 55), GREEN, "the top edge");
    assert_eq!(pixel(&p, 55, 100), GREEN, "the left edge");
    assert_eq!(pixel(&p, 100, 100), BLUE, "the middle, filled");
    let p = framed("1");
    assert_eq!(pixel(&p, 100, 55), GREEN, "the top edge");
    assert_eq!(pixel(&p, 100, 100), DARK, "the box's colour in the middle");
    // At 1.75x the box starts on device pixel 88. Its pieces are whole
    // device pixels wide, as Chrome's are: 6 points (10.5) round down to 10,
    // and 10 points of border (17.5) snap down to 17.
    let p = framed_at("1 fill", "6px", 1.75, (50., 100.));
    assert_eq!(pixel(&p, 150, 97), GREEN, "the top edge's last row");
    assert_eq!(pixel(&p, 150, 98), BLUE, "the middle's first row");
    let p = framed_at("1 fill", "1", 1.75, (50., 100.));
    assert_eq!(pixel(&p, 104, 150), GREEN, "the left edge's last column");
    assert_eq!(pixel(&p, 105, 150), BLUE, "the middle's first column");
    // At 1.25x a box 45 points high from device pixel 13 is 56 pixels high,
    // 44.800003 points in f32: its raster is 56 rows, not 57 squeezed into
    // 56, its edges as sharp. (10 points of border, 12.5, snap down to 12.)
    let p = framed_at("1 fill", "1", 1.25, (10., 45.));
    assert_eq!(pixel(&p, 60, 24), GREEN, "the top edge's last row");
    assert_eq!(pixel(&p, 60, 25), BLUE, "the middle's first row");
    assert_eq!(pixel(&p, 60, 56), BLUE, "the middle's last row");
    assert_eq!(pixel(&p, 60, 57), GREEN, "the bottom edge's first row");
}
/// A spaced border image's edge (`space`): as many copies as fit whole,
/// the room left spread evenly around them. Two 10-point copies on a top
/// edge 29 points long (a box 49 wide, its corners 10) lie 3 points apart,
/// the box's colour between them.
#[test]
fn a_spaced_border_image_spreads_its_copies() {
    use zgx::decoration::{BorderImageRepeat, BorderImageSlice, CssBorderImage, LayerPaint};
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    let _gpu_fixture = gpu_fixture();
    let image = {
        let mut pixels = Vec::new();
        for y in 0..3 {
            for x in 0..3 {
                pixels.extend(match (x == 1, y == 1) {
                    (false, false) => RED,
                    _ => GREEN,
                });
            }
        }
        Arc::new(zgx::image::ImageData::new(3, 3, pixels).unwrap())
    };
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    let mut quad = QuadStyle {
        fill: color(DARK),
        border_width: 10.,
        decoration: Some(Arc::new(Decoration::default())),
        ..Default::default()
    };
    let css = CssBorderImage {
        slice: BorderImageSlice::parse("1"),
        repeat: BorderImageRepeat::parse("space"),
        ..Default::default()
    };
    quad.decoration = zgx::decoration::css_layers(
        &quad,
        &Default::default(),
        None,
        Some(css.with(LayerPaint::Image(image))),
        Insets::default(),
    );
    scene.append(
        scene.root(),
        NodeKind::Quad(quad),
        Style {
            margin: Insets {
                left: 50.,
                top: 50.,
                ..Default::default()
            },
            ..fixed(49., 49.)
        },
    );
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let p = render(&mut gpu, &mut scene);
    // The top edge runs from 60 to 89: gaps 60–63, 73–76 and 86–89, copies
    // 63–73 and 76–86.
    let y = 55;
    assert_eq!(pixel(&p, 61, y), DARK, "the first gap");
    assert_eq!(pixel(&p, 68, y), GREEN, "the first copy");
    assert_eq!(pixel(&p, 74, y), DARK, "the gap between");
    assert_eq!(pixel(&p, 81, y), GREEN, "the second copy");
    assert_eq!(pixel(&p, 87, y), DARK, "the last gap");
}
/// Translucent gradient tiles meet without overlapping: the row where one
/// starts is as light as the rest, not painted twice.
#[test]
fn translucent_gradient_tiles_meet_without_overlapping() {
    use zgx::decoration::{BackgroundSize, CssBackground};
    let p = layered(&[zgx::decoration::LayerStyle {
        paint: solid_layer([255, 255, 255, 128]),
        css: CssBackground {
            size: BackgroundSize::parse("20px 20px"),
            ..Default::default()
        },
    }]);
    // Tiles start every 20 points from (50, 50).
    let inside = pixel(&p, 75, 75);
    assert_ne!(inside, DARK, "the tiles are drawn");
    assert_eq!(pixel(&p, 75, 70), inside, "a row where tiles meet");
    assert_eq!(pixel(&p, 70, 75), inside, "a column where tiles meet");
}
/// A blurred inset shadow: darkest at the box's edge, half its colour on the
/// hole's, gone well inside, even all round and cut to the corners; an offset
/// moves it, and a sharp one is as it was.
#[test]
fn an_inset_shadow_blurs_into_the_box() {
    let _gpu_fixture = gpu_fixture();
    use std::sync::Arc;
    use zgx::decoration::Decoration;
    let render = |inset: BoxShadow| {
        let mut scene = Scene::new(140., 140.);
        scene.append(
            scene.root(),
            NodeKind::Quad(QuadStyle {
                fill: Color(255, 255, 255, 255),
                radius: 20.,
                decoration: Some(Arc::new(Decoration {
                    inset_shadows: Some(Arc::from([inset])),
                    ..Default::default()
                })),
                ..Default::default()
            }),
            Style {
                width: Some(100.),
                height: Some(100.),
                margin: Insets {
                    left: 20.,
                    top: 20.,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        let mut gpu = GpuRenderer::new(140, 140).unwrap();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        gpu.readback().unwrap()
    };
    let grey = |pixels: &[u8], x: usize, y: usize| pixels[(y * 140 + x) * 4 + 1];
    let shadow = |blur_radius: f32, x: f32, y: f32| BoxShadow {
        color: Color(0, 0, 0, 255),
        offset: Transform { x, y },
        blur_radius,
        spread: 0.,
    };
    let soft = render(shadow(6., 0., 0.));
    // Half on the edge, lightening inward, the same on all four sides.
    let edge = grey(&soft, 70, 20);
    assert!((110..=145).contains(&edge), "half on its edge: {edge}");
    assert!(grey(&soft, 70, 26) > edge + 40, "lighter inward");
    assert!(grey(&soft, 70, 70) >= 250, "clear in the middle");
    for (x, y) in [(70, 119), (20, 70), (119, 70)] {
        assert!(grey(&soft, x, y).abs_diff(edge) <= 6, "even at {x},{y}");
    }
    // Cut to the rounded corners: outside them, what is behind.
    assert_eq!(grey(&soft, 22, 22), 0, "the page behind is clear");
    // Moved down: darker at the top, clearer at the bottom.
    let moved = render(shadow(6., 0., 10.));
    assert!(grey(&moved, 70, 22) < grey(&soft, 70, 22));
    assert!(grey(&moved, 70, 117) > grey(&soft, 70, 117));
    // Sharp, as before: all its colour within the offset, none past it.
    let sharp = render(shadow(0., 0., 8.));
    assert!(grey(&sharp, 70, 24) < 10 && grey(&sharp, 70, 32) > 245);
}

/// CSS draws an inset shadow inside the border, from the padding edge: a
/// 1 point ring under a 1 point border shows its whole width just inside it.
#[test]
fn an_inset_shadow_starts_at_the_padding_edge_inside_the_border() {
    let _gpu_fixture = gpu_fixture();
    use std::sync::Arc;
    use zgx::decoration::Decoration;
    let mut scene = Scene::new(140., 140.);
    scene.append(
        scene.root(),
        NodeKind::Quad(QuadStyle {
            fill: Color(255, 255, 255, 255),
            border_color: Color(0, 0, 255, 255),
            border_width: 1.,
            decoration: Some(Arc::new(Decoration {
                inset_shadows: Some(Arc::from([BoxShadow {
                    color: Color(255, 0, 0, 255),
                    offset: Transform { x: 0., y: 0. },
                    blur_radius: 0.,
                    spread: 1.,
                }])),
                ..Default::default()
            })),
            ..Default::default()
        }),
        Style {
            width: Some(100.),
            height: Some(100.),
            margin: Insets {
                left: 20.,
                top: 20.,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let mut gpu = GpuRenderer::new(140, 140).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let at = |x: usize, y: usize| {
        let i = (y * 140 + x) * 4;
        (pixels[i], pixels[i + 1], pixels[i + 2])
    };
    // The border's pixel is the border's; the shadow's ring is the next one in.
    assert_eq!(at(70, 20).2, 255, "the border row: {:?}", at(70, 20));
    assert!(at(70, 20).0 < 50, "the border is not red: {:?}", at(70, 20));
    assert!(
        at(70, 21).0 > 200 && at(70, 21).1 < 60,
        "the ring row: {:?}",
        at(70, 21)
    );
    assert_eq!(at(70, 22), (255, 255, 255), "clear inside the ring");
}

/// A list of shadows lies as CSS's `box-shadow` does: the first on top. Two
/// sharp rings of different spreads, outer and inset, where they overlap
/// show the first one's colour, and past it the second's.
#[test]
fn a_shadow_list_lies_first_on_top() {
    let _gpu_fixture = gpu_fixture();
    let ring = |color, spread| BoxShadow {
        color,
        offset: Transform { x: 0., y: 0. },
        blur_radius: 0.,
        spread,
    };
    let (red, blue) = (Color(255, 0, 0, 255), Color(0, 0, 255, 255));
    let list: Arc<[BoxShadow]> = Arc::from([ring(red, 10.), ring(blue, 20.)]);
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    scene.append(
        scene.root(),
        NodeKind::Quad(QuadStyle {
            fill: color(WHITE),
            decoration: Some(Arc::new(Decoration {
                shadows: Some(list.clone()),
                inset_shadows: Some(list),
                ..Default::default()
            })),
            ..Default::default()
        }),
        Style {
            margin: Insets {
                left: 50.,
                top: 50.,
                ..Default::default()
            },
            ..fixed(100., 100.)
        },
    );
    let mut gpu = GpuRenderer::new(SIZE, SIZE).unwrap();
    let p = render(&mut gpu, &mut scene);
    // The box is (50, 50) to (150, 150); its middle column is x = 100.
    assert_eq!(
        pixel(&p, 100, 45),
        RED,
        "outside, where both reach: the first"
    );
    assert_eq!(
        pixel(&p, 100, 35),
        [0, 0, 255, 255],
        "outside, past the first"
    );
    assert_eq!(
        pixel(&p, 100, 55),
        RED,
        "inside, where both reach: the first"
    );
    assert_eq!(
        pixel(&p, 100, 65),
        [0, 0, 255, 255],
        "inside, past the first"
    );
    assert_eq!(pixel(&p, 100, 100), WHITE, "the fill past both");
}

/// A square box 100 points wide at (20, 20) on a clear page, its `insets`
/// and its `shadow`, rendered.
fn shadowed_box(insets: &[BoxShadow], shadow: Option<BoxShadow>) -> Vec<u8> {
    rounded_shadowed_box(insets, shadow, 0.)
}
/// `shadowed_box` rounded `radius`.
fn rounded_shadowed_box(insets: &[BoxShadow], shadow: Option<BoxShadow>, radius: f32) -> Vec<u8> {
    let mut scene = Scene::new(140., 140.);
    scene.append(
        scene.root(),
        NodeKind::Quad(QuadStyle {
            fill: Color(255, 255, 255, 255),
            radius,
            shadow,
            decoration: Some(Arc::new(Decoration {
                inset_shadows: Some(Arc::from(insets)),
                ..Default::default()
            })),
            ..Default::default()
        }),
        Style {
            width: Some(100.),
            height: Some(100.),
            margin: Insets {
                left: 20.,
                top: 20.,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let mut gpu = GpuRenderer::new(140, 140).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    gpu.readback().unwrap()
}
fn black(x: f32, y: f32, blur_radius: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: Color(0, 0, 0, 255),
        offset: Transform { x, y },
        blur_radius,
        spread,
    }
}

/// As CSS's: an inset shadow's hole is the box shrunk by its spread (grown,
/// a negative one) and moved by its offset, so a sharp one's band on each
/// side is the spread less the offset's pull, none where it pulls past.
#[test]
fn an_inset_shadow_lies_where_its_hole_leaves_the_box() {
    let _gpu_fixture = gpu_fixture();
    let grey = |pixels: &[u8], x: usize, y: usize| pixels[(y * 140 + x) * 4 + 1];
    // 1 all round, moved 3 right: 4 on the left, 1 top and bottom, none on
    // the right.
    let sharp = shadowed_box(&[black(3., 0., 0., 1.)], None);
    assert_eq!(grey(&sharp, 23, 70), 0, "the left band's last column");
    assert_eq!(grey(&sharp, 24, 70), 255, "past it");
    assert_eq!(grey(&sharp, 70, 20), 0, "the top band");
    assert_eq!(grey(&sharp, 70, 21), 255);
    assert_eq!(grey(&sharp, 70, 119), 0, "the bottom band");
    assert_eq!(grey(&sharp, 119, 70), 255, "no band on the right");
    // A negative spread grows the hole: a blurred one lighter at the edge.
    let spread = |spread| grey(&shadowed_box(&[black(0., 0., 4., spread)], None), 70, 20);
    let (none, less) = (spread(0.), spread(-4.));
    assert!(less > none + 40, "{less} vs {none}");
}

/// A blurred inset shadow is its box less the hole blurred, as Chrome
/// blurs it: near a square box's corner, both sides' shadow (one less the
/// product of the hole's two blurred spans), and round a rounded one's, the
/// hole's shape blurred. The hole's distance alone gave a pixel only its
/// nearer side's, lighter by up to a tenth.
#[test]
fn a_blurred_inset_shadow_is_the_hole_blurred() {
    let _gpu_fixture = gpu_fixture();
    let sigma = 8_f64;
    let gaussian = |d: f64| {
        (-d * d / (2. * sigma * sigma)).exp() / (sigma * (2. * std::f64::consts::PI).sqrt())
    };
    // What of the hole (the box, rounded `radius`) a Gaussian about the
    // pixel at (`x`, `y`) covers, summed over a fine grid.
    let covered = |radius: f64, x: usize, y: usize| {
        let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
        let inside = |qx: f64, qy: f64| {
            let (dx, dy) = (
                (qx - 70.).abs() - (50. - radius),
                (qy - 70.).abs() - (50. - radius),
            );
            dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius <= 0.
        };
        let step = 0.25;
        let mut sum = 0.;
        let reach = (4. * sigma / step) as i32;
        for j in -reach..reach {
            for i in -reach..reach {
                let (qx, qy) = (px + (i as f64 + 0.5) * step, py + (j as f64 + 0.5) * step);
                if inside(qx, qy) {
                    sum += gaussian(qx - px) * gaussian(qy - py) * step * step;
                }
            }
        }
        sum
    };
    for radius in [0., 30.] {
        let pixels = rounded_shadowed_box(&[black(0., 0., sigma as f32, 0.)], None, radius);
        // (Inside the rounded box's curve too.)
        for (x, y) in [(32, 32), (40, 26), (70, 23), (26, 45), (45, 30), (24, 70)] {
            let expected = 255. * covered(radius as f64, x, y);
            let grey = f64::from(pixels[(y * 140 + x) * 4 + 1]);
            assert!(
                (grey - expected).abs() <= 2.5,
                "rounded {radius}, ({x}, {y}): {grey}, the hole blurred {expected:.1}"
            );
        }
    }
}

/// A sharp shadow's edge half across a pixel covers half of it, on its far
/// sides as on its near ones (the far ones' pixels fell outside its quad).
#[test]
fn a_sharp_shadow_covers_half_a_pixel_it_half_reaches() {
    let _gpu_fixture = gpu_fixture();
    let p = shadowed_box(&[], Some(black(0., 0., 0., 0.5)));
    let alpha = |x: usize, y: usize| p[(y * 140 + x) * 4 + 3];
    for (x, y, side) in [
        (19, 70, "left"),
        (120, 70, "right"),
        (70, 19, "top"),
        (70, 120, "bottom"),
    ] {
        let a = alpha(x, y);
        assert!((115..=140).contains(&a), "{side}: {a}");
    }
    assert_eq!(alpha(18, 70), 0);
    assert_eq!(alpha(121, 70), 0);
}
/// A background's clip box between device pixels lies as Blink snaps it:
/// laid out from the box as laid out, each edge then on its nearest pixel.
/// At 1.25, a box at 10.2 points (12.75 pixels, painted from 13) padded 6
/// (7.5 pixels) has its content box from 20.25 to 55.25 pixels, so 20 to
/// 55 whole; laid from the box as painted, it lay from 20.5 to 55.5, rows
/// 20 and 55 each half covered. (Its colour is cut to the content box too,
/// as CSS cuts it to the last layer's.)
#[test]
fn a_background_clip_box_between_pixels_snaps_from_the_box_as_laid_out() {
    const NONE: [u8; 4] = [0; 4];
    use zgx::decoration::{BackgroundBox, CssBackground, LayerStyle};
    let _gpu_fixture = gpu_fixture();
    let scale = 1.25;
    let side = (SIZE as f32 * scale) as u32;
    let mut scene = Scene::new(SIZE as f32, SIZE as f32);
    scene.set_pixel_scale(scale);
    let padding = Insets::all(6.);
    let mut quad = QuadStyle {
        fill: color(DARK),
        decoration: Some(Arc::new(Decoration::default())),
        ..Default::default()
    };
    let layer = LayerStyle {
        paint: solid_layer(RED),
        css: CssBackground {
            clip: BackgroundBox::parse("content-box"),
            ..Default::default()
        },
    };
    quad.decoration =
        zgx::decoration::css_layers(&quad, &Default::default(), Some(&[layer]), None, padding);
    scene.append(
        scene.root(),
        NodeKind::Quad(quad),
        Style {
            margin: Insets {
                left: 10.,
                top: 10.2,
                ..Default::default()
            },
            padding_edges: Some(padding),
            ..fixed(80., 40.)
        },
    );
    let mut gpu = GpuRenderer::new(side, side).unwrap();
    gpu.set_scale_factor(scale);
    scene.flush();
    gpu.render(&scene, &[Rect::new(0., 0., SIZE as f32, SIZE as f32)])
        .unwrap();
    let pixels = gpu.readback().unwrap();
    let at = |y: u32| -> [u8; 4] {
        pixels[((y * side + 62) * 4) as usize..][..4]
            .try_into()
            .unwrap()
    };
    let rows: Vec<[u8; 4]> = (18..22).chain(53..57).map(at).collect();
    assert_eq!(
        rows,
        [NONE, NONE, RED, RED, RED, RED, NONE, NONE],
        "rows 18 to 21 and 53 to 56"
    );
}

/// A box 100 points wide at (20, 20) of `fill`, rounded 20, casting
/// `shadow`, on a clear page: its pixels' alpha.
fn rounded_casting(fill: Color, shadow: BoxShadow) -> impl Fn(usize, usize) -> u8 {
    let mut scene = Scene::new(140., 140.);
    scene.append(
        scene.root(),
        NodeKind::Quad(QuadStyle {
            fill,
            radius: 20.,
            shadow: Some(shadow),
            ..Default::default()
        }),
        Style {
            width: Some(100.),
            height: Some(100.),
            margin: Insets {
                left: 20.,
                top: 20.,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let mut gpu = GpuRenderer::new(140, 140).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    move |x, y| pixels[(y * 140 + x) * 4 + 3]
}

/// A sharp shadow round a box (a focus ring) is antialiased round its
/// corners as Chrome's is, not cut on whole pixels: its outer arc (radius
/// 26 about (40, 40)), past the box's edge, has pixels it covers in part.
#[test]
fn a_sharp_ring_shadow_is_antialiased_round_its_corners() {
    let _gpu_fixture = gpu_fixture();
    let alpha = rounded_casting(Color(255, 255, 255, 255), black(0., 0., 0., 6.));
    // (Direct3D 11 draws a sharp shadow's quads with draw.hlsl's shader,
    // `d3d11_leave_out`: stepped.)
    #[cfg(d3d11)]
    if GpuRenderer::debug_d3d11_left_out().contains(&"continuous corners (drawn circular)") {
        eprintln!("skipped: Direct3D 11 draws sharp shadows stepped (d3d11_left_out)");
        return;
    }
    let partial = (0..40)
        .flat_map(|y| (0..40).map(move |x| (x, y)))
        .filter(|&(x, y)| (x as f32 + 0.5 - 40.).hypot(y as f32 + 0.5 - 40.) > 23.)
        .filter(|&(x, y)| (30..=225).contains(&alpha(x, y)))
        .count();
    assert!(partial >= 12, "{partial} pixels partly covered");
    assert_eq!(alpha(16, 70), 255, "the ring along a side");
    assert_eq!(alpha(13, 70), 0, "past it");
}

/// Under a box of an opaque colour, a shadow runs a pixel in under its
/// edge, as Chrome's does, so the box's antialiased edge shows no seam of
/// what's under both: inside the shadow's edge everything is covered (but
/// for a little where the ring's inner ramp, wider across a diagonal than
/// Skia's, meets the box's). A box of a translucent colour still shows none
/// of the shadow through it.
#[test]
fn a_shadow_runs_under_an_opaque_box_edge() {
    let _gpu_fixture = gpu_fixture();
    // Within 24 of the corner's centre (40, 40): the box's edge (20) and
    // the shadow's past it, a sharp one's and a blurred one's.
    let covered = |alpha: &dyn Fn(usize, usize) -> u8| {
        (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|&(x, y)| (x as f32 + 0.5 - 40.).hypot(y as f32 + 0.5 - 40.) < 24.)
            .map(|(x, y)| alpha(x, y))
            .min()
            .unwrap()
    };
    let opaque = Color(255, 255, 255, 255);
    for shadow in [black(0., 0., 0., 6.), black(1., 1., 1., 12.)] {
        let least = covered(&rounded_casting(opaque, shadow));
        assert!(least >= 245, "{least}");
    }
    let faint = Color(255, 255, 255, 128);
    let alpha = rounded_casting(faint, black(0., 0., 0., 6.));
    assert!((126..=130).contains(&alpha(20, 70)), "{}", alpha(20, 70));
    assert_eq!(alpha(19, 70), 255, "the shadow just outside");
}
