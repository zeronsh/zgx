//! Box shadows past the plain ones: inset shadows, and spreads between
//! pixels.

use super::{BLUE, INK, PAPER, Scene, css, el, placed, scene};
use zgx::compose::prelude::*;
use zgx::scene::{BoxShadow, Color, Transform};

const MIST: Color = Color(243, 244, 246, 255);
const RED: Color = Color(220, 38, 38, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const AMBER: Color = Color(250, 204, 21, 255);

/// A box of `fill` rounded `radius` with shadows inside it (CSS's `inset`):
/// each `(dx, dy, blur, spread, color)`, blur as CSS has it (twice sigma).
fn inset(
    (x, y, w, h): (f32, f32, f32, f32),
    fill: Color,
    radius: f32,
    shadows: &[(f32, f32, f32, f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let ours: Vec<BoxShadow> = shadows
        .iter()
        .map(|&(dx, dy, blur, spread, color)| BoxShadow {
            color,
            offset: Transform { x: dx, y: dy },
            blur_radius: blur / 2.,
            spread,
        })
        .collect();
    let theirs: Vec<String> = shadows
        .iter()
        .map(|&(dx, dy, blur, spread, color)| {
            format!("inset {dx}px {dy}px {blur}px {spread}px {}", css(color))
        })
        .collect();
    (
        v.bg(fill).rounded(radius).inset_shadows(ours),
        el(&format!(
            "{s}background:{};border-radius:{radius}px;box-shadow:{}",
            css(fill),
            theirs.join(",")
        )),
    )
}

/// A box of `fill` rounded `radius` casting one shadow `(dx, dy, blur,
/// spread, color)`.
fn cast(
    (x, y, w, h): (f32, f32, f32, f32),
    fill: Color,
    radius: f32,
    (dx, dy, blur, spread, color): (f32, f32, f32, f32, Color),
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

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene(
            "shadows_inset",
            "shadows",
            (300., 130.),
            MIST,
            vec![
                inset(
                    (10., 10., 85., 50.),
                    PAPER,
                    0.,
                    &[(0., 2., 6., 0., Color(0, 0, 0, 90))],
                ),
                inset((110., 10., 85., 50.), PAPER, 12., &[(0., 0., 0., 4., BLUE)]),
                inset(
                    (210., 10., 80., 50.),
                    PAPER,
                    25.,
                    &[(4., 4., 10., -2., Color(0, 0, 0, 120))],
                ),
                inset(
                    (10.5, 75.5, 85., 45.),
                    AMBER,
                    8.,
                    &[(1.5, 1.5, 0., 0.5, Color(0, 0, 0, 140))],
                ),
                inset(
                    (110., 75., 85., 45.),
                    PAPER,
                    6.,
                    &[
                        (0., 0., 0., 1.5, RED),
                        (0., 6., 12., 0., Color(0, 0, 0, 80)),
                    ],
                ),
            ],
        ),
        scene(
            "shadows_spread",
            "shadows",
            (300., 130.),
            MIST,
            vec![
                cast((15., 15., 60., 40.), PAPER, 0., (0., 0., 0., 2.5, BLUE)),
                cast((110., 15., 60., 40.), PAPER, 10., (0., 0., 0., 1.5, RED)),
                cast(
                    (210.5, 15.5, 60., 40.),
                    PAPER,
                    6.,
                    (0.5, 0.5, 0., 3.25, INK),
                ),
                cast(
                    (15., 80., 60., 40.),
                    PAPER,
                    8.,
                    (0., 4., 8., -3., Color(0, 0, 0, 120)),
                ),
                cast(
                    (110.25, 80.75, 60., 40.),
                    PAPER,
                    20.,
                    (0., 0., 6., 4.5, Color(37, 99, 235, 140)),
                ),
                cast(
                    (210., 80., 60., 40.),
                    Color(255, 255, 255, 0),
                    0.,
                    (2.5, 2.5, 0., 0.5, GREEN),
                ),
            ],
        ),
    ]
}
