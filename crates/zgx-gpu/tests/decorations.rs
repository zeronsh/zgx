use std::sync::Arc;
use zgx::{canvas::GradientStop, decoration::*, scene::*};
use zgx_gpu::GpuRenderer;
fn style(angle: f32) -> QuadStyle {
    QuadStyle {
        fill: Color(20, 40, 80, 255),
        border_color: Color(255, 255, 255, 255),
        decoration: Some(Arc::new(Decoration {
            background: Some(Background::Linear {
                angle,
                stops: vec![
                    GradientStop {
                        offset: 0.,
                        color: Color(255, 0, 0, 255),
                    },
                    GradientStop {
                        offset: 1.,
                        color: Color(0, 0, 255, 255),
                    },
                ]
                .into(),
            }),
            corners: Some(Corners {
                top_left: 20.,
                top_right: 3.,
                bottom_right: 14.,
                bottom_left: 0.,
            }),
            border_widths: Some(Insets {
                left: 8.,
                right: 2.,
                top: 4.,
                bottom: 6.,
            }),
            shadows: Some(
                vec![
                    BoxShadow {
                        color: Color(0, 255, 0, 180),
                        offset: Transform { x: -12., y: 0. },
                        blur_radius: 2.,
                        spread: 1.,
                    },
                    BoxShadow {
                        color: Color(255, 0, 255, 180),
                        offset: Transform { x: 12., y: 0. },
                        blur_radius: 2.,
                        spread: 1.,
                    },
                ]
                .into(),
            ),
            ..Default::default()
        })),
        ..Default::default()
    }
}
#[test]
fn detailed_panels_cache_resize_and_restore_all_shadow_extents() {
    for isolated in [false, true] {
        let mut scene = Scene::new(160., 130.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Quad(style(0.)),
            Style {
                width: Some(80.),
                height: Some(70.),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 40., y: 30. });
        scene.set_isolated(node, isolated);
        let mut gpu = GpuRenderer::new(160, 130).unwrap();
        let report = scene.flush();
        let stats = gpu.render(&scene, &report.damage).unwrap();
        // A gradient straight across draws as a ramp on the GPU: no raster.
        assert_eq!(stats.canvas_rasterizations, 0);
        let data = gpu.readback().unwrap();
        let pixel = |x: usize, y: usize| &data[(y * 160 + x) * 4..][..4];
        assert!(pixel(50, 65)[0] > 200);
        assert!(pixel(110, 65)[2] > 200);
        assert!(pixel(42, 70)[0] > 245 && pixel(42, 70)[1] > 245);
        assert!(pixel(30, 60)[1] > 50);
        assert!(pixel(128, 60)[0] > 50 && pixel(128, 60)[2] > 50);
        let stats = gpu
            .render(&scene, &[Rect::new(0., 0., 160., 130.)])
            .unwrap();
        assert_eq!(stats.canvas_rasterizations, 0);
        assert_eq!(stats.image_uploads, 0);
        let mut changed = style(1.);
        Arc::make_mut(changed.decoration.as_mut().unwrap()).border_style = BorderStyle::Dashed {
            length: 8.,
            gap: 5.,
        };
        scene.set_kind(node, NodeKind::Quad(changed));
        let report = scene.flush();
        assert_eq!(report.layout_nodes, 0);
        gpu.render(&scene, &report.damage).unwrap();
        let mut fresh = GpuRenderer::new(160, 130).unwrap();
        fresh
            .render(&scene, &[Rect::new(0., 0., 160., 130.)])
            .unwrap();
        assert_eq!(gpu.readback().unwrap(), fresh.readback().unwrap());
        scene.set_kind(
            node,
            NodeKind::Quad(QuadStyle {
                fill: Color(10, 20, 30, 255),
                ..Default::default()
            }),
        );
        let report = scene.flush();
        gpu.render(&scene, &report.damage).unwrap();
        let mut fresh = GpuRenderer::new(160, 130).unwrap();
        fresh
            .render(&scene, &[Rect::new(0., 0., 160., 130.)])
            .unwrap();
        assert_eq!(gpu.readback().unwrap(), fresh.readback().unwrap());
        assert_eq!(gpu.debug_cache_stats().canvas_raster_bytes, 0);
    }
}

#[test]
fn resizing_a_decorated_node_replaces_its_raster_instead_of_accumulating() {
    let mut gpu = GpuRenderer::new(320, 320).unwrap();
    let mut scene = Scene::new(320., 320.);
    let panel = scene.append(
        scene.root(),
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: style(45.),
        },
        Style {
            width: Some(200.),
            height: Some(200.),
            ..Default::default()
        },
    );
    let d = scene.flush().damage;
    gpu.render(&scene, &d).unwrap();
    let one = gpu.debug_cache_stats().image_bytes;
    // A live window resize: one new size (and raster) per frame, no structural
    // change; every size once, then the first again.
    for step in 0..101 {
        scene.set_style(
            panel,
            Style {
                width: Some(200. + (step % 100) as f32),
                height: Some(200. + (step % 100) as f32),
                ..Default::default()
            },
        );
        let d = scene.flush().damage;
        gpu.render(&scene, &d).unwrap();
    }
    let stats = gpu.debug_cache_stats();
    assert_eq!(stats.image_textures, 1, "stale rasters stay resident");
    assert!(stats.image_bytes <= one * 3);
}

#[test]
fn flat_fill_with_per_corner_radii_draws_on_the_gpu_without_a_raster() {
    let mut gpu = GpuRenderer::new(100, 100).unwrap();
    let mut scene = Scene::new(100., 100.);
    let quad = QuadStyle {
        fill: Color(255, 0, 0, 255),
        decoration: Some(Arc::new(Decoration {
            corners: Some(Corners {
                top_left: 0.,
                top_right: 30.,
                bottom_right: 30.,
                bottom_left: 0.,
            }),
            ..Default::default()
        })),
        ..Default::default()
    };
    scene.append(
        scene.root(),
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad,
        },
        Style {
            width: Some(100.),
            height: Some(100.),
            ..Default::default()
        },
    );
    let d = scene.flush().damage;
    let stats = gpu.render(&scene, &d).unwrap();
    assert_eq!(stats.canvas_rasterizations, 0);
    assert_eq!(gpu.debug_cache_stats().image_textures, 0);
    let pixels = gpu.readback().unwrap();
    let at = |x: usize, y: usize| &pixels[(y * 100 + x) * 4..(y * 100 + x) * 4 + 4];
    assert_eq!(at(1, 1)[0], 255, "square top-left corner is filled");
    assert_eq!(at(1, 98)[0], 255, "square bottom-left corner is filled");
    assert_eq!(at(98, 1)[3], 0, "rounded top-right corner is cut");
    assert_eq!(at(98, 98)[3], 0, "rounded bottom-right corner is cut");
    assert_eq!(at(50, 50), &[255, 0, 0, 255]);
}

#[test]
fn gradients_along_an_axis_draw_as_ramps_matching_the_raster() {
    // The same gradient straight down (a ramp) and at a hair off it (a
    // raster): the pixels agree, and only the second rasterizes.
    let render = |angle: f32| {
        let mut scene = Scene::new(100., 200.);
        let quad = QuadStyle {
            decoration: Some(Arc::new(Decoration {
                background: Some(Background::Linear {
                    angle,
                    stops: vec![
                        GradientStop {
                            offset: 0.2,
                            color: Color(255, 0, 0, 255),
                        },
                        GradientStop {
                            offset: 0.5,
                            color: Color(0, 0, 255, 128),
                        },
                        GradientStop {
                            offset: 1.,
                            color: Color(0, 255, 0, 255),
                        },
                    ]
                    .into(),
                }),
                ..Default::default()
            })),
            ..Default::default()
        };
        scene.append(
            scene.root(),
            NodeKind::Quad(quad),
            Style {
                width: Some(100.),
                height: Some(200.),
                ..Default::default()
            },
        );
        let mut gpu = GpuRenderer::new(100, 200).unwrap();
        let report = scene.flush();
        let stats = gpu.render(&scene, &report.damage).unwrap();
        (stats.canvas_rasterizations, gpu.readback().unwrap())
    };
    let (ramps, ramp) = render(std::f32::consts::FRAC_PI_2);
    let (rasters, raster) = render(std::f32::consts::FRAC_PI_2 + 1e-4);
    assert_eq!((ramps, rasters), (0, 1));
    for y in [2, 30, 40, 60, 99, 100, 150, 197] {
        let at = |data: &[u8]| data[(y * 100 + 50) * 4..][..4].to_vec();
        let (a, b) = (at(&ramp), at(&raster));
        assert!(
            a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 6),
            "row {y}: ramp {a:?}, raster {b:?}"
        );
    }
}

#[test]
fn gradients_along_an_axis_dither_as_chromes_do() {
    // Black to a grey of 16 across 64 pixels, a quarter of a level a pixel:
    // each pixel its value plus Skia's dither there (its 8x8 pattern, in the
    // frame's pixels), rounded, as Chrome draws a CSS gradient.
    let mut scene = Scene::new(64., 16.);
    let quad = QuadStyle {
        decoration: Some(Arc::new(Decoration {
            background: Some(Background::Linear {
                angle: 0.,
                stops: vec![
                    GradientStop {
                        offset: 0.,
                        color: Color(0, 0, 0, 255),
                    },
                    GradientStop {
                        offset: 1.,
                        color: Color(16, 16, 16, 255),
                    },
                ]
                .into(),
            }),
            ..Default::default()
        })),
        ..Default::default()
    };
    scene.append(
        scene.root(),
        NodeKind::Quad(quad),
        Style {
            width: Some(64.),
            height: Some(16.),
            ..Default::default()
        },
    );
    let mut gpu = GpuRenderer::new(64, 16).unwrap();
    let report = scene.flush();
    let stats = gpu.render(&scene, &report.damage).unwrap();
    assert_eq!(stats.canvas_rasterizations, 0, "drawn on the GPU");
    let pixels = gpu.readback().unwrap();
    let dither = |x: u32, y: u32| {
        let (x, y) = (x & 7, y & 7);
        let m =
            (y & 1) << 5 | (x & 1) << 4 | (y & 2) << 2 | (x & 2) << 1 | (y & 4) >> 1 | (x & 4) >> 2;
        ((m as f32 / 64. + 1. / 128.) * 255. + 0.5).floor() / 255. - 0.5
    };
    let mut off = Vec::new();
    for y in 0..16 {
        for x in 0..64 {
            let value = (x as f32 + 0.5) / 64. * 16.;
            let expected = (value + dither(x, y) + 0.5).floor() as u8;
            let found = pixels[((y * 64 + x) * 4) as usize];
            if found != expected {
                off.push((x, y, found, expected));
            }
        }
    }
    assert!(off.is_empty(), "{off:?}");
}

#[test]
fn a_shader_fill_leaves_its_spread_shadow_its_own_colour() {
    // A box shadow holds its spread where a fill's quad holds its uniforms:
    // the fill shades its box alone.
    let mut scene = Scene::new(100., 100.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let quad = QuadStyle {
        decoration: Some(Arc::new(Decoration {
            background: Some(Background::Shader(FillShader::new(
                "fn fill(input: FillInput) -> vec4<f32> { return vec4(1.0, 0.0, 0.0, 1.0); }",
                None,
            ))),
            shadows: Some(
                vec![BoxShadow {
                    color: Color(0, 255, 0, 255),
                    offset: Transform { x: 0., y: 0. },
                    blur_radius: 0.,
                    spread: 10.,
                }]
                .into(),
            ),
            ..Default::default()
        })),
        ..Default::default()
    };
    let node = scene.append(
        scene.root(),
        NodeKind::Quad(quad),
        Style {
            width: Some(40.),
            height: Some(40.),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x: 30., y: 30. });
    let mut gpu = GpuRenderer::new(100, 100).unwrap();
    let report = scene.flush();
    gpu.render(&scene, &report.damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let at = |x: usize, y: usize| &pixels[(y * 100 + x) * 4..][..4];
    assert_eq!(at(50, 50), [255, 0, 0, 255], "the fill");
    assert_eq!(at(25, 50), [0, 255, 0, 255], "its shadow");
}

#[test]
fn underlined_plain_text_draws_a_line_under_each_line_of_glyphs() {
    let render = |underline: Option<zgx::text_layout::TextUnderline>| {
        let mut gpu = GpuRenderer::new(120, 40).unwrap();
        let mut scene = Scene::new(120., 40.);
        let text = scene.append(
            scene.root(),
            NodeKind::Text {
                text: "HHHH".into(),
                font_size: 20.,
                color: Color(255, 255, 255, 255),
            },
            Style {
                width: Some(120.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_font(
            text,
            zgx::text_layout::FontStyle {
                underline,
                ..Default::default()
            },
        );
        let d = scene.flush().damage;
        gpu.render(&scene, &d).unwrap();
        gpu.readback().unwrap()
    };
    // The rows lit all along the text: only an underline's.
    let full_rows = |pixels: &[u8]| {
        (0..40)
            .filter(|y| (4..30).all(|x| pixels[(y * 120 + x) * 4 + 3] > 0))
            .collect::<Vec<_>>()
    };
    assert!(full_rows(&render(None)).is_empty());
    let rows = full_rows(&render(Some(zgx::text_layout::TextUnderline::new(Some(
        3.,
    )))));
    assert!(!rows.is_empty(), "a line under the glyphs");
}

/// Runs of bright and dark along `row` from `x0` to `x1` of a `width`-wide
/// readback: how many times it changes between them.
fn changes(data: &[u8], width: usize, row: usize, x0: usize, x1: usize) -> (usize, Vec<u8>) {
    let line: Vec<u8> = (x0..x1).map(|x| data[(row * width + x) * 4]).collect();
    let bright: Vec<bool> = line.iter().map(|v| *v > 128).collect();
    (bright.windows(2).filter(|w| w[0] != w[1]).count(), line)
}

/// A dotted border (`BorderStyle::DOTTED`) is round dots as wide as the
/// border, as far apart, along its middle: its top edge alternates dot and
/// gap, where a solid one is one run. CSS's dashes (`CssDashed`) take
/// their ratio from its width.
#[test]
fn dotted_borders_draw_dots_along_the_border() {
    let draw = |border_style: BorderStyle| {
        let mut scene = Scene::new(120., 60.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Quad(QuadStyle {
                fill: Color(0, 0, 0, 255),
                border_color: Color(255, 255, 255, 255),
                border_width: 4.,
                decoration: Some(Arc::new(Decoration {
                    border_style,
                    ..Default::default()
                })),
                ..Default::default()
            }),
            Style {
                width: Some(100.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 10., y: 10. });
        let mut gpu = GpuRenderer::new(120, 60).unwrap();
        let report = scene.flush();
        gpu.render(&scene, &report.damage).unwrap();
        gpu.readback().unwrap()
    };
    // The border's middle row: y 12.
    let (solid, _) = changes(&draw(BorderStyle::Solid), 120, 12, 20, 100);
    assert_eq!(solid, 0, "solid: one run");
    let (dotted, line) = changes(&draw(BorderStyle::DOTTED), 120, 12, 20, 100);
    // Dots 4 across every 8 or so: about ten over 80 points.
    assert!((14..=24).contains(&dotted), "{dotted} changes: {line:?}");
    assert!(
        line.iter().any(|v| *v > 230) && line.iter().any(|v| *v < 25),
        "{line:?}"
    );
    // CSS's dashes, 4 wide: 8 on and 4 off, about seven over 80 points.
    let (dashed, line) = changes(&draw(BorderStyle::CssDashed), 120, 12, 20, 100);
    assert!((10..=16).contains(&dashed), "{dashed} changes: {line:?}");
}

/// A white border of `style`, `width` wide, round a black box `(w, h)` at
/// (10, 10) rounded `radius`, read back at 1x.
fn css_border(style: BorderStyle, width: f32, (w, h): (f32, f32), radius: f32) -> Vec<u8> {
    let white = Color(255, 255, 255, 255);
    css_border_in(style, width, (w, h), radius, white)
}

/// `css_border` in `color`.
fn css_border_in(
    style: BorderStyle,
    width: f32,
    (w, h): (f32, f32),
    radius: f32,
    color: Color,
) -> Vec<u8> {
    let mut scene = Scene::new(w + 20., h + 20.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let node = scene.append(
        scene.root(),
        NodeKind::Quad(QuadStyle {
            fill: Color(0, 0, 0, 255),
            border_color: color,
            border_width: width,
            radius,
            decoration: Some(Arc::new(Decoration {
                border_style: style,
                ..Default::default()
            })),
            ..Default::default()
        }),
        Style {
            width: Some(w),
            height: Some(h),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x: 10., y: 10. });
    let mut gpu = GpuRenderer::new((w + 20.) as u32, (h + 20.) as u32).unwrap();
    let report = scene.flush();
    gpu.render(&scene, &report.damage).unwrap();
    gpu.readback().unwrap()
}

/// CSS's dashes and dots fall where Chrome's do (Blink's `BoxBorderPainter`):
/// along each side of a square box from corner to corner, a whole dash or
/// dot on each, the gap between them stretched to fit; all round a rounded
/// one, along its middle line, inset by half the width in whole pixels.
#[test]
fn css_dashes_and_dots_fall_as_chromes() {
    let runs = |line: &[u8]| {
        let bright: Vec<bool> = line.iter().map(|v| *v > 128).collect();
        let starts = (1..bright.len()).filter(|&i| bright[i] && !bright[i - 1]);
        starts.count() + usize::from(bright[0])
    };
    // 1 pixel dashed along 100: dashes 3 long, 20 of them 2.1 apart, the
    // first from the left corner and the last to the right.
    let width = 120;
    let pixels = css_border(BorderStyle::CssDashed, 1., (100., 50.), 0.);
    let top: Vec<u8> = (10..110).map(|x| pixels[(10 * width + x) * 4]).collect();
    assert_eq!(runs(&top), 20, "{top:?}");
    assert!(top[0] > 230 && top[2] > 230 && top[99] > 230, "{top:?}");
    assert!(top[3] < 128 && top[96] < 128, "{top:?}");
    // 4 pixels dotted along 100: round dots 4 across, as many as fit at
    // twice that, both ends' whole (centred 2 in from each corner).
    let pixels = css_border(BorderStyle::DOTTED, 4., (100., 50.), 0.);
    let top: Vec<u8> = (10..110).map(|x| pixels[(12 * width + x) * 4]).collect();
    assert_eq!(runs(&top), 13, "{top:?}");
    assert!(top[1] > 200 && top[98] > 200, "{top:?}");
    // 3 pixels dashed round a pill 100 by 65: its middle line inset by 1,
    // not 1.5, 267 long: 30 dashes of 6, not the 29 of a line 264 long.
    let (w, h, inset) = (100_f32, 65_f32, 1.5_f32);
    let pixels = css_border(BorderStyle::CssDashed, 3., (w, h), 32.5);
    let width = (w + 20.) as usize;
    let (x0, y0) = (10. + inset, 10. + inset);
    let (rw, rh, r) = (w - 2. * inset, h - 2. * inset, 31_f32);
    let straight = 2. * (rw - 2. * r) + 2. * (rh - 2. * r);
    let around = straight + 2. * std::f32::consts::PI * r;
    let at = |s: f32| -> (f32, f32) {
        let mut s = s;
        let corners = [
            (x0 + rw - r, y0 + r, -std::f32::consts::FRAC_PI_2),
            (x0 + rw - r, y0 + rh - r, 0.),
            (x0 + r, y0 + rh - r, std::f32::consts::FRAC_PI_2),
            (x0 + r, y0 + r, std::f32::consts::PI),
        ];
        let sides = [
            ((x0 + r, y0), (1., 0.), rw - 2. * r),
            ((x0 + rw, y0 + r), (0., 1.), rh - 2. * r),
            ((x0 + rw - r, y0 + rh), (-1., 0.), rw - 2. * r),
            ((x0, y0 + rh - r), (0., -1.), rh - 2. * r),
        ];
        for k in 0..4 {
            let ((sx, sy), (dx, dy), length) = sides[k];
            if s <= length {
                return (sx + dx * s, sy + dy * s);
            }
            s -= length;
            let (cx, cy, from) = corners[k];
            let arc = std::f32::consts::FRAC_PI_2 * r;
            if s <= arc {
                let turn = from + s / r;
                return (cx + r * turn.cos(), cy + r * turn.sin());
            }
            s -= arc;
        }
        (x0 + r, y0)
    };
    let ring: Vec<u8> = (0..4000)
        .map(|k| {
            let (x, y) = at(around * k as f32 / 4000.);
            pixels[(y as usize * width + x as usize) * 4]
        })
        .collect();
    let dashes = runs(&ring) - usize::from(ring[0] > 128 && ring[3999] > 128);
    assert_eq!(dashes, 30, "{ring:?}");
}

/// Round a rounded box CSS's dashes and dots fall where Chrome's do: along
/// its middle line as Skia measures it (`SkContourMeasure`), each corner in
/// chords within half a pixel of the arc, so a little shorter than it (592
/// pixels round, not 593, at 2x here), and the dashes past each corner that
/// much sooner. These rows are Chrome's own (its GPU raster), 2 points in
/// from the box's edge, 4 points wide, rounded 12, at 2x: its top, and its
/// left from the top down. (One pixel of the dashes' top is a dash's end
/// half covered, either way of the line.)
#[test]
fn css_dashes_round_corners_fall_as_chromes() {
    let rows = |style: BorderStyle| {
        let mut scene = Scene::new(120., 85.);
        scene.set_pixel_scale(2.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Quad(QuadStyle {
                fill: Color(0, 0, 0, 255),
                border_color: Color(255, 255, 255, 255),
                border_width: 4.,
                radius: 12.,
                decoration: Some(Arc::new(Decoration {
                    border_style: style,
                    ..Default::default()
                })),
                ..Default::default()
            }),
            Style {
                width: Some(100.),
                height: Some(65.),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 10., y: 10. });
        let mut gpu = GpuRenderer::new(240, 170).unwrap();
        gpu.set_scale_factor(2.);
        let report = scene.flush();
        gpu.render(&scene, &report.damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let lit = |x: usize, y: usize| match pixels[(y * 240 + x) * 4] > 128 {
            true => '#',
            false => '.',
        };
        let top: String = (20..220).map(|x| lit(x, 24)).collect();
        let left: String = (20..150).map(|y| lit(24, y)).collect();
        (top, left)
    };
    let (top, left) = rows(BorderStyle::CssDashed);
    let chrome = "..........#####........#################........################.......\
                  ################........################........################.......\
                  ################........################..................";
    let off = top
        .chars()
        .zip(chrome.chars())
        .filter(|(a, b)| a != b)
        .count();
    assert!(off <= 1, "dashed top\n{top}\n{chrome}");
    assert_eq!(
        left,
        "..........#######........################........################.......\
         ################........################..................",
        "dashed left"
    );
    let (top, left) = rows(BorderStyle::DOTTED);
    assert_eq!(
        top,
        "...................#########........########........########........########........\
         ########........########........########........########........########........\
         ########........#######.............",
        "dotted top"
    );
    assert_eq!(
        left,
        "......................########........########........########........########........\
         ########........########....................",
        "dotted left"
    );
}

/// CSS's `double`, `groove`, `ridge`, `inset` and `outset` borders paint as
/// Chrome's (Blink's `BoxBorderPainter`): a double's lines a third of the
/// width each, a third apart; a groove's and a ridge's halves and an inset's
/// and an outset's sides in Chrome's shades (white darkened to 171 and kept
/// as it is lightened; black lightened to 84, and to 168 twice); the sides
/// meeting on the diagonal from each outer corner to the inner one.
#[test]
fn css_relief_borders_paint_as_chromes() {
    // A box 100 by 50 at (10, 10) on a 120 by 70 target: the red channel at
    // (x, y) in from the box's top left.
    let width = 120;
    let at = |pixels: &[u8], x: usize, y: usize| pixels[((10 + y) * width + 10 + x) * 4];
    let (size, white) = ((100., 50.), Color(255, 255, 255, 255));
    // Double, 9 wide: lines 0..3 and 6..9 in from each side, the box's black
    // fill between.
    let pixels = css_border(BorderStyle::Double, 9., size, 0.);
    let across: Vec<u8> = (0..10).map(|y| at(&pixels, 50, y)).collect();
    assert_eq!(
        across,
        [255, 255, 255, 0, 0, 0, 255, 255, 255, 0],
        "{across:?}"
    );
    let left: Vec<u8> = (0..10).map(|x| at(&pixels, x, 25)).collect();
    assert_eq!(left, [255, 255, 255, 0, 0, 0, 255, 255, 255, 0], "{left:?}");
    // Under 3 pixels wide, solid.
    let pixels = css_border(BorderStyle::Double, 2., size, 0.);
    assert_eq!([at(&pixels, 50, 0), at(&pixels, 50, 1)], [255, 255]);
    // Inset, 6 wide, white: its top and left darkened, its bottom and right
    // white; the bottom-left corner split on its diagonal.
    let pixels = css_border(BorderStyle::Inset, 6., size, 0.);
    assert_eq!(at(&pixels, 50, 2), 171);
    assert_eq!(at(&pixels, 2, 25), 171);
    assert_eq!(at(&pixels, 50, 47), 255);
    assert_eq!(at(&pixels, 97, 25), 255);
    assert_eq!(at(&pixels, 1, 46), 171, "the left side, nearer its edge");
    assert_eq!(at(&pixels, 4, 48), 255, "the bottom, nearer its edge");
    // Outset, black: lightened to 168 on its top and left, 84 on its bottom
    // and right.
    let black = Color(0, 0, 0, 255);
    let pixels = css_border_in(BorderStyle::Outset, 6., size, 0., black);
    assert_eq!([at(&pixels, 50, 2), at(&pixels, 2, 25)], [168, 168]);
    assert_eq!([at(&pixels, 50, 47), at(&pixels, 97, 25)], [84, 84]);
    // Groove, 6 wide: the top's outer half darkened and its inner half white,
    // the bottom's the other way round; a ridge turned out.
    let pixels = css_border_in(BorderStyle::Groove, 6., size, 0., white);
    let top: Vec<u8> = (0..6).map(|y| at(&pixels, 50, y)).collect();
    assert_eq!(top, [171, 171, 171, 255, 255, 255], "{top:?}");
    let bottom: Vec<u8> = (44..50).map(|y| at(&pixels, 50, y)).collect();
    assert_eq!(bottom, [171, 171, 171, 255, 255, 255], "{bottom:?}");
    let pixels = css_border_in(BorderStyle::Ridge, 6., size, 0., white);
    let top: Vec<u8> = (0..6).map(|y| at(&pixels, 50, y)).collect();
    assert_eq!(top, [255, 255, 255, 171, 171, 171], "{top:?}");
    // 1 pixel wide, solid.
    let pixels = css_border_in(BorderStyle::Groove, 1., size, 0., white);
    assert_eq!([at(&pixels, 50, 0), at(&pixels, 50, 49)], [255, 255]);
    // Rounded: the double's lines follow the corners, the black between.
    let pixels = css_border(BorderStyle::Double, 9., size, 20.);
    let across: Vec<u8> = (0..10).map(|y| at(&pixels, 50, y)).collect();
    assert_eq!(
        across,
        [255, 255, 255, 0, 0, 0, 255, 255, 255, 0],
        "{across:?}"
    );
    assert_eq!(at(&pixels, 1, 1), 0, "outside the rounded corner");
}

/// An outline drawn dotted or dashed (`Scene::set_outline_style`) rings the
/// box outside it as a solid one does, broken as asked, and rasterizes once;
/// a solid one stays the shader's ring (no raster), and the box under them
/// is as it was.
#[test]
fn dotted_and_dashed_outlines_ring_the_box() {
    let draw = |outline_style: BorderStyle| {
        let mut scene = Scene::new(140., 80.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Quad(QuadStyle {
                fill: Color(40, 40, 40, 255),
                outline: Some(Outline {
                    width: 3.,
                    color: Color(255, 255, 255, 255),
                    offset: 4.,
                }),
                ..Default::default()
            }),
            Style {
                width: Some(80.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 30., y: 20. });
        scene.set_outline_style(node, outline_style);
        let mut gpu = GpuRenderer::new(140, 80).unwrap();
        let report = scene.flush();
        let first = gpu.render(&scene, &report.damage).unwrap();
        let again = gpu.render(&scene, &[Rect::new(0., 0., 140., 80.)]).unwrap();
        (
            gpu.readback().unwrap(),
            first.canvas_rasterizations,
            again.image_uploads,
        )
    };
    // The outline's middle row: 4 + 1.5 above the box's top (y 20), y 14.
    let (pixels, rasters, _) = draw(BorderStyle::Solid);
    assert_eq!(rasters, 0, "solid: the shader's ring");
    assert_eq!(changes(&pixels, 140, 14, 34, 106).0, 0, "solid: one run");
    assert_eq!(pixels[(40 * 140 + 70) * 4], 40, "the box under it");
    let (pixels, rasters, uploads) = draw(BorderStyle::DOTTED);
    assert_eq!(rasters, 1, "dotted: rasterized");
    assert_eq!(uploads, 0, "and kept");
    let (dotted, line) = changes(&pixels, 140, 14, 34, 106);
    // Dots 3 across every 6 or so: about twelve over 72 points.
    assert!((16..=30).contains(&dotted), "{dotted} changes: {line:?}");
    assert_eq!(pixels[(40 * 140 + 70) * 4], 40, "the box under it");
    let (pixels, _, _) = draw(BorderStyle::Dashed {
        length: 10.,
        gap: 6.,
    });
    let (dashed, line) = changes(&pixels, 140, 14, 34, 106);
    // Dashes 10 long every 16: four or five over 72 points.
    assert!((6..=12).contains(&dashed), "{dashed} changes: {line:?}");
    assert!(pixels[(14 * 140 + 10) * 4] < 25, "nothing past the outline");
}

/// A square outline dashed or dotted lays out as Chrome's (a box's outline
/// is a border of its own there): each side from corner to corner, a dash
/// or dot in each corner, the gap evened out along each side, and dots 2
/// wide a whole dot at each end. These rows are Chrome's own, at 1x: the
/// dashes ran on round the box, cut wherever the pattern fell.
#[test]
fn square_dashed_and_dotted_outlines_lay_out_as_chromes() {
    let draw = |outline_style: BorderStyle| {
        let mut scene = Scene::new(100., 70.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Quad(QuadStyle {
                fill: Color(40, 40, 40, 255),
                outline: Some(Outline {
                    width: 2.,
                    color: Color(255, 255, 255, 255),
                    offset: 2.,
                }),
                ..Default::default()
            }),
            Style {
                width: Some(70.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 15., y: 15. });
        scene.set_outline_style(node, outline_style);
        let mut gpu = GpuRenderer::new(100, 70).unwrap();
        let report = scene.flush();
        gpu.render(&scene, &report.damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let lit = |x: usize, y: usize| match pixels[(y * 100 + x) * 4] > 128 {
            true => '#',
            false => '.',
        };
        // Its outer edge: 2 + 2 out from the box, at 11.
        let top: String = (11..89).map(|x| lit(x, 11)).collect();
        let left: String = (11..59).map(|y| lit(11, y)).collect();
        (top, left)
    };
    let (top, left) = draw(BorderStyle::Dashed {
        length: 6.,
        gap: 4.,
    });
    assert_eq!(
        top,
        "######....######.....#####.....######....######.....#####.....######....######"
    );
    assert_eq!(left, "######.....#####.....######.....#####.....######");
    let (top, _) = draw(BorderStyle::DOTTED);
    assert_eq!(top, "##..".repeat(19) + "##");
}

/// A shown outline made dotted, dashed or solid again, with nothing else
/// changed, repaints where it is: the frame drawn from the scene's damage is
/// the one drawn whole.
#[test]
fn an_outline_restyled_alone_repaints() {
    let mut scene = Scene::new(140., 80.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let node = scene.append(
        scene.root(),
        NodeKind::Quad(QuadStyle {
            fill: Color(40, 40, 40, 255),
            outline: Some(Outline {
                width: 3.,
                color: Color(255, 255, 255, 255),
                offset: 4.,
            }),
            ..Default::default()
        }),
        Style {
            width: Some(80.),
            height: Some(40.),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x: 30., y: 20. });
    let mut gpu = GpuRenderer::new(140, 80).unwrap();
    let report = scene.flush();
    gpu.render(&scene, &report.damage).unwrap();
    for style in [
        BorderStyle::DOTTED,
        BorderStyle::Dashed {
            length: 10.,
            gap: 6.,
        },
        BorderStyle::Solid,
    ] {
        scene.set_outline_style(node, style);
        let report = scene.flush();
        assert!(!report.damage.is_empty(), "{style:?}: no damage");
        gpu.render(&scene, &report.damage).unwrap();
        let mut whole = GpuRenderer::new(140, 80).unwrap();
        whole
            .render(&scene, &[Rect::new(0., 0., 140., 80.)])
            .unwrap();
        assert!(
            gpu.readback().unwrap() == whole.readback().unwrap(),
            "{style:?}: drawn otherwise than whole"
        );
    }
}

/// An outer box shadow paints only outside its box, as CSS's do: a
/// translucent box shows what is under it, not its own shadow, and the clip
/// is the rounded box, so its shadow still shows past a rounded corner. A
/// spread that takes the shadow's corners off wholly keeps the box's own
/// (here 4, not the spread's 6).
#[test]
fn an_outer_shadow_paints_only_outside_its_box() {
    let (w, h) = (240usize, 140usize);
    let mut scene = Scene::new(w as f32, h as f32);
    scene.set_kind(
        scene.root(),
        NodeKind::Panel {
            layout: Layout::Overlay,
            quad: QuadStyle {
                fill: Color(255, 255, 255, 255),
                ..Default::default()
            },
        },
    );
    let boxes = [
        // Translucent, rounded 20, the shadow all round it.
        (
            Rect::new(20., 30., 80., 70.),
            Color(0, 0, 255, 64),
            20.,
            0.,
            0.,
        ),
        // Clear, rounded 4, the shadow shrunk by 6 and moved down 8.
        (
            Rect::new(140., 30., 80., 70.),
            Color(0, 0, 0, 0),
            4.,
            -6.,
            8.,
        ),
    ];
    for (rect, fill, radius, spread, down) in boxes {
        let node = scene.append(
            scene.root(),
            NodeKind::Panel {
                layout: Layout::Overlay,
                quad: QuadStyle {
                    fill,
                    radius,
                    shadow: Some(BoxShadow {
                        color: Color(0, 0, 0, 255),
                        offset: Transform { x: 0., y: down },
                        blur_radius: 6.,
                        spread,
                    }),
                    ..Default::default()
                },
            },
            Style {
                width: Some(rect.width),
                height: Some(rect.height),
                ..Default::default()
            },
        );
        scene.set_transform(
            node,
            Transform {
                x: rect.x,
                y: rect.y,
            },
        );
    }
    let mut gpu = GpuRenderer::new(w as u32, h as u32).unwrap();
    let report = scene.flush();
    gpu.render(&scene, &report.damage).unwrap();
    let data = gpu.readback().unwrap();
    let at = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        [data[i], data[i + 1], data[i + 2]]
    };
    // Inside the translucent box: white under its fill, no shadow.
    for (x, y) in [(60, 65), (22, 65), (60, 97)] {
        assert_eq!(at(x, y), [191, 191, 255], "translucent box at ({x}, {y})");
    }
    // Inside the clear box, even where its moved shadow is darkest.
    for (x, y) in [(180, 65), (180, 98), (141, 98)] {
        let [r, ..] = at(x, y);
        assert!(r >= 252, "clear box at ({x}, {y}): {r}");
    }
    // Past the rounded corners, inside the boxes' bounding rectangles (the
    // clear box's 4, where 6 would have hidden (141, 98) and 0 would hide
    // (140, 99)): the shadow shows; and below the clear box, moved there.
    for (x, y) in [(21, 31), (98, 98), (140, 99), (180, 104)] {
        let [r, ..] = at(x, y);
        assert!(r < 230, "shadow at ({x}, {y}): {r}");
    }
}

/// A big box's shadow is its rounded box blurred, as Chrome's is: around
/// each corner (one radius for all four, and four of their own) it's read
/// from a corner tile and drawn within a level of what
/// `decoration::shadow_tiled` reads there, at 1x and 2x; past the corners,
/// each side's blurred edge. The box's distance alone (main's erfc) put
/// several levels more shadow round a corner. A box too small for its
/// corners' tile (a circle with a wide blur, as `chrome_parity`'s
/// `shadows_large`, and a small box with corners of its own) is its sides
/// blurred less its corners' notches, read from their tiles: the distance
/// there drew up to 9 levels too dark beside the circle.
#[test]
fn a_big_box_shadow_is_its_rounded_box_blurred() {
    use zgx_gpu::decoration::{shadow_tile, shadow_tile_side, shadow_tile_small, shadow_tiled};
    let (w, h) = (260usize, 190usize);
    let big = Rect::new(50., 40., 160., 110.);
    for (core, sigma, corners) in [
        (big, 8., [16.; 4]),
        (big, 8., [24., 4., 16., 0.]),
        (Rect::new(89., 54., 82., 82.), 20., [41.; 4]),
        (Rect::new(100., 75., 60., 40.), 12., [4., 20., 0., 8.]),
    ] {
        for scale in [1usize, 2] {
            let mut scene = Scene::new(w as f32, h as f32);
            scene.set_kind(
                scene.root(),
                NodeKind::Panel {
                    layout: Layout::Overlay,
                    quad: QuadStyle {
                        fill: Color(255, 255, 255, 255),
                        ..Default::default()
                    },
                },
            );
            let node = scene.append(
                scene.root(),
                NodeKind::Panel {
                    layout: Layout::Overlay,
                    quad: QuadStyle {
                        fill: Color(255, 255, 255, 255),
                        shadow: Some(BoxShadow {
                            color: Color(0, 0, 0, 255),
                            offset: Transform { x: 0., y: 0. },
                            blur_radius: sigma,
                            spread: 0.,
                        }),
                        decoration: Some(Arc::new(Decoration {
                            corners: Some(Corners {
                                top_left: corners[0],
                                top_right: corners[1],
                                bottom_right: corners[2],
                                bottom_left: corners[3],
                            }),
                            ..Default::default()
                        })),
                        ..Default::default()
                    },
                },
                Style {
                    width: Some(core.width),
                    height: Some(core.height),
                    ..Default::default()
                },
            );
            scene.set_transform(
                node,
                Transform {
                    x: core.x,
                    y: core.y,
                },
            );
            let mut gpu = GpuRenderer::new((w * scale) as u32, (h * scale) as u32).unwrap();
            gpu.set_scale_factor(scale as f32);
            let report = scene.flush();
            gpu.render(&scene, &report.damage).unwrap();
            let data = gpu.readback().unwrap();
            let side = shadow_tile_side(corners, sigma, core.width, core.height).expect("a tile");
            let small = shadow_tile_small(corners, sigma, core.width, core.height);
            assert_eq!(small, core != big);
            let tile = shadow_tile(corners, sigma, side, small);
            let mut worst_erfc = 0f32;
            // Device pixels round each corner and along each side, outside
            // the box.
            let (x0, y0) = (core.x as usize * scale, core.y as usize * scale);
            let (x1, y1) = (
                x0 + core.width as usize * scale,
                y0 + core.height as usize * scale,
            );
            let reach = 30 * scale;
            for step in 0..=20 {
                let t = step * reach / 20;
                for (x, y) in [
                    (x0 - 1 - t / 2, y0 - 1 - t),
                    (x0 + t, y0 - 2),
                    (x1 + t / 3, y0 - 1 - t / 2),
                    (x1 + 1, y0 + t),
                    (x1 + t / 2, y1 + t / 3),
                    (x0 - 2 - t / 4, y1 + 1 + t / 2),
                    ((x0 + x1) / 2, y1 + t),
                    (x0 - 1 - t, (y0 + y1) / 2),
                ] {
                    let i = (y * w * scale + x) * 4;
                    let got = data[i];
                    let at = (
                        (x as f32 + 0.5) / scale as f32,
                        (y as f32 + 0.5) / scale as f32,
                    );
                    let cover = shadow_tiled(&tile, side, at, core, corners, sigma);
                    let want = 255. * (1. - cover);
                    assert!(
                        (f32::from(got) - want).abs() <= 1.5,
                        "{corners:?} at {scale}x, ({x}, {y}): {got} for {want}"
                    );
                    // The distance alone's cover, as main had it.
                    let middle = (core.x + core.width * 0.5, core.y + core.height * 0.5);
                    let corner = corners[match (at.0 > middle.0, at.1 > middle.1) {
                        (false, false) => 0,
                        (true, false) => 1,
                        (true, true) => 2,
                        (false, true) => 3,
                    }];
                    let q = (
                        (at.0 - middle.0).abs() - (core.width * 0.5 - corner),
                        (at.1 - middle.1).abs() - (core.height * 0.5 - corner),
                    );
                    let d = q.0.max(0.).hypot(q.1.max(0.)) + q.0.max(q.1).min(0.) - corner;
                    let erfc = 255. * (1. - zgx_gpu::decoration::shadow_coverage(d, sigma));
                    worst_erfc = worst_erfc.max((erfc - want).abs());
                }
            }
            assert!(worst_erfc > 4., "{corners:?}: erfc within {worst_erfc}");
        }
    }
}

/// CSS's dashes (`BorderStyle::CssDashed`) are in the ratio Chrome draws
/// for the outline's width on screen: 2 points wide, three widths on and two
/// off at 1x (6 and 4 pixels) and two on and one off at 2x, where it is 4
/// pixels wide (8 and 4). These rows are Chrome's own; lengths in points
/// can't say both.
#[test]
fn css_dashes_follow_the_width_on_screen() {
    for (scale, top, left) in [
        (
            1.,
            "######....######.....#####.....######....######.....#####.....######....######",
            "######.....#####.....######.....#####.....######",
        ),
        (
            2.,
            "########....########.....########....########....########.....########....\
             ########....########.....########....########....########.....########....########",
            "########.....#######.....########.....########....########.....########.....\
             #######.....########",
        ),
    ] {
        let mut scene = Scene::new(100., 70.);
        scene.set_pixel_scale(scale);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Quad(QuadStyle {
                fill: Color(40, 40, 40, 255),
                outline: Some(Outline {
                    width: 2.,
                    color: Color(255, 255, 255, 255),
                    offset: 2.,
                }),
                ..Default::default()
            }),
            Style {
                width: Some(70.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 15., y: 15. });
        scene.set_outline_style(node, BorderStyle::CssDashed);
        let s = scale as usize;
        let mut gpu = GpuRenderer::new(100 * s as u32, 70 * s as u32).unwrap();
        gpu.set_scale_factor(scale);
        let report = scene.flush();
        gpu.render(&scene, &report.damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let lit = |x: usize, y: usize| match pixels[(y * 100 * s + x) * 4] > 128 {
            true => '#',
            false => '.',
        };
        // Its outer edge: 2 + 2 out from the box, at 11.
        let edge = 11 * s;
        let got_top: String = (edge..89 * s).map(|x| lit(x, edge)).collect();
        let got_left: String = (edge..59 * s).map(|y| lit(edge, y)).collect();
        assert_eq!(got_top, top, "its top at {scale}x");
        assert_eq!(got_left, left, "its left at {scale}x");
    }
}

/// A box's CSS gradient (`Background::Css`) is drawn as Chrome draws it,
/// each pixel its colour at its middle: a repeating one's hard stripes
/// whole pixels where they fall on them, over the box's fill and cut to
/// its rounded corners.
#[test]
fn css_gradients_fill_their_boxes() {
    let draw = |text: &str, radius: f32| {
        let (w, h) = (100., 40.);
        let mut scene = Scene::new(w + 20., h + 20.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let gradient = CssGradient::parse(text).unwrap();
        let node = scene.append(
            scene.root(),
            NodeKind::Quad(QuadStyle {
                fill: Color(0, 255, 0, 255),
                radius,
                decoration: Some(Arc::new(Decoration {
                    background: Some(Background::Css(Arc::new(gradient))),
                    ..Default::default()
                })),
                ..Default::default()
            }),
            Style {
                width: Some(w),
                height: Some(h),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x: 10., y: 10. });
        let mut gpu = GpuRenderer::new((w + 20.) as u32, (h + 20.) as u32).unwrap();
        let report = scene.flush();
        gpu.render(&scene, &report.damage).unwrap();
        gpu.readback().unwrap()
    };
    let rgb = |pixels: &[u8], x: usize, y: usize| {
        let i = ((10 + y) * 120 + 10 + x) * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    let stripes = draw(
        "repeating-linear-gradient(to right, #f00 0 10px, #00f 10px 20px)",
        0.,
    );
    for (x, want) in [
        (0, [255, 0, 0]),
        (9, [255, 0, 0]),
        (10, [0, 0, 255]),
        (19, [0, 0, 255]),
    ] {
        assert_eq!(rgb(&stripes, x, 20), want, "at {x}");
    }
    assert_eq!(rgb(&stripes, 95, 5), [0, 0, 255]);
    // Over the fill where it is transparent; nothing past its rounded
    // corner.
    let quarters = draw(
        "repeating-conic-gradient(#f00 0 25%, rgba(0, 0, 255, 0) 25% 50%)",
        12.,
    );
    assert_eq!(rgb(&quarters, 70, 10), [255, 0, 0], "top right");
    assert_eq!(
        rgb(&quarters, 70, 30),
        [0, 255, 0],
        "bottom right, the fill"
    );
    assert_eq!(rgb(&quarters, 0, 0)[1], 0, "outside the corner");
}
