//! SVG icons as an interface draws them: the same document drawn by zgx
//! (its SVG view) and inline in Chrome's page, each fitted to its box as
//! `viewBox` meets it (svg.rs has the `svg` category's feature panes).
use super::{INK, PAPER, Scene, scene};
use std::sync::Arc;
use zgx::compose::prelude::*;

/// `body` as an SVG document of `view` units a side, drawn in a box at
/// (`x`, `y`), `size` square, in both.
fn icon(x: f32, y: f32, size: f32, view: f32, body: &str) -> (View, String) {
    let doc = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {view} {view}\" width=\"{size}\" height=\"{size}\">{body}</svg>"
    );
    let data = SvgData::new(doc.clone().into_bytes()).unwrap();
    (
        svg("icon", Arc::new(data))
            .absolute()
            .left(x)
            .top(y)
            .w(size)
            .h(size),
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{size}px;height:{size}px;line-height:0\">{doc}</div>"
        ),
    )
}

/// A check in a circle, stroked as an interface's line icons are: 2 units
/// on a 24-unit grid, round caps and joins.
const CHECK: &str = "<g fill=\"none\" stroke=\"#18181b\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M8 12.5l2.5 2.5L16 9.5\"/></g>";
/// A gear-like outline: straight and curved strokes, a hole.
const COG: &str = "<g fill=\"none\" stroke=\"#2563eb\" stroke-width=\"1.5\" stroke-linejoin=\"round\"><path d=\"M10 3h4l.6 2.4 2.1 1.2 2.4-.7 2 3.4-1.8 1.7v2.4l1.8 1.7-2 3.4-2.4-.7-2.1 1.2L14 21h-4l-.6-2.4-2.1-1.2-2.4.7-2-3.4 1.8-1.7v-2.4L2.9 8.9l2-3.4 2.4.7 2.1-1.2z\"/><circle cx=\"12\" cy=\"12\" r=\"3\"/></g>";
/// A filled ring by the even-odd rule, and a filled triangle.
const FILLS: &str = "<path fill=\"#18181b\" fill-rule=\"evenodd\" d=\"M12 2a10 10 0 1 1 0 20a10 10 0 1 1 0-20zm0 4a6 6 0 1 0 0 12a6 6 0 1 0 0-12z\"/><path fill=\"#dc2626\" d=\"M12 8l3.5 6h-7z\"/>";
/// Joins and caps on a thick polyline, a dashed line and a translucent
/// overlap.
const STROKES: &str = "<g fill=\"none\" stroke-width=\"3\"><polyline stroke=\"#18181b\" stroke-linejoin=\"miter\" points=\"3,20 8,6 13,20\"/><polyline stroke=\"#2563eb\" stroke-linejoin=\"bevel\" stroke-linecap=\"square\" points=\"15,20 18,8 21,20\"/></g><line x1=\"2\" y1=\"3\" x2=\"22\" y2=\"3\" stroke=\"#16a34a\" stroke-width=\"1.5\" stroke-dasharray=\"3 2\"/>";
/// A gradient and group opacity inside the document.
const PAINT: &str = "<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#2563eb\"/><stop offset=\"1\" stop-color=\"#dc2626\"/></linearGradient></defs><rect x=\"2\" y=\"2\" width=\"20\" height=\"20\" rx=\"5\" fill=\"url(#g)\"/><g opacity=\"0.5\"><circle cx=\"9\" cy=\"12\" r=\"5\" fill=\"#fff\"/><circle cx=\"15\" cy=\"12\" r=\"5\" fill=\"#fff\"/></g>";

pub(super) fn scenes() -> Vec<Scene> {
    let _ = INK;
    vec![
        // Line icons at the sizes interfaces use, on whole pixels and off
        // them.
        scene(
            "svg_icons",
            "svg",
            (220., 110.),
            PAPER,
            vec![
                icon(10., 10., 16., 24., CHECK),
                icon(36., 10., 20., 24., CHECK),
                icon(66., 10., 24., 24., CHECK),
                icon(100.5, 10.5, 24., 24., CHECK),
                icon(134.25, 10., 20., 24., CHECK),
                icon(164., 10., 48., 24., CHECK),
                icon(10., 60., 16., 24., COG),
                icon(36., 60., 24., 24., COG),
                icon(70., 60., 40., 24., COG),
                icon(120.5, 60.5, 20., 24., COG),
            ],
        ),
        // Fills, joins, caps, dashes and paint servers, large enough that
        // their edges are most of the picture.
        scene(
            "svg_shapes",
            "svg",
            (260., 80.),
            PAPER,
            vec![
                icon(10., 10., 60., 24., FILLS),
                icon(80., 10., 60., 24., STROKES),
                icon(150., 10., 60., 24., PAINT),
                icon(220., 10., 24., 24., FILLS),
                icon(220., 40., 24., 24., PAINT),
            ],
        ),
    ]
}
