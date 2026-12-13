//! Colour scenes: translucent fills blended over each other and over light
//! and dark grounds, each element's own alpha (no group opacity).
use super::{NIGHT, PAPER, Scene, rect, scene};
use zgx::scene::Color;

/// A row of swatches of `fill` at rising alphas from (`x`, `y`), each `w`
/// wide, over whatever is under them.
fn ramp(x: f32, y: f32, w: f32, fill: Color) -> Vec<(zgx::compose::View, String)> {
    [13, 38, 64, 102, 128, 153, 191, 230]
        .into_iter()
        .enumerate()
        .map(|(i, a)| {
            let Color(r, g, b, _) = fill;
            rect(x + i as f32 * w, y, w, 20., Color(r, g, b, a), 0.)
        })
        .collect()
}

pub(super) fn scenes() -> Vec<Scene> {
    let blue = Color(37, 99, 235, 255);
    let red = Color(220, 38, 38, 255);
    let white = Color(255, 255, 255, 255);
    let black = Color(0, 0, 0, 255);
    let mut on_light = vec![
        rect(10., 70., 120., 60., Color(250, 204, 21, 255), 0.),
        rect(140., 70., 120., 60., Color(22, 163, 74, 255), 0.),
    ];
    on_light.extend(ramp(10., 10., 31., blue));
    on_light.extend(ramp(10., 40., 31., black));
    // Over colour, then over each other.
    on_light.extend(ramp(10., 80., 31., red));
    on_light.extend(ramp(10., 105., 31., blue));
    on_light.push(rect(40., 90., 100., 30., Color(37, 99, 235, 128), 0.));
    let mut on_dark = vec![rect(10., 70., 250., 60., Color(55, 65, 81, 255), 0.)];
    on_dark.extend(ramp(10., 10., 31., white));
    on_dark.extend(ramp(10., 40., 31., blue));
    on_dark.extend(ramp(10., 80., 31., red));
    on_dark.extend(ramp(10., 105., 31., white));
    vec![
        scene(
            "colors_alpha_light",
            "colors",
            (270., 140.),
            PAPER,
            on_light,
        ),
        scene("colors_alpha_dark", "colors", (270., 140.), NIGHT, on_dark),
    ]
}
