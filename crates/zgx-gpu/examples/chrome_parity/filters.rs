//! The `filters` category: CSS `filter` functions other than blur
//! (brightness, contrast, grayscale, saturate, sepia, hue-rotate, invert,
//! opacity, drop-shadow), chains of them, and `backdrop-filter` with them.
//! `filter_none` draws the swatches unfiltered: the floor the others sit on.
use super::*;

const AMBER: Color = Color(234, 179, 8, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const RED: Color = Color(220, 38, 38, 255);
const VIOLET: Color = Color(124, 58, 237, 160);

/// A 70 by 50 swatch at (`x`, `y`), through `filter` in zgx and CSS's
/// `filter` (`css`): a hue sweep under a translucent chip and a white bar,
/// so a filter shows on every hue, on white and through alpha, applied to
/// the group (the chip's overlap is filtered once).
fn swatch(x: f32, y: f32, filter: impl FnOnce(View) -> View, css_filter: &str) -> (View, String) {
    let sweep = [(0., RED), (0.33, AMBER), (0.66, GREEN), (1., BLUE)];
    let (g, gh) = gradient(0., 0., 70., 50., 90., &sweep);
    let (c, ch) = rect(8., 8., 30., 30., VIOLET, 6.);
    let (b, bh) = rect(44., 30., 20., 12., PAPER, 0.);
    let (v, s) = placed(x, y, 70., 50.);
    let style = if css_filter.is_empty() {
        s
    } else {
        format!("{s}filter:{css_filter}")
    };
    (
        filter(v.child(g).child(c).child(b)),
        format!("<div style=\"{style}\">{gh}{ch}{bh}</div>"),
    )
}

/// A row of four swatches, each through its own filter.
fn swatches(name: &'static str, row: [(&dyn Fn(View) -> View, &str); 4]) -> Scene {
    scene(
        name,
        "filters",
        (330., 70.),
        PAPER,
        row.into_iter()
            .enumerate()
            .map(|(k, (f, c))| swatch(10. + 80. * k as f32, 10., f, c))
            .collect(),
    )
}

/// A 96-pixel ring, orange, its hole and outside transparent and its edges
/// smooth, shown 48 points large (so a pixel at 2x): what a transparent PNG
/// icon is. As zgx's image and as a PNG for the page.
fn ring() -> (std::sync::Arc<zgx::image::ImageData>, String) {
    let n = 96u32;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - 48., y as f32 + 0.5 - 48.);
            let d = (dx * dx + dy * dy).sqrt();
            // Inside the outer edge (44) and outside the hole (24), each a
            // pixel soft; a band half opaque between 24 and 32.
            let outer = (44. - d + 0.5).clamp(0., 1.);
            let inner = (d - 24. + 0.5).clamp(0., 1.);
            let band = if d < 32. { 0.5 } else { 1. };
            let a = outer * inner * band;
            px.extend_from_slice(&[249, 115, 22, (a * 255.).round() as u8]);
        }
    }
    let mut png = Vec::new();
    image::RgbaImage::from_raw(n, n, px.clone())
        .unwrap()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    (
        std::sync::Arc::new(zgx::image::ImageData::new(n, n, px).unwrap()),
        base64(&png),
    )
}

/// The ring at (`x`, `y`) in a box of its size, the box through `filter`.
fn ringed(x: f32, y: f32, filter: impl FnOnce(View) -> View, css_filter: &str) -> (View, String) {
    let (data, png) = ring();
    let (v, s) = placed(x, y, 48., 48.);
    (
        filter(v.child(image("ring", data).w(48.).h(48.))),
        format!(
            "<div style=\"{s}filter:{css_filter}\"><img src=\"data:image/png;base64,{png}\" style=\"display:block;width:48px;height:48px\"></div>"
        ),
    )
}

/// Hue stripes `w` by `h` at (`x`, `y`), what a backdrop filter reads.
fn stripes(x: f32, y: f32, w: f32, h: f32) -> Vec<(View, String)> {
    [RED, AMBER, GREEN, BLUE, Color(124, 58, 237, 255), INK]
        .into_iter()
        .enumerate()
        .map(|(k, c)| rect(x, y + k as f32 * h / 6., w, h / 6., c, 0.))
        .collect()
}

/// A 60 by 70 pane at (`x`, `y`) filling a 4% white, through `filter`
/// in zgx and CSS's `backdrop-filter` (`css`).
fn pane(x: f32, y: f32, filter: impl FnOnce(View) -> View, css_filter: &str) -> (View, String) {
    let (v, s) = placed(x, y, 60., 70.);
    let fill = Color(255, 255, 255, 10);
    (
        filter(v.bg(fill).rounded(10.)),
        el(&format!(
            "{s}background:{};border-radius:10px;backdrop-filter:{css_filter}",
            css(fill)
        )),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let shadow = Color(0, 0, 0, 140);
    let plain = |v: View| v;
    vec![
        swatches(
            "filter_none",
            [(&plain, ""), (&plain, ""), (&plain, ""), (&plain, "")],
        ),
        swatches(
            "filter_brightness",
            [
                (&|v: View| v.brightness(0.4), "brightness(0.4)"),
                (&|v: View| v.brightness(0.8), "brightness(0.8)"),
                (&|v: View| v.brightness(1.3), "brightness(1.3)"),
                (&|v: View| v.brightness(2.), "brightness(2)"),
            ],
        ),
        swatches(
            "filter_contrast",
            [
                (&|v: View| v.contrast(0.), "contrast(0)"),
                (&|v: View| v.contrast(0.5), "contrast(0.5)"),
                (&|v: View| v.contrast(1.5), "contrast(1.5)"),
                (&|v: View| v.contrast(3.), "contrast(3)"),
            ],
        ),
        // zgx has no grayscale: saturate(1 − amount) is the nearest, its
        // luma weights a rounding apart (0.213 against 0.2126).
        swatches(
            "filter_grayscale",
            [
                (&|v: View| v.saturate(0.), "grayscale(1)"),
                (&|v: View| v.saturate(0.25), "grayscale(0.75)"),
                (&|v: View| v.saturate(0.5), "grayscale(0.5)"),
                (&|v: View| v.saturate(0.8), "grayscale(0.2)"),
            ],
        ),
        swatches(
            "filter_saturate",
            [
                (&|v: View| v.saturate(0.), "saturate(0)"),
                (&|v: View| v.saturate(0.5), "saturate(0.5)"),
                (&|v: View| v.saturate(2.), "saturate(2)"),
                (&|v: View| v.saturate(4.), "saturate(4)"),
            ],
        ),
        swatches(
            "filter_sepia",
            [
                (&|v: View| v.sepia(1.), "sepia(1)"),
                (&|v: View| v.sepia(0.6), "sepia(0.6)"),
                (&|v: View| v.sepia(0.3), "sepia(0.3)"),
                (&|v: View| v.sepia(1.5), "sepia(1.5)"),
            ],
        ),
        swatches(
            "filter_hue_rotate",
            [
                (&|v: View| v.hue_rotate(30.), "hue-rotate(30deg)"),
                (&|v: View| v.hue_rotate(90.), "hue-rotate(90deg)"),
                (&|v: View| v.hue_rotate(180.), "hue-rotate(180deg)"),
                (&|v: View| v.hue_rotate(-120.), "hue-rotate(-120deg)"),
            ],
        ),
        swatches(
            "filter_invert",
            [
                (&|v: View| v.invert(1.), "invert(1)"),
                (&|v: View| v.invert(0.75), "invert(0.75)"),
                (&|v: View| v.invert(0.5), "invert(0.5)"),
                (&|v: View| v.invert(0.2), "invert(0.2)"),
            ],
        ),
        // `filter: opacity()` fades the group, as `opacity` does.
        swatches(
            "filter_opacity",
            [
                (&|v: View| v.opacity(0.8), "opacity(0.8)"),
                (&|v: View| v.opacity(0.5), "opacity(0.5)"),
                (&|v: View| v.opacity(0.25), "opacity(0.25)"),
                (&|v: View| v.opacity(0.), "opacity(0)"),
            ],
        ),
        // Order matters: each pair is one chain both ways round, and
        // brightness past 1 clamps before what follows reads it.
        swatches(
            "filter_chain",
            [
                (&|v: View| v.contrast(2.).sepia(1.), "contrast(2) sepia(1)"),
                (&|v: View| v.sepia(1.).contrast(2.), "sepia(1) contrast(2)"),
                (
                    &|v: View| v.brightness(1.8).saturate(0.3),
                    "brightness(1.8) saturate(0.3)",
                ),
                (
                    &|v: View| v.invert(1.).hue_rotate(180.).brightness(0.7),
                    "invert(1) hue-rotate(180deg) brightness(0.7)",
                ),
            ],
        ),
        swatches(
            "filter_chain_order",
            [
                (
                    &|v: View| v.hue_rotate(90.).brightness(0.5),
                    "hue-rotate(90deg) brightness(0.5)",
                ),
                (
                    &|v: View| v.brightness(0.5).hue_rotate(90.),
                    "brightness(0.5) hue-rotate(90deg)",
                ),
                (
                    &|v: View| v.saturate(3.).invert(1.),
                    "saturate(3) invert(1)",
                ),
                (&|v: View| v.opacity(0.5).sepia(1.), "opacity(0.5) sepia(1)"),
            ],
        ),
        scene(
            "drop_shadow_box",
            "filters",
            (330., 110.),
            PAPER,
            vec![
                {
                    let (v, s) = placed(20., 20., 70., 60.);
                    (
                        v.bg(BLUE).rounded(10.).drop_shadow(4., 6., 4., shadow),
                        el(&format!(
                            "{s}background:{};border-radius:10px;filter:drop-shadow(4px 6px 4px {})",
                            css(BLUE),
                            css(shadow)
                        )),
                    )
                },
                // A translucent box casts a lighter shadow: it goes by alpha.
                {
                    let (v, s) = placed(130., 20., 70., 60.);
                    let fill = Color(37, 99, 235, 90);
                    (
                        v.bg(fill).rounded(10.).drop_shadow(0., 8., 6., shadow),
                        el(&format!(
                            "{s}background:{};border-radius:10px;filter:drop-shadow(0 8px 6px {})",
                            css(fill),
                            css(Color(0, 0, 0, 140))
                        )),
                    )
                },
                // Unblurred and coloured, the box's exact silhouette.
                {
                    let (v, s) = placed(240., 20., 60., 60.);
                    let red = Color(220, 38, 38, 200);
                    (
                        v.bg(AMBER).rounded(30.).drop_shadow(6., 6., 0., red),
                        el(&format!(
                            "{s}background:{};border-radius:30px;filter:drop-shadow(6px 6px 0 {})",
                            css(AMBER),
                            css(red)
                        )),
                    )
                },
            ],
        ),
        scene(
            "drop_shadow_text",
            "filters",
            (330., 100.),
            PAPER,
            vec![
                {
                    let (v, h) = words(10., 10., 310., "Shadowed 28", 28., 600, 36., BLUE);
                    (
                        v.drop_shadow(2., 3., 2., shadow),
                        h.replacen(
                            "\">",
                            &format!(";filter:drop-shadow(2px 3px 2px {})\">", css(shadow)),
                            1,
                        ),
                    )
                },
                {
                    let (v, h) = words(10., 56., 310., PANGRAM, 15., 500, 22., INK);
                    let glow = Color(37, 99, 235, 200);
                    (
                        v.drop_shadow(0., 0., 3., glow),
                        h.replacen(
                            "\">",
                            &format!(";filter:drop-shadow(0 0 3px {})\">", css(glow)),
                            1,
                        ),
                    )
                },
            ],
        ),
        scene(
            "filter_image",
            "filters",
            (330., 80.),
            PAPER,
            vec![
                ringed(14., 16., |v| v, "none"),
                ringed(
                    94.,
                    16.,
                    |v| v.drop_shadow(3., 4., 3., shadow),
                    "drop-shadow(3px 4px 3px rgba(0,0,0,0.5490196))",
                ),
                ringed(174., 16., |v| v.hue_rotate(200.), "hue-rotate(200deg)"),
                ringed(
                    254.,
                    16.,
                    |v| v.saturate(0.).brightness(1.4),
                    "grayscale(1) brightness(1.4)",
                ),
            ],
        ),
        // Colour backdrop filters, no blur: each pane recolours the
        // stripes behind it (`backdrop_colors`), a list in its order.
        scene("backdrop_color", "filters", (330., 100.), PAPER, {
            use zgx::scene::ColorFunction as F;
            let mut items = stripes(10., 10., 310., 80.);
            items.extend([
                pane(
                    25.,
                    15.,
                    |v| v.backdrop_colors(&[F::Grayscale(1.)]),
                    "grayscale(1)",
                ),
                pane(
                    100.,
                    15.,
                    |v| v.backdrop_colors(&[F::Invert(1.)]),
                    "invert(1)",
                ),
                pane(
                    175.,
                    15.,
                    |v| v.backdrop_colors(&[F::Brightness(0.5)]),
                    "brightness(0.5)",
                ),
                pane(
                    250.,
                    15.,
                    |v| v.backdrop_colors(&[F::HueRotate(120.), F::Saturate(2.)]),
                    "hue-rotate(120deg) saturate(2)",
                ),
            ]);
            items
        }),
    ]
}
