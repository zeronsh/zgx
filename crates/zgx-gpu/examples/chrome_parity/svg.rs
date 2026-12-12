//! The `svg` category: SVG documents drawn by zgx's `svg` view and by
//! Chrome inline, the same source in both. Each scene sets out panes of one
//! feature: stroke widths, dashes, caps, joins and miters, non-scaling
//! strokes, fill rules, gradients (units, spread, transform), patterns,
//! group and element opacity, transforms, `viewBox` and
//! `preserveAspectRatio`, `currentColor` icons, and thin strokes.
use super::{Scene, scene};
use std::sync::Arc;
use zgx::compose::prelude::*;
use zgx::scene::Color;
use zgx::svg::SvgData;

const PAPER: Color = Color(255, 255, 255, 255);

/// `body` with its ids (one letter each) and their references made its
/// own: inline in a page, Chrome finds the first of an id among them all.
fn unique_ids(body: &str) -> String {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut out = body.to_owned();
    for id in ["c", "f", "g", "p"] {
        out = out
            .replace(&format!("id=\"{id}\""), &format!("id=\"{id}{n}\""))
            .replace(&format!("url(#{id})"), &format!("url(#{id}{n})"));
    }
    out
}
/// An SVG document shown as an image, `w` by `h` at (`x`, `y`), in both:
/// zgx's `svg` view and Chrome's `<img>` of the same source (whose own size,
/// `viewBox` and `preserveAspectRatio` may differ from the box).
fn image(x: f32, y: f32, (w, h): (f32, f32), source: &str) -> (View, String) {
    let data = SvgData::new(source.as_bytes().to_vec()).expect("an SVG source");
    (
        svg("image", Arc::new(data))
            .absolute()
            .left(x)
            .top(y)
            .w(w)
            .h(h),
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px\"><img style=\"display:block;width:{w}px;height:{h}px\" src=\"data:image/svg+xml;base64,{}\"></div>",
            super::base64(source.as_bytes())
        ),
    )
}
/// An SVG document `w` by `h` at (`x`, `y`): `body` inside a root of that
/// size, its `viewBox` `view` (`None`: the size itself) and the root's other
/// attributes `attrs`.
fn doc(
    x: f32,
    y: f32,
    (w, h): (f32, f32),
    view: Option<&str>,
    attrs: &str,
    body: &str,
) -> (View, String) {
    let view = view.map_or_else(|| format!("0 0 {w} {h}"), str::to_owned);
    // Ids are the page's in Chrome: each document's own.
    let body = unique_ids(body);
    let source = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"{view}\" {attrs}>{body}</svg>"
    );
    let data = SvgData::new(source.clone().into_bytes()).expect("an SVG source");
    (
        svg("pane", Arc::new(data))
            .absolute()
            .left(x)
            .top(y)
            .w(w)
            .h(h),
        format!(
            "<div style=\"position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px\">{}</div>",
            block(&source)
        ),
    )
}
/// `source` with its root a block, in the page: added to a `style` it has
/// (a second `style` attribute is dropped, and the first's with it).
fn block(source: &str) -> String {
    let root = &source[..source.find('>').unwrap_or(source.len())];
    match root.find(" style=\"") {
        Some(at) => {
            let at = at + " style=\"".len();
            format!("{}display:block;{}", &source[..at], &source[at..])
        }
        None => source.replacen("<svg ", "<svg style=\"display:block\" ", 1),
    }
}
/// A pane of the grid: 72 by 72, column `k` of row `row`.
fn pane(k: usize, row: usize, body: &str) -> (View, String) {
    doc(
        8. + k as f32 * 80.,
        8. + row as f32 * 80.,
        (72., 72.),
        None,
        "",
        body,
    )
}
/// A scene of panes, four to a row.
fn grid(name: &'static str, bodies: &[&str]) -> Scene {
    let rows = bodies.len().div_ceil(4);
    scene(
        name,
        "svg",
        (328., 8. + rows as f32 * 80.),
        PAPER,
        bodies
            .iter()
            .enumerate()
            .map(|(k, body)| pane(k % 4, k / 4, body))
            .collect(),
    )
}

pub(crate) fn scenes() -> Vec<Scene> {
    let line = |w: &str| {
        format!(
            "<path d=\"M8 12H64M8 28L64 44M36 52V68\" stroke=\"#18181b\" stroke-width=\"{w}\" fill=\"none\"/>"
        )
    };
    let widths: Vec<String> = ["0.5", "1", "1.5", "2", "3", "4.5", "6", "9"]
        .into_iter()
        .map(line)
        .collect();
    let dash = |a: &str, o: &str| {
        format!(
            "<path d=\"M8 10H64\" stroke=\"#2563eb\" stroke-width=\"2\" stroke-dasharray=\"{a}\" stroke-dashoffset=\"{o}\"/>\
             <circle cx=\"36\" cy=\"44\" r=\"22\" fill=\"none\" stroke=\"#18181b\" stroke-width=\"3\" stroke-dasharray=\"{a}\" stroke-dashoffset=\"{o}\"/>"
        )
    };
    let dashes = [
        dash("4 2", "0"),
        dash("8 4 2 4", "0"),
        dash("6", "3"),
        dash("1 3", "0"),
        dash("10 5", "-7"),
        dash("0 6", "0").replace(
            "stroke-width=\"3\"",
            "stroke-width=\"5\" stroke-linecap=\"round\"",
        ),
        dash("12 4 4 4", "20"),
        dash("3.5 1.5", "0.75"),
    ];
    let cap = |c: &str| {
        format!(
            "<path d=\"M16 14H56M16 36L56 52\" stroke=\"#2563eb\" stroke-width=\"10\" stroke-linecap=\"{c}\" fill=\"none\"/>\
             <path d=\"M16 14H56M16 36L56 52\" stroke=\"#fff\" stroke-width=\"1\" fill=\"none\"/>"
        )
    };
    let join = |j: &str, limit: &str, d: &str| {
        format!(
            "<path d=\"{d}\" stroke=\"#18181b\" stroke-width=\"8\" stroke-linejoin=\"{j}\" stroke-miterlimit=\"{limit}\" fill=\"none\"/>"
        )
    };
    let zigzag = "M10 60L24 14L38 60L52 22L62 60";
    let caps_joins = [
        cap("butt"),
        cap("round"),
        cap("square"),
        join("miter", "4", zigzag),
        join("round", "4", zigzag),
        join("bevel", "4", zigzag),
        join("miter", "1", "M12 20L60 36L12 52"),
        join("miter", "10", "M12 26L60 36L12 46"),
    ];
    let scaled = |effect: &str, transform: &str| {
        format!(
            "<g transform=\"{transform}\"><rect x=\"4\" y=\"4\" width=\"20\" height=\"20\" fill=\"none\" stroke=\"#2563eb\" stroke-width=\"2\" {effect}/>\
             <circle cx=\"14\" cy=\"14\" r=\"5\" fill=\"none\" stroke=\"#18181b\" stroke-width=\"1\" {effect}/></g>"
        )
    };
    let non_scaling = [
        scaled("", "scale(2.5)"),
        scaled("vector-effect=\"non-scaling-stroke\"", "scale(2.5)"),
        scaled("", "scale(2.5 1.2)"),
        scaled("vector-effect=\"non-scaling-stroke\"", "scale(2.5 1.2)"),
        scaled("", "translate(36 0) rotate(45) scale(1.8)"),
        scaled(
            "vector-effect=\"non-scaling-stroke\"",
            "translate(36 0) rotate(45) scale(1.8)",
        ),
        scaled("", "matrix(2 0.4 -0.6 1.6 12 4)"),
        scaled(
            "vector-effect=\"non-scaling-stroke\"",
            "matrix(2 0.4 -0.6 1.6 12 4)",
        ),
    ];
    let star = "M36 4L45 64L6 24H66L27 64Z";
    let rings = "M36 6A30 30 0 1 1 35.99 6ZM36 18A18 18 0 1 1 35.99 18ZM36 28A8 8 0 1 0 36.01 28Z";
    let squares = "M8 8H64V64H8ZM20 20H52V52H20ZM28 28V44H44V28Z";
    let rule = |d: &str, r: &str| format!("<path d=\"{d}\" fill=\"#2563eb\" fill-rule=\"{r}\"/>");
    let clip = |r: &str| {
        format!(
            "<clipPath id=\"c\"><path d=\"{star}\" clip-rule=\"{r}\"/></clipPath>\
             <rect width=\"72\" height=\"72\" fill=\"#dc2626\" clip-path=\"url(#c)\"/>"
        )
    };
    let fill_rules = [
        rule(star, "nonzero"),
        rule(star, "evenodd"),
        rule(rings, "nonzero"),
        rule(rings, "evenodd"),
        rule(squares, "nonzero"),
        rule(squares, "evenodd"),
        clip("nonzero"),
        clip("evenodd"),
    ];
    let linear = |attrs: &str, shape: &str| {
        format!(
            "<linearGradient id=\"g\" {attrs}><stop offset=\"0\" stop-color=\"#2563eb\"/>\
             <stop offset=\"0.5\" stop-color=\"#f59e0b\"/><stop offset=\"1\" stop-color=\"#dc2626\" stop-opacity=\"0.4\"/></linearGradient>{shape}"
        )
    };
    let fill_box = "<rect x=\"6\" y=\"6\" width=\"60\" height=\"60\" fill=\"url(#g)\"/>";
    let fill_wide = "<rect x=\"4\" y=\"20\" width=\"64\" height=\"32\" fill=\"url(#g)\"/>";
    let linears = [
        linear("", fill_box),
        linear("x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"", fill_wide),
        linear(
            "gradientUnits=\"userSpaceOnUse\" x1=\"20\" y1=\"0\" x2=\"52\" y2=\"0\"",
            fill_box,
        ),
        linear(
            "gradientUnits=\"userSpaceOnUse\" x1=\"28\" y1=\"0\" x2=\"44\" y2=\"0\" spreadMethod=\"reflect\"",
            fill_box,
        ),
        linear(
            "gradientUnits=\"userSpaceOnUse\" x1=\"28\" y1=\"0\" x2=\"44\" y2=\"0\" spreadMethod=\"repeat\"",
            fill_box,
        ),
        linear("gradientTransform=\"rotate(60 0.5 0.5)\"", fill_box),
        linear(
            "x1=\"0.3\" x2=\"0.6\" spreadMethod=\"repeat\" gradientTransform=\"skewX(20)\"",
            fill_wide,
        ),
        linear(
            "",
            "<path d=\"M8 36C20 8 52 8 64 36\" stroke=\"url(#g)\" stroke-width=\"8\" fill=\"none\"/>\
             <circle cx=\"36\" cy=\"52\" r=\"14\" fill=\"none\" stroke=\"url(#g)\" stroke-width=\"4\"/>",
        ),
    ];
    let radial = |attrs: &str, shape: &str| {
        format!(
            "<radialGradient id=\"g\" {attrs}><stop offset=\"0\" stop-color=\"#fef3c7\"/>\
             <stop offset=\"0.6\" stop-color=\"#16a34a\"/><stop offset=\"1\" stop-color=\"#1e3a8a\"/></radialGradient>{shape}"
        )
    };
    let radials = [
        radial("", fill_box),
        radial("", fill_wide),
        radial("fx=\"0.25\" fy=\"0.3\"", fill_box),
        radial("r=\"0.2\" spreadMethod=\"reflect\"", fill_box),
        radial("r=\"0.2\" spreadMethod=\"repeat\"", fill_box),
        radial(
            "gradientUnits=\"userSpaceOnUse\" cx=\"24\" cy=\"30\" r=\"40\" fx=\"50\" fy=\"40\"",
            fill_box,
        ),
        radial(
            "gradientTransform=\"translate(0.5 0.5) scale(1 0.4) rotate(30) translate(-0.5 -0.5)\"",
            fill_box,
        ),
        radial("fr=\"0.15\" r=\"0.45\"", fill_box),
    ];
    let pattern = |attrs: &str, content: &str| {
        format!(
            "<pattern id=\"p\" {attrs}>{content}</pattern>\
             <rect x=\"6\" y=\"6\" width=\"60\" height=\"60\" fill=\"url(#p)\" stroke=\"#18181b\"/>"
        )
    };
    let dots = "<circle cx=\"5\" cy=\"5\" r=\"3\" fill=\"#2563eb\"/><rect x=\"8\" y=\"0\" width=\"2\" height=\"10\" fill=\"#dc2626\"/>";
    let patterns = [
        pattern(
            "patternUnits=\"userSpaceOnUse\" width=\"10\" height=\"10\"",
            dots,
        ),
        pattern(
            "patternUnits=\"userSpaceOnUse\" width=\"10\" height=\"10\" x=\"3\" y=\"2\"",
            dots,
        ),
        pattern("width=\"0.25\" height=\"0.25\"", dots),
        pattern(
            "width=\"0.2\" height=\"0.2\" patternContentUnits=\"objectBoundingBox\"",
            "<circle cx=\"0.1\" cy=\"0.1\" r=\"0.07\" fill=\"#16a34a\"/>",
        ),
        pattern(
            "patternUnits=\"userSpaceOnUse\" width=\"10\" height=\"10\" patternTransform=\"rotate(30)\"",
            dots,
        ),
        pattern(
            "patternUnits=\"userSpaceOnUse\" width=\"8\" height=\"8\" patternTransform=\"scale(1.5) skewX(15)\"",
            "<path d=\"M0 0L8 8M8 0L0 8\" stroke=\"#7c3aed\" stroke-width=\"1\"/>",
        ),
        pattern(
            "patternUnits=\"userSpaceOnUse\" width=\"12\" height=\"12\" viewBox=\"0 0 4 4\"",
            "<rect width=\"2\" height=\"2\" fill=\"#f59e0b\"/><rect x=\"2\" y=\"2\" width=\"2\" height=\"2\" fill=\"#18181b\"/>",
        ),
        pattern(
            "patternUnits=\"userSpaceOnUse\" width=\"7.5\" height=\"7.5\"",
            "<rect width=\"3.75\" height=\"3.75\" fill=\"#18181b\"/>",
        ),
    ];
    let pair = |outer: &str, a: &str, b: &str| {
        format!(
            "<rect x=\"0\" y=\"30\" width=\"72\" height=\"12\" fill=\"#18181b\"/>\
             <g {outer}><rect x=\"8\" y=\"8\" width=\"40\" height=\"40\" fill=\"#2563eb\" {a}/>\
             <circle cx=\"46\" cy=\"46\" r=\"20\" fill=\"#dc2626\" stroke=\"#f59e0b\" stroke-width=\"6\" {b}/></g>"
        )
    };
    let opacities = [
        pair("opacity=\"0.5\"", "", ""),
        pair("", "opacity=\"0.5\"", "opacity=\"0.5\""),
        pair("", "fill-opacity=\"0.5\"", "fill-opacity=\"0.5\""),
        pair("", "", "stroke-opacity=\"0.4\""),
        pair(
            "opacity=\"0.6\"",
            "opacity=\"0.6\"",
            "fill-opacity=\"0.3\" stroke-opacity=\"0.7\"",
        ),
        pair("fill-opacity=\"0.5\"", "", ""),
        pair("style=\"opacity:0.35\"", "", ""),
        pair("", "", "opacity=\"0.5\"").replace("fill=\"#dc2626\"", "fill=\"rgba(220,38,38,0.5)\""),
    ];
    let shape = "<rect x=\"-10\" y=\"-10\" width=\"20\" height=\"20\" fill=\"#2563eb\" stroke=\"#18181b\" stroke-width=\"1\"/><path d=\"M-10 0H10\" stroke=\"#fff\" stroke-width=\"1.5\"/>";
    let moved = |t: &str| format!("<g transform=\"translate(36 36) {t}\">{shape}</g>");
    let transforms = [
        moved(""),
        moved("rotate(30)"),
        moved("scale(2 1.2)"),
        moved("skewX(30)"),
        moved("skewY(-20) scale(1.5)"),
        moved("matrix(1.2 0.5 -0.8 1.1 0 0)"),
        format!(
            "<g transform=\"translate(36 36) rotate(-15)\"><g transform=\"scale(1.6)\"><g transform=\"translate(0.5 0.25) rotate(40)\">{shape}</g></g></g>"
        ),
        moved("rotate(45) translate(10.25 0.5)"),
    ];
    let content = "<rect x=\"0\" y=\"0\" width=\"40\" height=\"20\" fill=\"#dbeafe\"/>\
                   <circle cx=\"20\" cy=\"10\" r=\"9\" fill=\"#2563eb\"/><path d=\"M0 0L40 20\" stroke=\"#dc2626\"/>";
    let fit = |aspect: &str, x: f32, y: f32| {
        doc(
            x,
            y,
            (72., 48.),
            Some("0 0 40 20"),
            &format!("preserveAspectRatio=\"{aspect}\" style=\"background:#f4f4f5\""),
            content,
        )
    };
    let tall = |aspect: &str, x: f32, y: f32| {
        doc(
            x,
            y,
            (40., 72.),
            Some("0 0 40 20"),
            &format!("preserveAspectRatio=\"{aspect}\""),
            content,
        )
    };
    let icon_body = "<path d=\"M3 12h18M12 3v18\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\"/>\
                     <circle cx=\"12\" cy=\"12\" r=\"8\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"/>";
    let two_tone = "<circle cx=\"12\" cy=\"12\" r=\"9\" fill=\"#fde68a\"/>\
                    <path d=\"M7 12l3 3 7-7\" stroke=\"currentColor\" stroke-width=\"2\" fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>";
    let tinted = |x: f32, size: f32, body: &str, color: Color| {
        let source = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 24 24\" fill=\"none\">{body}</svg>"
        );
        let data = SvgData::new(source.clone().into_bytes())
            .expect("an SVG source")
            .current_color();
        (
            svg("icon", Arc::new(data))
                .absolute()
                .left(x)
                .top(12.)
                .w(size)
                .h(size)
                .text_color(color),
            format!(
                "<div style=\"position:absolute;left:{x}px;top:12px;width:{size}px;height:{size}px;color:{}\">{}</div>",
                super::css(color),
                block(&source)
            ),
        )
    };
    let lucide = |size: f32, x: f32, y: f32| {
        doc(
            x,
            y,
            (size, size),
            Some("0 0 24 24"),
            "fill=\"none\" stroke=\"#18181b\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
            "<path d=\"M15 6l-6 6 6 6\"/><rect x=\"3\" y=\"3\" width=\"18\" height=\"18\" rx=\"2\"/>\
             <path d=\"M12 2v2M12 20v2\"/><circle cx=\"18.5\" cy=\"5.5\" r=\"1.5\"/>",
        )
    };
    let filtered = |primitives: &str| {
        format!(
            "<filter id=\"f\">{primitives}</filter><g filter=\"url(#f)\">\
             <rect x=\"14\" y=\"14\" width=\"30\" height=\"30\" fill=\"#2563eb\"/>\
             <circle cx=\"46\" cy=\"46\" r=\"14\" fill=\"#dc2626\"/></g>"
        )
    };
    let thin = |w: &str, offset: f32| {
        format!(
            "<g stroke=\"#18181b\" stroke-width=\"{w}\" fill=\"none\">\
             <path d=\"M4 {a}H68M4 {b}L68 {c}\"/><path d=\"M{d} 4V68\"/>\
             <circle cx=\"44\" cy=\"44\" r=\"18\"/><rect x=\"{e}\" y=\"40\" width=\"16\" height=\"24\"/></g>",
            a = 8. + offset,
            b = 16. + offset,
            c = 34. + offset,
            d = 12. + offset,
            e = 18. + offset,
        )
    };
    vec![
        grid(
            "svg_stroke_widths",
            &widths.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_dashes",
            &dashes.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_caps_joins",
            &caps_joins.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_non_scaling",
            &non_scaling.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_fill_rule",
            &fill_rules.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_linear",
            &linears.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_radial",
            &radials.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_patterns",
            &patterns.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_opacity",
            &opacities.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        grid(
            "svg_transforms",
            &transforms.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        scene(
            "svg_view_box",
            "svg",
            (328., 192.),
            PAPER,
            vec![
                fit("xMidYMid meet", 8., 8.),
                fit("xMinYMin meet", 88., 8.),
                fit("xMaxYMax meet", 168., 8.),
                fit("none", 248., 8.),
                fit("xMidYMid slice", 8., 64.),
                fit("xMinYMin slice", 88., 64.),
                fit("xMaxYMax slice", 168., 64.),
                doc(248., 64., (72., 48.), Some("-10 -5 60 30"), "", content),
                tall("xMidYMid meet", 8., 116.),
                tall("xMidYMax meet", 56., 116.),
                tall("xMidYMid slice", 104., 116.),
                tall("xMaxYMid slice", 152., 116.),
                tall("none", 200., 116.),
            ],
        ),
        scene(
            "svg_image_fit",
            "svg",
            (328., 136.),
            PAPER,
            [
                Some("xMidYMid meet"),
                Some("none"),
                Some("xMinYMin meet"),
                Some("xMaxYMax meet"),
                Some("xMidYMid slice"),
                None,
            ]
            .into_iter()
            .enumerate()
            .map(|(k, aspect)| {
                let attrs = aspect.map_or_else(String::new, |a| {
                    format!(" viewBox=\"0 0 40 20\" preserveAspectRatio=\"{a}\"")
                });
                let source = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"{attrs}>{content}</svg>"
                );
                image(
                    8. + (k % 4) as f32 * 80.,
                    8. + (k / 4) as f32 * 64.,
                    (72., 56.),
                    &source,
                )
            })
            .collect(),
        ),
        scene(
            "svg_current_color",
            "svg",
            (328., 96.),
            PAPER,
            vec![
                tinted(8., 24., icon_body, Color(24, 24, 27, 255)),
                tinted(40., 24., icon_body, Color(37, 99, 235, 255)),
                tinted(72., 32., icon_body, Color(220, 38, 38, 200)),
                tinted(112., 24., two_tone, Color(22, 163, 74, 255)),
                tinted(144., 40., two_tone, Color(124, 58, 237, 255)),
                tinted(192., 16., icon_body, Color(37, 99, 235, 255)),
                tinted(216., 20., two_tone, Color(24, 24, 27, 255)),
                tinted(244., 48., icon_body, Color(22, 163, 74, 255)),
            ],
        ),
        scene(
            "svg_icon_sizes",
            "svg",
            (328., 64.),
            PAPER,
            vec![
                lucide(12., 8., 8.),
                lucide(14., 28., 8.),
                lucide(16., 50., 8.),
                lucide(18., 74., 8.),
                lucide(20., 100., 8.),
                lucide(24., 128., 8.),
                lucide(28., 160., 8.),
                lucide(32., 196., 8.),
                lucide(40., 236., 8.),
                lucide(48., 280., 8.),
            ],
        ),
        grid(
            "svg_filters",
            &[
                &filtered("<feGaussianBlur stdDeviation=\"2\"/>"),
                &filtered("<feGaussianBlur stdDeviation=\"5\"/>"),
                &filtered("<feGaussianBlur stdDeviation=\"3 0.5\"/>"),
                &filtered(
                    "<feDropShadow dx=\"2\" dy=\"3\" stdDeviation=\"2\" flood-color=\"#18181b\" flood-opacity=\"0.5\"/>",
                ),
                &filtered(
                    "<feOffset dx=\"4\" dy=\"4\" result=\"o\"/><feMerge><feMergeNode in=\"o\"/><feMergeNode in=\"SourceGraphic\"/></feMerge>",
                ),
                &filtered("<feColorMatrix type=\"saturate\" values=\"0.2\"/>"),
                &filtered("<feColorMatrix type=\"hueRotate\" values=\"90\"/>"),
                &filtered(
                    "<feFlood flood-color=\"#16a34a\"/><feComposite in2=\"SourceAlpha\" operator=\"in\"/>",
                ),
            ],
        ),
        grid(
            "svg_thin_strokes",
            &[
                &thin("0.25", 0.),
                &thin("0.5", 0.),
                &thin("0.75", 0.5),
                &thin("1", 0.),
                &thin("1", 0.5),
                &thin("1.25", 0.25),
                &thin("1.5", 0.),
                &thin("2", 0.5),
            ],
        ),
    ]
}
