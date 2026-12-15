//! Tilted children seen from their parent's perspective (CSS's
//! `perspective` and `perspective-origin`, `child_perspective`) and hidden
//! back faces (`backface-visibility`), against Chrome's.
use super::{PAPER, Scene, css, placed, scene};
use zgx::compose::prelude::*;
use zgx::scene::Color;

const GROUND: Color = Color(241, 245, 249, 255);
/// A card's two halves, so its turn shows which way it faces.
const HALVES: [Color; 2] = [Color(37, 99, 235, 255), Color(234, 179, 8, 255)];

/// A card `size` square, blue on the left and gold on the right, tilted by
/// `tilt` (degrees about x, then about y), its back hidden or not.
fn card(size: f32, tilt: (f32, f32), hidden: bool) -> (View, String) {
    let half = size / 2.;
    let mut view = div().w(size).h(size).flex_row();
    let mut html = format!(
        "<div style=\"width:{size}px;height:{size}px;flex:none;display:flex;flex-direction:row;transform:rotateX({}deg) rotateY({}deg)",
        tilt.0, tilt.1
    );
    if tilt.0 != 0. {
        view = view.rotate_x(tilt.0.to_radians());
    }
    if tilt.1 != 0. {
        view = view.rotate_y(tilt.1.to_radians());
    }
    if hidden {
        view = view.backface_hidden(true);
        html.push_str(";backface-visibility:hidden");
    }
    html.push_str("\">");
    for c in HALVES {
        view = view.child(div().w(half).h(size).bg(c));
        html.push_str(&format!(
            "<div style=\"width:{half}px;height:{size}px;flex:none;background:{}\"></div>",
            css(c)
        ));
    }
    html.push_str("</div>");
    (view, html)
}

/// A row of `cards` in a box at (`x`, `y`), `w` by `h`, 10 points in and
/// 18 apart, seen from `distance` away looking from `origin` (none: no
/// perspective).
fn row(
    (x, y, w, h): (f32, f32, f32, f32),
    perspective: Option<(f32, (f32, f32))>,
    cards: Vec<(View, String)>,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let mut view = v.bg(GROUND).flex_row().gap(18.).p(10.);
    let mut html = format!(
        "<div style=\"{s}background:{};display:flex;flex-direction:row;gap:18px;padding:10px",
        css(GROUND)
    );
    if let Some((distance, (ox, oy))) = perspective {
        view = view.child_perspective(distance).perspective_origin(ox, oy);
        html.push_str(&format!(
            ";perspective:{distance}px;perspective-origin:{}% {}%",
            ox * 100.,
            oy * 100.
        ));
    }
    html.push_str("\">");
    for (card, card_html) in cards {
        view = view.child(card);
        html.push_str(&card_html);
    }
    html.push_str("</div>");
    (view, html)
}

pub(super) fn scenes() -> Vec<Scene> {
    let centre = (0.5, 0.5);
    vec![
        scene(
            "perspective_children",
            "transforms",
            (360., 250.),
            PAPER,
            vec![
                // Alike, each turned to the eye as it sits in the row.
                row(
                    (10., 10., 340., 110.),
                    Some((300., centre)),
                    (0..4).map(|_| card(66., (0., 40.), false)).collect(),
                ),
                // Seen from the top left, tipped back about x.
                row(
                    (10., 130., 340., 110.),
                    Some((240., (0., 0.))),
                    vec![
                        card(66., (45., 0.), false),
                        card(66., (-35., 0.), false),
                        card(66., (30., 30.), false),
                        card(66., (0., -50.), false),
                    ],
                ),
            ],
        ),
        scene(
            "backface_hidden",
            "transforms",
            (360., 250.),
            PAPER,
            vec![
                // Turned past a quarter: the hidden ones show nothing.
                row(
                    (10., 10., 340., 110.),
                    Some((400., centre)),
                    vec![
                        card(66., (0., 150.), true),
                        card(66., (0., 150.), false),
                        card(66., (0., 30.), true),
                        card(66., (120., 0.), true),
                    ],
                ),
                // A side seen by the parent's perspective, not the card's
                // own: turned 80 degrees, the left card's back faces the
                // eye from where it sits; without a perspective, none does.
                row(
                    (10., 130., 340., 110.),
                    Some((150., (1., 0.5))),
                    vec![
                        card(66., (0., 80.), true),
                        card(66., (0., -80.), true),
                        card(66., (0., 100.), true),
                        card(66., (0., -100.), false),
                    ],
                ),
            ],
        ),
    ]
}

/// A face of `solid_box`: its colour, its turn about y in degrees, whether
/// its back is hidden, and its box (x, y, width, height).
type Face = (Color, f32, bool, (f32, f32, f32, f32));
/// A `w` by `h` box turned `tilt` (degrees about x, then y), keeping its
/// `faces` in 3D or not: each face a `color` box filling it, turned `turn`
/// degrees about y, its back hidden or not.
fn solid_box(
    (w, h): (f32, f32),
    tilt: (f32, f32),
    preserve: bool,
    faces: &[Face],
) -> (View, String) {
    let mut view = div().w(w).h(h).shrink_0();
    let mut html = format!(
        "<div style=\"position:relative;width:{w}px;height:{h}px;flex:none;transform:rotateX({}deg) rotateY({}deg)",
        tilt.0, tilt.1
    );
    if tilt.0 != 0. {
        view = view.rotate_x(tilt.0.to_radians());
    }
    if tilt.1 != 0. {
        view = view.rotate_y(tilt.1.to_radians());
    }
    if preserve {
        view = view.preserve_3d(true);
        html.push_str(";transform-style:preserve-3d");
    }
    html.push_str("\">");
    for &(color, turn, hidden, (x, y, fw, fh)) in faces {
        let mut face = div().absolute().left(x).top(y).w(fw).h(fh).bg(color);
        let mut style = format!(
            "position:absolute;left:{x}px;top:{y}px;width:{fw}px;height:{fh}px;background:{};transform:rotateY({turn}deg)",
            css(color)
        );
        if turn != 0. {
            face = face.rotate_y(turn.to_radians());
        }
        if hidden {
            face = face.backface_hidden(true);
            style.push_str(";backface-visibility:hidden");
        }
        view = view.child(face);
        html.push_str(&format!("<div style=\"{style}\"></div>"));
    }
    html.push_str("</div>");
    (view, html)
}

pub(super) fn preserve_scenes() -> Vec<Scene> {
    let centre = (0.5, 0.5);
    let [blue, gold] = HALVES;
    // Two faces back to back, each hiding its back: a card that flips.
    let card = |turn: f32| {
        solid_box(
            (90., 70.),
            (0., turn),
            true,
            &[
                (blue, 0., true, (0., 0., 90., 70.)),
                (gold, 180., true, (0., 0., 90., 70.)),
            ],
        )
    };
    // A card standing out of its tipped parent: drawn on it, or in 3D.
    let standing = |preserve: bool| {
        solid_box(
            (120., 80.),
            (50., 0.),
            preserve,
            &[
                (GROUND_DARK, 0., false, (0., 0., 120., 80.)),
                (blue, 60., false, (30., 15., 60., 50.)),
            ],
        )
    };
    vec![scene(
        "preserve_3d",
        "transforms",
        (360., 250.),
        PAPER,
        vec![
            row(
                (10., 10., 340., 110.),
                Some((400., centre)),
                vec![card(30.), card(100.), card(160.)],
            ),
            row(
                (10., 130., 340., 110.),
                Some((300., centre)),
                vec![standing(false), standing(true)],
            ),
        ],
    )]
}

const GROUND_DARK: Color = Color(148, 163, 184, 255);
