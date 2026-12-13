//! CSS's `clip-path` (`css_clip_path`), against Chrome's.
use super::{PAPER, Scene, css, placed, scene};
use zgx::compose::prelude::*;
use zgx::decoration::CssClipPath;
use zgx::scene::{BoxShadow, Color, Transform};

/// Red, green, blue and gold, for a clip's edge to cross.
const STRIPES: [Color; 4] = [
    Color(220, 38, 38, 255),
    Color(22, 163, 74, 255),
    Color(37, 99, 235, 255),
    Color(234, 179, 8, 255),
];

/// Four stripes filling a box `w` by `h` at (`x`, `y`), clipped by `clip`.
fn striped((x, y, w, h): (f32, f32, f32, f32), clip: &str) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let parsed = CssClipPath::parse(clip).unwrap_or_else(|| panic!("{clip} reads"));
    let stripe = w / 4.;
    let mut view = v.flex_row().css_clip_path(parsed);
    let mut html = format!("<div style=\"{s}display:flex;flex-direction:row;clip-path:{clip}\">");
    for c in STRIPES {
        view = view.child(div().w(stripe).h(h).bg(c));
        html.push_str(&format!(
            "<div style=\"width:{stripe}px;height:{h}px;flex:none;background:{}\"></div>",
            css(c)
        ));
    }
    html.push_str("</div>");
    (view, html)
}
/// A box with an 8-point slate border, 10 points of padding and corners of
/// 18, its content box filled gold, clipped by `clip`.
fn boxed(x: f32, y: f32, clip: &str) -> (View, String) {
    let (v, s) = placed(x, y, 96., 76.);
    let parsed = CssClipPath::parse(clip).unwrap_or_else(|| panic!("{clip} reads"));
    let (border, fill, gold) = (
        Color(100, 116, 139, 255),
        Color(219, 234, 254, 255),
        Color(234, 179, 8, 255),
    );
    (
        v.bg(fill)
            .border(8.)
            .border_color(border)
            .rounded(18.)
            .p(10.)
            .css_clip_path(parsed)
            .child(div().w(60.).h(40.).bg(gold)),
        format!(
            "<div style=\"{s}background:{};border:8px solid {};border-radius:18px;padding:10px;clip-path:{clip}\">\
             <div style=\"width:60px;height:40px;background:{}\"></div></div>",
            css(fill),
            css(border),
            css(gold)
        ),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let shapes = [
        "circle(40% at 50% 50%)",
        "ellipse(45% 35% at 40% 50%)",
        "polygon(50% 0, 100% 100%, 0 100%)",
        "inset(10px 20px round 12px 4px)",
        "path('M10 5 L70 10 Q80 40 50 55 C30 60 0 40 10 5 Z')",
        "polygon(evenodd, 40px 0, 64px 60px, 4px 22px, 76px 22px, 16px 60px)",
        "circle(closest-side at 30% 40%)",
        "ellipse(farthest-side closest-side at left top)",
    ];
    let boxes = [
        "padding-box",
        "content-box",
        "circle(50%) content-box",
        "border-box",
        "inset(0 round 24px) padding-box",
        "ellipse(50% 50%) padding-box",
    ];
    vec![
        scene(
            "clip_shapes",
            "clips",
            (380., 160.),
            PAPER,
            shapes
                .iter()
                .enumerate()
                .map(|(i, clip)| {
                    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
                    striped((10. + col * 92., 10. + row * 74., 80., 64.), clip)
                })
                .collect(),
        ),
        scene(
            "clip_boxes",
            "clips",
            (340., 190.),
            PAPER,
            boxes
                .iter()
                .enumerate()
                .map(|(i, clip)| {
                    let (col, row) = ((i % 3) as f32, (i / 3) as f32);
                    boxed(10. + col * 110., 10. + row * 90., clip)
                })
                .collect(),
        ),
        scene(
            "clip_past_the_box",
            "clips",
            (240., 130.),
            PAPER,
            vec![{
                // A shadow outside the box, kept where the circle reaches
                // past it.
                let (v, s) = placed(70., 35., 100., 60.);
                let blue = Color(37, 99, 235, 255);
                let shadow = Color(0, 0, 0, 115);
                let clip = "circle(70% at 50% 50%)";
                (
                    v.bg(blue)
                        .shadow(BoxShadow {
                            color: shadow,
                            offset: Transform { x: 12., y: 12. },
                            blur_radius: 0.,
                            spread: 0.,
                        })
                        .css_clip_path(CssClipPath::parse(clip).unwrap()),
                    format!(
                        "<div style=\"{s}background:{};box-shadow:12px 12px 0 0 {};clip-path:{clip}\"></div>",
                        css(blue),
                        css(shadow)
                    ),
                )
            }],
        ),
    ]
}
