//! Dashed and dotted borders, square and round, as CSS lays them out.

use super::{BLUE, INK, PAPER, Scene, css, el, placed, scene};
use zgx::compose::prelude::*;
use zgx::decoration::BorderStyle;
use zgx::scene::Color;

const MIST: Color = Color(243, 244, 246, 255);

/// A white box (`x`, `y`, `w`, `h`) rounded `radius`, its border `width` of
/// `color` in CSS's `style` (`dashed` or `dotted`).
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
        _ => BorderStyle::CSS_DASHED,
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
    ]
}
