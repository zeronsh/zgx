//! Views shown smaller than they are laid out (`scale` below 1), against
//! Chrome's: each rasterized at the scale it shows, its edges, borders and
//! text as sharp as drawn there.
use super::{INK, PAPER, Scene, css, placed, scene};
use zgx::compose::prelude::*;
use zgx::scene::Color;

const GROUND: Color = Color(241, 245, 249, 255);
const QUARTERS: [Color; 4] = [
    Color(37, 99, 235, 255),
    Color(234, 179, 8, 255),
    Color(22, 163, 74, 255),
    Color(24, 24, 27, 255),
];

/// A cell `index` of a 4 by 3 grid, each 90 by 80, holding a 60 by 40 box
/// 15 in and 20 down, scaled by `scale` (across, down) and turned `turn`
/// degrees about its centre: four quarters, or a bordered label.
fn cell(index: usize, scale: (f32, f32), turn: f32, label: bool) -> (View, String) {
    let (x, y) = ((index % 4) as f32 * 90., (index / 4) as f32 * 80. + 10.);
    let (v, s) = placed(x, y, 90., 80.);
    let mut boxed = div()
        .absolute()
        .left(15.)
        .top(20.)
        .w(60.)
        .h(40.)
        .scale_xy(scale.0, scale.1);
    let mut style = format!(
        "position:absolute;left:15px;top:20px;width:60px;height:40px;box-sizing:border-box;transform:rotate({turn}deg) scale({},{})",
        scale.0, scale.1
    );
    if turn != 0. {
        boxed = boxed.rotate(turn.to_radians());
    }
    let mut inner = String::new();
    if label {
        boxed = boxed
            .bg(PAPER)
            .border(2.)
            .border_color(QUARTERS[0])
            .rounded(6.)
            .child(
                text("Ag 42")
                    .absolute()
                    .left(8.)
                    .top(8.)
                    .font_family("Geist")
                    .font_weight(600)
                    .text_size(16.)
                    .text_color(INK),
            );
        style.push_str(&format!(
            ";background:{};border:2px solid {};border-radius:6px",
            css(PAPER),
            css(QUARTERS[0])
        ));
        inner.push_str(&format!(
            "<div style=\"position:absolute;left:8px;top:8px;font:600 16px/normal Geist;color:{};white-space:nowrap\">Ag 42</div>",
            css(INK)
        ));
    } else {
        boxed = boxed.flex_col();
        style.push_str(";display:flex;flex-direction:column");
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
    }
    (
        v.bg(GROUND).child(boxed),
        format!(
            "<div style=\"{s}background:{}\"><div style=\"{style}\">{inner}</div></div>",
            css(GROUND)
        ),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let cells: [((f32, f32), f32, bool); 12] = [
        ((0.9, 0.9), 0., false),
        ((0.8, 0.8), 0., false),
        ((0.7, 0.7), 0., false),
        ((0.6, 0.6), 0., false),
        ((0.5, 0.5), 0., false),
        ((0.75, 0.5), 0., false),
        ((0.9, 0.9), 0., true),
        ((0.7, 0.7), 0., true),
        ((0.55, 0.55), 0., true),
        ((0.8, 1.), 0., true),
        ((0.7, 0.7), 20., false),
        ((0.6, 0.6), 30., true),
    ];
    vec![scene(
        "scaled_down",
        "transforms",
        (360., 250.),
        PAPER,
        cells
            .into_iter()
            .enumerate()
            .map(|(i, (scale, turn, label))| cell(i, scale, turn, label))
            .collect(),
    )]
}
