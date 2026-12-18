//! CSS's `filter` (`css_filter`), `backdrop-filter` (`css_backdrop_filter`)
//! and `mix-blend-mode` (`blend`), against Chrome's.
use super::{BLUE, INK, PAPER, Scene, css, el, placed, rect, scene};
use zgx::compose::prelude::*;
use zgx::decoration::CssFilter;
use zgx::scene::{BlendMode, Color};

/// Hues and greys for a filter to change: red, green, blue, gold, white,
/// slate.
const STRIPES: [Color; 6] = [
    Color(220, 38, 38, 255),
    Color(22, 163, 74, 255),
    Color(37, 99, 235, 255),
    Color(234, 179, 8, 255),
    Color(255, 255, 255, 255),
    Color(100, 116, 139, 255),
];

/// Six stripes, each 16 by 48, at (`x`, `y`) through `filter`.
fn swatch(x: f32, y: f32, filter: &str) -> (View, String) {
    let (v, s) = placed(x, y, 96., 48.);
    let parsed = CssFilter::parse(filter).unwrap_or_else(|| panic!("{filter} reads"));
    let mut view = v.flex_row().css_filter(parsed);
    let mut html = format!("<div style=\"{s}display:flex;flex-direction:row;filter:{filter}\">");
    for c in STRIPES {
        view = view.child(div().w(16.).h(48.).bg(c));
        html.push_str(&format!(
            "<div style=\"width:16px;height:48px;flex:none;background:{}\"></div>",
            css(c)
        ));
    }
    html.push_str("</div>");
    (view, html)
}
/// A box of `fill`, rounded `radius`, through `filter`.
fn filtered(
    (x, y, w, h): (f32, f32, f32, f32),
    fill: Color,
    radius: f32,
    filter: &str,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let parsed = CssFilter::parse(filter).unwrap_or_else(|| panic!("{filter} reads"));
    (
        v.bg(fill).rounded(radius).css_filter(parsed),
        format!(
            "<div style=\"{s}background:{};border-radius:{radius}px;filter:{filter}\"></div>",
            css(fill)
        ),
    )
}
/// Swatches through `filters`, two to a row.
fn swatches(filters: &[&str]) -> Vec<(View, String)> {
    filters
        .iter()
        .enumerate()
        .map(|(i, f)| swatch(10. + (i % 2) as f32 * 116., 10. + (i / 2) as f32 * 58., f))
        .collect()
}
/// A box, its left half orange and its right teal, mixed with what lies
/// under it by `mode`.
fn blended(x: f32, y: f32, mode: &str) -> (View, String) {
    let (v, s) = placed(x, y, 64., 28.);
    let (orange, teal) = (Color(249, 115, 22, 255), Color(20, 184, 166, 200));
    let blend = BlendMode::parse(mode).unwrap_or_else(|| panic!("{mode} reads"));
    (
        v.flex_row()
            .blend(blend)
            .child(div().w(32.).h(28.).bg(orange))
            .child(div().w(32.).h(28.).bg(teal)),
        format!(
            "<div style=\"{s}display:flex;flex-direction:row;mix-blend-mode:{mode}\">\
             <div style=\"width:32px;height:28px;flex:none;background:{}\"></div>\
             <div style=\"width:32px;height:28px;flex:none;background:{}\"></div></div>",
            css(orange),
            css(teal)
        ),
    )
}

/// Red, gold, green, blue, violet and ink bands, `h` tall in all, for a
/// backdrop filter to change.
fn bands(x: f32, y: f32, w: f32, h: f32) -> Vec<(View, String)> {
    let violet = Color(124, 58, 237, 255);
    [STRIPES[0], STRIPES[3], STRIPES[1], BLUE, violet, INK]
        .into_iter()
        .enumerate()
        .map(|(k, c)| rect(x, y + k as f32 * h / 6., w, h / 6., c, 0.))
        .collect()
}
/// A 60 by 70 pane at (`x`, `y`) filling a 4% white, rounded 10, with
/// CSS's `backdrop-filter` `filter`.
fn pane(x: f32, y: f32, filter: &str) -> (View, String) {
    let (v, s) = placed(x, y, 60., 70.);
    let fill = Color(255, 255, 255, 10);
    let parsed = CssFilter::parse(filter).unwrap_or_else(|| panic!("{filter} reads"));
    (
        v.bg(fill).rounded(10.).css_backdrop_filter(parsed),
        el(&format!(
            "{s}background:{};border-radius:10px;backdrop-filter:{filter}",
            css(fill)
        )),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let modes = [
        "normal",
        "multiply",
        "screen",
        "overlay",
        "darken",
        "lighten",
        "color-dodge",
        "color-burn",
        "hard-light",
        "soft-light",
        "difference",
        "exclusion",
        "hue",
        "saturation",
        "color",
        "luminosity",
    ];
    // Under the blended boxes: the stripes, across the scene and fading
    // from opaque at the top to half at the bottom.
    let mut under: Vec<(View, String)> = STRIPES
        .iter()
        .enumerate()
        .map(|(i, c)| rect(i as f32 * 50., 0., 50., 78., *c, 0.))
        .collect();
    under.extend(STRIPES.iter().enumerate().map(|(i, c)| {
        let half = Color(c.0, c.1, c.2, 128);
        rect(i as f32 * 50., 78., 50., 78., half, 0.)
    }));
    let mut blends = under;
    blends.extend(
        modes
            .iter()
            .enumerate()
            .map(|(i, mode)| blended(8. + (i % 4) as f32 * 74., 8. + (i / 4) as f32 * 36., mode)),
    );
    vec![
        scene(
            "filters_color",
            "filters",
            (240., 242.),
            PAPER,
            swatches(&[
                "brightness(1.4)",
                "contrast(1.8)",
                "grayscale(0.7)",
                "saturate(2.5)",
                "hue-rotate(120deg)",
                "invert(0.8)",
                "sepia(1)",
                "opacity(0.5)",
            ]),
        ),
        scene(
            "filters_chain",
            "filters",
            (240., 184.),
            PAPER,
            swatches(&[
                "brightness(2) contrast(0.5)",
                "sepia(1) hue-rotate(90deg)",
                "invert(48%) sepia(79%) saturate(2476%) hue-rotate(86deg) brightness(118%) contrast(119%)",
                "invert(1) hue-rotate(180deg)",
                "contrast(0.5) brightness(1.5) saturate(0.3)",
                "grayscale(1) brightness(1.2) opacity(0.8)",
            ]),
        ),
        scene(
            "filters_drop_shadow",
            "filters",
            (240., 150.),
            PAPER,
            vec![
                filtered(
                    (16., 16., 70., 50.),
                    BLUE,
                    12.,
                    "drop-shadow(4px 6px 8px rgba(0, 0, 0, 0.45))",
                ),
                filtered(
                    (130., 16., 70., 50.),
                    Color(234, 179, 8, 255),
                    25.,
                    "drop-shadow(0 4px 6px rgba(37, 99, 235, 0.8)) sepia(1)",
                ),
                filtered(
                    (16., 86., 70., 44.),
                    Color(22, 163, 74, 255),
                    6.,
                    "blur(2px) drop-shadow(3px 3px 4px rgba(0, 0, 0, 0.6))",
                ),
                filtered(
                    (130., 86., 70., 44.),
                    BLUE,
                    0.,
                    "drop-shadow(-4px 4px 0 #dc2626) hue-rotate(180deg)",
                ),
            ],
        ),
        scene("blend_modes", "blending", (300., 156.), PAPER, blends),
        // What lies behind four panes, through their colour filters.
        scene("backdrop_color", "filters", (330., 100.), PAPER, {
            let mut items = bands(10., 10., 310., 80.);
            items.extend([
                pane(25., 15., "grayscale(1)"),
                pane(100., 15., "invert(1)"),
                pane(175., 15., "brightness(0.5)"),
                pane(250., 15., "hue-rotate(120deg) saturate(2)"),
            ]);
            items
        }),
    ]
}
