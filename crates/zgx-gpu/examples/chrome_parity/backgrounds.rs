//! Backgrounds as CSS lays them: cut to and laid over its boxes
//! (`background-clip`, `background-origin`), and its tiles sized, placed
//! and repeated.

use super::{BLUE, INK, NIGHT, PAPER, Scene, base64, css, el, placed, scene, stop_list};
use zgx::compose::prelude::*;
use zgx::decoration::{BackgroundBox, BackgroundPosition, BackgroundRepeat, BackgroundSize};
use zgx::scene::{Color, Insets};

/// A linear gradient: its CSS angle and its stops.
type Gradient<'a> = (f32, &'a [(f32, Color)]);
/// An image, and its PNG as a data URL.
type Picture = (std::sync::Arc<zgx::image::ImageData>, String);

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
/// A 16-pixel square in four colours, and its PNG as a data URL.
fn quarters() -> Picture {
    let colours = [[220, 38, 38], [37, 99, 235], [22, 163, 74], [245, 158, 11]];
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let [r, g, b] = colours[(y / 8) * 2 + x / 8];
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(16, 16, pixels.clone())
        .unwrap()
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    (
        std::sync::Arc::new(zgx::image::ImageData::new(16, 16, pixels).unwrap()),
        format!("data:image/png;base64,{}", base64(png.get_ref())),
    )
}
/// A box with a border over `ground`, its gradient or image tiles sized,
/// placed and repeated as CSS's `background-size`, `-position` and
/// `-repeat` say.
fn tiled_box(
    (x, y, w, h): (f32, f32, f32, f32),
    (border, color, radius, ground): (f32, Color, f32, Color),
    background: Result<Gradient<'_>, &Picture>,
    (size, position, repeat): (&str, &str, &str),
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let v = v
        .rounded(radius)
        .border_color(color)
        .border_edges(Insets::all(border))
        .bg(ground);
    let (v, paint) = match background {
        Ok((degrees, stops)) => {
            let (list, css_stops) = stop_list(stops);
            (
                v.bg_gradient((degrees - 90.).to_radians(), list),
                format!("linear-gradient({degrees}deg,{css_stops})"),
            )
        }
        Err((image, url)) => (
            v.bg_image(image.clone(), zgx::style::ObjectFit::None),
            format!("url({url})"),
        ),
    };
    let v = v
        .bg_size(BackgroundSize::parse(size).unwrap())
        .bg_position(BackgroundPosition::parse(position).unwrap())
        .bg_repeat(BackgroundRepeat::parse(repeat).unwrap());
    (
        v,
        el(&format!(
            "{s}border-radius:{radius}px;border:{border}px solid {};background-color:{};background-image:{paint};background-size:{size};background-position:{position};background-repeat:{repeat}",
            css(color),
            css(ground),
        )),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let red = Color(220, 38, 38, 255);
    let green = Color(22, 163, 74, 255);
    let quarters = quarters();
    vec![
        scene(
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
        ),
        scene(
            "paint_bg_tiles",
            "paint",
            (360., 175.),
            PAPER,
            vec![
                tiled_box(
                    (10., 10., 160., 45.),
                    (4., Color(24, 24, 27, 90), 8., PAPER),
                    Ok((90., &[(0., red), (1., BLUE)])),
                    ("24px 16px", "0 0", "repeat"),
                ),
                tiled_box(
                    (190., 10., 160., 45.),
                    (2., INK, 0., PAPER),
                    Ok((135., &[(0., green), (1., NIGHT)])),
                    ("30px 20px", "right 10px bottom 5px", "no-repeat"),
                ),
                tiled_box(
                    (10., 65., 160., 45.),
                    (0., INK, 0., Color(243, 244, 246, 255)),
                    Err(&quarters),
                    ("auto", "center", "space"),
                ),
                tiled_box(
                    (190., 65., 160., 45.),
                    (3., Color(24, 24, 27, 90), 6., PAPER),
                    Err(&quarters),
                    ("20px auto", "0 0", "round"),
                ),
                tiled_box(
                    (10., 120., 160., 45.),
                    (0., INK, 12., Color(243, 244, 246, 255)),
                    Err(&quarters),
                    ("contain", "center", "no-repeat"),
                ),
                tiled_box(
                    (190., 120., 160., 45.),
                    (2., INK, 0., PAPER),
                    Ok((90., &[(0., red), (1., Color(245, 158, 11, 255))])),
                    ("50% auto", "center", "repeat-x"),
                ),
            ],
        ),
    ]
}
