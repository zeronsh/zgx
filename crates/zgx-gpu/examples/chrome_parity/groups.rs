//! CSS's groups: what `isolation`, `opacity`, `filter`, a transform, a clip
//! and `mix-blend-mode` itself bound a blended child to, and the order
//! `filter`, `opacity` and `mix-blend-mode` apply in on one element, against
//! Chrome's.
use super::{PAPER, Scene, css, placed, scene};
use zgx::compose::prelude::*;
use zgx::decoration::{CssClipPath, CssFilter};
use zgx::scene::{BlendMode, Color};

const GOLD: Color = Color(234, 179, 8, 255);
const TEAL: Color = Color(20, 184, 166, 255);
const SKY: Color = Color(56, 189, 248, 255);
const RED: Color = Color(220, 38, 38, 255);
const BLUE: Color = Color(37, 99, 235, 204);

/// What a group's element is given: its view's, and its CSS.
type Given = (fn(View) -> View, &'static str);

/// The page under a cell `w` by `h` at (`x`, `y`): its left half gold, its
/// right teal.
fn page(x: f32, y: f32, w: f32, h: f32) -> Vec<(View, String)> {
    [(0., GOLD), (w / 2., TEAL)]
        .into_iter()
        .map(|(dx, c)| {
            let (v, s) = placed(x + dx, y, w / 2., h);
            (
                v.bg(c),
                format!("<div style=\"{s}background:{}\"></div>", css(c)),
            )
        })
        .collect()
}

/// A box of `c` at (`x`, `y`) in its parent, `w` by `h`.
fn child(x: f32, y: f32, w: f32, h: f32, c: Color) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    (
        v.bg(c),
        format!("<div style=\"{s}background:{}\"></div>", css(c)),
    )
}

/// A cell over the page: a parent given `parent`, holding a red box mixed
/// by `mode` over the page, and over a sky band under it where `band`.
fn bounded(x: f32, y: f32, (given, style): Given, mode: &str, band: bool) -> Vec<(View, String)> {
    let (w, h) = (64., 64.);
    let mut items = page(x, y, w, h);
    let (v, s) = placed(x, y, w, h);
    let blend = BlendMode::parse(mode).unwrap_or_else(|| panic!("{mode} reads"));
    let band = match band {
        true => child(0., 0., w, 26., SKY),
        false => (div(), String::new()),
    };
    let (r, rs) = child(10., 12., 44., 44., RED);
    let red = (
        r.blend(blend),
        rs.replacen(
            "background:",
            &format!("mix-blend-mode:{mode};background:"),
            1,
        ),
    );
    items.push((
        given(v).child(band.0).child(red.0),
        format!("<div style=\"{s}{style}\">{}{}</div>", band.1, red.1),
    ));
    items
}

/// A cell over the page: an element given `element`, holding a red box and
/// a translucent blue one over it.
fn grouped(x: f32, y: f32, (given, style): Given) -> Vec<(View, String)> {
    let (w, h) = (80., 64.);
    let mut items = page(x, y, w, h);
    let (v, s) = placed(x, y, w, h);
    let red = child(8., 8., 44., 40., RED);
    let blue = child(28., 20., 44., 36., BLUE);
    items.push((
        given(v).child(red.0).child(blue.0),
        format!("<div style=\"{s}{style}\">{}{}</div>", red.1, blue.1),
    ));
    items
}

fn filter(text: &str) -> CssFilter {
    CssFilter::parse(text).unwrap_or_else(|| panic!("{text} reads"))
}

pub(super) fn scenes() -> Vec<Scene> {
    // What bounds a blended child: nothing (the page shows through), then
    // each of CSS's isolated groups.
    let parents: [Given; 5] = [
        (|v| v, ""),
        (|v| v.isolated(true), "isolation:isolate;"),
        (|v| v.opacity(0.9), "opacity:0.9;"),
        (
            |v| v.css_filter(filter("saturate(0.5)")),
            "filter:saturate(0.5);",
        ),
        (|v| v.scale(0.9), "transform:scale(0.9);"),
    ];
    let more: [Given; 5] = [
        (
            |v| v.css_clip_path(CssClipPath::parse("inset(0 round 10px)").unwrap()),
            "clip-path:inset(0 round 10px);",
        ),
        (|v| v.blend(BlendMode::Screen), "mix-blend-mode:screen;"),
        (
            |v| v.overflow_hidden().rounded(10.),
            "overflow:hidden;border-radius:10px;",
        ),
        (
            |v| v.isolated(true).opacity(0.5),
            "isolation:isolate;opacity:0.5;",
        ),
        (
            |v| v.css_filter(filter("brightness(1.2)")).opacity(0.8),
            "filter:brightness(1.2);opacity:0.8;",
        ),
    ];
    let mut isolation = Vec::new();
    for (row, (parents, mode, band)) in [
        (&parents, "multiply", true),
        (&parents, "difference", true),
        (&more, "multiply", true),
        // The blended box alone in its parent: nothing overlaps it there.
        (&parents, "multiply", false),
    ]
    .into_iter()
    .enumerate()
    {
        for (col, given) in parents.iter().enumerate() {
            let (x, y) = (10. + col as f32 * 74., 10. + row as f32 * 74.);
            isolation.extend(bounded(x, y, *given, mode, band));
        }
    }
    // One element's filter, opacity and blend: CSS filters the group, then
    // fades it, then mixes it with the page.
    let orders: [Given; 8] = [
        (
            |v| v.css_filter(filter("brightness(1.6)")).opacity(0.6),
            "filter:brightness(1.6);opacity:0.6;",
        ),
        (
            |v| v.css_filter(filter("invert(1)")).blend(BlendMode::Multiply),
            "filter:invert(1);mix-blend-mode:multiply;",
        ),
        (
            |v| v.opacity(0.5).blend(BlendMode::Multiply),
            "opacity:0.5;mix-blend-mode:multiply;",
        ),
        (
            |v| {
                v.css_filter(filter("sepia(1)"))
                    .opacity(0.7)
                    .blend(BlendMode::Screen)
            },
            "filter:sepia(1);opacity:0.7;mix-blend-mode:screen;",
        ),
        (
            |v| v.opacity(0.5).blend(BlendMode::Difference),
            "opacity:0.5;mix-blend-mode:difference;",
        ),
        // A difference kept on purpose: zgx applies brightness, contrast
        // and saturate to each child as it draws, with no layer (so a
        // button's hover brightness costs none), and a contrast past 1
        // clamps each child's colours apart. Where the translucent blue
        // lies over the red, Chrome's contrast of the two together is
        // (0, 6, 255), zgx's (51, 34, 204): about 4 levels over the cell.
        (
            |v| v.css_filter(filter("contrast(3)")),
            "filter:contrast(3);",
        ),
        (
            |v| {
                v.css_filter(filter("blur(2px)"))
                    .opacity(0.6)
                    .blend(BlendMode::Multiply)
            },
            "filter:blur(2px);opacity:0.6;mix-blend-mode:multiply;",
        ),
        (
            |v| {
                v.css_filter(filter("drop-shadow(4px 4px 0 #000)"))
                    .opacity(0.5)
                    .blend(BlendMode::Multiply)
            },
            "filter:drop-shadow(4px 4px 0 #000);opacity:0.5;mix-blend-mode:multiply;",
        ),
    ];
    let mut order = Vec::new();
    for (i, given) in orders.iter().enumerate() {
        let (x, y) = (10. + (i % 4) as f32 * 92., 10. + (i / 4) as f32 * 74.);
        order.extend(grouped(x, y, *given));
    }
    vec![
        scene(
            "isolation_blend",
            "blending",
            (380., 306.),
            PAPER,
            isolation,
        ),
        scene("group_effect_order", "blending", (380., 158.), PAPER, order),
    ]
}
