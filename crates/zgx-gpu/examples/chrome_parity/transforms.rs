//! Transforms, clips, images and backdrop blur: rotated, scaled and
//! translated boxes and text at fractions of a pixel, rounded and nested
//! overflow clips, images fitted, scaled up and down, placed at fractions,
//! rounded and faded, and frosted glass over a busy ground.
use super::{
    BLUE, INK, PANGRAM, PAPER, Scene, base64, bordered, css, placed, rect, shadowed_on, words,
};
use std::sync::Arc;
use zgx::compose::prelude::*;
use zgx::image::{ImageData, ImageRendering};
use zgx::scene::Color;

const RED: Color = Color(220, 38, 38, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const AMBER: Color = Color(250, 204, 21, 255);
const MIST: Color = Color(243, 244, 246, 255);

/// An image in both: its pixels for zgx and a PNG data URL for the page.
#[derive(Clone)]
struct Picture {
    data: Arc<ImageData>,
    url: Arc<str>,
}
impl Picture {
    fn new(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Self {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&pixel(x, y));
            }
        }
        let mut png = Vec::new();
        image::RgbaImage::from_raw(width, height, rgba.clone())
            .unwrap()
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        Self {
            data: Arc::new(ImageData::new(width, height, rgba).unwrap()),
            url: format!("data:image/png;base64,{}", base64(&png)).into(),
        }
    }
}
fn mix(a: f32, b: f32, t: f32) -> u8 {
    (a + (b - a) * t).round().clamp(0., 255.) as u8
}
/// A small "photo": a red to blue sky, an amber band across it, a dark disc
/// and a corner of one-pixel checks, whose detail scaling shows.
fn photo(width: u32, height: u32) -> Picture {
    let (w, h) = (width as f32, height as f32);
    Picture::new(width, height, move |x, y| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let t = fx / w;
        let mut p = [mix(220., 37., t), mix(38., 99., t), mix(38., 235., t), 255];
        if ((fx - fy * w / h) - w * 0.15).abs() < w * 0.06 {
            p = [250, 204, 21, 255];
        }
        let (dx, dy) = (fx - w * 0.7, fy - h * 0.62);
        if dx * dx + dy * dy < (h * 0.22) * (h * 0.22) {
            p = [24, 24, 27, 255];
        }
        if x < width / 4 && y >= height * 3 / 4 && (x + y) % 2 == 0 {
            p = [255, 255, 255, 255];
        }
        p
    })
}
/// Fine detail for drawing smaller: one-pixel lines, two-pixel checks and
/// a ring, black on white.
fn fine(width: u32, height: u32) -> Picture {
    let (w, h) = (width as f32, height as f32);
    Picture::new(width, height, move |x, y| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let ink = if y < height / 2 {
            if x < width / 2 {
                x % 2 == 0
            } else {
                (x / 2 + y / 2) % 2 == 0
            }
        } else {
            let r = ((fx - w * 0.5).powi(2) + (fy - h * 0.75).powi(2)).sqrt();
            x < width / 3 && y % 3 == 0 || (r - h * 0.18).abs() < 1.5
        };
        if ink {
            [24, 24, 27, 255]
        } else {
            [255, 255, 255, 255]
        }
    })
}
/// Pixel art: a 12 by 12 face, four colours, for drawing larger.
fn sprite() -> Picture {
    const ROWS: [&str; 12] = [
        "....yyyy....",
        "..yyyyyyyy..",
        ".yyyyyyyyyy.",
        ".yykyyyykyy.",
        "yyykyyyykyyy",
        "yyyyyyyyyyyy",
        "yyyyyyyyyyyy",
        "yykyyyyyykyy",
        ".yykkkkkkyy.",
        ".yyyrrrryyy.",
        "..yyyyyyyy..",
        "....yyyy....",
    ];
    Picture::new(12, 12, |x, y| {
        match ROWS[y as usize].as_bytes()[x as usize] {
            b'y' => [250, 204, 21, 255],
            b'k' => [24, 24, 27, 255],
            b'r' => [220, 38, 38, 255],
            _ => [37, 99, 235, 0],
        }
    })
}
/// A translucent picture: a disc fading out to its edge.
fn glow(size: u32) -> Picture {
    let s = size as f32;
    Picture::new(size, size, move |x, y| {
        let r = ((x as f32 + 0.5 - s / 2.).powi(2) + (y as f32 + 0.5 - s / 2.).powi(2)).sqrt();
        let a = (1. - r / (s / 2.)).clamp(0., 1.);
        [22, 163, 74, (a * 255.).round() as u8]
    })
}

/// One item of a scene: its view, its HTML (one element at the top), and
/// whether its box is measured (an untransformed box: `getBoundingClientRect`
/// is a transformed one's bounding box, zgx's bounds its laid-out box).
struct Item(View, String, bool);
fn measured((v, h): (View, String)) -> Item {
    Item(v, h, true)
}
fn unmeasured((v, h): (View, String)) -> Item {
    Item(v, h, false)
}
fn build(
    name: &'static str,
    category: &'static str,
    (width, height): (f32, f32),
    ground: Color,
    items: Vec<Item>,
) -> Scene {
    let mut view = div().w(width).h(height).bg(ground);
    let mut html = String::new();
    let mut ids = Vec::new();
    for (k, Item(v, h, measure)) in items.into_iter().enumerate() {
        if measure {
            let id = format!("x{k}");
            view = view.child(v.id(id.clone()));
            let at = h.find(' ').expect("an element with attributes");
            html.push_str(&format!("{} id=\"{id}\"{}", &h[..at], &h[at..]));
            ids.push(id);
        } else {
            view = view.child(v);
            html.push_str(&h);
        }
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
        after_mount: None,
    }
}
/// `html`'s top element with `extra` appended to its style.
fn styled(html: &str, extra: &str) -> String {
    let at = html.find("\">").expect("a style attribute");
    format!("{};{extra}{}", &html[..at], &html[at..])
}
/// Rotated clockwise by `deg` about its centre, in both.
fn rotated((v, h): (View, String), deg: f32) -> Item {
    Item(
        v.rotate(deg.to_radians()),
        styled(&h, &format!("transform:rotate({deg}deg)")),
        false,
    )
}
/// Tilted in depth about its centre, in both: `perspective(distance)` then
/// `rotateX(x)` and `rotateY(y)` (degrees; a distance of 0 has none).
fn tilted((v, h): (View, String), x: f32, y: f32, distance: f32) -> Item {
    let mut v = v.rotate_x(x.to_radians()).rotate_y(y.to_radians());
    let mut css = String::from("transform:");
    if distance > 0. {
        v = v.perspective(distance);
        css.push_str(&format!("perspective({distance}px) "));
    }
    css.push_str(&format!("rotateX({x}deg) rotateY({y}deg)"));
    Item(v, styled(&h, &css), false)
}
/// Turned in depth in both: `view` makes zgx's, `transform` is CSS's (and
/// `origin`, as fractions, its `transform-origin`).
fn turned(
    (v, h): (View, String),
    view: impl FnOnce(View) -> View,
    transform: &str,
    (ox, oy): (f32, f32),
) -> Item {
    let css = format!(
        "transform-origin:{}% {}%;transform:{transform}",
        ox * 100.,
        oy * 100.
    );
    Item(view(v.transform_origin(ox, oy)), styled(&h, &css), false)
}
/// A box `(x, y, w, h)` holding `children` (each placed in it), its own
/// look `look` in both, as a view and the start of its element.
fn holder(
    (x, y, w, h): (f32, f32, f32, f32),
    look: impl FnOnce(View) -> View,
    css_look: &str,
    children: Vec<(View, String)>,
) -> (View, String) {
    let (mut v, s) = placed(x, y, w, h);
    v = look(v);
    let mut inner = String::new();
    for (cv, ch) in children {
        v = v.child(cv);
        inner.push_str(&ch);
    }
    (v, format!("<div style=\"{s}{css_look}\">{inner}</div>"))
}
/// An image at (`x`, `y`), `w` by `h`, fitted `fit`, then `look` in both.
#[allow(clippy::too_many_arguments)]
fn picture(
    p: &Picture,
    (x, y, w, h): (f32, f32, f32, f32),
    fit: ObjectFit,
    look: impl FnOnce(View) -> View,
    css_look: &str,
) -> (View, String) {
    let css_fit = match fit {
        ObjectFit::Fill => "fill",
        ObjectFit::Contain => "contain",
        ObjectFit::Cover => "cover",
        ObjectFit::None => "none",
        ObjectFit::ScaleDown => "scale-down",
    };
    (
        look(
            image("", p.data.clone())
                .absolute()
                .left(x)
                .top(y)
                .w(w)
                .h(h)
                .object_fit(fit),
        ),
        format!(
            "<img src=\"{}\" style=\"position:absolute;display:block;left:{x}px;top:{y}px;width:{w}px;height:{h}px;object-fit:{css_fit};{css_look}\">",
            p.url
        ),
    )
}
/// Stripes of colour and a line of text, to see a backdrop through.
fn busy_ground(width: f32, height: f32) -> Vec<Item> {
    let mut items = Vec::new();
    let colours = [RED, AMBER, GREEN, BLUE, INK];
    let mut x = 0.;
    let mut k = 0;
    while x < width {
        items.push(unmeasured(rect(x, 0., 12., height, colours[k % 5], 0.)));
        x += 24.;
        k += 1;
    }
    items.push(unmeasured(words(
        8.,
        8.,
        width - 16.,
        PANGRAM,
        15.,
        600,
        20.,
        PAPER,
    )));
    items
}

pub(super) fn scenes() -> Vec<Scene> {
    let photo = photo(96, 64);
    let fine = fine(240, 160);
    let sprite = sprite();
    let glow = glow(48);
    vec![
        build(
            "transforms_rotate",
            "transforms",
            (280., 160.),
            MIST,
            vec![
                rotated(rect(30., 30., 60., 40., BLUE, 0.), 15.),
                rotated(rect(125., 25., 50., 50., INK, 0.), 45.),
                rotated(rect(205., 20., 50., 70., RED, 10.), -20.),
                rotated(bordered(25., 105., 100., 40., [2.; 4], INK, 6.), 5.),
                rotated(rect(160., 115., 90., 1., INK, 0.), 3.),
                {
                    let (v, h) = rect(160., 130., 80., 20., GREEN, 4.);
                    Item(
                        v.skew((-15f32).to_radians(), 0.),
                        styled(&h, "transform:skew(-15deg,0deg)"),
                        false,
                    )
                },
            ],
        ),
        build(
            "transforms_fractional",
            "transforms",
            (280., 140.),
            MIST,
            vec![
                {
                    let (v, h) = bordered(10., 10., 60., 40., [1.; 4], INK, 0.);
                    Item(
                        v.translate(0.5, 0.25),
                        styled(&h, "transform:translate(0.5px,0.25px)"),
                        false,
                    )
                },
                {
                    let (v, h) = rect(90., 10., 40., 40., BLUE, 6.);
                    Item(
                        v.translate(0.33, 0.67),
                        styled(&h, "transform:translate(0.33px,0.67px)"),
                        false,
                    )
                },
                {
                    let (v, h) = bordered(160., 15., 40., 30., [1.; 4], INK, 4.);
                    Item(v.scale(1.5), styled(&h, "transform:scale(1.5)"), false)
                },
                {
                    let (v, h) = bordered(10., 70., 80., 60., [2.; 4], BLUE, 10.);
                    Item(v.scale(0.75), styled(&h, "transform:scale(0.75)"), false)
                },
                {
                    let (v, h) = rect(110., 75., 60., 50., RED, 25.);
                    Item(
                        v.scale_xy(1.3, 0.7),
                        styled(&h, "transform:scale(1.3,0.7)"),
                        false,
                    )
                },
                {
                    let (v, h) = rect(200., 75., 60., 50., GREEN, 0.);
                    Item(
                        v.transform_origin(0., 0.).rotate(10f32.to_radians()),
                        styled(&h, "transform-origin:0 0;transform:rotate(10deg)"),
                        false,
                    )
                },
            ],
        ),
        build(
            "transforms_text",
            "transforms",
            (360., 170.),
            PAPER,
            vec![
                rotated(
                    holder(
                        (10., 20., 340., 24.),
                        |v| v,
                        "",
                        vec![words(0., 0., 340., PANGRAM, 15., 400, 20., INK)],
                    ),
                    -4.,
                ),
                {
                    let (v, h) = holder(
                        (10., 60., 340., 20.),
                        |v| v,
                        "",
                        vec![words(0., 0., 340., PANGRAM, 13., 400, 20., INK)],
                    );
                    Item(
                        v.translate(0.5, 0.3),
                        styled(&h, "transform:translate(0.5px,0.3px)"),
                        false,
                    )
                },
                {
                    let (v, h) = holder(
                        (10., 95., 220., 20.),
                        |v| v,
                        "",
                        vec![words(
                            0.,
                            0.,
                            220.,
                            "Scaled one and a third",
                            13.,
                            500,
                            20.,
                            BLUE,
                        )],
                    );
                    Item(
                        v.transform_origin(0., 0.).scale(4. / 3.),
                        styled(&h, "transform-origin:0 0;transform:scale(1.3333333)"),
                        false,
                    )
                },
                rotated(
                    holder(
                        (200., 125., 140., 30.),
                        |v| v.bg(INK).rounded(6.),
                        &format!("background:{};border-radius:6px", css(INK)),
                        vec![words(10., 6., 130., "Rotated label", 14., 500, 18., PAPER)],
                    ),
                    12.,
                ),
            ],
        ),
        build(
            "clip_rounded",
            "clips",
            (300., 140.),
            MIST,
            vec![
                measured(holder(
                    (10., 10., 90., 120.),
                    |v| v.bg(PAPER).rounded(16.).overflow_hidden(),
                    "background:#fff;border-radius:16px;overflow:hidden",
                    vec![
                        rect(-10., -10., 60., 60., BLUE, 0.),
                        rect(50., 80., 60., 60., RED, 0.),
                        rect(0., 55., 90., 10., INK, 0.),
                    ],
                )),
                measured(holder(
                    (110., 10., 80., 80.),
                    |v| v.bg(INK).rounded(40.).overflow_hidden(),
                    &format!("background:{};border-radius:40px;overflow:hidden", css(INK)),
                    vec![
                        rect(0., 0., 80., 40., AMBER, 0.),
                        rect(30., 0., 20., 80., GREEN, 0.),
                    ],
                )),
                measured(holder(
                    (200., 10., 90., 120.),
                    |v| {
                        v.bg(PAPER)
                            .rounded(18.)
                            .border_color(BLUE)
                            .border_edges(zgx::scene::Insets {
                                top: 4.,
                                right: 4.,
                                bottom: 4.,
                                left: 4.,
                            })
                            .overflow_hidden()
                    },
                    &format!(
                        "background:#fff;border-radius:18px;border:4px solid {};overflow:hidden",
                        css(BLUE)
                    ),
                    vec![
                        rect(-4., -4., 50., 50., RED, 0.),
                        rect(40., 70., 60., 60., INK, 0.),
                    ],
                )),
                measured(holder(
                    (110.5, 100.5, 80., 30.),
                    |v| v.bg(PAPER).rounded(8.).overflow_hidden(),
                    "background:#fff;border-radius:8px;overflow:hidden",
                    vec![words(6., 5., 200., PANGRAM, 14., 400, 20., INK)],
                )),
            ],
        ),
        build(
            "clip_nested",
            "clips",
            (280., 150.),
            MIST,
            vec![
                measured(holder(
                    (10., 10., 130., 130.),
                    |v| v.bg(BLUE).rounded(24.).overflow_hidden(),
                    &format!(
                        "background:{};border-radius:24px;overflow:hidden",
                        css(BLUE)
                    ),
                    vec![
                        holder(
                            (-10., 30., 100., 90.),
                            |v| v.bg(PAPER).rounded(16.).overflow_hidden(),
                            "background:#fff;border-radius:16px;overflow:hidden",
                            vec![
                                rect(0., 0., 120., 20., RED, 0.),
                                rect(60., 40., 60., 60., INK, 30.),
                                rect(-5., 70., 40., 40., GREEN, 0.),
                            ],
                        ),
                        rect(100., 100., 40., 40., AMBER, 0.),
                    ],
                )),
                measured(holder(
                    (150.5, 10.25, 120., 130.),
                    |v| v.bg(INK).rounded(12.5).overflow_hidden(),
                    &format!(
                        "background:{};border-radius:12.5px;overflow:hidden",
                        css(INK)
                    ),
                    vec![holder(
                        (8.25, 8.5, 104., 114.),
                        |v| v.bg(AMBER).rounded(6.).overflow_hidden(),
                        &format!(
                            "background:{};border-radius:6px;overflow:hidden",
                            css(AMBER)
                        ),
                        vec![holder(
                            (6., 6., 92., 102.),
                            |v| v.bg(PAPER).rounded(50.).overflow_hidden(),
                            "background:#fff;border-radius:50px;overflow:hidden",
                            vec![rect(46., 0., 46., 102., BLUE, 0.)],
                        )],
                    )],
                )),
            ],
        ),
        build(
            "clip_transformed",
            "clips",
            (280., 150.),
            MIST,
            vec![
                rotated(
                    holder(
                        (30., 30., 90., 90.),
                        |v| v.bg(PAPER).rounded(14.).overflow_hidden(),
                        "background:#fff;border-radius:14px;overflow:hidden",
                        vec![
                            rect(-10., -10., 50., 50., RED, 0.),
                            rect(45., 45., 60., 60., BLUE, 0.),
                        ],
                    ),
                    20.,
                ),
                measured(holder(
                    (160., 20., 100., 110.),
                    |v| v.bg(PAPER).rounded(20.).overflow_hidden(),
                    "background:#fff;border-radius:20px;overflow:hidden",
                    vec![
                        {
                            let (v, h) = rect(-20., 30., 140., 30., GREEN, 0.);
                            (
                                v.rotate((-25f32).to_radians()),
                                styled(&h, "transform:rotate(-25deg)"),
                            )
                        },
                        {
                            let (v, h) = rect(30., 70., 60., 60., INK, 8.);
                            (
                                v.rotate(30f32.to_radians()),
                                styled(&h, "transform:rotate(30deg)"),
                            )
                        },
                    ],
                )),
            ],
        ),
        build(
            "images_fit",
            "images",
            (360., 110.),
            MIST,
            vec![
                measured(picture(
                    &photo,
                    (10., 10., 80., 90.),
                    ObjectFit::Contain,
                    |v| v.bg(PAPER),
                    "background:#fff",
                )),
                measured(picture(
                    &photo,
                    (100., 10., 80., 90.),
                    ObjectFit::Cover,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &photo,
                    (190., 10., 80., 90.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &photo,
                    (280., 25., 70., 70.),
                    ObjectFit::None,
                    |v| v,
                    "",
                )),
            ],
        ),
        build(
            "images_scaled",
            "images",
            (380., 180.),
            PAPER,
            vec![
                measured(picture(
                    &fine,
                    (10., 10., 60., 40.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &fine,
                    (80., 10., 120., 80.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &fine,
                    (10., 100., 72., 48.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &sprite,
                    (210., 10., 72., 72.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &sprite,
                    (290., 10., 72., 72.),
                    ObjectFit::Fill,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
                measured(picture(
                    &photo,
                    (210., 95., 150., 75.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
            ],
        ),
        build(
            "images_fractional",
            "images",
            (340., 110.),
            MIST,
            vec![
                measured(picture(
                    &photo,
                    (10.5, 10.25, 96., 64.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &photo,
                    (120.33, 10.5, 48., 32.),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &photo,
                    (120., 50., 72., 48.),
                    ObjectFit::Cover,
                    |v| v.rounded(12.),
                    "border-radius:12px",
                )),
                measured(picture(
                    &photo,
                    (210.5, 10.5, 90., 90.),
                    ObjectFit::Cover,
                    |v| v.rounded(45.),
                    "border-radius:45px",
                )),
                measured(picture(
                    &sprite,
                    (308.25, 30.75, 24.5, 24.5),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
            ],
        ),
        build("images_opacity", "images", (320., 120.), PAPER, {
            let mut items: Vec<Item> = busy_ground(320., 120.);
            items.push(measured(picture(
                &photo,
                (10., 30., 96., 64.),
                ObjectFit::Fill,
                |v| v.opacity(0.5),
                "opacity:0.5",
            )));
            items.push(measured(picture(
                &photo,
                (120., 30., 80., 80.),
                ObjectFit::Cover,
                |v| v.rounded(16.).opacity(0.7),
                "border-radius:16px;opacity:0.7",
            )));
            items.push(measured(picture(
                &glow,
                (215., 30., 48., 48.),
                ObjectFit::Fill,
                |v| v,
                "",
            )));
            items.push(measured(picture(
                &glow,
                (265., 60., 48., 48.),
                ObjectFit::Fill,
                |v| v.opacity(0.6),
                "opacity:0.6",
            )));
            items
        }),
        build("backdrop_blur", "backdrop", (320., 140.), PAPER, {
            let mut items = busy_ground(320., 140.);
            items.push(measured(holder(
                (20., 30., 130., 90.),
                |v| {
                    v.bg(Color(255, 255, 255, 90))
                        .rounded(14.)
                        .backdrop_blur(6.)
                },
                &format!(
                    "background:{};border-radius:14px;backdrop-filter:blur(6px)",
                    css(Color(255, 255, 255, 90))
                ),
                vec![],
            )));
            items.push(measured(holder(
                (170., 30., 130., 90.),
                |v| v.bg(Color(17, 24, 39, 60)).backdrop_blur(2.),
                &format!(
                    "background:{};backdrop-filter:blur(2px)",
                    css(Color(17, 24, 39, 60))
                ),
                vec![words(10., 34., 110., "Frosted", 16., 600, 20., PAPER)],
            )));
            items
        }),
        build("backdrop_fractional", "backdrop", (240., 120.), PAPER, {
            let mut items = busy_ground(240., 120.);
            items.push(measured(holder(
                (20.5, 40.25, 200., 50.),
                |v| {
                    v.bg(Color(255, 255, 255, 140))
                        .rounded(25.)
                        .backdrop_blur(10.)
                },
                &format!(
                    "background:{};border-radius:25px;backdrop-filter:blur(10px)",
                    css(Color(255, 255, 255, 140))
                ),
                vec![],
            )));
            items
        }),
        build(
            "transforms_3d",
            "transforms",
            (420., 170.),
            MIST,
            vec![
                tilted(
                    holder(
                        (15., 25., 110., 120.),
                        |v| v.bg(PAPER).rounded(12.),
                        "background:#fff;border-radius:12px",
                        vec![
                            rect(10., 10., 90., 40., BLUE, 6.),
                            words(10., 60., 90., "Tilted card", 14., 600, 18., INK),
                        ],
                    ),
                    0.,
                    35.,
                    400.,
                ),
                tilted(
                    holder(
                        (145., 25., 120., 110.),
                        |v| v.bg(INK).rounded(10.),
                        &format!("background:{};border-radius:10px", css(INK)),
                        vec![words(10., 10., 100., PANGRAM, 13., 400, 18., PAPER)],
                    ),
                    40.,
                    0.,
                    300.,
                ),
                tilted(rect(285., 30., 50., 110., GREEN, 0.), 0., 60., 0.),
                tilted(
                    picture(&photo, (345., 40., 64., 96.), ObjectFit::Cover, |v| v, ""),
                    -30.,
                    0.,
                    250.,
                ),
            ],
        ),
        build(
            "transforms_3d_more",
            "transforms",
            (440., 270.),
            MIST,
            vec![
                // Both axes at once.
                turned(
                    holder(
                        (15., 25., 100., 110.),
                        |v| v.bg(PAPER).rounded(12.),
                        "background:#fff;border-radius:12px",
                        vec![
                            rect(10., 10., 80., 36., BLUE, 6.),
                            words(10., 56., 80., "Both axes", 14., 600, 18., INK),
                        ],
                    ),
                    |v| {
                        v.perspective(500.)
                            .rotate_x(25f32.to_radians())
                            .rotate_y(-35f32.to_radians())
                    },
                    "perspective(500px) rotateX(25deg) rotateY(-35deg)",
                    (0.5, 0.5),
                ),
                // Near the eye: its near side comes 31 points of 150 closer.
                turned(
                    rect(140., 40., 80., 100., GREEN, 8.),
                    |v| v.perspective(150.).rotate_y(50f32.to_radians()),
                    "perspective(150px) rotateY(50deg)",
                    (0.5, 0.5),
                ),
                // A door, turned about its left edge.
                turned(
                    rect(245., 30., 70., 110., AMBER, 0.),
                    |v| v.perspective(300.).rotate_y(55f32.to_radians()),
                    "perspective(300px) rotateY(55deg)",
                    (0., 0.5),
                ),
                // A tilt with a turn and a scale after it.
                turned(
                    bordered(335., 35., 80., 80., [3.; 4], BLUE, 10.),
                    |v| {
                        v.perspective(400.)
                            .rotate_x(30f32.to_radians())
                            .rotate(15f32.to_radians())
                            .scale(0.9)
                    },
                    "perspective(400px) rotateX(30deg) rotate(15deg) scale(0.9)",
                    (0.5, 0.5),
                ),
                // A card casting a shadow, tilted with it.
                turned(
                    shadowed_on(
                        PAPER,
                        (25., 165., 120., 80.),
                        10.,
                        (0., 6., 16., 0.),
                        Color(0, 0, 0, 90),
                    ),
                    |v| v.perspective(400.).rotate_y(30f32.to_radians()),
                    "perspective(400px) rotateY(30deg)",
                    (0.5, 0.5),
                ),
                // Tilted, holding a box turned flat inside it.
                turned(
                    holder(
                        (175., 160., 120., 90.),
                        |v| v.bg(INK).rounded(8.),
                        &format!("background:{};border-radius:8px", css(INK)),
                        vec![(
                            rect(35., 20., 50., 50., RED, 4.)
                                .0
                                .rotate(20f32.to_radians()),
                            styled(
                                &rect(35., 20., 50., 50., RED, 4.).1,
                                "transform:rotate(20deg)",
                            ),
                        )],
                    ),
                    |v| v.perspective(300.).rotate_x(35f32.to_radians()),
                    "perspective(300px) rotateX(35deg)",
                    (0.5, 0.5),
                ),
                // Tilted away about its top edge, past a quarter turn's half.
                turned(
                    picture(&photo, (325., 160., 96., 90.), ObjectFit::Cover, |v| v, ""),
                    |v| v.perspective(250.).rotate_x(-50f32.to_radians()),
                    "perspective(250px) rotateX(-50deg)",
                    (0.5, 0.),
                ),
            ],
        ),
        build(
            "images_pixelated",
            "images",
            (360., 130.),
            PAPER,
            vec![
                measured(picture(
                    &sprite,
                    (10., 10., 30., 30.),
                    ObjectFit::Fill,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
                measured(picture(
                    &sprite,
                    (50.5, 10.25, 40.5, 40.5),
                    ObjectFit::Fill,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
                measured(picture(
                    &sprite,
                    (100., 10., 53., 37.),
                    ObjectFit::Fill,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
                measured(picture(
                    &sprite,
                    (165., 10., 90., 60.),
                    ObjectFit::Contain,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
                measured(picture(
                    &fine,
                    (10., 60., 144., 64.),
                    ObjectFit::Fill,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
                measured(picture(
                    &photo,
                    (165., 75., 33.6, 22.4),
                    ObjectFit::Fill,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
                measured(picture(
                    &photo,
                    (210.3, 75.6, 141.1, 47.3),
                    ObjectFit::Fill,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                )),
            ],
        ),
        build(
            "images_position",
            "images",
            (380., 100.),
            MIST,
            [
                (ObjectFit::None, (0., 0.), "0% 0%"),
                (ObjectFit::None, (1., 1.), "100% 100%"),
                (ObjectFit::Cover, (0., 0.), "0% 0%"),
                (ObjectFit::Cover, (1., 0.5), "100% 50%"),
                (ObjectFit::Contain, (0., 1.), "0% 100%"),
                (ObjectFit::Contain, (0.25, 0.75), "25% 75%"),
                (ObjectFit::None, (0.33, 0.66), "33% 66%"),
            ]
            .into_iter()
            .enumerate()
            .map(|(k, (fit, (x, y), at))| {
                measured(picture(
                    &photo,
                    (8. + 53. * k as f32, 15.5, 45., 70.),
                    fit,
                    |v| v.bg(PAPER).object_position(x, y),
                    &format!("background:#fff;object-position:{at}"),
                ))
            })
            .collect(),
        ),
        build(
            "images_fit_rounded",
            "images",
            (450., 120.),
            MIST,
            vec![
                // Contained in a box rounded so far that its corners cut
                // into the picture's band.
                measured(picture(
                    &photo,
                    (10., 10., 70., 100.),
                    ObjectFit::Contain,
                    |v| v.rounded(35.),
                    "border-radius:35px",
                )),
                // Contained over the box's own ground, rounded.
                measured(picture(
                    &photo,
                    (90., 10., 80., 100.),
                    ObjectFit::Contain,
                    |v| v.bg(AMBER).rounded(16.),
                    &format!("background:{};border-radius:16px", css(AMBER)),
                )),
                // Unscaled and larger than its box: its corners cut it.
                measured(picture(
                    &photo,
                    (180., 25.5, 60., 50.),
                    ObjectFit::None,
                    |v| v.rounded(24.),
                    "border-radius:24px",
                )),
                // Covering, from its top-left corner.
                measured(picture(
                    &photo,
                    (250., 10., 60., 100.),
                    ObjectFit::Cover,
                    |v| v.rounded(30.).object_position(0., 0.),
                    "border-radius:30px;object-position:0% 0%",
                )),
                // Bordered: the picture inside the border, under its inner
                // corners.
                measured(picture(
                    &photo,
                    (320., 10., 70., 70.),
                    ObjectFit::ScaleDown,
                    |v| {
                        v.bg(PAPER).rounded(18.).border_color(BLUE).border_edges(
                            zgx::scene::Insets {
                                top: 4.,
                                right: 4.,
                                bottom: 4.,
                                left: 4.,
                            },
                        )
                    },
                    &format!(
                        "box-sizing:border-box;background:#fff;border-radius:18px;border:4px solid {}",
                        css(BLUE)
                    ),
                )),
                // A circle at fractions of a point.
                measured(picture(
                    &photo,
                    (400.5, 70.25, 40., 40.),
                    ObjectFit::Cover,
                    |v| v.rounded(20.),
                    "border-radius:50%",
                )),
            ],
        ),
        build(
            "images_smoothing",
            "images",
            (400., 200.),
            PAPER,
            vec![
                measured(picture(
                    &fine,
                    (10., 10., 88.8, 59.2),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &fine,
                    (110., 10., 170.4, 113.6),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &fine,
                    (10., 80., 52.8, 35.2),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &photo,
                    (290., 10., 124.8, 83.2),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &photo,
                    (290.5, 100.25, 41.3, 27.5),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &sprite,
                    (10., 130., 15.6, 15.6),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &sprite,
                    (40., 130., 50.4, 50.4),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
                measured(picture(
                    &glow,
                    (110., 130., 62.4, 62.4),
                    ObjectFit::Fill,
                    |v| v,
                    "",
                )),
            ],
        ),
        build("blur_edges", "blur", (320., 150.), PAPER, {
            let mut items = vec![
                // A blur reaching past the scene's edge, and into the next box.
                unmeasured({
                    let (v, h) = rect(-10., 10., 60., 50., BLUE, 0.);
                    (v.filter_blur(6.), styled(&h, "filter:blur(6px)"))
                }),
                unmeasured({
                    let (v, h) = rect(70., 10., 40., 40., RED, 20.);
                    (v.filter_blur(12.), styled(&h, "filter:blur(12px)"))
                }),
                unmeasured({
                    let (v, h) = words(130., 12., 180., "Blurred words", 18., 600, 22., INK);
                    (v.filter_blur(1.5), styled(&h, "filter:blur(1.5px)"))
                }),
            ];
            // A blurred child of a rounded clip: cut by the clip, not spread past it.
            items.push(measured(holder(
                (20., 75., 120., 65.),
                |v| v.bg(MIST).rounded(16.).overflow_hidden(),
                &format!(
                    "background:{};border-radius:16px;overflow:hidden",
                    css(MIST)
                ),
                vec![{
                    let (v, h) = rect(-15., 20., 80., 60., GREEN, 0.);
                    (v.filter_blur(8.), styled(&h, "filter:blur(8px)"))
                }],
            )));
            // Frosted glass against the scene's edge, over stripes.
            for k in 0..6 {
                items.push(unmeasured(rect(
                    160. + 28. * k as f32,
                    70.,
                    14.,
                    80.,
                    [RED, AMBER, GREEN, BLUE, INK, RED][k],
                    0.,
                )));
            }
            items.push(measured(holder(
                (230., 90., 90., 60.),
                |v| v.bg(Color(255, 255, 255, 90)).backdrop_blur(8.),
                &format!(
                    "background:{};backdrop-filter:blur(8px)",
                    css(Color(255, 255, 255, 90))
                ),
                vec![],
            )));
            items
        }),
    ]
}
