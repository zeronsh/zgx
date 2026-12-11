//! CSS's `transform` as one string (each function, in 2D and 3D),
//! `transform-origin` with keywords and lengths, and the individual
//! `translate`, `rotate` and `scale` (`css_transform` and the like),
//! against Chrome's; and each interpolated between two values, against
//! Chrome's animation of them paused there.
use super::{PAPER, Scene, css, placed, scene};
use zgx::compose::prelude::*;
use zgx::scene::Color;

const GROUND: Color = Color(241, 245, 249, 255);
/// A box's quarters, so its turn, mirror and skew show.
const QUARTERS: [Color; 4] = [
    Color(37, 99, 235, 255),
    Color(234, 179, 8, 255),
    Color(22, 163, 74, 255),
    Color(24, 24, 27, 255),
];

/// What a box is styled with: each of CSS's properties, as written.
#[derive(Default, Clone, Copy)]
struct Moved {
    transform: Option<&'static str>,
    origin: Option<&'static str>,
    translate: Option<&'static str>,
    rotate: Option<&'static str>,
    scale: Option<&'static str>,
    /// A property, `t` of the way between two of its values.
    between: Option<(&'static str, &'static str, &'static str, f32)>,
}
fn transform(css: &'static str) -> Moved {
    Moved {
        transform: Some(css),
        ..Moved::default()
    }
}

/// A cell `index` of a 4 by 3 grid, each 90 by 80, holding a 60 by 40 box
/// of four quarters 15 in and 20 down, moved as `moved` says.
fn cell(index: usize, moved: Moved) -> (View, String) {
    let (x, y) = (
        (index % 4) as f32 * 90. + 0.,
        (index / 4) as f32 * 80. + 10.,
    );
    let (v, s) = placed(x, y, 90., 80.);
    let mut boxed = div().absolute().left(15.).top(20.).w(60.).h(40.).flex_col();
    let mut style =
        "position:absolute;left:15px;top:20px;width:60px;height:40px;display:flex;flex-direction:column"
            .to_string();
    if let Some(t) = moved.transform {
        boxed = boxed.css_transform(t);
        style.push_str(&format!(";transform:{t}"));
    }
    if let Some(o) = moved.origin {
        boxed = boxed.css_transform_origin(o);
        style.push_str(&format!(";transform-origin:{o}"));
    }
    if let Some(t) = moved.translate {
        boxed = boxed.css_translate(t);
        style.push_str(&format!(";translate:{t}"));
    }
    if let Some(r) = moved.rotate {
        boxed = boxed.css_rotate(r);
        style.push_str(&format!(";rotate:{r}"));
    }
    if let Some(sc) = moved.scale {
        boxed = boxed.css_scale(sc);
        style.push_str(&format!(";scale:{sc}"));
    }
    let mut sheet = String::new();
    if let Some((property, from, to, t)) = moved.between {
        let parts = zgx::css_transform::interpolate_property(property, from, to, t).unwrap();
        boxed = boxed.css_transform_parts(&parts);
        style.push_str(&format!(";animation:between{index} 1s linear -{t}s paused"));
        sheet = format!(
            "<style>@keyframes between{index} {{ from {{ {property}:{from} }} to {{ {property}:{to} }} }}</style>"
        );
    }
    let mut inner = String::new();
    for row in QUARTERS.chunks(2) {
        let mut line = div().w(60.).h(20.).flex_row();
        inner.push_str(
            "<div style=\"width:60px;height:20px;flex:none;display:flex;flex-direction:row\">",
        );
        for &c in row {
            line = line.child(div().w(30.).h(20.).bg(c));
            inner.push_str(&format!(
                "<div style=\"width:30px;height:20px;flex:none;background:{}\"></div>",
                css(c)
            ));
        }
        inner.push_str("</div>");
        boxed = boxed.child(line);
    }
    (
        v.bg(GROUND).child(boxed),
        format!(
            "<div style=\"{s}background:{}\">{sheet}<div style=\"{style}\">{inner}</div></div>",
            css(GROUND)
        ),
    )
}

fn grid(name: &'static str, cells: Vec<Moved>) -> Scene {
    scene(
        name,
        "transforms",
        (360., 250.),
        PAPER,
        cells
            .into_iter()
            .enumerate()
            .map(|(i, m)| cell(i, m))
            .collect(),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let with_origin = |t: &'static str, o: &'static str| Moved {
        transform: Some(t),
        origin: Some(o),
        ..Moved::default()
    };
    let between = |property, from, to, t| Moved {
        between: Some((property, from, to, t)),
        ..Moved::default()
    };
    vec![
        grid(
            "css_transform_between",
            vec![
                between(
                    "transform",
                    "translate(10px) rotate(0deg)",
                    "translate(-10px) scale(0.6)",
                    0.5,
                ),
                between("transform", "rotate(0deg)", "rotate(270deg)", 0.5),
                between(
                    "transform",
                    "none",
                    "translate(10px, 5px) scale(0.7) rotate(90deg)",
                    0.5,
                ),
                between("transform", "rotateX(60deg)", "rotateY(60deg)", 0.5),
                between(
                    "transform",
                    "skew(10deg) scale(0.8)",
                    "scale(1.1) skew(-20deg)",
                    0.4,
                ),
                between(
                    "transform",
                    "perspective(200px) rotateY(0deg)",
                    "perspective(400px) rotateY(50deg)",
                    0.5,
                ),
                // A matrix part with a percentage: made at the box's size.
                between(
                    "transform",
                    "translate(10px, 20%)",
                    "rotate(45deg) translate(50%)",
                    0.5,
                ),
                between("translate", "10px", "-20% 8px", 0.5),
                between("rotate", "x 70deg", "y 70deg", 0.5),
                between("scale", "none", "0.6 1.2", 0.3),
                Moved {
                    transform: Some("rotate(30deg)"),
                    between: Some(("transform-origin", "left top", "right bottom", 0.5)),
                    ..Moved::default()
                },
                between(
                    "transform",
                    "rotate(-30deg) scale(1.2)",
                    "rotate(30deg) scale(0.8)",
                    0.75,
                ),
            ],
        ),
        grid(
            "css_transform_2d",
            vec![
                transform("translate(10px, -6px)"),
                transform("translateX(-8px) translateY(5px)"),
                transform("scale(0.6)"),
                transform("scale(1.3, 0.7)"),
                transform("rotate(30deg)"),
                transform("rotate(-0.15turn)"),
                transform("skew(20deg, 10deg)"),
                transform("skewX(-25deg)"),
                transform("skewY(15deg)"),
                transform("matrix(0.9, 0.3, -0.2, 0.8, 4, 6)"),
                transform("translate(20%, 25%) rotate(15deg)"),
                transform("rotate(45deg) scale(0.7) translateX(10px)"),
            ],
        ),
        grid(
            "css_transform_origin",
            vec![
                with_origin("rotate(25deg)", "left top"),
                with_origin("rotate(25deg)", "right bottom"),
                with_origin("rotate(25deg)", "center"),
                with_origin("rotate(25deg)", "20px 10px"),
                with_origin("rotate(25deg)", "100% 0"),
                with_origin("rotate(25deg)", "top right"),
                with_origin("rotate(25deg)", "bottom"),
                with_origin("rotate(25deg)", "30% 70%"),
                with_origin("scale(0.6)", "left"),
                with_origin("scale(0.6)", "right top"),
                with_origin("scale(0.6)", "10px 30px"),
                with_origin("skewX(20deg)", "center bottom"),
            ],
        ),
        grid(
            "css_transform_individual",
            vec![
                Moved {
                    translate: Some("10px 5px"),
                    ..Moved::default()
                },
                Moved {
                    translate: Some("-20% 0"),
                    ..Moved::default()
                },
                Moved {
                    rotate: Some("30deg"),
                    ..Moved::default()
                },
                Moved {
                    rotate: Some("z -20deg"),
                    ..Moved::default()
                },
                Moved {
                    rotate: Some("x 50deg"),
                    ..Moved::default()
                },
                Moved {
                    rotate: Some("1 1 0 50deg"),
                    ..Moved::default()
                },
                Moved {
                    scale: Some("0.7"),
                    ..Moved::default()
                },
                Moved {
                    scale: Some("1.2 0.6"),
                    ..Moved::default()
                },
                Moved {
                    translate: Some("10px 0"),
                    rotate: Some("30deg"),
                    scale: Some("0.8"),
                    ..Moved::default()
                },
                Moved {
                    transform: Some("translateX(15px)"),
                    rotate: Some("20deg"),
                    ..Moved::default()
                },
                Moved {
                    transform: Some("rotate(30deg)"),
                    scale: Some("1.3 1"),
                    origin: Some("left top"),
                    ..Moved::default()
                },
                Moved {
                    transform: Some("skewX(15deg)"),
                    translate: Some("0 10%"),
                    rotate: Some("-15deg"),
                    ..Moved::default()
                },
            ],
        ),
        grid(
            "css_transform_3d",
            vec![
                transform("perspective(200px) rotateY(50deg)"),
                transform("perspective(150px) rotateX(-40deg)"),
                transform("rotate3d(1, 1, 0, 50deg)"),
                transform("perspective(300px) rotate3d(1, -1, 0.5, 60deg)"),
                transform("perspective(200px) translateZ(40px)"),
                transform("perspective(200px) translateZ(-60px)"),
                transform("scale3d(1.2, 0.8, 2)"),
                transform(
                    "matrix3d(0.7071, 0, -0.7071, 0.0028, 0, 1, 0, 0, 0.7071, 0, 0.7071, -0.0028, 0, 0, 0, 1)",
                ),
                with_origin("perspective(250px) rotateY(30deg)", "left center"),
                transform("rotateX(60deg)"),
                transform("perspective(none) rotateY(40deg)"),
                transform("perspective(200px) translate3d(10px, 5px, 30px) rotateZ(10deg)"),
            ],
        ),
    ]
}
