//! The `blend` category: CSS `mix-blend-mode` for every mode, four to a
//! scene, each pane bands of colour (one translucent) across the
//! backdrop's stripes, and `isolation`: what a blended child mixes with
//! under a plain parent, an isolated one, and one a group of its own.
use super::{Scene, placed, rect, scene};
use zgx::compose::prelude::*;
use zgx::scene::{BlendMode, Color};

const PAPER: Color = Color(255, 255, 255, 255);
const RED: Color = Color(220, 38, 38, 255);
const AMBER: Color = Color(245, 158, 11, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const BLUE: Color = Color(37, 99, 235, 255);
const VIOLET: Color = Color(124, 58, 237, 255);
const INK: Color = Color(24, 24, 27, 255);

/// Stripes across, `w` by `h` at (`x`, `y`), with a grey ramp down the
/// last sixth: saturated colours, near black and greys for each mode.
fn backdrop(x: f32, y: f32, w: f32, h: f32) -> Vec<(View, String)> {
    let mut items: Vec<_> = [RED, AMBER, GREEN, BLUE, VIOLET, INK]
        .into_iter()
        .enumerate()
        .map(|(k, c)| rect(x, y + k as f32 * h / 6., w, h / 6., c, 0.))
        .collect();
    let bars = (w / 24.) as usize;
    items.extend((0..bars).map(|k| {
        let grey = (k * 255 / bars.max(2).saturating_sub(1)).min(255) as u8;
        rect(
            x + 6. + k as f32 * 24.,
            y,
            4.,
            h,
            Color(grey, grey, grey, 255),
            0.,
        )
    }));
    items
}

/// The source's bands, 60 by 70 from the origin: warm, cool and
/// translucent, mid grey, a light translucent grey.
const BANDS: [Color; 4] = [
    Color(250, 200, 60, 255),
    Color(40, 180, 220, 200),
    Color(128, 128, 128, 255),
    Color(235, 235, 235, 140),
];

/// A 60 by 70 box at (`x`, `y`) mixing its bands with what lies beneath
/// by `mode`.
fn blended(x: f32, y: f32, mode: BlendMode) -> (View, String) {
    let (v, s) = placed(x, y, 60., 70.);
    let bands: Vec<_> = BANDS
        .into_iter()
        .enumerate()
        .map(|(k, c)| rect(k as f32 * 15., 0., 15., 70., c, 0.))
        .collect();
    let html: String = bands.iter().map(|(_, h)| h.as_str()).collect();
    (
        bands
            .into_iter()
            .fold(v.blend(mode), |v, (b, _)| v.child(b)),
        format!(
            "<div style=\"{s}mix-blend-mode:{}\">{html}</div>",
            mode.name()
        ),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let mut out: Vec<Scene> = BlendMode::ALL
        .chunks(4)
        .zip(["blend_basic", "blend_dodge", "blend_light", "blend_color"])
        .map(|(modes, name)| {
            let mut items = backdrop(10., 10., 310., 90.);
            for (k, mode) in modes.iter().enumerate() {
                items.push(blended(22. + k as f32 * 76., 20., *mode));
            }
            scene(name, "blend", (330., 110.), PAPER, items)
        })
        .collect();
    // Isolation: a multiply under a plain parent mixes with the stripes;
    // under an isolated parent, with the parent's own (empty) group, so it
    // shows as normal; a difference in a translucent parent (a group of
    // its own); a screen over an amber card in an isolated parent.
    out.push(scene("blend_isolation", "blend", (330., 110.), PAPER, {
        let mut items = backdrop(10., 10., 310., 90.);
        let parent = |x: f32, isolate: bool, opacity: f32, card: bool, mode: BlendMode| {
            let (v, s) = placed(x, 20., 60., 70.);
            let (child, child_css) = blended(0., 0., mode);
            let (card_v, card_css) = rect(0., 35., 60., 35., AMBER, 0.);
            let mut v = v;
            let mut html = String::new();
            if card {
                v = v.child(card_v);
                html.push_str(&card_css);
            }
            html.push_str(&child_css);
            let mut style = s;
            if isolate {
                v = v.isolated(true);
                style.push_str("isolation:isolate;");
            }
            if opacity < 1. {
                v = v.opacity(opacity);
                style.push_str(&format!("opacity:{opacity};"));
            }
            (
                v.child(child),
                format!("<div style=\"{style}\">{html}</div>"),
            )
        };
        items.extend([
            parent(22., false, 1., false, BlendMode::Multiply),
            parent(98., true, 1., false, BlendMode::Multiply),
            parent(174., false, 0.8, false, BlendMode::Difference),
            parent(250., true, 1., true, BlendMode::Screen),
        ]);
        items
    }));
    // Groups CSS makes of other stacking contexts, and one it doesn't: a
    // multiply under a filtered parent and a difference under a scaled one
    // mix with their parents' (empty) groups; a multiply under a clipping,
    // rounded parent (no stacking context) mixes with the stripes; a soft
    // light, rounded, half over a translucent card in an isolated parent
    // mixes with the card where it is and with nothing past it.
    out.push(scene("blend_groups", "blend", (330., 110.), PAPER, {
        let mut items = backdrop(10., 10., 310., 90.);
        let (v, s) = placed(22., 20., 60., 70.);
        let (child, child_css) = blended(0., 0., BlendMode::Multiply);
        items.push((
            v.brightness(0.9).child(child),
            format!("<div style=\"{s}filter:brightness(0.9)\">{child_css}</div>"),
        ));
        let (v, s) = placed(98., 20., 60., 70.);
        let (child, child_css) = blended(0., 0., BlendMode::Difference);
        items.push((
            v.scale(0.9).child(child),
            format!("<div style=\"{s}transform:scale(0.9)\">{child_css}</div>"),
        ));
        let (v, s) = placed(174., 20., 60., 70.);
        let (child, child_css) = blended(0., 0., BlendMode::Multiply);
        items.push((
            v.overflow_hidden().rounded(16.).child(child),
            format!("<div style=\"{s}overflow:hidden;border-radius:16px\">{child_css}</div>"),
        ));
        let (v, s) = placed(250., 20., 60., 70.);
        let (card, card_css) = rect(0., 0., 60., 40., Color(37, 99, 235, 128), 0.);
        let (dot, dot_css) = rect(10., 20., 40., 40., Color(250, 200, 60, 230), 20.);
        let (dot, dot_css) = (
            dot.blend(BlendMode::SoftLight),
            dot_css.replacen(
                "border-radius",
                "mix-blend-mode:soft-light;border-radius",
                1,
            ),
        );
        items.push((
            v.isolated(true).child(card).child(dot),
            format!("<div style=\"{s}isolation:isolate\">{card_css}{dot_css}</div>"),
        ));
        items
    }));
    out
}
