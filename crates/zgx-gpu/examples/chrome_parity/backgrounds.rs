//! Backgrounds as CSS lays them: cut to and laid over its boxes
//! (`background-clip`, `background-origin`), its tiles sized, placed and
//! repeated, and laid over the window or what a box scrolls
//! (`background-attachment: fixed`, `local`),
//! and its list of layers, the first on top; and a border drawn from a
//! picture cut in nine (`border-image`).

use super::{BLUE, INK, NIGHT, PAPER, Scene, base64, css, el, placed, scene, stop_list};
use zgx::compose::prelude::*;
use zgx::decoration::{
    BackgroundAttachment, BackgroundBox, BackgroundPosition, BackgroundRepeat, BackgroundSize,
    BorderImageRepeat, BorderImageSlice, BorderImageWidth, CssBackground, LayerPaint, LayerStyle,
};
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
/// A frame 30 pixels square cut in nine 10-pixel cells: a colour in each
/// corner, stripes along the edges (across the top and bottom, down the
/// sides) so repeats show, a pale middle.
fn frame() -> Picture {
    let mut pixels = Vec::with_capacity(30 * 30 * 4);
    for y in 0..30 {
        for x in 0..30 {
            let (column, row) = (x / 10, y / 10);
            let rgb: [u8; 3] = match (column, row) {
                (0, 0) => [220, 38, 38],
                (2, 0) => [37, 99, 235],
                (0, 2) => [22, 163, 74],
                (2, 2) => [245, 158, 11],
                (1, 1) => [254, 243, 199],
                (1, _) if x % 10 < 5 => [24, 24, 27],
                (1, _) => [148, 163, 184],
                _ if y % 10 < 5 => [124, 58, 237],
                _ => [236, 72, 153],
            };
            pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(30, 30, pixels.clone())
        .unwrap()
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    (
        std::sync::Arc::new(zgx::image::ImageData::new(30, 30, pixels).unwrap()),
        format!("data:image/png;base64,{}", base64(png.get_ref())),
    )
}
/// A box with a `border`-wide border drawn from an image or a gradient
/// (CSS's `border-image`), cut, sized and repeated as `slice`, `width` and
/// `repeat` say, over `ground`, rounded `radius`.
fn framed_box(
    (x, y, w, h): (f32, f32, f32, f32),
    (border, radius, ground): (f32, f32, Color),
    source: Result<Gradient<'_>, &Picture>,
    (slice, width, repeat): (&str, &str, &str),
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (paint, image) = match source {
        Ok((degrees, stops)) => {
            let (list, css_stops) = stop_list(stops);
            (
                LayerPaint::Linear {
                    angle: (degrees - 90.).to_radians(),
                    stops: list.into(),
                },
                format!("linear-gradient({degrees}deg,{css_stops})"),
            )
        }
        Err((image, url)) => (LayerPaint::Image(image.clone()), format!("url({url})")),
    };
    let v = v
        .rounded(radius)
        .border_edges(Insets::all(border))
        .border_color(Color(0, 0, 0, 0))
        .bg(ground)
        .border_image(paint)
        .border_image_slice(BorderImageSlice::parse(slice).unwrap())
        .border_image_width(BorderImageWidth::parse(width).unwrap())
        .border_image_repeat(BorderImageRepeat::parse(repeat).unwrap());
    (
        v,
        el(&format!(
            "{s}border-radius:{radius}px;border:{border}px solid transparent;background-color:{};border-image-source:{image};border-image-slice:{slice};border-image-width:{width};border-image-repeat:{repeat}",
            css(ground),
        )),
    )
}
/// A box with a border over `ground`, its gradient or image tiles sized,
/// placed and repeated as CSS's `background-size`, `-position` and
/// `-repeat` say.
fn tiled_box(
    at: (f32, f32, f32, f32),
    look: (f32, Color, f32, Color),
    background: Result<Gradient<'_>, &Picture>,
    (size, position, repeat): (&str, &str, &str),
) -> (View, String) {
    attached_box(at, look, background, (size, position, repeat, "scroll"))
}
/// `tiled_box`, its tiles laid over what CSS's `background-attachment`
/// names (`fixed`: the window).
fn attached_box(
    (x, y, w, h): (f32, f32, f32, f32),
    look: (f32, Color, f32, Color),
    background: Result<Gradient<'_>, &Picture>,
    tiles: (&str, &str, &str, &str),
) -> (View, String) {
    attached_on(placed(x, y, w, h), look, background, tiles)
}
/// `attached_box` on `(v, s)`, a box placed in both.
fn attached_on(
    (v, s): (View, String),
    (border, color, radius, ground): (f32, Color, f32, Color),
    background: Result<Gradient<'_>, &Picture>,
    (size, position, repeat, attachment): (&str, &str, &str, &str),
) -> (View, String) {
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
    let (v, attached) = match attachment {
        "scroll" => (v, String::new()),
        other => (
            v.bg_attachment(BackgroundAttachment::parse(other).unwrap()),
            format!(";background-attachment:{other}"),
        ),
    };
    (
        v,
        el(&format!(
            "{s}border-radius:{radius}px;border:{border}px solid {};background-color:{};background-image:{paint};background-size:{size};background-position:{position};background-repeat:{repeat}{attached}",
            css(color),
            css(ground),
        )),
    )
}
/// `attached_box` scrolling (CSS's `overflow: auto`, no scrollbar) over
/// content `content` tall, scrolled `offset` down (the page sets its
/// `scrollTop`).
fn scrolled_box(
    at: (f32, f32, f32, f32),
    look: (f32, Color, f32, Color),
    background: Result<Gradient<'_>, &Picture>,
    tiles: (&str, &str, &str, &str),
    (content, offset): (f32, f32),
) -> (View, String) {
    let (x, y, w, h) = at;
    let (_, s) = placed(x, y, w, h);
    let v = scroll(scroll_offset(offset))
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .h(h);
    let (v, html) = attached_on((v, s), look, background, tiles);
    let v = v.child(div().w(w - 2. * look.0).h(content));
    let html = html.replacen(
        "\"></div>",
        &format!(
            ";overflow:auto;scrollbar-width:none\"><div style=\"height:{content}px\"></div></div><script>document.currentScript.previousElementSibling.scrollTop={offset}</script>"
        ),
        1,
    );
    (v, html)
}
/// A scroll offset holding `value`, of a runtime of the scenes' own: no
/// page scrolls it.
fn scroll_offset(value: f32) -> zgx::reactive::Signal<f32> {
    thread_local!(static RUNTIME: zgx::reactive::Runtime = zgx::reactive::Runtime::new());
    RUNTIME.with(|runtime| runtime.signal(value))
}
/// One of `layered_box`'s layers: a gradient (CSS angle, stops) or an
/// image, and its size, position, repeat, clip and origin in CSS's syntax.
type Layer<'a> = (Result<Gradient<'a>, &'a Picture>, [&'a str; 5]);
/// A box with a border and padding over `ground`, its background CSS's
/// list of `layers`, the first on top.
fn layered_box(
    (x, y, w, h): (f32, f32, f32, f32),
    (border, color, radius, padding, ground): (f32, Color, f32, f32, Color),
    layers: &[Layer],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let mut styles = Vec::new();
    let mut css_lists: [Vec<String>; 6] = Default::default();
    for (paint, [size, position, repeat, clip, origin]) in layers {
        let (paint, image) = match paint {
            Ok((degrees, stops)) => {
                let (list, css_stops) = stop_list(stops);
                (
                    LayerPaint::Linear {
                        angle: (degrees - 90.).to_radians(),
                        stops: list.into(),
                    },
                    format!("linear-gradient({degrees}deg,{css_stops})"),
                )
            }
            Err((image, url)) => (LayerPaint::Image(image.clone()), format!("url({url})")),
        };
        styles.push(LayerStyle {
            paint,
            css: CssBackground {
                clip: BackgroundBox::parse(clip),
                origin: BackgroundBox::parse(origin),
                size: BackgroundSize::parse(size),
                position: BackgroundPosition::parse(position),
                repeat: BackgroundRepeat::parse(repeat),
                attachment: None,
            },
        });
        for (list, value) in css_lists
            .iter_mut()
            .zip([&image, *size, *position, *repeat, *clip, *origin].map(String::from))
        {
            list.push(value);
        }
    }
    let v = v
        .p(padding)
        .rounded(radius)
        .border_color(color)
        .border_edges(Insets::all(border))
        .bg(ground)
        .bg_layers(styles);
    let [images, sizes, positions, repeats, clips, origins] = css_lists.map(|l| l.join(","));
    (
        v,
        el(&format!(
            "{s}padding:{padding}px;border-radius:{radius}px;border:{border}px solid {};background-color:{};background-image:{images};background-size:{sizes};background-position:{positions};background-repeat:{repeats};background-clip:{clips};background-origin:{origins}",
            css(color),
            css(ground),
        )),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let red = Color(220, 38, 38, 255);
    let green = Color(22, 163, 74, 255);
    let quarters = quarters();
    let frame = frame();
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
        // Tiles laid over the window: they line up across boxes as one
        // pattern from the window's corner, beside the same tiles laid over
        // their box.
        scene(
            "paint_bg_attachment",
            "paint",
            (360., 175.),
            PAPER,
            vec![
                attached_box(
                    (10., 10., 160., 45.),
                    (4., Color(24, 24, 27, 90), 8., PAPER),
                    Ok((90., &[(0., red), (1., BLUE)])),
                    ("24px 16px", "0 0", "repeat", "fixed"),
                ),
                attached_box(
                    (190., 10., 160., 45.),
                    (4., Color(24, 24, 27, 90), 8., PAPER),
                    Ok((90., &[(0., red), (1., BLUE)])),
                    ("24px 16px", "0 0", "repeat", "scroll"),
                ),
                attached_box(
                    (10., 65., 160., 45.),
                    (0., INK, 0., Color(243, 244, 246, 255)),
                    Err(&quarters),
                    ("auto", "0 0", "repeat", "fixed"),
                ),
                attached_box(
                    (190., 65., 160., 45.),
                    (2., INK, 6., PAPER),
                    Err(&quarters),
                    ("auto", "200px 72px", "no-repeat", "fixed"),
                ),
                attached_box(
                    (10.5, 120.25, 339., 45.),
                    (2., INK, 12., PAPER),
                    Ok((
                        135.,
                        &[(0., green), (0.5, green), (0.5, NIGHT), (1., NIGHT)],
                    )),
                    ("40px 40px", "center", "repeat", "fixed"),
                ),
            ],
        ),
        // Scroll views scrolled down, their background laid over what they
        // hold (`local`: it scrolls with it, sized to it) beside the same
        // laid over their box: a gradient the content's height, a pattern
        // and an image laid once at the content's foot.
        scene(
            "paint_bg_local",
            "paint",
            (360., 250.),
            PAPER,
            vec![
                scrolled_box(
                    (10., 10., 160., 110.),
                    (4., Color(24, 24, 27, 90), 8., PAPER),
                    Ok((180., &[(0., red), (0.5, BLUE), (1., green)])),
                    ("100% 100%", "0 0", "no-repeat", "local"),
                    (330., 60.),
                ),
                scrolled_box(
                    (190., 10., 160., 110.),
                    (4., Color(24, 24, 27, 90), 8., PAPER),
                    Ok((180., &[(0., red), (0.5, BLUE), (1., green)])),
                    ("100% 100%", "0 0", "no-repeat", "scroll"),
                    (330., 60.),
                ),
                scrolled_box(
                    (10., 130., 160., 110.),
                    (2., INK, 0., Color(243, 244, 246, 255)),
                    Ok((
                        135.,
                        &[(0., green), (0.5, green), (0.5, NIGHT), (1., NIGHT)],
                    )),
                    ("24px 24px", "0 0", "repeat", "local"),
                    (400., 17.),
                ),
                scrolled_box(
                    (190., 130., 160., 110.),
                    (2., INK, 6., PAPER),
                    Err(&quarters),
                    ("auto", "right bottom", "no-repeat", "local"),
                    (200., 100.),
                ),
            ],
        ),
        scene(
            "paint_bg_layers",
            "paint",
            (360., 175.),
            PAPER,
            vec![
                layered_box(
                    (10., 10., 160., 45.),
                    (4., Color(24, 24, 27, 90), 8., 0., PAPER),
                    &[
                        (
                            Ok((
                                45.,
                                &[
                                    (0., Color(255, 255, 255, 140)),
                                    (0.5, Color(255, 255, 255, 0)),
                                ],
                            )),
                            ["20px 20px", "0 0", "repeat", "border-box", "padding-box"],
                        ),
                        (
                            Ok((180., &[(0., red), (1., BLUE)])),
                            ["auto", "0 0", "repeat", "border-box", "padding-box"],
                        ),
                    ],
                ),
                layered_box(
                    (190., 10., 160., 45.),
                    (6., Color(24, 24, 27, 90), 0., 0., Color(243, 244, 246, 255)),
                    &[
                        (
                            Err(&quarters),
                            ["auto", "center", "no-repeat", "border-box", "padding-box"],
                        ),
                        (
                            Ok((90., &[(0., green), (0.5, NIGHT), (1., green)])),
                            ["24px 100%", "0 0", "repeat-x", "padding-box", "padding-box"],
                        ),
                    ],
                ),
                layered_box(
                    (10., 65., 160., 45.),
                    (2., INK, 0., 6., PAPER),
                    &[
                        (
                            Err(&quarters),
                            [
                                "auto",
                                "right 4px bottom 4px",
                                "no-repeat",
                                "border-box",
                                "padding-box",
                            ],
                        ),
                        (
                            Ok((90., &[(0., red), (1., Color(245, 158, 11, 255))])),
                            [
                                "50% 10px",
                                "center top",
                                "repeat-x",
                                "border-box",
                                "padding-box",
                            ],
                        ),
                        (
                            Ok((0., &[(0., BLUE), (1., NIGHT)])),
                            ["auto", "0 0", "repeat", "content-box", "padding-box"],
                        ),
                    ],
                ),
                layered_box(
                    (190., 65., 160., 45.),
                    (3., Color(24, 24, 27, 90), 10., 0., PAPER),
                    &[
                        (
                            Ok((
                                90.,
                                &[(0., Color(17, 24, 39, 160)), (1., Color(17, 24, 39, 0))],
                            )),
                            ["auto", "0 0", "no-repeat", "border-box", "padding-box"],
                        ),
                        (
                            Err(&quarters),
                            ["20px auto", "0 0", "round", "border-box", "padding-box"],
                        ),
                    ],
                ),
                layered_box(
                    (10., 120., 340., 45.),
                    (0., INK, 12., 0., Color(243, 244, 246, 255)),
                    &[
                        (
                            Err(&quarters),
                            [
                                "32px 32px",
                                "center",
                                "space no-repeat",
                                "border-box",
                                "padding-box",
                            ],
                        ),
                        (
                            Ok((
                                135.,
                                &[(0., Color(37, 99, 235, 90)), (1., Color(220, 38, 38, 90))],
                            )),
                            ["auto", "0 0", "repeat", "border-box", "border-box"],
                        ),
                    ],
                ),
            ],
        ),
        scene(
            "paint_border_image",
            "paint",
            (360., 175.),
            PAPER,
            vec![
                framed_box(
                    (10., 10., 160., 45.),
                    (10., 0., Color(243, 244, 246, 255)),
                    Err(&frame),
                    ("10", "1", "stretch"),
                ),
                framed_box(
                    (190., 10., 160., 45.),
                    (10., 8., PAPER),
                    Err(&frame),
                    ("10 fill", "1", "round"),
                ),
                framed_box(
                    (10., 65., 160., 45.),
                    (10., 0., PAPER),
                    Err(&frame),
                    ("10", "1", "repeat"),
                ),
                framed_box(
                    (190., 65., 160., 45.),
                    (8., 0., Color(243, 244, 246, 255)),
                    Err(&frame),
                    ("10 fill", "6px 12px", "space round"),
                ),
                framed_box(
                    (10., 120., 340., 45.),
                    (12., 0., PAPER),
                    Ok((
                        45.,
                        &[(0., Color(220, 38, 38, 255)), (0.5, NIGHT), (1., BLUE)],
                    )),
                    ("25%", "1", "stretch"),
                ),
            ],
        ),
    ]
}
