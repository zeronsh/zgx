//! The `backdrop` category: CSS `backdrop-filter` over a busy backdrop, its
//! blur at several radii, at the edges of its box and of the page, chains
//! of colour functions after it, and the backdrop root Chrome picks (an
//! ancestor's opacity: the filter reads only what that ancestor paints).
use super::{Scene, css, el, placed, rect, scene};
use zgx::compose::prelude::*;
use zgx::scene::{Color, ColorFunction as F};

const PAPER: Color = Color(255, 255, 255, 255);
const RED: Color = Color(220, 38, 38, 255);
const AMBER: Color = Color(245, 158, 11, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const BLUE: Color = Color(37, 99, 235, 255);
const VIOLET: Color = Color(124, 58, 237, 255);
const INK: Color = Color(24, 24, 27, 255);

/// Stripes across, `w` by `h` at (`x`, `y`), and thin bars down over them:
/// edges both ways for a blur to soften, colours for a filter to move.
fn backdrop(x: f32, y: f32, w: f32, h: f32) -> Vec<(View, String)> {
    let mut items: Vec<_> = [RED, AMBER, GREEN, BLUE, VIOLET, INK]
        .into_iter()
        .enumerate()
        .map(|(k, c)| rect(x, y + k as f32 * h / 6., w, h / 6., c, 0.))
        .collect();
    let bars = (w / 24.) as usize;
    items.extend((0..bars).map(|k| rect(x + 6. + k as f32 * 24., y, 4., h, PAPER, 0.)));
    items
}

/// A `w` by `h` pane at (`x`, `y`), rounded 10, filling a 4% white, through
/// `filter` in zgx and CSS's `backdrop-filter` (`css`).
fn pane(
    (x, y, w, h): (f32, f32, f32, f32),
    filter: impl FnOnce(View) -> View,
    css_filter: &str,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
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
    vec![
        // Blur radii, narrow to wide.
        scene("backdrop_blur", "backdrop", (330., 110.), PAPER, {
            let mut items = backdrop(10., 10., 310., 90.);
            for (k, radius) in [1., 3., 6., 14.].into_iter().enumerate() {
                items.push(pane(
                    (22. + k as f32 * 76., 20., 60., 70.),
                    |v| v.backdrop_blur(radius),
                    &format!("blur({radius}px)"),
                ));
            }
            items
        }),
        // What a blur reads at its box's edges and past the page's: a pane
        // straddling a hard edge of the backdrop, one square, and one past
        // the page's corner.
        scene("backdrop_blur_edges", "backdrop", (260., 110.), PAPER, {
            let mut items = backdrop(0., 0., 130., 110.);
            items.extend([
                pane((100., 20., 60., 70.), |v| v.backdrop_blur(8.), "blur(8px)"),
                {
                    let (v, s) = placed(20., 25., 50., 50.);
                    (
                        v.backdrop_blur(5.),
                        el(&format!("{s}backdrop-filter:blur(5px)")),
                    )
                },
                pane((-20., -20., 60., 60.), |v| v.backdrop_blur(6.), "blur(6px)"),
                pane(
                    (190., 60., 90., 70.),
                    |v| v.backdrop_blur(10.),
                    "blur(10px)",
                ),
            ]);
            items
        }),
        // Colour functions alone, and after a blur.
        scene("backdrop_colors", "backdrop", (330., 110.), PAPER, {
            let mut items = backdrop(10., 10., 310., 90.);
            let panes: [(&[F], f32, &str); 4] = [
                (&[F::Grayscale(1.)], 0., "grayscale(1)"),
                (&[F::Invert(1.)], 0., "invert(1)"),
                (&[F::Sepia(0.8)], 4., "blur(4px) sepia(0.8)"),
                (&[F::HueRotate(120.)], 0., "hue-rotate(120deg)"),
            ];
            for (k, (functions, blur, css)) in panes.into_iter().enumerate() {
                items.push(pane(
                    (22. + k as f32 * 76., 20., 60., 70.),
                    |v| v.backdrop_blur(blur).backdrop_colors(functions),
                    css,
                ));
            }
            items
        }),
        // Chains, each function's colours clamped before the next, as a
        // glass pane's: one whose steps can't leave 0..1, and three that do.
        scene("backdrop_chain", "backdrop", (330., 110.), PAPER, {
            let mut items = backdrop(10., 10., 310., 90.);
            let panes: [(&[F], f32, &str); 4] = [
                (&[F::Saturate(1.8)], 8., "blur(8px) saturate(1.8)"),
                (
                    &[F::Brightness(1.4), F::Contrast(0.7)],
                    0.,
                    "brightness(1.4) contrast(0.7)",
                ),
                (
                    &[F::Brightness(0.6), F::Saturate(2.)],
                    6.,
                    "blur(6px) brightness(0.6) saturate(2)",
                ),
                (
                    &[F::HueRotate(90.), F::Contrast(1.5), F::Invert(0.3)],
                    0.,
                    "hue-rotate(90deg) contrast(1.5) invert(0.3)",
                ),
            ];
            for (k, (functions, blur, css)) in panes.into_iter().enumerate() {
                items.push(pane(
                    (22. + k as f32 * 76., 20., 60., 70.),
                    |v| v.backdrop_blur(blur).backdrop_colors(functions),
                    css,
                ));
            }
            items
        }),
        // An ancestor at opacity 0.9 is the backdrop root: its pane blurs
        // only what that ancestor paints (a green card, then nothing), not
        // the stripes under the ancestor.
        scene("backdrop_root", "backdrop", (260., 110.), PAPER, {
            let mut items = backdrop(0., 0., 260., 110.);
            let (card, card_css) = rect(10., 10., 70., 70., GREEN, 8.);
            let (glass, glass_css) =
                pane((50., 20., 80., 60.), |v| v.backdrop_blur(6.), "blur(6px)");
            let (root, root_css) = placed(20., 10., 220., 90.);
            items.push((
                root.opacity(0.9).child(card).child(glass),
                format!("<div style=\"{root_css}opacity:0.9\">{card_css}{glass_css}</div>"),
            ));
            items
        }),
    ]
}
