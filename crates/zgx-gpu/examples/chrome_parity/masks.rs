//! The `masks` category: `mask-image` with linear and radial gradients and
//! with an image at its size and place, `clip-path: inset()` in pixels, in
//! percent and rounded, and a clip with opacity and filters on the same
//! box (CSS filters first, then clips, then fades). Run it at 1x, 1.5x and
//! 2x.
use super::*;
use std::sync::Arc;
use zgx::decoration::Gradient;
use zgx::image::ImageData;

const AMBER: Color = Color(234, 179, 8, 255);
const GREEN: Color = Color(22, 163, 74, 255);
const RED: Color = Color(220, 38, 38, 255);
const VIOLET: Color = Color(124, 58, 237, 160);
const W: f32 = 80.;
const H: f32 = 60.;

/// An 80 by 60 tile at (`x`, `y`) through `f` in zgx and `style` in CSS: a
/// hue sweep under a translucent chip, a white bar and a dark rule along
/// its edges, so a mask shows on every hue and a clip at every side.
fn tile(x: f32, y: f32, f: impl FnOnce(View) -> View, style: &str) -> (View, String) {
    let sweep = [(0., RED), (0.33, AMBER), (0.66, GREEN), (1., BLUE)];
    let (g, gh) = gradient(0., 0., W, H, 90., &sweep);
    let (c, ch) = rect(8., 8., 34., 34., VIOLET, 6.);
    let (b, bh) = rect(48., 36., 24., 14., PAPER, 0.);
    let (r, rs) = placed(0., 0., W, H);
    let rule = format!("<div style=\"{rs}border:2px solid {}\"></div>", css(INK));
    let (v, s) = placed(x, y, W, H);
    (
        f(v.child(g)
            .child(c)
            .child(b)
            .child(r.border(2.).border_color(INK))),
        format!("<div style=\"{s}{style}\">{gh}{ch}{bh}{rule}</div>"),
    )
}

/// A row of four tiles, each its own way.
fn tiles(name: &'static str, row: [(&dyn Fn(View) -> View, String); 4]) -> Scene {
    scene(
        name,
        "masks",
        (370., 80.),
        PAPER,
        row.into_iter()
            .enumerate()
            .map(|(k, (f, c))| tile(10. + 90. * k as f32, 10., f, &c))
            .collect(),
    )
}

fn stops(list: &[(f32, u8)]) -> Vec<GradientStop> {
    list.iter()
        .map(|&(offset, a)| GradientStop {
            offset,
            color: Color(0, 0, 0, a),
        })
        .collect()
}
fn css_stops(list: &[(f32, u8)], scale: f32) -> String {
    let all: Vec<String> = list
        .iter()
        .map(|&(o, a)| format!("rgba(0,0,0,{}) {}%", f32::from(a) / 255., o * scale * 100.))
        .collect();
    all.join(",")
}
/// A linear mask at CSS's `degrees` (90 runs left to right).
fn linear(degrees: f32, list: &[(f32, u8)]) -> (Gradient, String) {
    (
        Gradient::Linear {
            angle: (degrees - 90.).to_radians(),
            stops: stops(list).into(),
        },
        format!(
            "mask-image:linear-gradient({degrees}deg,{})",
            css_stops(list, 1.)
        ),
    )
}
/// A radial mask about `center` (fractions), `radius` 1 at the farthest
/// corner: CSS's default ellipse, its stops drawn in by `radius`.
fn radial(center: (f32, f32), radius: f32, list: [(f32, u8); 3]) -> (Gradient, String) {
    let s = stops(&list);
    (
        Gradient::Radial {
            center,
            radius,
            stops: [s[0], s[1], s[2]].into(),
        },
        format!(
            "mask-image:radial-gradient(ellipse farthest-corner at {}% {}%,{})",
            center.0 * 100.,
            center.1 * 100.,
            css_stops(&list, radius)
        ),
    )
}

/// `n` pixels square: a disc of `n`/2 with a soft pixel edge, alpha only
/// (white), and its PNG.
fn disc(n: u32) -> (Arc<ImageData>, String) {
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    let r = n as f32 / 2.;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let a = (r - 1. - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.);
            px.extend_from_slice(&[255, 255, 255, (a * 255.).round() as u8]);
        }
    }
    png(n, n, px)
}
/// `n` pixels square of four quarters, each a different alpha, and a
/// transparent cross between them a pixel wide: what sampling a mask
/// shows at its edges.
fn quarters(n: u32) -> (Arc<ImageData>, String) {
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    let half = n / 2;
    for y in 0..n {
        for x in 0..n {
            let a = if x == half || y == half {
                0
            } else {
                [255, 170, 100, 40][usize::from(x > half) + 2 * usize::from(y > half)]
            };
            px.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    png(n, n, px)
}
fn png(w: u32, h: u32, px: Vec<u8>) -> (Arc<ImageData>, String) {
    let mut out = Vec::new();
    image::RgbaImage::from_raw(w, h, px.clone())
        .unwrap()
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    (Arc::new(ImageData::new(w, h, px).unwrap()), base64(&out))
}
/// An image mask drawn `size` large at `at` from the tile's origin, no
/// repeat.
fn image_mask(
    (data, png): (Arc<ImageData>, String),
    size: (f32, f32),
    at: (f32, f32),
) -> (impl Fn(View) -> View, String) {
    (
        move |v: View| v.mask(data.clone(), size).mask_offset(at.0, at.1),
        format!(
            "mask-image:url(data:image/png;base64,{png});mask-size:{}px {}px;mask-position:{}px {}px;mask-repeat:no-repeat;mask-origin:border-box",
            size.0, size.1, at.0, at.1
        ),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let fade = linear(90., &[(0., 255), (1., 0)]);
    let list = linear(180., &[(0., 255), (0.6, 255), (1., 0)]);
    let corner = linear(45., &[(0.2, 0), (0.8, 255)]);
    let hard = linear(90., &[(0., 255), (0.5, 255), (0.5, 60), (1., 60)]);
    let centred = radial((0.5, 0.5), 1., [(0., 255), (0.5, 200), (1., 0)]);
    let near = radial((0.5, 0.5), 0.6, [(0., 255), (0.7, 255), (1., 0)]);
    let off = radial((0.3, 0.4), 1., [(0., 255), (0.4, 120), (1., 0)]);
    let spot = radial((0.8, 0.2), 0.5, [(0., 255), (0.9, 255), (1., 0)]);
    let ring = image_mask(disc(96), (48., 48.), (14., 4.));
    let small = image_mask(disc(96), (30., 30.), (40., 20.));
    let big = image_mask(disc(12), (56., 56.), (10., 0.));
    let crossed = image_mask(quarters(9), (54., 54.), (12., 2.));
    let shadow = Color(0, 0, 0, 160);
    vec![
        tiles(
            "mask_linear",
            [
                (&|v: View| v.mask_gradient(fade.0.clone()), fade.1.clone()),
                (&|v: View| v.mask_gradient(list.0.clone()), list.1.clone()),
                (
                    &|v: View| v.mask_gradient(corner.0.clone()),
                    corner.1.clone(),
                ),
                (&|v: View| v.mask_gradient(hard.0.clone()), hard.1.clone()),
            ],
        ),
        tiles(
            "mask_radial",
            [
                (
                    &|v: View| v.mask_gradient(centred.0.clone()),
                    centred.1.clone(),
                ),
                (&|v: View| v.mask_gradient(near.0.clone()), near.1.clone()),
                (&|v: View| v.mask_gradient(off.0.clone()), off.1.clone()),
                (&|v: View| v.mask_gradient(spot.0.clone()), spot.1.clone()),
            ],
        ),
        // An image's alpha at its size and place: drawn smaller than it is,
        // larger (how it's filtered up), and a sharp-edged one larger.
        tiles(
            "mask_image",
            [
                (&ring.0, ring.1.clone()),
                (&small.0, small.1.clone()),
                (&big.0, big.1.clone()),
                (&crossed.0, crossed.1.clone()),
            ],
        ),
        tiles(
            "clip_inset",
            [
                (
                    &|v: View| v.clip_inset(8., 12., 16., 4.),
                    "clip-path:inset(8px 12px 16px 4px)".into(),
                ),
                (
                    &|v: View| v.clip_inset_percent(10., 20., 10., 20.),
                    "clip-path:inset(10% 20%)".into(),
                ),
                (
                    &|v: View| v.clip_inset(-4., 10., 6.5, 10.5),
                    "clip-path:inset(-4px 10px 6.5px 10.5px)".into(),
                ),
                (
                    &|v: View| v.clip_inset(0., 0., 0., 0.),
                    "clip-path:inset(0)".into(),
                ),
            ],
        ),
        // `inset(… round r)`: zgx rounds the inset box by the view's own
        // corners where it clips its overflow.
        tiles(
            "clip_inset_round",
            [
                (
                    &|v: View| v.rounded(12.).overflow_hidden().clip_inset(8., 8., 8., 8.),
                    "clip-path:inset(8px round 12px)".into(),
                ),
                (
                    &|v: View| v.rounded(30.).overflow_hidden().clip_inset(4., 4., 4., 4.),
                    "clip-path:inset(4px round 30px)".into(),
                ),
                (
                    &|v: View| {
                        v.rounded_corners(Corners {
                            top_left: 20.,
                            top_right: 4.,
                            bottom_right: 20.,
                            bottom_left: 4.,
                        })
                        .overflow_hidden()
                        .clip_inset(6., 10., 6., 10.)
                    },
                    "clip-path:inset(6px 10px round 20px 4px)".into(),
                ),
                (
                    &|v: View| {
                        v.rounded(10.)
                            .overflow_hidden()
                            .clip_inset_percent(0., 0., 30., 0.)
                    },
                    "clip-path:inset(0 0 30% 0 round 10px)".into(),
                ),
            ],
        ),
        // A clip with a fade and filters on the same box: CSS filters the
        // box, clips what that made, then fades it, so a blur's and a
        // shadow's spill past the clip is cut.
        tiles(
            "clip_mix",
            [
                (
                    &|v: View| v.clip_inset(8., 8., 8., 8.).opacity(0.5),
                    "clip-path:inset(8px);opacity:0.5".into(),
                ),
                (
                    &|v: View| v.clip_inset(8., 8., 8., 8.).saturate(0.),
                    "clip-path:inset(8px);filter:saturate(0)".into(),
                ),
                (
                    &|v: View| v.clip_inset(8., 8., 8., 8.).filter_blur(3.),
                    "clip-path:inset(8px);filter:blur(3px)".into(),
                ),
                (
                    &move |v: View| v.clip_inset(8., 8., 8., 8.).drop_shadow(4., 6., 3., shadow),
                    format!(
                        "clip-path:inset(8px);filter:drop-shadow(4px 6px 3px {})",
                        css(shadow)
                    ),
                ),
            ],
        ),
        // A mask with a fade and a filter, and a rounded clip fading.
        tiles(
            "mask_mix",
            [
                (
                    &|v: View| v.mask_gradient(fade.0.clone()).opacity(0.5),
                    format!("{};opacity:0.5", fade.1),
                ),
                (
                    &|v: View| v.mask_gradient(centred.0.clone()).filter_blur(2.),
                    format!("{};filter:blur(2px)", centred.1),
                ),
                (
                    &|v: View| {
                        v.mask_gradient(list.0.clone())
                            .drop_shadow(0., 4., 2., shadow)
                    },
                    format!("{};filter:drop-shadow(0 4px 2px {})", list.1, css(shadow)),
                ),
                (
                    &|v: View| {
                        v.rounded(16.)
                            .overflow_hidden()
                            .clip_inset(6., 6., 6., 6.)
                            .opacity(0.6)
                    },
                    "clip-path:inset(6px round 16px);opacity:0.6".into(),
                ),
            ],
        ),
    ]
}
