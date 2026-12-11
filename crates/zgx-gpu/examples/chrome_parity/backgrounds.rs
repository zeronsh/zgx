//! Backgrounds as CSS lays them: cut to and laid over its boxes
//! (`background-clip`, `background-origin`).

use super::{BLUE, INK, NIGHT, PAPER, Scene, css, el, placed, scene, stop_list};
use zgx::compose::prelude::*;
use zgx::decoration::BackgroundBox;
use zgx::scene::{Color, Insets};

/// A linear gradient: its CSS angle and its stops.
type Gradient<'a> = (f32, &'a [(f32, Color)]);

/// A box with a border and padding whose background (a colour, or a
/// gradient at `degrees` through stops) is cut to `clip` and laid over
/// `origin`, as CSS's `background-clip` and `background-origin`.
fn background_boxes(
    (x, y, w, h): (f32, f32, f32, f32),
    (border, color, padding, radius): (f32, Color, f32, f32),
    background: Result<Color, Gradient<'_>>,
    (clip, origin): (BackgroundBox, BackgroundBox),
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let v = v
        .p(padding)
        .rounded(radius)
        .border_color(color)
        .border_edges(Insets::all(border))
        .bg_clip(clip)
        .bg_origin(origin);
    let (v, paint) = match background {
        Ok(fill) => (v.bg(fill), format!("background-color:{}", css(fill))),
        Err((degrees, stops)) => {
            let (list, css_stops) = stop_list(stops);
            (
                v.bg_gradient((degrees - 90.).to_radians(), list),
                format!("background-image:linear-gradient({degrees}deg,{css_stops})"),
            )
        }
    };
    (
        v,
        el(&format!(
            "{s}padding:{padding}px;border-radius:{radius}px;border:{border}px solid {};{paint};background-clip:{};background-origin:{}",
            css(color),
            clip.css(),
            origin.css()
        )),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let red = Color(220, 38, 38, 255);
    let green = Color(22, 163, 74, 255);
    vec![scene(
        "paint_bg_clip",
        "paint",
        (360., 120.),
        PAPER,
        vec![
            background_boxes(
                (10., 10., 160., 45.),
                (8., Color(24, 24, 27, 90), 0., 12.),
                Ok(red),
                (BackgroundBox::Padding, BackgroundBox::Padding),
            ),
            background_boxes(
                (190., 10., 160., 45.),
                (2., INK, 10., 0.),
                Ok(BLUE),
                (BackgroundBox::Content, BackgroundBox::Padding),
            ),
            background_boxes(
                (10., 65., 160., 45.),
                (6., Color(24, 24, 27, 90), 12., 10.),
                Err((90., &[(0., red), (1., BLUE)])),
                (BackgroundBox::Border, BackgroundBox::Content),
            ),
            background_boxes(
                (190., 65., 160., 45.),
                (10., Color(255, 255, 255, 120), 4., 20.),
                Err((180., &[(0., green), (1., NIGHT)])),
                (BackgroundBox::Padding, BackgroundBox::Border),
            ),
        ],
    )]
}
