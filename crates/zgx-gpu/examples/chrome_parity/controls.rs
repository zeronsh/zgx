//! Form control scenes: zgx's controls against Chrome's drawing of the same
//! controls. Fields and buttons are styled alike in both (zgx's have no
//! look of their own). Checkboxes, radios, the range and the select are
//! zgx's design, written in CSS for Chrome from zgx's light theme tokens
//! (`themes/zgx-light.json`) and the controls' own sizes: a box 16 square
//! with a 1-wide border (`compose_checkbox`, `radio`), a slider's panel,
//! rail and thumb (`WidgetStyles::slider`, `mount_slider`) and the select's
//! button (`zgx_components::select`).
use super::{INK, PAPER, Scene, css, scene};
use zgx::compose::prelude::*;
use zgx::scene::Color;
use zgx_components::SelectOption;

const GREY: Color = Color(161, 161, 170, 255);
/// A theme's tokens the controls draw with.
struct Tokens {
    input_bg: &'static str,
    border_strong: &'static str,
    accent: &'static str,
    accent_text: &'static str,
    text_primary: &'static str,
    text_secondary: &'static str,
    button_bg: &'static str,
    hover: &'static str,
}
/// zgx's light theme's (`zgx-light.json`).
const LIGHT: Tokens = Tokens {
    input_bg: "#eceef2",        // input.bg = surface.sunken
    border_strong: "#aeb5c0",   // border.strong
    accent: "#2563eb",          // accent
    accent_text: "#ffffff",     // accent.text
    text_primary: "#1a1f29",    // text.primary
    text_secondary: "#5a6474",  // text.secondary
    button_bg: "#e8ebf0",       // button.bg
    hover: "rgba(0,0,0,0.051)", // hover, #0000000d
};
/// zgx's dark theme's (`zgx-dark.json`), which leaves `input.bg` and
/// `button.bg` to their defaults, `surface.raised` (`theme::tokens`).
const DARK: Tokens = Tokens {
    input_bg: "#232e40",
    border_strong: "#46576f",
    accent: "#5ea5ff",
    accent_text: "#08111f",
    text_primary: "#e5edf7",
    text_secondary: "#8a9ab0",
    button_bg: "#232e40",
    hover: "#3b527080",
};
/// The dark theme's `background`, the ground its controls sit on.
const DARK_GROUND: Color = Color(16, 20, 28, 255);
/// Text as zgx's body: `font.size.md` in `font.sans`, the system's face.
const BODY_FONT: &str = "16px system-ui";

/// A checkbox (`radio`: a radio button) at (`x`, `y`), `on` or not, as zgx
/// draws it: a row padded 4, gap 6, holding a box 16 square with a 1-wide
/// border (rounded 4, or 8 for a radio) and the empty label, one line of
/// body text high. On, the box takes the accent and shows the checkmark
/// (`compose_checkbox::mark`) or the radio's dot, 6 across, in the accent's
/// text colour; the mark's canvas sits inside the border, as the padding
/// box's background.
fn toggle_html(k: &Tokens, (x, y): (f32, f32), radio: bool, on: bool) -> String {
    let (kind, radius) = if radio { ("radio", 8) } else { ("checkbox", 4) };
    let (fill, edge) = if on {
        (k.accent, k.accent)
    } else {
        (k.input_bg, k.border_strong)
    };
    let mark = match (on, radio) {
        (false, _) => String::new(),
        (true, false) => format!(
            "background-image:url(&quot;data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><path d='M4.5 8.4L7 10.9L11.5 5.4' fill='none' stroke='{}' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/></svg>&quot;);background-repeat:no-repeat;",
            k.accent_text.replace('#', "%23")
        ),
        (true, true) => format!(
            "background-image:url(&quot;data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='14' height='14'><circle cx='7' cy='7' r='3' fill='{}'/></svg>&quot;);background-repeat:no-repeat;",
            k.accent_text.replace('#', "%23")
        ),
    };
    format!(
        "<div style=\"position:absolute;left:{x}px;top:{y}px;display:flex;align-items:center;gap:6px;padding:4px;font:{BODY_FONT}\"><input type={kind}{} style=\"appearance:none;margin:0;box-sizing:border-box;width:16px;height:16px;flex-shrink:0;border:1px solid {edge};border-radius:{radius}px;background-color:{fill};{mark}\"><span>&#8203;</span></div>",
        if on { " checked" } else { "" }
    )
}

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

/// The select's trigger at (`x`, `y`), as `zgx_components::select` builds
/// it: a button (`WidgetStyles::button`: padded 8 by 12, `button.bg`,
/// `radius.md`) at least 120 wide, its label growing and the chevron, the
/// text `⌄` in `text.secondary`, at the end, 8 apart. zgx's lines are as
/// high as their own font's; Chrome's line would grow to the fallback
/// font's `⌄`, so the chevron's line takes no height, on the label's
/// baseline.
fn select_html(k: &Tokens, (x, y): (f32, f32)) -> String {
    format!(
        "<div style=\"position:absolute;left:{x}px;top:{y}px;display:flex;flex-direction:column\"><button style=\"appearance:none;margin:0;display:flex;align-items:baseline;justify-content:space-between;gap:8px;min-width:120px;padding:8px 12px;border:0;border-radius:6px;background:{};font:{BODY_FONT};color:{};text-align:left\"><span style=\"flex-grow:1\">Medium</span><span style=\"line-height:0;color:{}\">⌄</span></button></div>",
        k.button_bg, k.text_primary, k.text_secondary
    )
}

/// The slider at (`x`, `y`), 129 wide, at 30 of 0 to 100, as zgx draws it
/// (`WidgetStyles::slider`, `mount_slider`): a panel `control.height` (36)
/// high, padded 6 by 8, in `input.bg`, rounded `radius.md`; inside, a
/// thumb 10 by 20 in the text colour travels the width less its own, over
/// a rail 4 high from the thumb's half-width in from each end, `accent`
/// up to the thumb's centre and `hover` after it.
fn range_html(k: &Tokens, (x, y): (f32, f32)) -> String {
    // The content box is 113 wide: the thumb travels 103, at 30% 30.9.
    let at = 5. + 0.3 * 103.;
    let Tokens {
        input_bg,
        accent,
        hover,
        text_primary,
        ..
    } = k;
    format!(
        "<div style=\"position:absolute;left:{x}px;top:{y}px;box-sizing:border-box;width:129px;height:36px;padding:6px 8px;background:{input_bg};border-radius:6px\"><style>#range{{appearance:none;display:block;margin:0;padding:0;width:113px;height:24px;background:transparent}}#range::-webkit-slider-runnable-track{{height:4px;background:linear-gradient(to right,transparent 5px,{accent} 5px,{accent} {at}px,{hover} {at}px,{hover} 108px,transparent 108px)}}#range::-webkit-slider-thumb{{appearance:none;width:10px;height:20px;margin-top:-8px;border:0;border-radius:0;background:{text_primary}}}</style><input id=range type=range value=30></div>"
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
/// The scene in zgx's dark theme, its page's CSS written from that theme's
/// tokens (`DARK`).
fn dark(scene: Scene) -> Scene {
    Scene {
        view: theme_scope(ThemeOverride::new().theme(zgx::theme::DARK), scene.view),
        ..scene
    }
}

/// The toggles, the select and the slider together in zgx's dark theme on
/// its ground: an app in dark mode, its controls drawn from the dark
/// tokens.
fn controls_dark() -> Scene {
    let toggle = |x: f32, round: bool, on: bool| {
        let view = if round {
            component(move |cx| radio("", cx.state(if on { 1 } else { 0 }), 1))
        } else {
            component(move |cx| checkbox("", cx.state(on)))
        };
        (
            view.absolute().left(x).top(10.),
            toggle_html(&DARK, (x, 10.), round, on),
        )
    };
    dark(scene(
        "controls_dark",
        "controls",
        (300., 100.),
        DARK_GROUND,
        vec![
            toggle(10., false, false),
            toggle(50., false, true),
            toggle(90., true, false),
            toggle(130., true, true),
            (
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
                .top(50.),
                select_html(&DARK, (10., 50.)),
            ),
            (
                component(|cx| slider("Volume", cx.state(30.), 0.0..=100.))
                    .absolute()
                    .left(160.)
                    .top(50.)
                    .w(129.),
                range_html(&DARK, (160., 50.)),
            ),
        ],
    ))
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
                push(
                    100.,
                    10.,
                    150.,
                    "Cancel changes",
                    Color(244, 244, 245, 255),
                    INK,
                ),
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
                    toggle_html(&LIGHT, (10., 10.), false, false),
                ),
                (
                    component(|cx| checkbox("", cx.state(true)))
                        .absolute()
                        .left(50.)
                        .top(10.),
                    toggle_html(&LIGHT, (50., 10.), false, true),
                ),
                (
                    component(|cx| radio("", cx.state(0), 1))
                        .absolute()
                        .left(90.)
                        .top(10.),
                    toggle_html(&LIGHT, (90., 10.), true, false),
                ),
                (
                    component(|cx| radio("", cx.state(1), 1))
                        .absolute()
                        .left(130.)
                        .top(10.),
                    toggle_html(&LIGHT, (130., 10.), true, true),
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
                select_html(&LIGHT, (10., 10.)),
            )],
        )),
        light(scene(
            "controls_range",
            "controls",
            (200., 56.),
            PAPER,
            vec![(
                component(|cx| slider("Volume", cx.state(30.), 0.0..=100.))
                    .absolute()
                    .left(10.)
                    .top(10.)
                    .w(129.),
                range_html(&LIGHT, (10., 10.)),
            )],
        )),
        controls_dark(),
    ]
}
