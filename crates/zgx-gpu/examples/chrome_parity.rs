//! Chrome parity: the same scenes drawn by zgx's GPU renderer offscreen and,
//! as hand-written HTML and CSS, by headless Chrome, and how far apart they
//! are by category. `scripts/parity/run.py` drives it; see
//! docs/validation.md ("Chrome parity").
//!
//! `chrome_parity render <dir> <scale>` writes each scene's zgx picture
//! (`<name>@<scale>x.zgx.png`), its page (`<name>.html`) and `scenes.tsv`
//! (name, category, width, height). `chrome_parity diff <dir> <scale> <a>
//! <b>` compares the pictures tagged `a` with those tagged `b`
//! (`<name>@<scale>x.<tag>.png`) and prints a table by category: the mean
//! difference of a channel (0–255), the share of pixels any channel of which
//! is more than 2 apart, and the mean difference along edges (pixels within
//! a pixel of a change in `b`), where antialiasing, corners and the weight of
//! text show.
//!
//! `render` also writes `<name>@<scale>x.zgx.json`: where zgx laid out each
//! element given an id, in device pixels: its box (`[x, y, width, height]`)
//! and, for text, each line's baseline and each character's left edge (by
//! its index in the text). Each page, opened at `#geometry`, writes the same
//! from Chrome's layout; `run.py` compares the two.
#[path = "chrome_parity/apps.rs"]
mod apps;
#[path = "chrome_parity/colors.rs"]
mod colors;
#[path = "chrome_parity/controls.rs"]
mod controls;
#[path = "chrome_parity/coverage.rs"]
mod coverage;
#[path = "chrome_parity/motion.rs"]
mod motion;
#[path = "chrome_parity/scrollbars.rs"]
mod scrollbars;
#[path = "chrome_parity/svg.rs"]
mod svg;
#[path = "chrome_parity/svg_icons.rs"]
mod svg_icons;

#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;
use std::fmt::Write as _;
use zgx::canvas::GradientStop;
use zgx::compose::prelude::*;
use zgx::decoration::Corners;
use zgx::scene::{BlendMode, BoxShadow, Color, Insets, Transform};
use zgx::widgets::Ui;
#[cfg(not(target_arch = "wasm32"))]
use zgx_gpu::GpuRenderer;

#[path = "chrome_parity/backgrounds.rs"]
mod backgrounds;
#[path = "chrome_parity/borders.rs"]
mod borders;
#[path = "chrome_parity/clips.rs"]
mod clips;
#[path = "chrome_parity/filters.rs"]
mod filters;
#[path = "chrome_parity/groups.rs"]
mod groups;
#[path = "chrome_parity/scaled.rs"]
mod scaled;
#[path = "chrome_parity/text_breadth.rs"]
mod text_breadth;
#[path = "chrome_parity/transforms.rs"]
mod transforms;

const GEIST: &[u8] = include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");
/// Geist's regular alone, renamed (`Geist Single`, its ASCII): a family of one
/// face, installed nowhere else, whose bold and italic both draw synthetic.
const GEIST_SINGLE: &[u8] = include_bytes!("../tests/fonts/GeistSingle-subset.ttf");
const INK: Color = Color(24, 24, 27, 255);
const BLUE: Color = Color(37, 99, 235, 255);
const PAPER: Color = Color(255, 255, 255, 255);
const NIGHT: Color = Color(17, 24, 39, 255);
const GREY: Color = Color(156, 163, 175, 255);
const PANGRAM: &str = "Sphinx of black quartz, judge my vow 4,096";
const PARAGRAPH: &str = "Retained views lay out once and repaint only what changed, so an idle window does no work at all while it waits.";

#[path = "chrome_parity/outlines.rs"]
mod outlines;
#[path = "chrome_parity/shadows.rs"]
mod shadows;

pub(crate) struct Scene {
    pub(crate) name: &'static str,
    pub(crate) category: &'static str,
    pub(crate) width: f32,
    pub(crate) height: f32,
    ground: Color,
    pub(crate) view: View,
    /// The elements in the page's body, each placed absolutely.
    html: String,
    /// The ids given to elements in both, whose geometry is compared.
    ids: Vec<String>,
    /// What the scene does once mounted and laid out, before it is drawn
    /// (`Scene::after_mount`): to its views in zgx, found by id in the
    /// handle (focus a field, select its text), and in Chrome's page, as a
    /// script run at the end of its body (`el.focus()`).
    after_mount: Option<(AfterMount, &'static str)>,
}
/// A scene's step after mounting, in zgx (`Scene::after_mount`).
type AfterMount = fn(&mut Ui, &zgx::compose::ViewHandle);
impl Scene {
    /// The scene with `zgx` run on its mounted views and `script` in Chrome's
    /// page, each after mounting and before the scene is drawn and measured:
    /// a focused field, a selection, a caret.
    fn after_mount(self, zgx: AfterMount, script: &'static str) -> Self {
        Self {
            after_mount: Some((zgx, script)),
            ..self
        }
    }
}

fn css(c: Color) -> String {
    format!("rgba({},{},{},{})", c.0, c.1, c.2, f32::from(c.3) / 255.)
}
/// A box at (`x`, `y`), `w` by `h`, in both: the view and its CSS start.
fn placed(x: f32, y: f32, w: f32, h: f32) -> (View, String) {
    (
        div().absolute().left(x).top(y).w(w).h(h),
        format!(
            "position:absolute;box-sizing:border-box;left:{x}px;top:{y}px;width:{w}px;height:{h}px;"
        ),
    )
}
fn el(style: &str) -> String {
    format!("<div style=\"{style}\"></div>")
}
fn scene(
    name: &'static str,
    category: &'static str,
    (width, height): (f32, f32),
    ground: Color,
    items: Vec<(View, String)>,
) -> Scene {
    let mut view = div().w(width).h(height).bg(ground);
    let mut html = String::new();
    let mut ids = Vec::new();
    for (k, (v, h)) in items.into_iter().enumerate() {
        let id = k.to_string();
        view = view.child(v.id(id.clone()));
        html.push_str(&h.replacen("<div ", &format!("<div id=\"{id}\" "), 1));
        ids.push(id);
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
/// A solid box, filled `fill`, rounded `radius`.
fn rect(x: f32, y: f32, w: f32, h: f32, fill: Color, radius: f32) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(fill).rounded(radius),
        el(&format!(
            "{s}background:{};border-radius:{radius}px",
            css(fill)
        )),
    )
}
fn corners(x: f32, y: f32, w: f32, h: f32, r: [f32; 4]) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(BLUE).rounded_corners(Corners {
            top_left: r[0],
            top_right: r[1],
            bottom_right: r[2],
            bottom_left: r[3],
        }),
        el(&format!(
            "{s}background:{};border-radius:{}px {}px {}px {}px",
            css(BLUE),
            r[0],
            r[1],
            r[2],
            r[3]
        )),
    )
}
/// A white box with `sides` (top, right, bottom, left) of `color`, rounded `radius`.
fn bordered(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sides: [f32; 4],
    color: Color,
    radius: f32,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(PAPER)
            .rounded(radius)
            .border_color(color)
            .border_edges(Insets {
                top: sides[0],
                right: sides[1],
                bottom: sides[2],
                left: sides[3],
            }),
        el(&format!(
            "{s}background:#fff;border-radius:{radius}px;border-style:solid;border-color:{};border-width:{}px {}px {}px {}px",
            css(color),
            sides[0],
            sides[1],
            sides[2],
            sides[3]
        )),
    )
}
/// A box with a linear gradient at `degrees` (CSS's: 90 runs left to right).
fn gradient(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    degrees: f32,
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let list: Vec<GradientStop> = stops
        .iter()
        .map(|&(offset, color)| GradientStop { offset, color })
        .collect();
    let css_stops: Vec<String> = stops
        .iter()
        .map(|&(o, c)| format!("{} {}%", css(c), o * 100.))
        .collect();
    (
        v.bg_gradient((degrees - 90.).to_radians(), list),
        el(&format!(
            "{s}background:linear-gradient({degrees}deg,{})",
            css_stops.join(",")
        )),
    )
}
/// `stops` as zgx's and as a CSS stop list.
fn stop_list(stops: &[(f32, Color)]) -> (Vec<GradientStop>, String) {
    (
        stops
            .iter()
            .map(|&(offset, color)| GradientStop { offset, color })
            .collect(),
        stops
            .iter()
            .map(|&(o, c)| format!("{} {}%", css(c), o * 100.))
            .collect::<Vec<_>>()
            .join(","),
    )
}
/// A box rounded `radius` with a radial gradient (`bg_radial`: two or three
/// stops, the first at 0 and the last at 1), an ellipse about `center`
/// (fractions of the box) reaching its farthest corner: CSS's default.
fn radial(
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    center: (f32, f32),
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (list, css_stops) = stop_list(stops);
    let v = match *list.as_slice() {
        [a, b] => v.bg_radial(center, 1., [a, b]),
        [a, b, c] => v.bg_radial(center, 1., [a, b, c]),
        _ => unreachable!("bg_radial takes two or three stops"),
    };
    (
        v.rounded(radius),
        el(&format!(
            "{s}border-radius:{radius}px;background:radial-gradient(ellipse farthest-corner at {}% {}%,{css_stops})",
            center.0 * 100.,
            center.1 * 100.
        )),
    )
}
/// A box with any number of radial stops, through a brush (`bg_fill`):
/// the same farthest-corner ellipse about `center`.
fn radial_brush(
    (x, y, w, h): (f32, f32, f32, f32),
    center: (f32, f32),
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (list, css_stops) = stop_list(stops);
    let (cx, cy) = (center.0 * w, center.1 * h);
    // CSS's farthest-corner ellipse keeps farthest-side's ratio: each
    // radius the farthest side's times √2.
    let (rx, ry) = (
        cx.max(w - cx) * std::f32::consts::SQRT_2,
        cy.max(h - cy) * std::f32::consts::SQRT_2,
    );
    let brush = Brush::radial(
        Affine::scale(rx, ry).then(Affine::translation(cx, cy)),
        list,
    )
    .unwrap();
    (
        v.bg_fill(brush),
        el(&format!(
            "{s}background:radial-gradient(ellipse farthest-corner at {}% {}%,{css_stops})",
            center.0 * 100.,
            center.1 * 100.
        )),
    )
}
/// SVG `body` drawn in the box at (`x`, `y`), `w` by `h`, in its own
/// coordinates: in the box, which Chrome puts at whole device pixels as it
/// does any box's background.
fn svg_in((_, _, w, h): (f32, f32, f32, f32), style: &str, body: &str) -> String {
    format!(
        "<div style=\"{style}\"><svg width=\"{w}\" height=\"{h}\" style=\"display:block\">{body}</svg></div>"
    )
}
/// A box with a linear brush from `from` to `to` (in the box's own
/// coordinates, past its edges too), as an SVG gradient in user space: its
/// ends where they are drawn, not CSS's line through the box's middle.
fn linear_points(
    (x, y, w, h): (f32, f32, f32, f32),
    from: (f32, f32),
    to: (f32, f32),
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (list, _) = stop_list(stops);
    let brush = Brush::linear(
        zgx::canvas::Point::new(from.0, from.1),
        zgx::canvas::Point::new(to.0, to.1),
        list,
    )
    .unwrap();
    let svg_stops: String = stops
        .iter()
        .map(|&(o, c)| format!("<stop offset=\"{o}\" stop-color=\"{}\"/>", css(c)))
        .collect();
    (
        v.bg_fill(brush),
        svg_in(
            (x, y, w, h),
            &s,
            &format!(
                "<defs><linearGradient id=\"lg{x}-{y}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{svg_stops}</linearGradient></defs><rect width=\"{w}\" height=\"{h}\" fill=\"url(#lg{x}-{y})\"/>",
                from.0, from.1, to.0, to.1
            ),
        ),
    )
}
/// A box of slash stripes (`Brush::Slash`): `foreground` where x + y, in
/// the box, modulo `spacing` is under `width`, over `background`. Each
/// stripe is its own polygon in the page, so Chrome antialiases its edges
/// as any drawn edge (a pattern's tiles could seam at a fractional scale).
fn slash(
    (x, y, w, h): (f32, f32, f32, f32),
    (spacing, width): (f32, f32),
    foreground: Color,
    background: Color,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let mut bands = String::new();
    let mut k = 0.;
    while k * spacing < w + h {
        let (a, b) = (k * spacing, k * spacing + width);
        bands.push_str(&format!("<polygon points=\"{a},0 {b},0 0,{b} 0,{a}\"/>"));
        k += 1.;
    }
    (
        v.bg_fill(Brush::Slash {
            background,
            foreground,
            spacing,
            width,
        }),
        svg_in(
            (x, y, w, h),
            &s,
            &format!(
                "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/><g fill=\"{}\">{bands}</g>",
                css(background),
                css(foreground)
            ),
        ),
    )
}
/// A box rounded `radius` with a conic gradient about `center` (fractions
/// of the box) starting `from` degrees (CSS's: 0 points up, clockwise),
/// through a brush (`bg_fill`).
fn conic(
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    center: (f32, f32),
    from: f32,
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (list, css_stops) = stop_list(stops);
    // The brush's offset 0 lies along +x; CSS's 0deg points up.
    let brush = Brush::conic(
        Affine::rotation((from - 90.).to_radians())
            .then(Affine::translation(center.0 * w, center.1 * h)),
        list,
    )
    .unwrap();
    (
        v.bg_fill(brush).rounded(radius),
        el(&format!(
            "{s}border-radius:{radius}px;background:conic-gradient(from {from}deg at {}% {}%,{css_stops})",
            center.0 * 100.,
            center.1 * 100.
        )),
    )
}
/// A shadow as (dx, dy, CSS's blur, spread, colour).
type Shadow = (f32, f32, f32, f32, Color);
/// CSS's `box-shadow` list for `shadows`, `inset` or not; zgx's sigma is
/// half CSS's blur.
fn shadow_list(shadows: &[Shadow], inset: bool) -> (Vec<BoxShadow>, String) {
    (
        shadows
            .iter()
            .map(|&(dx, dy, blur, spread, color)| BoxShadow {
                color,
                offset: Transform { x: dx, y: dy },
                blur_radius: blur / 2.,
                spread,
            })
            .collect(),
        shadows
            .iter()
            .map(|&(dx, dy, blur, spread, color)| {
                format!(
                    "{}{dx}px {dy}px {blur}px {spread}px {}",
                    if inset { "inset " } else { "" },
                    css(color)
                )
            })
            .collect::<Vec<_>>()
            .join(","),
    )
}
/// A box of `fill` rounded `radius` casting `outer` shadows and `inner`
/// (inset) ones, each list in CSS's order: the first on top.
fn shadows_on(
    fill: Color,
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    outer: &[Shadow],
    inner: &[Shadow],
) -> (View, String) {
    let (mut v, s) = placed(x, y, w, h);
    let (outer, outer_css) = shadow_list(outer, false);
    let (inner, inner_css) = shadow_list(inner, true);
    let list: Vec<&str> = [outer_css.as_str(), inner_css.as_str()]
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    v = v.bg(fill).rounded(radius);
    if !outer.is_empty() {
        v = v.shadows(outer);
    }
    if !inner.is_empty() {
        v = v.inset_shadows(inner);
    }
    (
        v,
        el(&format!(
            "{s}background:{};border-radius:{radius}px;box-shadow:{}",
            css(fill),
            list.join(",")
        )),
    )
}
/// A box of `fill` rounded `radius` mixed with what lies under it by `mode`
/// (CSS's `mix-blend-mode`, named `name` there).
fn blended(
    (x, y, w, h): (f32, f32, f32, f32),
    fill: Color,
    radius: f32,
    mode: BlendMode,
    name: &str,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(fill).rounded(radius).blend(mode),
        el(&format!(
            "{s}background:{};border-radius:{radius}px;mix-blend-mode:{name}",
            css(fill)
        )),
    )
}
/// Text whose glyphs show a linear gradient at `degrees` over its box
/// (CSS's `background-clip: text`), laid out as `words` does.
fn gradient_words(
    (x, y, w): (f32, f32, f32),
    value: &str,
    (size, weight, line): (f32, u16, f32),
    degrees: f32,
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, html) = words(x, y, w, value, size, weight, line, INK);
    let (list, css_stops) = stop_list(stops);
    (
        v.text_gradient(zgx::decoration::Gradient::Linear {
            angle: (degrees - 90.).to_radians(),
            stops: list.into(),
        }),
        html.replacen(
            "\">",
            &format!(
                ";background:linear-gradient({degrees}deg,{css_stops});-webkit-background-clip:text;background-clip:text;-webkit-text-fill-color:transparent\">"
            ),
            1,
        ),
    )
}
/// A box with a linear gradient at `degrees` inside a `border` wide border
/// of `color`: CSS lays the gradient over the padding box (its origin) and
/// paints it under the border too (its clip, the border box).
fn gradient_bordered(
    (x, y, w, h): (f32, f32, f32, f32),
    (border, color): (f32, Color),
    radius: f32,
    degrees: f32,
    stops: &[(f32, Color)],
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (list, css_stops) = stop_list(stops);
    (
        v.bg_gradient((degrees - 90.).to_radians(), list)
            .rounded(radius)
            .border_color(color)
            .border_edges(Insets::all(border)),
        el(&format!(
            "{s}border-radius:{radius}px;border:{border}px solid {};background:linear-gradient({degrees}deg,{css_stops})",
            css(color)
        )),
    )
}
/// A white box rounded `radius` casting a shadow: CSS's blur is twice its sigma.
#[allow(clippy::too_many_arguments)]
fn shadowed(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    shadow: (f32, f32, f32, f32),
    color: Color,
) -> (View, String) {
    shadowed_on(PAPER, (x, y, w, h), radius, shadow, color)
}
/// A box of `fill` rounded `radius` casting a shadow, which paints only
/// outside it (seen through a translucent fill).
fn shadowed_on(
    fill: Color,
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    (dx, dy, blur, spread): (f32, f32, f32, f32),
    color: Color,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(fill).rounded(radius).shadow(BoxShadow {
            color,
            offset: Transform { x: dx, y: dy },
            blur_radius: blur / 2.,
            spread,
        }),
        el(&format!(
            "{s}background:{};border-radius:{radius}px;box-shadow:{dx}px {dy}px {blur}px {spread}px {}",
            css(fill),
            css(color)
        )),
    )
}
/// Text at (`x`, `y`), `w` wide, Geist at `size` and `weight`, rows
/// `line` apart (0: normal).
#[allow(clippy::too_many_arguments)]
fn words(
    x: f32,
    y: f32,
    w: f32,
    value: &str,
    size: f32,
    weight: u16,
    line: f32,
    color: Color,
) -> (View, String) {
    let mut v = text(value)
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        // CSS wraps a block's text at its width; zgx wraps only when asked.
        .text_wrap(true)
        .font_family("Geist")
        .font_weight(weight)
        .text_size(size)
        .text_color(color);
    let lh = if line > 0. {
        v = v.line_height(line);
        format!("{line}px")
    } else {
        "normal".into()
    };
    (
        v,
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{w}px;font:{weight} {size}px/{lh} Geist;color:{}\">{value}</div>",
            css(color)
        ),
    )
}

/// A field holding "Retained views", Geist at 16, its box styled alike in
/// both (white, a grey border, rounded 4, 8 across) and no focus ring.
fn field() -> (View, String) {
    field_with("Retained views", |editor| editor, "")
}
/// `field` holding `value`, its editor styled further by `look` in zgx and
/// its `<input>` by `css`, a style sheet's rules (`input::selection`).
fn field_with(value: &'static str, look: fn(View) -> View, css_rules: &str) -> (View, String) {
    (
        component(move |cx| look(text_input("Name", cx.state(value.to_string()))))
            .absolute()
            .left(10.)
            .top(10.)
            .w(220.)
            .h(36.)
            .px(8.)
            .bg(PAPER)
            .border(1.)
            .border_color(GREY)
            .rounded(4.)
            .focus(|s| s.border_color(GREY))
            .font_family("Geist")
            .text_size(16.)
            .text_color(INK),
        format!(
            "<div style=\"position:absolute;left:10px;top:10px;width:220px;height:36px\"><style>{css_rules}</style><input value=\"{value}\" style=\"box-sizing:border-box;width:100%;height:100%;margin:0;padding:0 8px;background:#fff;border:1px solid {};border-radius:4px;outline:none;font:400 16px Geist;color:{}\"></div>",
            css(GREY),
            css(INK)
        ),
    )
}
/// `field`'s scene's step once mounted: the field focused, its caret at `at`.
fn focus_field(ui: &mut Ui, handle: &zgx::compose::ViewHandle, at: usize) {
    select_field(ui, handle, at, at);
}
/// `field`'s scene's step once mounted: the field focused, `from` to `to`
/// selected.
fn select_field(ui: &mut Ui, handle: &zgx::compose::ViewHandle, from: usize, to: usize) {
    let field = handle.find("0").expect("the field");
    ui.input.focus(&ui.scene, Some(field));
    if let Some(editor) = ui.focused_editor() {
        editor.editor.borrow_mut().set_selection(from, to);
        editor.refresh();
    }
}

fn scenes() -> Vec<Scene> {
    let red = Color(220, 38, 38, 255);
    let green = Color(22, 163, 74, 255);
    let clear_red = Color(220, 38, 38, 0);
    vec![
        scene(
            "rects_fractional",
            "shapes",
            (200., 120.),
            PAPER,
            vec![
                rect(10.5, 10.25, 60., 40., INK, 0.),
                rect(90.33, 10.5, 40.5, 40.5, BLUE, 0.),
                rect(150., 10., 1., 100., INK, 0.),
                rect(160.5, 10., 1., 100., INK, 0.),
                rect(10., 70., 120., 0.5, INK, 0.),
                rect(10., 80.5, 120., 1., INK, 0.),
            ],
        ),
        scene(
            "circles",
            "shapes",
            (200., 120.),
            PAPER,
            vec![
                rect(10., 10., 100., 100., BLUE, 50.),
                rect(120., 10., 24., 24., INK, 12.),
                rect(150.5, 10.5, 9., 9., INK, 4.5),
                rect(120., 50., 70., 30., red, 15.),
            ],
        ),
        scene(
            "rounded_rects",
            "corners",
            (240., 140.),
            PAPER,
            vec![
                rect(10., 10., 100., 60., BLUE, 2.),
                rect(130., 10., 100., 60., BLUE, 8.),
                rect(10., 80., 100., 50., INK, 20.),
                rect(130.5, 80.5, 100., 50., INK, 12.),
            ],
        ),
        scene(
            "radii_overflow",
            "corners",
            (240., 140.),
            PAPER,
            vec![
                corners(10., 10., 100., 100., [80., 10., 80., 10.]),
                corners(130., 10., 100., 60., [60., 60., 0., 0.]),
                corners(130., 80., 100., 50., [40., 4., 40., 4.]),
            ],
        ),
        scene(
            "radii_reach_styles",
            "corners",
            (260., 150.),
            Color(243, 244, 246, 255),
            vec![
                {
                    let (v, s) = placed(15., 15., 110., 50.);
                    (
                        v.bg(PAPER)
                            .border_color(BLUE)
                            .border_edges(Insets {
                                top: 3.,
                                right: 3.,
                                bottom: 3.,
                                left: 3.,
                            })
                            .rounded_corners(Corners {
                                top_left: 60.,
                                top_right: 60.,
                                bottom_right: 0.,
                                bottom_left: 0.,
                            }),
                        el(&format!(
                            "{s}background:#fff;border:3px solid {};border-radius:60px 60px 0 0",
                            css(BLUE)
                        )),
                    )
                },
                {
                    let (v, s) = placed(145., 20., 100., 44.);
                    (
                        v.bg(PAPER)
                            .rounded_corners(Corners {
                                top_left: 0.,
                                top_right: 44.,
                                bottom_right: 44.,
                                bottom_left: 0.,
                            })
                            .shadow(BoxShadow {
                                color: Color(0, 0, 0, 80),
                                offset: Transform { x: 0., y: 3. },
                                blur_radius: 6.,
                                spread: 0.,
                            }),
                        el(&format!(
                            "{s}background:#fff;border-radius:0 44px 44px 0;box-shadow:0 3px 12px 0 {}",
                            css(Color(0, 0, 0, 80))
                        )),
                    )
                },
                {
                    let (v, s) = placed(20., 95., 120., 32.);
                    (
                        v.bg(BLUE).rounded_corners(Corners {
                            top_left: 32.,
                            top_right: 32.,
                            bottom_right: 0.,
                            bottom_left: 0.,
                        }),
                        el(&format!(
                            "{s}background:{};border-radius:32px 32px 0 0",
                            css(BLUE)
                        )),
                    )
                },
            ],
        ),
        scene(
            "borders_uniform",
            "borders",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                bordered(10., 10., 100., 50., [1.; 4], INK, 0.),
                bordered(130., 10., 100., 50., [1.; 4], INK, 6.),
                bordered(10., 75., 100., 55., [3.; 4], BLUE, 12.),
                bordered(130., 75., 100., 55., [8.; 4], BLUE, 27.5),
            ],
        ),
        scene(
            "borders_uneven",
            "borders",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                bordered(10., 10., 100., 55., [1., 4., 8., 2.], INK, 0.),
                bordered(130., 10., 100., 55., [1., 4., 8., 2.], INK, 16.),
                bordered(10., 75., 100., 55., [0., 0., 2., 0.], BLUE, 0.),
                bordered(130., 75., 100., 55., [10., 2., 10., 2.], BLUE, 20.),
            ],
        ),
        scene(
            "borders_fractional",
            "borders",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                bordered(10., 10., 100., 50., [0.5; 4], INK, 0.),
                bordered(130., 10., 100., 50., [1.5; 4], INK, 6.),
                bordered(10., 75., 100., 55., [2.25; 4], BLUE, 12.),
                bordered(130., 75., 100., 55., [0.75, 1.25, 2.5, 0.4], BLUE, 0.),
            ],
        ),
        scene(
            "gradients_axis",
            "gradients",
            (240., 140.),
            PAPER,
            vec![
                gradient(10., 10., 220., 30., 90., &[(0., INK), (1., PAPER)]),
                gradient(10., 50., 220., 30., 90., &[(0., red), (1., BLUE)]),
                gradient(10., 90., 100., 40., 180., &[(0., green), (1., BLUE)]),
                gradient(
                    130.,
                    90.,
                    100.,
                    40.,
                    45.,
                    &[(0., red), (0.5, PAPER), (1., green)],
                ),
            ],
        ),
        scene(
            "gradients_transparent",
            "gradients",
            (240., 100.),
            Color(250, 204, 21, 255),
            vec![
                gradient(10., 10., 220., 35., 90., &[(0., red), (1., clear_red)]),
                gradient(
                    10.,
                    55.,
                    220.,
                    35.,
                    90.,
                    &[(0., BLUE), (1., Color(0, 0, 0, 0))],
                ),
            ],
        ),
        // Paint past solid fills and linear gradients: radial and conic
        // gradients, lists of shadows and inset ones, blend modes, text
        // showing a gradient, and a gradient under a border.
        scene(
            "paint_radial",
            "paint",
            (360., 130.),
            PAPER,
            vec![
                radial((10., 10., 100., 110.), 0., (0.5, 0.5), &[(0., BLUE), (1., PAPER)]),
                radial(
                    (125., 10., 110., 110.),
                    55.,
                    (0.3, 0.35),
                    &[(0., PAPER), (0.35, BLUE), (1., NIGHT)],
                ),
                radial(
                    (250., 10., 100., 50.),
                    12.,
                    (0.5, 0.5),
                    &[(0., red), (1., clear_red)],
                ),
                radial_brush(
                    (250., 70., 100., 50.),
                    (0.5, 0.5),
                    &[(0., red), (0.25, PAPER), (0.5, BLUE), (0.75, PAPER), (1., green)],
                ),
            ],
        ),
        // Linear brushes between two points of the box, some past its
        // edges: where the gradient runs, not only its angle.
        scene(
            "paint_linear_points",
            "paint",
            (360., 130.),
            PAPER,
            vec![
                linear_points((10., 10., 100., 50.), (10., 0.), (90., 0.), &[(0., red), (1., BLUE)]),
                linear_points(
                    (130., 10., 100., 50.),
                    (20., 10.),
                    (80., 45.),
                    &[(0., red), (0.5, PAPER), (1., BLUE)],
                ),
                linear_points(
                    (250., 10., 100., 110.),
                    (50., 100.),
                    (60., 5.),
                    &[(0., NIGHT), (1., Color(250, 204, 21, 255))],
                ),
                linear_points(
                    (10., 70., 220., 50.),
                    (-30., -20.),
                    (240., 60.),
                    &[(0., BLUE), (0.3, Color(236, 72, 153, 255)), (1., Color(250, 204, 21, 255))],
                ),
            ],
        ),
        // Slash stripes, wide and narrow, a stripe as wide as its gap and
        // one of two pixels: every edge antialiased as a drawn one.
        scene(
            "paint_slash",
            "paint",
            (360., 130.),
            PAPER,
            vec![
                slash((10., 10., 100., 110.), (10., 4.), red, PAPER),
                slash((125., 10., 110., 110.), (16., 8.), BLUE, Color(244, 244, 245, 255)),
                slash((250., 10., 100., 110.), (7., 2.), NIGHT, Color(250, 204, 21, 255)),
            ],
        ),
        scene(
            "paint_conic",
            "paint",
            (360., 130.),
            PAPER,
            vec![
                conic(
                    (10., 10., 110., 110.),
                    55.,
                    (0.5, 0.5),
                    0.,
                    &[(0., red), (0.33, green), (0.67, BLUE), (1., red)],
                ),
                conic(
                    (135., 10., 110., 110.),
                    0.,
                    (0.3, 0.6),
                    45.,
                    &[(0., NIGHT), (1., PAPER)],
                ),
                conic(
                    (260., 10., 90., 110.),
                    8.,
                    (0.5, 0.5),
                    0.,
                    &[(0., BLUE), (0.25, BLUE), (0.25, PAPER), (0.5, PAPER), (0.5, BLUE), (0.75, BLUE), (0.75, PAPER), (1., PAPER)],
                ),
            ],
        ),
        scene(
            "paint_shadows_multi",
            "paint",
            (360., 140.),
            Color(244, 244, 245, 255),
            vec![
                shadows_on(
                    PAPER,
                    (25., 25., 90., 80.),
                    10.,
                    &[(0., 1., 2., 0., Color(0, 0, 0, 30)), (0., 8., 24., -4., Color(0, 0, 0, 60))],
                    &[],
                ),
                shadows_on(
                    PAPER,
                    (140., 25., 90., 80.),
                    0.,
                    &[(-6., -6., 0., 0., red), (6., 6., 0., 0., BLUE)],
                    &[],
                ),
                shadows_on(
                    BLUE,
                    (255., 30., 80., 70.),
                    35.,
                    &[(0., 0., 0., 4., PAPER), (0., 0., 0., 8., BLUE), (0., 0., 16., 8., Color(37, 99, 235, 120))],
                    &[],
                ),
            ],
        ),
        scene(
            "paint_shadows_inset",
            "paint",
            (360., 130.),
            PAPER,
            vec![
                shadows_on(
                    Color(244, 244, 245, 255),
                    (10., 10., 100., 110.),
                    10.,
                    &[],
                    &[(0., 2., 6., 0., Color(0, 0, 0, 70))],
                ),
                shadows_on(
                    PAPER,
                    (125., 10., 110., 110.),
                    0.,
                    &[],
                    &[(8., 8., 0., 0., BLUE), (-4., -4., 12., 2., Color(220, 38, 38, 150))],
                ),
                shadows_on(
                    PAPER,
                    (250., 10., 100., 110.),
                    50.,
                    &[(0., 4., 12., 0., Color(0, 0, 0, 50))],
                    &[(0., 0., 20., 6., Color(37, 99, 235, 160))],
                ),
            ],
        ),
        scene(
            "paint_blend",
            "paint",
            (360., 130.),
            PAPER,
            {
                let mut items = vec![gradient(
                    10.,
                    10.,
                    340.,
                    110.,
                    90.,
                    &[(0., Color(250, 204, 21, 255)), (0.5, Color(236, 72, 153, 255)), (1., BLUE)],
                )];
                let modes = [
                    (BlendMode::Multiply, "multiply"),
                    (BlendMode::Screen, "screen"),
                    (BlendMode::Overlay, "overlay"),
                    (BlendMode::Difference, "difference"),
                    (BlendMode::ColorBurn, "color-burn"),
                    (BlendMode::Luminosity, "luminosity"),
                ];
                for (k, (mode, name)) in modes.into_iter().enumerate() {
                    let (col, row) = ((k % 3) as f32, (k / 3) as f32);
                    items.push(blended(
                        (25. + col * 110., 20. + row * 50., 90., 40.),
                        Color(20, 184, 166, 255),
                        8.,
                        mode,
                        name,
                    ));
                }
                items
            },
        ),
        scene(
            "paint_text_clip",
            "paint",
            (360., 110.),
            PAPER,
            vec![
                gradient_words(
                    (10., 10., 340.),
                    "Gradient 48,213",
                    (36., 700, 44.),
                    90.,
                    &[(0., red), (0.5, Color(236, 72, 153, 255)), (1., BLUE)],
                ),
                gradient_words(
                    (10., 62., 340.),
                    "Requests per second",
                    (24., 500, 32.),
                    180.,
                    &[(0., NIGHT), (1., BLUE)],
                ),
            ],
        ),
        scene(
            "paint_bg_border",
            "paint",
            (360., 120.),
            PAPER,
            vec![
                gradient_bordered(
                    (10., 10., 160., 45.),
                    (8., INK),
                    0.,
                    90.,
                    &[(0., red), (1., BLUE)],
                ),
                gradient_bordered(
                    (190., 10., 160., 45.),
                    (8., Color(24, 24, 27, 90)),
                    12.,
                    90.,
                    &[(0., red), (1., BLUE)],
                ),
                gradient_bordered(
                    (10., 65., 160., 45.),
                    (12., Color(255, 255, 255, 120)),
                    22.,
                    180.,
                    &[(0., green), (1., NIGHT)],
                ),
                gradient_bordered(
                    (190., 65., 160., 45.),
                    (3., BLUE),
                    6.,
                    135.,
                    &[(0., PAPER), (1., Color(250, 204, 21, 255))],
                ),
            ],
        ),
        scene(
            "shadows_small",
            "shadows",
            (240., 140.),
            Color(243, 244, 246, 255),
            vec![
                shadowed(20., 20., 80., 40., 6., (0., 1., 3., 0.), Color(0, 0, 0, 40)),
                shadowed(
                    140.,
                    20.,
                    80.,
                    40.,
                    6.,
                    (0., 2., 6., -1.),
                    Color(0, 0, 0, 60),
                ),
                shadowed(20., 85., 80., 35., 0., (2., 2., 0., 0.), Color(0, 0, 0, 90)),
                shadowed(
                    140.,
                    85.,
                    80.,
                    35.,
                    17.5,
                    (0., 4., 8., 2.),
                    Color(37, 99, 235, 90),
                ),
            ],
        ),
        scene(
            "shadows_large",
            "shadows",
            (280., 180.),
            Color(243, 244, 246, 255),
            vec![
                shadowed(
                    40.,
                    40.,
                    80.,
                    90.,
                    12.,
                    (0., 10., 30., 0.),
                    Color(0, 0, 0, 70),
                ),
                shadowed(
                    170.,
                    50.,
                    70.,
                    70.,
                    35.,
                    (0., 0., 40., 6.),
                    Color(0, 0, 0, 90),
                ),
            ],
        ),
        // Cards and a dialog: boxes large beside their blur, whose rounded
        // corners' shadows come from the corner tiles.
        scene(
            "shadows_cards",
            "shadows",
            (480., 240.),
            Color(243, 244, 246, 255),
            vec![
                shadowed(
                    30.,
                    30.,
                    200.,
                    120.,
                    12.,
                    (0., 8., 24., 0.),
                    Color(0, 0, 0, 60),
                ),
                shadowed(
                    280.,
                    30.,
                    160.,
                    170.,
                    24.,
                    (0., 4., 16., -2.),
                    Color(0, 0, 0, 90),
                ),
            ],
        ),
        scene(
            "shadows_translucent",
            "shadows",
            (280., 180.),
            Color(243, 244, 246, 255),
            vec![
                shadowed_on(
                    Color(255, 255, 255, 80),
                    (30., 30., 90., 110.),
                    16.,
                    (0., 8., 24., 0.),
                    Color(0, 0, 0, 90),
                ),
                shadowed_on(
                    Color(37, 99, 235, 40),
                    (160., 40., 90., 90.),
                    6.,
                    (0., 12., 30., -6.),
                    Color(0, 0, 0, 110),
                ),
            ],
        ),
        scene(
            "filter_blur",
            "blur",
            (240., 120.),
            PAPER,
            vec![
                {
                    let (v, s) = placed(30., 30., 70., 60.);
                    (
                        v.bg(BLUE).rounded(8.).filter_blur(4.),
                        el(&format!(
                            "{s}background:{};border-radius:8px;filter:blur(4px)",
                            css(BLUE)
                        )),
                    )
                },
                {
                    let (v, s) = placed(140., 30., 70., 60.);
                    (
                        v.bg(INK).filter_blur(1.),
                        el(&format!("{s}background:{};filter:blur(1px)", css(INK))),
                    )
                },
            ],
        ),
        scene(
            "translucent_overlap",
            "blending",
            (240., 130.),
            PAPER,
            vec![
                rect(10., 10., 80., 80., Color(220, 38, 38, 128), 0.),
                rect(50., 40., 80., 80., Color(37, 99, 235, 128), 0.),
                rect(140., 10., 90., 50., Color(0, 0, 0, 26), 0.),
                rect(140., 70., 90., 50., Color(255, 255, 255, 200), 25.),
                rect(160., 60., 50., 20., Color(22, 163, 74, 160), 10.),
            ],
        ),
        scene(
            "group_opacity",
            "blending",
            (240., 130.),
            PAPER,
            vec![
                (
                    div()
                        .absolute()
                        .left(10.)
                        .top(10.)
                        .w(110.)
                        .h(110.)
                        .opacity(0.5)
                        .child(rect(0., 0., 70., 70., red, 0.).0)
                        .child(rect(40., 40., 70., 70., BLUE, 0.).0),
                    format!(
                        "<div style=\"position:absolute;left:10px;top:10px;width:110px;height:110px;opacity:0.5\">{}{}</div>",
                        rect(0., 0., 70., 70., red, 0.).1,
                        rect(40., 40., 70., 70., BLUE, 0.).1
                    ),
                ),
                (
                    div()
                        .absolute()
                        .left(125.)
                        .top(10.)
                        .w(110.)
                        .h(110.)
                        .isolated(true)
                        .opacity(0.5)
                        .child(rect(0., 0., 70., 70., red, 0.).0)
                        .child(rect(40., 40., 70., 70., BLUE, 0.).0),
                    format!(
                        "<div style=\"position:absolute;left:125px;top:10px;width:110px;height:110px;opacity:0.5\">{}{}</div>",
                        rect(0., 0., 70., 70., red, 0.).1,
                        rect(40., 40., 70., 70., BLUE, 0.).1
                    ),
                ),
            ],
        ),
        // Opacity over a drop shadow fades the two as one, as CSS's does:
        // where the box covers its shadow, the shadow doesn't show through.
        scene("opacity_drop_shadow", "blending", (380., 100.), PAPER, {
            let faded = |x: f32,
                         fill: Color,
                         radius: f32,
                         opacity: f32,
                         (dx, dy, blur, shadow): (f32, f32, f32, Color)| {
                let (v, s) = placed(x, 15., 70., 55.);
                (
                    v.bg(fill)
                        .rounded(radius)
                        .opacity(opacity)
                        .drop_shadow(dx, dy, blur, shadow),
                    el(&format!(
                        "{s}background:{};border-radius:{radius}px;opacity:{opacity};\
                         filter:drop-shadow({dx}px {dy}px {blur}px {})",
                        css(fill),
                        css(shadow)
                    )),
                )
            };
            let card = {
                let (v, s) = placed(190., 15., 70., 55.);
                let shadow = Color(0, 0, 0, 90);
                (
                    v.bg(PAPER)
                        .rounded(8.)
                        .opacity(0.6)
                        .drop_shadow(0., 4., 8., shadow)
                        .child(rect(10., 10., 40., 20., BLUE, 4.).0),
                    format!(
                        "<div style=\"{s}background:{};border-radius:8px;opacity:0.6;\
                         filter:drop-shadow(0px 4px 8px {})\">{}</div>",
                        css(PAPER),
                        css(shadow),
                        rect(10., 10., 40., 20., BLUE, 4.).1
                    ),
                )
            };
            vec![
                faded(10., BLUE, 10., 0.5, (0., 8., 6., Color(0, 0, 0, 153))),
                faded(100., Color(220, 38, 38, 255), 0., 0.5, (10., 10., 0., BLUE)),
                card,
                faded(280., INK, 6., 0.25, (6., 6., 2., Color(22, 163, 74, 255))),
            ]
        }),
        scene(
            "text_body",
            "text",
            (400., 120.),
            PAPER,
            vec![
                words(10., 10., 380., PANGRAM, 13., 400, 20., INK),
                words(10., 35., 380., PANGRAM, 11., 500, 16., INK),
                words(
                    10.,
                    55.,
                    380.,
                    PANGRAM,
                    15.,
                    400,
                    22.,
                    Color(75, 85, 99, 255),
                ),
                words(10., 82., 380., PANGRAM, 13., 600, 20., BLUE),
            ],
        ),
        scene(
            "text_on_dark",
            "text",
            (400., 80.),
            NIGHT,
            vec![
                words(
                    10.,
                    10.,
                    380.,
                    PANGRAM,
                    13.,
                    400,
                    20.,
                    Color(243, 244, 246, 255),
                ),
                words(
                    10.,
                    35.,
                    380.,
                    PANGRAM,
                    13.,
                    500,
                    20.,
                    Color(156, 163, 175, 255),
                ),
            ],
        ),
        scene(
            "text_large",
            "text",
            (360., 130.),
            PAPER,
            vec![
                words(10., 10., 340., "Quartz 48,213", 32., 600, 40., INK),
                words(10., 60., 340., "Requests per second", 24., 400, 30., INK),
                words(10., 98., 340., "Light 300 at 20", 20., 300, 26., BLUE),
            ],
        ),
        scene(
            "paragraph_wrap",
            "layout",
            (260., 140.),
            PAPER,
            vec![words(10., 10., 220., PARAGRAPH, 14., 400, 0., INK)],
        ),
        scene(
            "line_height_normal",
            "layout",
            (260., 140.),
            PAPER,
            vec![
                words(10., 10., 240., "Thirteen at normal", 13., 400, 0., INK),
                words(10., 40., 240., "Twelve at normal", 12., 400, 0., INK),
                words(10., 70., 240., "Eighteen at normal", 18., 400, 0., INK),
                words(10., 100., 240., "Twenty-eight", 28., 400, 0., INK),
            ],
        ),
        // The platform's UI font: zgx's default sans-serif, CSS's `system-ui`.
        scene(
            "line_height_system",
            "layout",
            (340., 170.),
            PAPER,
            [(10., 12.), (32., 13.), (56., 14.), (80., 16.), (106., 20.), (136., 24.)]
                .into_iter()
                .map(|(y, size)| {
                    (
                        text("System font at normal")
                            .absolute()
                            .left(10.)
                            .top(y)
                            .w(320.)
                            .text_size(size)
                            .text_color(INK),
                        format!(
                            "<div style=\"position:absolute;left:10px;top:{y}px;width:320px;font:400 {size}px system-ui;color:{}\">System font at normal</div>",
                            css(INK)
                        ),
                    )
                })
                .collect(),
        ),
        {
            let chip = |i: usize, label: &'static str| {
                (
                    div()
                        .id(format!("chip{i}"))
                        .px(10.)
                        .py(4.)
                        .bg(Color(229, 231, 235, 255))
                        .rounded(6.)
                        .child(
                            text(label)
                                .id(format!("chip{i}.text"))
                                .font_family("Geist")
                                .text_size(13.)
                                .text_color(INK),
                        ),
                    format!(
                        "<div id=\"chip{i}\" style=\"padding:4px 10px;background:{};border-radius:6px;font:400 13px Geist;color:{}\"><span id=\"chip{i}.text\">{label}</span></div>",
                        css(Color(229, 231, 235, 255)),
                        css(INK)
                    ),
                )
            };
            let chips = [
                "Inbox",
                "Drafts",
                "Sent mail",
                "Archive",
                "Spam",
                "Trash",
                "Labels",
            ];
            let mut row = div()
                .absolute()
                .left(10.)
                .top(10.)
                .w(240.)
                .flex_row()
                .flex_wrap()
                .gap(6.);
            let mut html = String::new();
            for (i, c) in chips.into_iter().enumerate() {
                let (v, h) = chip(i, c);
                row = row.child(v);
                html.push_str(&h);
            }
            let mut chips_scene = scene(
                "flex_chips",
                "layout",
                (260., 120.),
                PAPER,
                vec![(
                    row,
                    format!(
                        "<div style=\"position:absolute;left:10px;top:10px;width:240px;display:flex;flex-direction:row;flex-wrap:wrap;gap:6px\">{html}</div>"
                    ),
                )],
            );
            for i in 0..chips.len() {
                chips_scene.ids.push(format!("chip{i}"));
                chips_scene.ids.push(format!("chip{i}.text"));
            }
            chips_scene
        },
        // A focused field, its caret after its text: focused once mounted
        // (`Scene::after_mount`), as a script focuses Chrome's.
        scene("field_caret", "editing", (240., 56.), PAPER, vec![field()]).after_mount(
            |ui, handle| focus_field(ui, handle, 14),
            "const f = document.querySelector('input'); f.focus(); f.setSelectionRange(14, 14);",
        ),
        // Its first word selected, a square wash of one colour in both,
        // the glyphs over it their own.
        scene(
            "field_selection",
            "editing",
            (240., 56.),
            PAPER,
            vec![field_with(
                "Retained views",
                |editor| editor.selection_color(Color(191, 219, 254, 255)).selection_radius(0.),
                "input::selection{background:rgb(191,219,254);color:rgb(24,24,27)}",
            )],
        )
        .after_mount(
            |ui, handle| select_field(ui, handle, 0, 8),
            "const f = document.querySelector('input'); f.focus(); f.setSelectionRange(0, 8);",
        ),
        // An empty field's placeholder, in its own colour.
        scene(
            "field_placeholder",
            "editing",
            (240., 56.),
            PAPER,
            vec![{
                let (view, html) = field_with(
                    "",
                    |editor| editor.placeholder("Search views").placeholder_color(GREY),
                    "input::placeholder{color:rgb(156,163,175);opacity:1}",
                );
                (view, html.replace("<input ", "<input placeholder=\"Search views\" "))
            }],
        ),
        // Its caret before its text: at the line's start, not half before it.
        scene("field_caret_start", "editing", (240., 56.), PAPER, vec![field()]).after_mount(
            |ui, handle| focus_field(ui, handle, 0),
            "const f = document.querySelector('input'); f.focus(); f.setSelectionRange(0, 0);",
        ),
    ]
    .into_iter()
    .chain(borders::scenes())
    .chain(shadows::scenes())
    .chain(outlines::scenes())
    .chain(filters::scenes())
    .chain(groups::scenes())
    .chain(clips::scenes())
    .chain(text_breadth::scenes())
    .chain(transforms::scenes())
    .chain(backgrounds::scenes())
    .chain(colors::scenes())
    .chain(controls::scenes())
    .chain(coverage::scenes())
    .chain(scrollbars::scenes())
    .chain(svg_icons::scenes())
    .chain(apps::scenes())
    .chain(motion::scenes())
    .chain(scaled::scenes())
    .collect()
}

/// Every scene, in `render`'s order: zgx-dom's `dom_parity` mounts them as a
/// page's (crates/zgx-dom/examples/dom_parity.rs).
pub(crate) fn every_scene() -> Vec<Scene> {
    scenes().into_iter().chain(svg::scenes()).collect()
}

/// Opened at `#geometry`, a page writes where Chrome laid out each element
/// with an id, as `render`'s JSON has zgx's, into a `<pre>` that
/// `--dump-dom` shows.
const GEOMETRY: &str = r##"<script>
if (location.hash == "#geometry") addEventListener("load", () => document.fonts.ready.then(() => {
  const px = devicePixelRatio, out = {};
  for (const e of document.querySelectorAll("[id]")) {
    const g = {}, r = e.getBoundingClientRect();
    if (e.tagName != "SPAN") g.box = [r.left * px, r.top * px, r.width * px, r.height * px];
    const t = e.childNodes.length == 1 && e.firstChild.nodeType == 3 ? e.firstChild : null;
    if (t) {
      const s = t.data, tops = [];
      let bottom = -Infinity;
      g.glyphs = {};
      for (let i = 0; i < s.length; i++) {
        const range = document.createRange();
        range.setStart(t, i);
        range.setEnd(t, i + 1);
        const q = range.getClientRects()[0];
        if (!q) continue;
        g.glyphs[i] = q.left * px;
        // A space where a line breaks may report the next line's top.
        if (/\s/.test(s[i])) continue;
        // A character below the last one starts a line; on one line, a
        // fallback font's taller box (an emoji's, CJK's) overlaps it.
        if (q.top >= bottom - 1) tops.push(q.top);
        bottom = q.bottom;
      }
      // A character's box is its font's ascent above the baseline, which an
      // empty inline-block at the start sits on.
      const probe = document.createElement("span");
      probe.style.cssText = "display:inline-block;width:0;height:0";
      e.prepend(probe);
      const ascent = probe.getBoundingClientRect().top - tops[0];
      probe.remove();
      // The lines it shows: a clamped text's go on past its box, hidden,
      // as zgx's side has them (`geometry`).
      const last = Math.round(r.bottom * px);
      g.lines = tops.map(top => (top + ascent) * px).filter(y => Math.round(y) <= last);
    }
    out[e.id] = g;
  }
  const pre = document.createElement("pre");
  pre.id = "geometry";
  pre.textContent = JSON.stringify(out);
  document.documentElement.append(pre);
}));
</script>"##;

/// Scene `name`'s view, for the parity scenes mounted as DOM
/// (crates/zgx-dom/examples/parity.rs).
#[cfg(target_arch = "wasm32")]
pub(crate) fn view_of(name: &str) -> Option<View> {
    scenes()
        .into_iter()
        .find(|scene| scene.name == name)
        .map(|scene| scene.view)
}

fn page(scene: &Scene, faces: &str) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>{faces}html,body{{margin:0;padding:0;overflow:hidden}}body{{position:relative;width:{}px;height:{}px;background:{};-webkit-font-smoothing:antialiased}}</style>{GEOMETRY}</head><body>{}</body></html>",
        scene.width,
        scene.height,
        css(scene.ground),
        scene.html
    );
    if let Some((_, script)) = scene.after_mount {
        // Before the page's load, which measures it.
        let at = out.len() - "</body></html>".len();
        out.insert_str(at, &format!("<script>{script}</script>"));
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
/// Where zgx laid out scene `name`'s elements `ids`, as JSON, in device
/// pixels: see the module's comment. Baselines are where the renderer draws
/// them: each text laid out again in `fonts` as it is drawn.
#[cfg(not(target_arch = "wasm32"))]
fn geometry(
    name: &str,
    ids: &[String],
    ui: &Ui,
    handle: &zgx::compose::ViewHandle,
    fonts: &std::cell::RefCell<cosmic_text::FontSystem>,
    scale: f32,
) -> String {
    let tree = ui.scene.borrow();
    let mut out = Vec::new();
    for id in ids {
        let node = handle
            .find(id)
            .unwrap_or_else(|| panic!("{name}: no element {id}"));
        let b = tree.bounds(node);
        let mut g = String::new();
        if !id.ends_with(".text") {
            let _ = write!(
                g,
                "\"box\":[{},{},{},{}]",
                b.x * scale,
                b.y * scale,
                b.width * scale,
                b.height * scale
            );
        }
        if let (
            Some(lines),
            zgx::scene::NodeKind::Text {
                text, font_size, ..
            },
        ) = (tree.text_lines(node), tree.kind(node))
        {
            let laid = zgx_gpu::text::ShapedText::with_font(
                &mut fonts.borrow_mut(),
                text.to_string(),
                *font_size,
                Some(b.width),
                tree.font(node),
            );
            // The lines it shows: a clamped text's (`truncate`, `line_clamp`)
            // go on past its box, hidden.
            let bottom = ((b.y + b.height) * scale).round();
            let baselines: Vec<String> = laid
                .drawn_baselines(scale)
                .iter()
                .map(|y| (b.y * scale).round() + y)
                .take_while(|&y| y <= bottom)
                .map(|y| format!("{y}"))
                .collect();
            let mut glyphs = Vec::new();
            for line in lines.iter().take(baselines.len().max(1)) {
                // Each grapheme's left edge, by where it starts in the text
                // as the page counts (UTF-16 code units): the left of its
                // selection, as the page's script measures it (a Range's
                // client rects), whichever way its run goes and wherever a
                // direction changes beside it; in the window's points, as the
                // node's box.
                use unicode_segmentation::UnicodeSegmentation;
                let start = line.range.start;
                for (at, grapheme) in text[line.range.clone()].grapheme_indices(true) {
                    let from = start + at;
                    let rects = laid.selection(from..from + grapheme.len());
                    let Some(left) = rects.iter().map(|r| r.x).reduce(f32::min) else {
                        continue;
                    };
                    let index = text[..from].encode_utf16().count();
                    glyphs.push(format!("\"{index}\":{}", (b.x + left) * scale));
                }
            }
            if !g.is_empty() {
                g.push(',');
            }
            let _ = write!(
                g,
                "\"lines\":[{}],\"glyphs\":{{{}}}",
                baselines.join(","),
                glyphs.join(",")
            );
        }
        out.push(format!("\"{id}\":{{{g}}}"));
    }
    format!("{{{}}}", out.join(","))
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Draws `name` again while a frame went without pixels it waited for (an
/// image still decoding, a shadow's corner tile refused that frame), as a
/// window's host does (`GpuRenderer::images_decoded`): what is recorded is
/// what a window shows once it settles, not its first frame's stand-in.
/// One that never settles fails the run rather than record the stand-in.
#[cfg(not(target_arch = "wasm32"))]
fn settle(gpu: &mut GpuRenderer, ui: &Ui, name: &str) {
    const FRAMES: u32 = 100;
    for _ in 0..FRAMES {
        if !gpu.images_decoded() {
            return;
        }
        // Decoding goes on off this thread: a moment for it. All of it
        // again, as a host's next frame is after one went without.
        std::thread::sleep(std::time::Duration::from_millis(5));
        let scene = ui.scene.borrow();
        let whole = [scene.bounds(scene.root())];
        gpu.render(&scene, &whole).unwrap();
    }
    panic!("{name} still waited for pixels after {FRAMES} frames");
}

#[cfg(not(target_arch = "wasm32"))]
fn render(dir: &std::path::Path, scale: f32) {
    std::fs::create_dir_all(dir).unwrap();
    let faces = format!(
        "@font-face{{font-family:Geist;src:url(data:font/ttf;base64,{}) format('truetype');font-weight:100 900}}\
         @font-face{{font-family:'Geist Single';src:url(data:font/ttf;base64,{}) format('truetype')}}",
        base64(GEIST),
        base64(GEIST_SINGLE),
    );
    let mut index = String::new();
    // `run.py --only`: the scenes named, or of the categories named, or
    // whose names start with one ending in `*` (`text_*`); none, every one.
    let only = std::env::var("ZGX_PARITY_ONLY").unwrap_or_default();
    let wanted: Vec<&str> = only.split(',').filter(|s| !s.is_empty()).collect();
    let chosen = |scene: &Scene| {
        wanted.is_empty()
            || wanted.iter().any(|want| match want.strip_suffix('*') {
                Some(prefix) => scene.name.starts_with(prefix),
                None => scene.name == *want || scene.category == *want,
            })
    };
    for scene in every_scene().into_iter().filter(chosen) {
        let (w, h) = (
            (scene.width * scale).round() as u32,
            (scene.height * scale).round() as u32,
        );
        let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
        if index.is_empty() {
            let info = gpu.adapter_info();
            eprintln!("zgx on {} ({:?})", info.name, info.backend);
        }
        gpu.set_scale_factor(scale);
        for font in [GEIST, GEIST_SINGLE] {
            zgx_gpu::text::FontData::new(font)
                .unwrap()
                .install(&mut gpu.text_system().borrow_mut());
        }
        let mut ui = Ui::new(scene.width, scene.height);
        // As a window's host does: boxes on whole device pixels.
        ui.scene.borrow_mut().set_pixel_scale(scale);
        gpu.install_text(&mut ui.scene.borrow_mut());
        let handle = ui.mount(scene.view);
        ui.prepare_frame();
        if let Some((after_mount, _)) = scene.after_mount {
            after_mount(&mut ui, &handle);
            ui.prepare_frame();
        }
        let damage = ui.scene.borrow_mut().flush().damage;
        gpu.render(&ui.scene.borrow(), &damage).unwrap();
        settle(&mut gpu, &ui, scene.name);
        let pixels = gpu.readback().unwrap();
        std::fs::write(
            dir.join(format!("{}@{scale}x.zgx.json", scene.name)),
            geometry(
                scene.name,
                &scene.ids,
                &ui,
                &handle,
                &gpu.text_system(),
                scale,
            ),
        )
        .unwrap();
        drop(handle);
        image::RgbaImage::from_raw(w, h, pixels)
            .unwrap()
            .save(dir.join(format!("{}@{scale}x.zgx.png", scene.name)))
            .unwrap();
        std::fs::write(
            dir.join(format!("{}.html", scene.name)),
            page(
                &Scene {
                    view: div(),
                    ..scene
                },
                &faces,
            ),
        )
        .unwrap();
        let _ = writeln!(
            index,
            "{}\t{}\t{}\t{}",
            scene.name, scene.category, scene.width, scene.height
        );
    }
    std::fs::write(dir.join("scenes.tsv"), index).unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
#[cfg(not(target_arch = "wasm32"))]
struct Tally {
    sum: f64,
    channels: f64,
    far: f64,
    pixels: f64,
    edge_sum: f64,
    edge_channels: f64,
}
#[cfg(not(target_arch = "wasm32"))]
impl Tally {
    fn add(&mut self, o: &Tally) {
        self.sum += o.sum;
        self.channels += o.channels;
        self.far += o.far;
        self.pixels += o.pixels;
        self.edge_sum += o.edge_sum;
        self.edge_channels += o.edge_channels;
    }
    fn row(&self) -> String {
        format!(
            "{:6.2} {:7.2}% {:6.2}",
            self.sum / self.channels.max(1.),
            100. * self.far / self.pixels.max(1.),
            self.edge_sum / self.edge_channels.max(1.)
        )
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// How `a` differs from `b` (the reference, whose changes mark edges), RGB.
#[cfg(not(target_arch = "wasm32"))]
fn compare(a: &image::RgbaImage, b: &image::RgbaImage) -> Tally {
    let (w, h) = b.dimensions();
    assert_eq!(a.dimensions(), (w, h), "pictures of different sizes");
    let luma = |x: u32, y: u32| {
        let p = b.get_pixel(x, y).0;
        i32::from(p[0]) * 2 + i32::from(p[1]) * 5 + i32::from(p[2])
    };
    let mut t = Tally::default();
    for y in 0..h {
        for x in 0..w {
            let (p, q) = (a.get_pixel(x, y).0, b.get_pixel(x, y).0);
            let mut worst = 0;
            let mut sum = 0;
            for i in 0..3 {
                let d = p[i].abs_diff(q[i]);
                worst = worst.max(d);
                sum += u32::from(d);
            }
            t.sum += f64::from(sum);
            t.channels += 3.;
            t.pixels += 1.;
            if worst > 2 {
                t.far += 1.;
            }
            let here = luma(x, y);
            let mut edge = false;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && (nx as u32) < w && (ny as u32) < h {
                    edge |= (luma(nx as u32, ny as u32) - here).abs() > 16;
                }
            }
            if edge {
                t.edge_sum += f64::from(sum);
                t.edge_channels += 3.;
            }
        }
    }
    t
}

#[cfg(not(target_arch = "wasm32"))]
fn diff(dir: &std::path::Path, scale: &str, a: &str, b: &str) {
    let index = std::fs::read_to_string(dir.join("scenes.tsv")).unwrap();
    let mut by_category: BTreeMap<String, Tally> = BTreeMap::new();
    let mut all = Tally::default();
    println!(
        "{:<22} {:<10} {:>6} {:>8} {:>6}",
        "scene", "category", "mean", ">2/255", "edges"
    );
    for line in index.lines() {
        let mut f = line.split('\t');
        let (name, category) = (f.next().unwrap(), f.next().unwrap());
        let open = |tag: &str| {
            let path = dir.join(format!("{name}@{scale}x.{tag}.png"));
            image::open(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
                .to_rgba8()
        };
        let t = compare(&open(a), &open(b));
        println!("{name:<22} {category:<10} {}", t.row());
        by_category.entry(category.into()).or_default().add(&t);
        all.add(&t);
    }
    println!();
    for (category, t) in &by_category {
        println!("{:<22} {category:<10} {}", "", t.row());
    }
    println!("{:<22} {:<10} {}", "", "all", all.row());
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    // macOS thickens text by its colour as AppKit draws it (font smoothing,
    // `text::smoothing`), and keeps that weight on purpose: Chrome draws
    // without it. The harness compares the rest, unsmoothed on both sides.
    zgx_gpu::text::set_font_smoothing(Some(false));
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["render", dir, scale] => render(dir.as_ref(), scale.parse().expect("a scale")),
        ["diff", dir, scale, a, b] => diff(dir.as_ref(), scale, a, b),
        _ => {
            eprintln!("chrome_parity render <dir> <scale> | diff <dir> <scale> <a> <b>");
            std::process::exit(2);
        }
    }
}
