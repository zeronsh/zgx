//! Motion scenes: frames of animations, each box at the values Chrome's
//! computed style holds at a moment of a 1000 ms Web Animation (sampled by
//! scripts/parity/motion.html, which zgx's anime.animate and ui.tween match
//! per value in crates/zgx-script/tests/motion_parity.rs): translated,
//! scaled and rotated about its centre, faded, and its colour and width
//! between two. What is left to compare is how the frame is drawn.
use super::{PAPER, Scene, css};
use zgx::compose::prelude::*;
use zgx::scene::Color;

/// A frame: opacity, x, scale, rotation (degrees), colour, width, and the
/// alpha of a blue fading in.
type Frame = (f32, f32, f32, f32, Color, f32, u8);

/// `ease` at 150 and 350 ms, `ease-in-out` half way, and an overshooting
/// `cubic-bezier(0.34, 1.56, 0.64, 1)` at 450 ms.
const FRAMES: [Frame; 4] = [
    (
        0.348365,
        37.0913,
        0.685457,
        16.6911,
        Color(208, 0, 47, 255),
        118.531,
        47,
    ),
    (
        0.683836,
        120.959,
        1.10479,
        54.4315,
        Color(101, 0, 154, 255),
        160.469,
        154,
    ),
    (0.6, 100., 1., 45., Color(128, 0, 128, 255), 150., 128),
    (
        1.,
        213.184,
        1.56592,
        95.9328,
        Color(0, 0, 255, 255),
        206.578,
        255,
    ),
];

pub(super) fn scenes() -> Vec<Scene> {
    let (width, height) = (520., 440.);
    let mut view = div().w(width).h(height).bg(PAPER);
    let mut html = String::new();
    for (row, &(opacity, x, scale, rotate, fill, w, wash)) in FRAMES.iter().enumerate() {
        let top = 30. + row as f32 * 105.;
        view = view
            .child(
                div()
                    .absolute()
                    .left(30.)
                    .top(top)
                    .w(w)
                    .h(40.)
                    .bg(fill)
                    .opacity(opacity)
                    .translate(x, 0.)
                    .scale(scale)
                    .rotate(rotate.to_radians()),
            )
            .child(
                div()
                    .absolute()
                    .left(440.)
                    .top(top)
                    .w(60.)
                    .h(40.)
                    .bg(Color(0, 0, 255, wash)),
            );
        html.push_str(&format!(
            "<div style=\"position:absolute;left:30px;top:{top}px;width:{w}px;height:40px;background:{};opacity:{opacity};translate:{x}px;scale:{scale};rotate:{rotate}deg\"></div>\
             <div style=\"position:absolute;left:440px;top:{top}px;width:60px;height:40px;background:{}\"></div>",
            css(fill),
            css(Color(0, 0, 255, wash)),
        ));
    }
    vec![Scene {
        name: "motion_frames",
        category: "motion",
        width,
        height,
        ground: PAPER,
        view,
        html,
        // Chrome's boxes are where transforms take them, zgx's where layout
        // put them: compared by pixels alone.
        ids: Vec::new(),
        after_mount: None,
    }]
}
