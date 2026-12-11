//! Chrome parity's scenes: each drawn by zgx (a view) and by Chrome (its
//! hand-written HTML and CSS), shared by the GPU renderer's example
//! (`chrome_parity`) and zgx-dom's (`dom_parity`), which mounts the views as
//! DOM in the same Chrome.
#![allow(dead_code)]

use std::fmt::Write as _;
use zgx::canvas::GradientStop;
use zgx::compose::prelude::*;
use zgx::decoration::Corners;
use zgx::scene::{BoxShadow, Color, Insets, Transform};

#[path = "borders.rs"]
mod borders;
#[path = "clips.rs"]
mod clips;
#[path = "filters.rs"]
mod filters;

pub(crate) const GEIST: &[u8] =
    include_bytes!("../../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");
const INK: Color = Color(24, 24, 27, 255);
const BLUE: Color = Color(37, 99, 235, 255);
const PAPER: Color = Color(255, 255, 255, 255);
const NIGHT: Color = Color(17, 24, 39, 255);
const PANGRAM: &str = "Sphinx of black quartz, judge my vow 4,096";
const PARAGRAPH: &str = "Retained views lay out once and repaint only what changed, so an idle window does no work at all while it waits.";

#[path = "outlines.rs"]
mod outlines;
#[path = "shadows.rs"]
mod shadows;

pub(crate) struct Scene {
    pub(crate) name: &'static str,
    pub(crate) category: &'static str,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) ground: Color,
    pub(crate) view: View,
    /// The elements in the page's body, each placed absolutely.
    pub(crate) html: String,
    /// The ids given to elements in both, whose geometry is compared.
    pub(crate) ids: Vec<String>,
}

pub(crate) fn css(c: Color) -> String {
    format!("rgba({},{},{},{})", c.0, c.1, c.2, f32::from(c.3) / 255.)
}
/// A box at (`x`, `y`), `w` by `h`, in both: the view and its CSS start.
fn placed(x: f32, y: f32, w: f32, h: f32) -> (View, String) {
    (
        div().absolute().left(x).top(y).w(w).h(h),
        format!(
            "position:absolute;box-sizing:border-box;left:{x}px;top:{y}px;width:{w}px;height:{h}px;"
        ),
    )
}
fn el(style: &str) -> String {
    format!("<div style=\"{style}\"></div>")
}
fn scene(
    name: &'static str,
    category: &'static str,
    (width, height): (f32, f32),
    ground: Color,
    items: Vec<(View, String)>,
) -> Scene {
    let mut view = div().w(width).h(height).bg(ground);
    let mut html = String::new();
    let mut ids = Vec::new();
    for (k, (v, h)) in items.into_iter().enumerate() {
        let id = k.to_string();
        view = view.child(v.id(id.clone()));
        html.push_str(&h.replacen("<div ", &format!("<div id=\"{id}\" "), 1));
        ids.push(id);
    }
    Scene {
        name,
        category,
        width,
        height,
        ground,
        view,
        html,
        ids,
    }
}
/// A solid box, filled `fill`, rounded `radius`.
fn rect(x: f32, y: f32, w: f32, h: f32, fill: Color, radius: f32) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(fill).rounded(radius),
        el(&format!(
            "{s}background:{};border-radius:{radius}px",
            css(fill)
        )),
    )
}
fn corners(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(BLUE).rounded_corners(Corners {
            top_left: r[0],
            top_right: r[1],
            bottom_right: r[2],
            bottom_left: r[3],
        }),
        el(&format!(
            "{s}background:{};border-radius:{}px {}px {}px {}px",
            css(BLUE),
            r[0],
            r[1],
            r[2],
            r[3]
        )),
    )
}
/// A white box with `sides` (top, right, bottom, left) of `color`, rounded `radius`.
fn bordered(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sides: [f32; 4],
    color: Color,
    radius: f32,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(PAPER)
            .rounded(radius)
            .border_color(color)
            .border_edges(Insets {
                top: sides[0],
                right: sides[1],
                bottom: sides[2],
                left: sides[3],
            }),
        el(&format!(
            "{s}background:#fff;border-radius:{radius}px;border-style:solid;border-color:{};border-width:{}px {}px {}px {}px",
            css(color),
            sides[0],
            sides[1],
            sides[2],
            sides[3]
        )),
    )
}
/// A box with a linear gradient at `degrees` (CSS's: 90 runs left to right).
fn gradient(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    degrees: f32,
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let list: Vec<GradientStop> = stops
        .iter()
        .map(|&(offset, color)| GradientStop { offset, color })
        .collect();
    let css_stops: Vec<String> = stops
        .iter()
        .map(|&(o, c)| format!("{} {}%", css(c), o * 100.))
        .collect();
    (
        v.bg_gradient((degrees - 90.).to_radians(), list),
        el(&format!(
            "{s}background:linear-gradient({degrees}deg,{})",
            css_stops.join(",")
        )),
    )
}
/// A white box rounded `radius` casting a shadow: CSS's blur is twice its sigma.
#[allow(clippy::too_many_arguments)]
fn shadowed(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    shadow: (f32, f32, f32, f32),
    color: Color,
) -> (View, String) {
    shadowed_on(PAPER, (x, y, w, h), radius, shadow, color)
}
/// A box of `fill` rounded `radius` casting a shadow, which paints only
/// outside it (seen through a translucent fill).
fn shadowed_on(
    fill: Color,
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    (dx, dy, blur, spread): (f32, f32, f32, f32),
    color: Color,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(fill).rounded(radius).shadow(BoxShadow {
            color,
            offset: Transform { x: dx, y: dy },
            blur_radius: blur / 2.,
            spread,
        }),
        el(&format!(
            "{s}background:{};border-radius:{radius}px;box-shadow:{dx}px {dy}px {blur}px {spread}px {}",
            css(fill),
            css(color)
        )),
    )
}
/// Text at (`x`, `y`), `w` wide, Geist at `size` and `weight`, rows
/// `line` apart (0: normal).
#[allow(clippy::too_many_arguments)]
fn words(
    x: f32,
    y: f32,
    w: f32,
    value: &str,
    size: f32,
    weight: u16,
    line: f32,
    color: Color,
) -> (View, String) {
    let mut v = text(value)
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        // CSS wraps a block's text at its width; zgx wraps only when asked.
        .text_wrap(true)
        .font_family("Geist")
        .font_weight(weight)
        .text_size(size)
        .text_color(color);
    let lh = if line > 0. {
        v = v.line_height(line);
        format!("{line}px")
    } else {
        "normal".into()
    };
    (
        v,
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{w}px;font:{weight} {size}px/{lh} Geist;color:{}\">{value}</div>",
            css(color)
        ),
    )
}

pub(crate) fn scenes() -> Vec<Scene> {
    let red = Color(220, 38, 38, 255);
    let green = Color(22, 163, 74, 255);
    let clear_red = Color(220, 38, 38, 0);
    vec![
        scene(
            "rects_fractional",
            "shapes",
            (200., 120.),
            PAPER,
            vec![
                rect(10.5, 10.25, 60., 40., INK, 0.),
                rect(90.33, 10.5, 40.5, 40.5, BLUE, 0.),
                rect(150., 10., 1., 100., INK, 0.),
                rect(160.5, 10., 1., 100., INK, 0.),
                rect(10., 70., 120., 0.5, INK, 0.),
                rect(10., 80.5, 120., 1., INK, 0.),
            ],
        ),
        scene(
            "circles",
            "shapes",
            (200., 120.),
            PAPER,
            vec![
                rect(10., 10., 100., 100., BLUE, 50.),
                rect(120., 10., 24., 24., INK, 12.),
                rect(150.5, 10.5, 9., 9., INK, 4.5),
                rect(120., 50., 70., 30., red, 15.),
            ],
        ),
        scene(
            "rounded_rects",
            "corners",
            (240., 140.),
            PAPER,
            vec![
                rect(10., 10., 100., 60., BLUE, 2.),
                rect(130., 10., 100., 60., BLUE, 8.),
                rect(10., 80., 100., 50., INK, 20.),
                rect(130.5, 80.5, 100., 50., INK, 12.),
            ],
        ),
        scene(
            "radii_overflow",
            "corners",
            (240., 140.),
            PAPER,
            vec![
                corners(10., 10., 100., 100., [80., 10., 80., 10.]),
                corners(130., 10., 100., 60., [60., 60., 0., 0.]),
                corners(130., 80., 100., 50., [40., 4., 40., 4.]),
            ],
        ),
        scene(
            "radii_reach_styles",
            "corners",
            (260., 150.),
            Color(243, 244, 246, 255),
            vec![
                {
                    let (v, s) = placed(15., 15., 110., 50.);
                    (
                        v.bg(PAPER)
                            .border_color(BLUE)
                            .border_edges(Insets {
                                top: 3.,
                                right: 3.,
                                bottom: 3.,
                                left: 3.,
                            })
                            .rounded_corners(Corners {
                                top_left: 60.,
                                top_right: 60.,
                                bottom_right: 0.,
                                bottom_left: 0.,
                            }),
                        el(&format!(
                            "{s}background:#fff;border:3px solid {};border-radius:60px 60px 0 0",
                            css(BLUE)
                        )),
                    )
                },
                {
                    let (v, s) = placed(145., 20., 100., 44.);
                    (
                        v.bg(PAPER)
                            .rounded_corners(Corners {
                                top_left: 0.,
                                top_right: 44.,
                                bottom_right: 44.,
                                bottom_left: 0.,
                            })
                            .shadow(BoxShadow {
                                color: Color(0, 0, 0, 80),
                                offset: Transform { x: 0., y: 3. },
                                blur_radius: 6.,
                                spread: 0.,
                            }),
                        el(&format!(
                            "{s}background:#fff;border-radius:0 44px 44px 0;box-shadow:0 3px 12px 0 {}",
                            css(Color(0, 0, 0, 80))
                        )),
                    )
                },
                {
                    let (v, s) = placed(20., 95., 120., 32.);
                    (
                        v.bg(BLUE).rounded_corners(Corners {
                            top_left: 32.,
                            top_right: 32.,
                            bottom_right: 0.,
                            bottom_left: 0.,
                        }),
                        el(&format!(
                            "{s}background:{};border-radius:32px 32px 0 0",
                            css(BLUE)
                        )),
                    )
                },
            ],
        ),
        scene(
            "borders_uniform",
            "borders",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                bordered(10., 10., 100., 50., [1.; 4], INK, 0.),
                bordered(130., 10., 100., 50., [1.; 4], INK, 6.),
                bordered(10., 75., 100., 55., [3.; 4], BLUE, 12.),
                bordered(130., 75., 100., 55., [8.; 4], BLUE, 27.5),
            ],
        ),
        scene(
            "borders_uneven",
            "borders",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                bordered(10., 10., 100., 55., [1., 4., 8., 2.], INK, 0.),
                bordered(130., 10., 100., 55., [1., 4., 8., 2.], INK, 16.),
                bordered(10., 75., 100., 55., [0., 0., 2., 0.], BLUE, 0.),
                bordered(130., 75., 100., 55., [10., 2., 10., 2.], BLUE, 20.),
            ],
        ),
        scene(
            "borders_fractional",
            "borders",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                bordered(10., 10., 100., 50., [0.5; 4], INK, 0.),
                bordered(130., 10., 100., 50., [1.5; 4], INK, 6.),
                bordered(10., 75., 100., 55., [2.25; 4], BLUE, 12.),
                bordered(130., 75., 100., 55., [0.75, 1.25, 2.5, 0.4], BLUE, 0.),
            ],
        ),
        scene(
            "gradients_axis",
            "gradients",
            (240., 140.),
            PAPER,
            vec![
                gradient(10., 10., 220., 30., 90., &[(0., INK), (1., PAPER)]),
                gradient(10., 50., 220., 30., 90., &[(0., red), (1., BLUE)]),
                gradient(10., 90., 100., 40., 180., &[(0., green), (1., BLUE)]),
                gradient(
                    130.,
                    90.,
                    100.,
                    40.,
                    45.,
                    &[(0., red), (0.5, PAPER), (1., green)],
                ),
            ],
        ),
        scene(
            "gradients_transparent",
            "gradients",
            (240., 100.),
            Color(250, 204, 21, 255),
            vec![
                gradient(10., 10., 220., 35., 90., &[(0., red), (1., clear_red)]),
                gradient(
                    10.,
                    55.,
                    220.,
                    35.,
                    90.,
                    &[(0., BLUE), (1., Color(0, 0, 0, 0))],
                ),
            ],
        ),
        scene(
            "shadows_small",
            "shadows",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                shadowed(20., 20., 80., 40., 6., (0., 1., 3., 0.), Color(0, 0, 0, 40)),
                shadowed(
                    140.,
                    20.,
                    80.,
                    40.,
                    6.,
                    (0., 2., 6., -1.),
                    Color(0, 0, 0, 60),
                ),
                shadowed(20., 85., 80., 35., 0., (2., 2., 0., 0.), Color(0, 0, 0, 90)),
                shadowed(
                    140.,
                    85.,
                    80.,
                    35.,
                    17.5,
                    (0., 4., 8., 2.),
                    Color(37, 99, 235, 90),
                ),
            ],
        ),
        scene(
            "shadows_large",
            "shadows",
            (280., 180.),
            Color(243, 244, 246, 255),
            vec![
                shadowed(
                    40.,
                    40.,
                    80.,
                    90.,
                    12.,
                    (0., 10., 30., 0.),
                    Color(0, 0, 0, 70),
                ),
                shadowed(
                    170.,
                    50.,
                    70.,
                    70.,
                    35.,
                    (0., 0., 40., 6.),
                    Color(0, 0, 0, 90),
                ),
            ],
        ),
        // Cards and a dialog: boxes large beside their blur, whose rounded
        // corners' shadows come from the corner tiles.
        scene(
            "shadows_cards",
            "shadows",
            (480., 240.),
            Color(243, 244, 246, 255),
            vec![
                shadowed(
                    30.,
                    30.,
                    200.,
                    120.,
                    12.,
                    (0., 8., 24., 0.),
                    Color(0, 0, 0, 60),
                ),
                shadowed(
                    280.,
                    30.,
                    160.,
                    170.,
                    24.,
                    (0., 4., 16., -2.),
                    Color(0, 0, 0, 90),
                ),
            ],
        ),
        scene(
            "shadows_translucent",
            "shadows",
            (280., 180.),
            Color(243, 244, 246, 255),
            vec![
                shadowed_on(
                    Color(255, 255, 255, 80),
                    (30., 30., 90., 110.),
                    16.,
                    (0., 8., 24., 0.),
                    Color(0, 0, 0, 90),
                ),
                shadowed_on(
                    Color(37, 99, 235, 40),
                    (160., 40., 90., 90.),
                    6.,
                    (0., 12., 30., -6.),
                    Color(0, 0, 0, 110),
                ),
            ],
        ),
        scene(
            "filter_blur",
            "blur",
            (240., 120.),
            PAPER,
            vec![
                {
                    let (v, s) = placed(30., 30., 70., 60.);
                    (
                        v.bg(BLUE).rounded(8.).filter_blur(4.),
                        el(&format!(
                            "{s}background:{};border-radius:8px;filter:blur(4px)",
                            css(BLUE)
                        )),
                    )
                },
                {
                    let (v, s) = placed(140., 30., 70., 60.);
                    (
                        v.bg(INK).filter_blur(1.),
                        el(&format!("{s}background:{};filter:blur(1px)", css(INK))),
                    )
                },
            ],
        ),
        scene(
            "translucent_overlap",
            "blending",
            (240., 130.),
            PAPER,
            vec![
                rect(10., 10., 80., 80., Color(220, 38, 38, 128), 0.),
                rect(50., 40., 80., 80., Color(37, 99, 235, 128), 0.),
                rect(140., 10., 90., 50., Color(0, 0, 0, 26), 0.),
                rect(140., 70., 90., 50., Color(255, 255, 255, 200), 25.),
                rect(160., 60., 50., 20., Color(22, 163, 74, 160), 10.),
            ],
        ),
        scene(
            "group_opacity",
            "blending",
            (240., 130.),
            PAPER,
            vec![
                (
                    div()
                        .absolute()
                        .left(10.)
                        .top(10.)
                        .w(110.)
                        .h(110.)
                        .opacity(0.5)
                        .child(rect(0., 0., 70., 70., red, 0.).0)
                        .child(rect(40., 40., 70., 70., BLUE, 0.).0),
                    format!(
                        "<div style=\"position:absolute;left:10px;top:10px;width:110px;height:110px;opacity:0.5\">{}{}</div>",
                        rect(0., 0., 70., 70., red, 0.).1,
                        rect(40., 40., 70., 70., BLUE, 0.).1
                    ),
                ),
                (
                    div()
                        .absolute()
                        .left(125.)
                        .top(10.)
                        .w(110.)
                        .h(110.)
                        .isolated(true)
                        .opacity(0.5)
                        .child(rect(0., 0., 70., 70., red, 0.).0)
                        .child(rect(40., 40., 70., 70., BLUE, 0.).0),
                    format!(
                        "<div style=\"position:absolute;left:125px;top:10px;width:110px;height:110px;opacity:0.5\">{}{}</div>",
                        rect(0., 0., 70., 70., red, 0.).1,
                        rect(40., 40., 70., 70., BLUE, 0.).1
                    ),
                ),
            ],
        ),
        scene(
            "text_body",
            "text",
            (400., 120.),
            PAPER,
            vec![
                words(10., 10., 380., PANGRAM, 13., 400, 20., INK),
                words(10., 35., 380., PANGRAM, 11., 500, 16., INK),
                words(
                    10.,
                    55.,
                    380.,
                    PANGRAM,
                    15.,
                    400,
                    22.,
                    Color(75, 85, 99, 255),
                ),
                words(10., 82., 380., PANGRAM, 13., 600, 20., BLUE),
            ],
        ),
        scene(
            "text_on_dark",
            "text",
            (400., 80.),
            NIGHT,
            vec![
                words(
                    10.,
                    10.,
                    380.,
                    PANGRAM,
                    13.,
                    400,
                    20.,
                    Color(243, 244, 246, 255),
                ),
                words(
                    10.,
                    35.,
                    380.,
                    PANGRAM,
                    13.,
                    500,
                    20.,
                    Color(156, 163, 175, 255),
                ),
            ],
        ),
        scene(
            "text_large",
            "text",
            (360., 130.),
            PAPER,
            vec![
                words(10., 10., 340., "Quartz 48,213", 32., 600, 40., INK),
                words(10., 60., 340., "Requests per second", 24., 400, 30., INK),
                words(10., 98., 340., "Light 300 at 20", 20., 300, 26., BLUE),
            ],
        ),
        scene(
            "paragraph_wrap",
            "layout",
            (260., 140.),
            PAPER,
            vec![words(10., 10., 220., PARAGRAPH, 14., 400, 0., INK)],
        ),
        scene(
            "line_height_normal",
            "layout",
            (260., 140.),
            PAPER,
            vec![
                words(10., 10., 240., "Thirteen at normal", 13., 400, 0., INK),
                words(10., 40., 240., "Twelve at normal", 12., 400, 0., INK),
                words(10., 70., 240., "Eighteen at normal", 18., 400, 0., INK),
                words(10., 100., 240., "Twenty-eight", 28., 400, 0., INK),
            ],
        ),
        // The platform's UI font: zgx's default sans-serif, CSS's `system-ui`.
        scene(
            "line_height_system",
            "layout",
            (340., 170.),
            PAPER,
            [(10., 12.), (32., 13.), (56., 14.), (80., 16.), (106., 20.), (136., 24.)]
                .into_iter()
                .map(|(y, size)| {
                    (
                        text("System font at normal")
                            .absolute()
                            .left(10.)
                            .top(y)
                            .w(320.)
                            .text_size(size)
                            .text_color(INK),
                        format!(
                            "<div style=\"position:absolute;left:10px;top:{y}px;width:320px;font:400 {size}px system-ui;color:{}\">System font at normal</div>",
                            css(INK)
                        ),
                    )
                })
                .collect(),
        ),
        {
            let chip = |i: usize, label: &'static str| {
                (
                    div()
                        .id(format!("chip{i}"))
                        .px(10.)
                        .py(4.)
                        .bg(Color(229, 231, 235, 255))
                        .rounded(6.)
                        .child(
                            text(label)
                                .id(format!("chip{i}.text"))
                                .font_family("Geist")
                                .text_size(13.)
                                .text_color(INK),
                        ),
                    format!(
                        "<div id=\"chip{i}\" style=\"padding:4px 10px;background:{};border-radius:6px;font:400 13px Geist;color:{}\"><span id=\"chip{i}.text\">{label}</span></div>",
                        css(Color(229, 231, 235, 255)),
                        css(INK)
                    ),
                )
            };
            let chips = [
                "Inbox",
                "Drafts",
                "Sent mail",
                "Archive",
                "Spam",
                "Trash",
                "Labels",
            ];
            let mut row = div()
                .absolute()
                .left(10.)
                .top(10.)
                .w(240.)
                .flex_row()
                .flex_wrap()
                .gap(6.);
            let mut html = String::new();
            for (i, c) in chips.into_iter().enumerate() {
                let (v, h) = chip(i, c);
                row = row.child(v);
                html.push_str(&h);
            }
            let mut chips_scene = scene(
                "flex_chips",
                "layout",
                (260., 120.),
                PAPER,
                vec![(
                    row,
                    format!(
                        "<div style=\"position:absolute;left:10px;top:10px;width:240px;display:flex;flex-direction:row;flex-wrap:wrap;gap:6px\">{html}</div>"
                    ),
                )],
            );
            for i in 0..chips.len() {
                chips_scene.ids.push(format!("chip{i}"));
                chips_scene.ids.push(format!("chip{i}.text"));
            }
            chips_scene
        },
    ]
    .into_iter()
    .chain(borders::scenes())
    .chain(shadows::scenes())
    .chain(outlines::scenes())
    .chain(filters::scenes())
    .chain(clips::scenes())
    .collect()
}

/// Opened at `#geometry`, a page writes where Chrome laid out each element
/// with an id, as `render`'s JSON has zgx's, into a `<pre>` that
/// `--dump-dom` shows.
const GEOMETRY: &str = r##"<script>
if (location.hash == "#geometry") addEventListener("load", () => document.fonts.ready.then(() => {
  const px = devicePixelRatio, out = {};
  for (const e of document.querySelectorAll("[id]")) {
    const g = {}, r = e.getBoundingClientRect();
    if (e.tagName != "SPAN") g.box = [r.left * px, r.top * px, r.width * px, r.height * px];
    const t = e.childNodes.length == 1 && e.firstChild.nodeType == 3 ? e.firstChild : null;
    if (t) {
      const s = t.data, tops = [];
      g.glyphs = {};
      for (let i = 0; i < s.length; i++) {
        const range = document.createRange();
        range.setStart(t, i);
        range.setEnd(t, i + 1);
        const q = range.getClientRects()[0];
        if (!q) continue;
        g.glyphs[i] = q.left * px;
        // A space where a line breaks may report the next line's top.
        if (/\s/.test(s[i])) continue;
        if (!tops.length || Math.abs(q.top - tops[tops.length - 1]) > 1) tops.push(q.top);
      }
      // A character's box is its font's ascent above the baseline, which an
      // empty inline-block at the start sits on.
      const probe = document.createElement("span");
      probe.style.cssText = "display:inline-block;width:0;height:0";
      e.prepend(probe);
      const ascent = probe.getBoundingClientRect().top - tops[0];
      probe.remove();
      g.lines = tops.map(top => (top + ascent) * px);
    }
    out[e.id] = g;
  }
  const pre = document.createElement("pre");
  pre.id = "geometry";
  pre.textContent = JSON.stringify(out);
  document.documentElement.append(pre);
}));
</script>"##;

pub(crate) fn page(scene: &Scene, font: &str) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>@font-face{{font-family:Geist;src:url(data:font/ttf;base64,{font}) format('truetype');font-weight:100 900}}html,body{{margin:0;padding:0;overflow:hidden}}body{{position:relative;width:{}px;height:{}px;background:{};-webkit-font-smoothing:antialiased}}</style>{GEOMETRY}</head><body>{}</body></html>",
        scene.width,
        scene.height,
        css(scene.ground),
        scene.html
    );
    out
}
