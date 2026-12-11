//! Form control scenes: zgx's controls against Chrome's drawing of the same
//! HTML controls. Fields and buttons are styled alike in both (zgx's have
//! no look of their own). Checkboxes, radios and ranges are each side's
//! own design, a known difference (docs/validation.md), as is a select's.
use super::{INK, PAPER, Scene, css, scene};
use zgx::compose::prelude::*;
use zgx::scene::Color;
use zgx_components::SelectOption;

const GREY: Color = Color(161, 161, 170, 255);

/// A field at (`x`, `y`), 200 by 32, holding `value` or showing
/// `placeholder`, styled alike in both.
fn field(x: f32, y: f32, value: &'static str, placeholder: &'static str) -> (View, String) {
    (
        component(move |cx| {
            text_input("Field", cx.state(value.to_string()))
                .placeholder(placeholder)
                .absolute()
                .left(x)
                .top(y)
                .w(200.)
                .h(32.)
                .px(8.)
                .bg(PAPER)
                .border(1.)
                .border_color(GREY)
                .rounded(4.)
                .font_family("Geist")
                .text_size(14.)
                .text_color(INK)
        }),
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:200px;height:32px\"><input value=\"{value}\" placeholder=\"{placeholder}\" style=\"box-sizing:border-box;width:100%;height:100%;margin:0;padding:0 8px;background:#fff;border:1px solid {};border-radius:4px;outline:none;font:400 14px Geist;color:{}\"></div>",
            css(GREY),
            css(INK)
        ),
    )
}

/// A button at (`x`, `y`), `w` by 32, its label centred, styled alike.
fn push(x: f32, y: f32, w: f32, label: &'static str, fill: Color, ink: Color) -> (View, String) {
    (
        button()
            .absolute()
            .left(x)
            .top(y)
            .w(w)
            .h(32.)
            .bg(fill)
            .rounded(6.)
            .items_center()
            .justify_center()
            .child(
                text(label)
                    .font_family("Geist")
                    .text_size(14.)
                    .font_weight(500)
                    .text_color(ink),
            ),
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{w}px;height:32px\"><button style=\"box-sizing:border-box;width:100%;height:100%;margin:0;padding:0;border:0;border-radius:6px;background:{};color:{};font:500 14px Geist\">{label}</button></div>",
            css(fill),
            css(ink)
        ),
    )
}

/// The scene in zgx's light theme, as Chrome's page is light: a theme
/// scope, so it is the same natively and as DOM.
pub(super) fn light(scene: Scene) -> Scene {
    Scene {
        view: theme_scope(ThemeOverride::new().theme(zgx::theme::LIGHT), scene.view),
        ..scene
    }
}

pub(super) fn scenes() -> Vec<Scene> {
    let blue = Color(37, 99, 235, 255);
    vec![
        scene(
            "controls_fields",
            "controls",
            (240., 100.),
            PAPER,
            vec![
                field(10., 10., "Retained views", ""),
                field(10., 56., "", "Search messages"),
            ],
        ),
        scene(
            "controls_buttons",
            "controls",
            (260., 56.),
            PAPER,
            vec![
                push(10., 10., 80., "Save", blue, PAPER),
                push(100., 10., 150., "Cancel changes", Color(244, 244, 245, 255), INK),
            ],
        ),
        light(scene(
            "controls_toggles",
            "controls",
            (200., 40.),
            PAPER,
            vec![
                (
                    component(|cx| checkbox("", cx.state(false)))
                        .absolute()
                        .left(10.)
                        .top(10.),
                    "<div style=\"position:absolute;left:10px;top:10px\"><input type=checkbox style=\"margin:0\"></div>".into(),
                ),
                (
                    component(|cx| checkbox("", cx.state(true)))
                        .absolute()
                        .left(50.)
                        .top(10.),
                    "<div style=\"position:absolute;left:50px;top:10px\"><input type=checkbox checked style=\"margin:0\"></div>".into(),
                ),
                (
                    component(|cx| radio("", cx.state(0), 1))
                        .absolute()
                        .left(90.)
                        .top(10.),
                    "<div style=\"position:absolute;left:90px;top:10px\"><input type=radio style=\"margin:0\"></div>".into(),
                ),
                (
                    component(|cx| radio("", cx.state(1), 1))
                        .absolute()
                        .left(130.)
                        .top(10.),
                    "<div style=\"position:absolute;left:130px;top:10px\"><input type=radio checked style=\"margin:0\"></div>".into(),
                ),
            ],
        )),
        light(scene(
            "controls_select",
            "controls",
            (200., 52.),
            PAPER,
            vec![(
                component(|cx| {
                    zgx_components::select(
                        "Size",
                        cx.state("m".to_string()),
                        vec![
                            SelectOption::new("s", "Small"),
                            SelectOption::new("m", "Medium"),
                            SelectOption::new("l", "Large"),
                        ],
                        "",
                    )
                })
                .absolute()
                .left(10.)
                .top(10.),
                "<div style=\"position:absolute;left:10px;top:10px\"><select style=\"margin:0\"><option>Small</option><option selected>Medium</option><option>Large</option></select></div>".into(),
            )],
        )),
        light(scene(
            "controls_range",
            "controls",
            (200., 40.),
            PAPER,
            vec![(
                component(|cx| slider("Volume", cx.state(30.), 0.0..=100.))
                    .absolute()
                    .left(10.)
                    .top(10.)
                    .w(129.),
                "<div style=\"position:absolute;left:10px;top:10px;width:129px\"><input type=range value=30 style=\"margin:0;width:100%\"></div>".into(),
            )],
        )),
    ]
}
