//! Text decoration and outlines: underlines, line-throughs and their
//! styles, letter spacing, truncation, and outlines with their offsets,
//! radii and styles (category "decoration").
use super::{INK, PAPER, Scene, css, placed, scene};
use zgx::compose::prelude::*;
use zgx::decoration::Corners;
use zgx::rich_text::LineStyle;
use zgx::scene::Color;

const RED: Color = Color(220, 38, 38, 255);
const BLUE: Color = super::BLUE;
const GREY: Color = Color(243, 244, 246, 255);
/// Text without descenders: an underline meets no glyph, skipping ink or not.
const PLAIN: &str = "Retained views laid out once";
/// Text whose descenders cross an underline, which Chrome skips (`text-decoration-skip-ink: auto`).
const DESCENDING: &str = "Typography, jumping quickly";

/// Plain text at (`x`, `y`), `w` wide, Geist at `size`, styled further by
/// `view` in zgx and `extra` in CSS.
fn styled(
    (x, y, w): (f32, f32, f32),
    value: &str,
    size: f32,
    color: Color,
    view: impl FnOnce(View) -> View,
    extra: &str,
) -> (View, String) {
    let v = text(value)
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .text_wrap(true)
        .font_family("Geist")
        .text_size(size)
        .text_color(color);
    (
        view(v),
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{w}px;font:400 {size}px Geist;color:{};{extra}\">{value}</div>",
            css(color)
        ),
    )
}

/// A span's line: in zgx a `Decoration`, in CSS its `text-decoration`.
struct Line {
    strike: bool,
    thickness: f32,
    style: LineStyle,
    color: Option<Color>,
}
fn line(strike: bool, thickness: f32, style: LineStyle) -> Line {
    Line {
        strike,
        thickness,
        style,
        color: None,
    }
}

/// Rich text of one span decorated by `l`, Geist at `size`.
fn decorated((x, y, w): (f32, f32, f32), value: &str, size: f32, l: Line) -> (View, String) {
    let mut d = Decoration::new(l.thickness).line(l.style);
    if let Some(c) = l.color {
        d = d.color(c);
    }
    let span = text_span(value.to_string());
    let span = if l.strike {
        span.strikethrough(d)
    } else {
        span.underline(d)
    };
    let view: View = rich_text()
        .child(span)
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .text_wrap(true)
        .font_family("Geist")
        .text_size(size)
        .text_color(INK)
        .into();
    let style = match l.style {
        LineStyle::Solid => "solid",
        LineStyle::Double => "double",
        LineStyle::Dotted => "dotted",
        LineStyle::Dashed => "dashed",
        LineStyle::Wavy => "wavy",
        _ => unreachable!(),
    };
    let color = l.color.map_or(String::new(), |c| format!(" {}", css(c)));
    (
        view,
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{w}px;font:400 {size}px Geist;color:{}\"><span style=\"text-decoration:{} {style}{color};text-decoration-thickness:{}px\">{value}</span></div>",
            css(INK),
            if l.strike {
                "line-through"
            } else {
                "underline"
            },
            l.thickness
        ),
    )
}

/// A grey box `w` by `h` rounded `radius`, outlined `width` of `color` at
/// `offset`, drawn `style`.
#[allow(clippy::too_many_arguments)]
fn outlined(
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    width: f32,
    offset: f32,
    color: Color,
    style: BorderStyle,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let css_style = match style {
        BorderStyle::Solid => "solid",
        BorderStyle::Dashed { length: 0., .. } => "dotted",
        _ => "dashed",
    };
    (
        v.bg(Color(229, 231, 235, 255))
            .rounded(radius)
            .outline(width, color)
            .outline_offset(offset)
            .outline_style(style),
        format!(
            "<div style=\"{s}background:{};border-radius:{radius}px;outline:{width}px {css_style} {};outline-offset:{offset}px\"></div>",
            css(Color(229, 231, 235, 255)),
            css(color)
        ),
    )
}
/// CSS's dashes for a line `width` wide (Blink's `DashLengthRatio` and
/// `DashGapRatio`): three widths on and two off, two and one from 3 wide.
fn css_dashes(width: f32) -> BorderStyle {
    let (on, off) = if width >= 3. { (2., 1.) } else { (3., 2.) };
    BorderStyle::Dashed {
        length: on * width,
        gap: off * width,
    }
}

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        // `text-decoration: underline` as the font and size set it.
        scene(
            "underline_auto",
            "decoration",
            (340., 170.),
            PAPER,
            [(10., 12.), (32., 14.), (58., 16.), (86., 20.), (120., 28.)]
                .into_iter()
                .map(|(y, size)| {
                    styled(
                        (10., y, 320.),
                        PLAIN,
                        size,
                        INK,
                        |v| v.text_underline(true),
                        "text-decoration:underline",
                    )
                })
                .collect(),
        ),
        scene(
            "underline_offset",
            "decoration",
            (340., 120.),
            PAPER,
            [(10., 1.), (40., 3.), (74., 6.)]
                .into_iter()
                .map(|(y, offset)| {
                    styled(
                        (10., y, 320.),
                        PLAIN,
                        16.,
                        BLUE,
                        |v| v.text_underline(true).underline_offset(offset),
                        &format!("text-decoration:underline;text-underline-offset:{offset}px"),
                    )
                })
                .collect(),
        ),
        // Descenders cross the underline: Chrome skips their ink.
        scene(
            "underline_skip_ink",
            "decoration",
            (340., 90.),
            PAPER,
            vec![
                styled(
                    (10., 10., 320.),
                    DESCENDING,
                    16.,
                    INK,
                    |v| v.text_underline(true),
                    "text-decoration:underline",
                ),
                styled(
                    (10., 40., 320.),
                    DESCENDING,
                    26.,
                    INK,
                    |v| v.text_underline(true),
                    "text-decoration:underline",
                ),
            ],
        ),
        scene(
            "line_through",
            "decoration",
            (340., 160.),
            PAPER,
            [
                (10., 13., 1.),
                (34., 16., 1.),
                (62., 24., 2.),
                (100., 32., 3.),
            ]
            .into_iter()
            .map(|(y, size, t)| {
                decorated((10., y, 320.), PLAIN, size, line(true, t, LineStyle::Solid))
            })
            .collect(),
        ),
        scene(
            "decoration_styles",
            "decoration",
            (340., 200.),
            PAPER,
            vec![
                decorated(
                    (10., 8., 320.),
                    PLAIN,
                    16.,
                    line(false, 1., LineStyle::Dotted),
                ),
                decorated(
                    (10., 34., 320.),
                    PLAIN,
                    16.,
                    line(false, 1., LineStyle::Dashed),
                ),
                decorated(
                    (10., 60., 320.),
                    PLAIN,
                    16.,
                    line(false, 1., LineStyle::Wavy),
                ),
                decorated(
                    (10., 88., 320.),
                    PLAIN,
                    16.,
                    line(false, 1., LineStyle::Double),
                ),
                decorated(
                    (10., 116., 320.),
                    PLAIN,
                    16.,
                    line(false, 3., LineStyle::Dotted),
                ),
                decorated(
                    (10., 144., 320.),
                    PLAIN,
                    16.,
                    line(false, 2., LineStyle::Dashed),
                ),
                decorated(
                    (10., 170., 320.),
                    PLAIN,
                    16.,
                    Line {
                        color: Some(RED),
                        ..line(false, 2., LineStyle::Wavy)
                    },
                ),
            ],
        ),
        scene(
            "decoration_color",
            "decoration",
            (340., 100.),
            PAPER,
            vec![
                decorated(
                    (10., 10., 320.),
                    PLAIN,
                    16.,
                    Line {
                        color: Some(RED),
                        ..line(false, 1., LineStyle::Solid)
                    },
                ),
                decorated(
                    (10., 36., 320.),
                    PLAIN,
                    16.,
                    Line {
                        color: Some(BLUE),
                        ..line(false, 2., LineStyle::Solid)
                    },
                ),
                decorated(
                    (10., 64., 320.),
                    PLAIN,
                    18.,
                    Line {
                        color: Some(RED),
                        ..line(true, 2., LineStyle::Solid)
                    },
                ),
            ],
        ),
        scene(
            "letter_spacing",
            "decoration",
            (400., 150.),
            PAPER,
            [
                (10., 13., 0.5),
                (32., 13., 1.),
                (54., 13., 2.),
                (76., 13., -0.5),
                (98., 16., 3.),
                (124., 11., 1.5),
            ]
            .into_iter()
            .map(|(y, size, spacing)| {
                styled(
                    (10., y, 380.),
                    PLAIN,
                    size,
                    INK,
                    |v| v.letter_spacing(spacing),
                    &format!("letter-spacing:{spacing}px"),
                )
            })
            .collect(),
        ),
        // Pixels only: the geometry would compare where each layout puts
        // the characters cut off, which neither draws (zgx's measures lay the
        // text out wrapped, Chrome's on one line past the box).
        {
            let mut cut = scene(
                "ellipsis",
                "decoration",
                (260., 130.),
                PAPER,
                vec![
                    styled(
                        (10., 10., 120.),
                        PLAIN,
                        14.,
                        INK,
                        |v| v.truncate(),
                        "white-space:nowrap;overflow:hidden;text-overflow:ellipsis",
                    ),
                    styled(
                        (10., 34., 200.),
                        super::PANGRAM,
                        13.,
                        BLUE,
                        |v| v.truncate(),
                        "white-space:nowrap;overflow:hidden;text-overflow:ellipsis",
                    ),
                    styled(
                        (10., 60., 160.),
                        super::PARAGRAPH,
                        14.,
                        INK,
                        |v| {
                            v.line_clamp(2)
                                .text_overflow(zgx::text_layout::TextOverflow::Ellipsis)
                        },
                        "display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden",
                    ),
                ],
            );
            cut.ids.clear();
            cut
        },
        scene(
            "outlines",
            "decoration",
            (300., 150.),
            GREY,
            vec![
                outlined((15., 15., 70., 40.), 0., 1., 0., INK, BorderStyle::Solid),
                outlined((115., 15., 70., 40.), 8., 2., 2., BLUE, BorderStyle::Solid),
                outlined((215., 15., 70., 40.), 6., 3., -3., RED, BorderStyle::Solid),
                outlined((20., 90., 80., 36.), 18., 2., 4., BLUE, BorderStyle::Solid),
                outlined((130., 90., 60., 40.), 0., 4., 1., INK, BorderStyle::Solid),
                outlined((220., 90., 60., 40.), 20., 1., 3., INK, BorderStyle::Solid),
            ],
        ),
        scene(
            "outline_styles",
            "decoration",
            (300., 150.),
            GREY,
            vec![
                outlined((15., 15., 70., 40.), 0., 2., 2., BLUE, css_dashes(2.)),
                outlined((115., 15., 70., 40.), 0., 2., 2., BLUE, BorderStyle::DOTTED),
                outlined((215., 15., 70., 40.), 8., 1., 2., INK, css_dashes(1.)),
                outlined((20., 90., 70., 40.), 0., 3., 3., RED, BorderStyle::DOTTED),
                outlined((120., 90., 70., 40.), 10., 3., 2., RED, css_dashes(3.)),
            ],
        ),
        // Uneven radii, the outline's grown alike by its offset and width.
        {
            let (v, s) = placed(30., 30., 120., 70.);
            let radii = Corners {
                top_left: 24.,
                top_right: 4.,
                bottom_right: 24.,
                bottom_left: 0.,
            };
            scene(
                "outline_radii",
                "decoration",
                (200., 130.),
                GREY,
                vec![(
                    v.bg(PAPER)
                        .rounded_corners(radii)
                        .outline(3., BLUE)
                        .outline_offset(3.),
                    format!(
                        "<div style=\"{s}background:#fff;border-radius:24px 4px 24px 0;outline:3px solid {};outline-offset:3px\"></div>",
                        css(BLUE)
                    ),
                )],
            )
        },
    ]
}
