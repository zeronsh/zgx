//! Solid outlines and their offsets, whole and between pixels.

use super::{BLUE, INK, Scene, css, el, placed, scene};
use zgx::compose::prelude::*;
use zgx::scene::Color;

const MIST: Color = Color(243, 244, 246, 255);
const RED: Color = Color(220, 38, 38, 255);
const GREEN: Color = Color(22, 163, 74, 255);

/// A grey box (`x`, `y`, `w`, `h`) rounded `radius`, its outline `width`
/// of `color` `offset` out from it (in, for a negative one).
fn outlined(
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    (width, offset): (f32, f32),
    color: Color,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(MIST)
            .rounded(radius)
            .outline(width, color)
            .outline_offset(offset),
        el(&format!(
            "{s}background:{};border-radius:{radius}px;outline:{width}px solid {};outline-offset:{offset}px",
            css(MIST),
            css(color)
        )),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    vec![scene(
        "outlines",
        "borders",
        (300., 150.),
        Color(255, 255, 255, 255),
        vec![
            outlined((15., 15., 70., 45.), 0., (2., 0.), BLUE),
            outlined((115., 15., 70., 45.), 8., (2., 4.), BLUE),
            outlined((215., 15., 70., 45.), 12., (3., -6.), RED),
            outlined((15., 90., 70., 45.), 0., (1., 2.5), INK),
            outlined((115., 90., 70., 45.), 0., (0.5, -0.5), INK),
            outlined((215.5, 90.5, 70., 45.), 10., (1.5, 2.), GREEN),
        ],
    )]
}
