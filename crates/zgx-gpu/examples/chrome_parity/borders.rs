//! Dashed, dotted, double, groove, ridge, inset and outset borders, square
//! and round, as CSS lays them out.

use super::{BLUE, INK, PAPER, Scene, css, el, placed, scene};
use zgx::compose::prelude::*;
use zgx::decoration::BorderStyle;
use zgx::scene::Color;

const MIST: Color = Color(243, 244, 246, 255);
const SLATE: Color = Color(100, 116, 139, 255);
const SAND: Color = Color(214, 196, 160, 255);

/// A white box (`x`, `y`, `w`, `h`) rounded `radius`, its border `width` of
/// `color` in CSS's `style` (`dashed`, `dotted`, `double`, `groove`,
/// `ridge`, `inset` or `outset`).
fn lined(
    (x, y, w, h): (f32, f32, f32, f32),
    width: f32,
    color: Color,
    radius: f32,
    style: &str,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let line = match style {
        "dotted" => BorderStyle::DOTTED,
        "double" => BorderStyle::Double,
        "groove" => BorderStyle::Groove,
        "ridge" => BorderStyle::Ridge,
        "inset" => BorderStyle::Inset,
        "outset" => BorderStyle::Outset,
        _ => BorderStyle::CssDashed,
    };
    (
        v.bg(PAPER)
            .rounded(radius)
            .border(width)
            .border_color(color)
            .border_style(line),
        el(&format!(
            "{s}background:#fff;border-radius:{radius}px;border:{width}px {style} {}",
            css(color)
        )),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene(
            "borders_dashed",
            "borders",
            (240., 150.),
            MIST,
            vec![
                lined((10., 10., 100., 50.), 1., INK, 0., "dashed"),
                lined((130., 10., 100., 50.), 2., INK, 0., "dashed"),
                lined((10., 75., 100., 65.), 4., BLUE, 12., "dashed"),
                lined((130., 75., 100., 65.), 3., BLUE, 32.5, "dashed"),
            ],
        ),
        scene(
            "borders_dotted",
            "borders",
            (240., 150.),
            MIST,
            vec![
                lined((10., 10., 100., 50.), 1., INK, 0., "dotted"),
                lined((130., 10., 100., 50.), 3., INK, 0., "dotted"),
                lined((10., 75., 100., 65.), 4., BLUE, 12., "dotted"),
                lined((130., 75., 100., 65.), 6., BLUE, 32.5, "dotted"),
            ],
        ),
        // Dashes and dots round tight and wide corners: thin dashes, square
        // dots (3 pixels and under) and round ones, laid along the curve.
        scene(
            "borders_dashed_round",
            "borders",
            (240., 150.),
            MIST,
            vec![
                lined((10., 10., 100., 50.), 2., INK, 6., "dashed"),
                lined((130., 10., 100., 50.), 3., INK, 10., "dotted"),
                lined((10., 75., 100., 65.), 5., BLUE, 20., "dotted"),
                lined((130., 75., 100., 65.), 1., BLUE, 24., "dashed"),
            ],
        ),
        scene(
            "borders_double",
            "borders",
            (240., 150.),
            MIST,
            vec![
                lined((10., 10., 100., 50.), 3., INK, 0., "double"),
                lined((130., 10., 100., 50.), 7., INK, 0., "double"),
                lined((10., 75., 100., 65.), 6., BLUE, 12., "double"),
                lined((130., 75., 100., 65.), 9., BLUE, 32.5, "double"),
            ],
        ),
        scene(
            "borders_grooved",
            "borders",
            (240., 150.),
            MIST,
            vec![
                lined((10., 10., 100., 50.), 6., SLATE, 0., "groove"),
                lined((130., 10., 100., 50.), 5., SAND, 0., "ridge"),
                lined((10., 75., 100., 65.), 8., SAND, 12., "groove"),
                lined((130., 75., 100., 65.), 6., SLATE, 32.5, "ridge"),
            ],
        ),
        scene(
            "borders_inset",
            "borders",
            (240., 150.),
            MIST,
            vec![
                lined((10., 10., 100., 50.), 4., SLATE, 0., "inset"),
                lined((130., 10., 100., 50.), 4., SAND, 0., "outset"),
                lined((10., 75., 100., 65.), 6., INK, 12., "outset"),
                lined((130., 75., 100., 65.), 5., BLUE, 32.5, "inset"),
            ],
        ),
    ]
}
