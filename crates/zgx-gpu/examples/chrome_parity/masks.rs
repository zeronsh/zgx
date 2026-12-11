//! CSS's `mask-image`, `mask-size`, `mask-position` and `mask-repeat`
//! (`css_mask`), against Chrome's, and with `clip-path` on the same box.
use super::{PAPER, Scene, css, placed, scene};
use std::sync::{Arc, OnceLock};
use zgx::compose::prelude::*;
use zgx::decoration::{CssClipPath, CssMask};
use zgx::image::ImageData;
use zgx::scene::Color;

/// Red, green, blue and gold, for a mask's alpha to show.
const STRIPES: [Color; 4] = [
    Color(220, 38, 38, 255),
    Color(22, 163, 74, 255),
    Color(37, 99, 235, 255),
    Color(234, 179, 8, 255),
];

/// A mask's lists: `mask-image`, and `mask-size`, `mask-position` and
/// `mask-repeat` where given.
type Lists<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Option<&'a str>);

/// A 20-pixel picture for masks: a soft disc, and a clear quarter.
fn picture() -> (Arc<ImageData>, String) {
    static MADE: OnceLock<(Arc<ImageData>, String)> = OnceLock::new();
    MADE.get_or_init(|| {
        let n = 20u32;
        let mut rgba = Vec::new();
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 + 0.5 - 10., y as f32 + 0.5 - 10.);
                let disc = (9. - (dx * dx + dy * dy).sqrt()).clamp(0., 3.) / 3.;
                let alpha = if x >= 12 && y < 8 { 0. } else { disc };
                rgba.extend_from_slice(&[0, 0, 0, (alpha * 255.).round() as u8]);
            }
        }
        let mut png = Vec::new();
        image::RgbaImage::from_raw(n, n, rgba.clone())
            .unwrap()
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let image = Arc::new(ImageData::new(n, n, rgba).unwrap());
        (image, format!("data:image/png;base64,{}", base64(&png)))
    })
    .clone()
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            match i <= chunk.len() {
                true => out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char),
                false => out.push('='),
            }
        }
    }
    out
}

/// Four stripes filling a box `w` by `h` at (`x`, `y`), masked by `lists`
/// (`url(picture)` is `picture()`).
fn striped(
    (x, y, w, h): (f32, f32, f32, f32),
    (image, size, position, repeat): Lists,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (pixels, url) = picture();
    let mut mask = CssMask::parse_with(image, &zgx::theme::parse_color, &mut |_| {
        Some(pixels.clone())
    })
    .unwrap_or_else(|| panic!("{image} reads"));
    let mut style = format!("mask-image:{};", image.replace("picture", &url));
    if let Some(size) = size {
        assert!(mask.set_size(size), "{size} reads");
        style.push_str(&format!("mask-size:{size};"));
    }
    if let Some(position) = position {
        assert!(mask.set_position(position), "{position} reads");
        style.push_str(&format!("mask-position:{position};"));
    }
    if let Some(repeat) = repeat {
        assert!(mask.set_repeat(repeat), "{repeat} reads");
        style.push_str(&format!("mask-repeat:{repeat};"));
    }
    let stripe = w / 4.;
    let mut view = v.flex_row().css_mask(mask);
    let mut html = format!("<div style=\"{s}display:flex;flex-direction:row;{style}\">");
    for c in STRIPES {
        view = view.child(div().w(stripe).h(h).bg(c));
        html.push_str(&format!(
            "<div style=\"width:{stripe}px;height:{h}px;flex:none;background:{}\"></div>",
            css(c)
        ));
    }
    html.push_str("</div>");
    (view, html)
}

/// `cells` in rows of four, 80 by 64 each.
fn grid(name: &'static str, cells: &[Lists]) -> Scene {
    let rows = cells.len().div_ceil(4) as f32;
    scene(
        name,
        "masks",
        (380., 10. + rows * 74.),
        PAPER,
        (cells.iter().enumerate())
            .map(|(i, lists)| {
                let (col, row) = ((i % 4) as f32, (i / 4) as f32);
                striped((10. + col * 92., 10. + row * 74., 80., 64.), *lists)
            })
            .collect(),
    )
}

/// `cells` as `grid`'s, each clipped too by its `clip-path`: both apply.
fn clipped(name: &'static str, cells: &[(&str, Lists)]) -> Scene {
    let rows = cells.len().div_ceil(4) as f32;
    scene(
        name,
        "masks",
        (380., 10. + rows * 74.),
        PAPER,
        (cells.iter().enumerate())
            .map(|(i, (clip, lists))| {
                let (col, row) = ((i % 4) as f32, (i / 4) as f32);
                let at = (10. + col * 92., 10. + row * 74., 80., 64.);
                let (view, html) = striped(at, *lists);
                let path = CssClipPath::parse(clip).unwrap_or_else(|| panic!("{clip} reads"));
                let html = html.replacen(
                    "display:flex;",
                    &format!("display:flex;clip-path:{clip};"),
                    1,
                );
                (view.css_clip_path(path), html)
            })
            .collect(),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let dot = "radial-gradient(circle, #000 0 5px, transparent 6px)";
    vec![
        grid(
            "mask_gradients",
            &[
                ("linear-gradient(#000, transparent)", None, None, None),
                (
                    "radial-gradient(circle, #000 40%, transparent 70%)",
                    None,
                    None,
                    None,
                ),
                (
                    "conic-gradient(#000 0 25%, transparent 0 50%, #000 0 75%, transparent 0)",
                    None,
                    None,
                    None,
                ),
                (
                    "repeating-linear-gradient(45deg, #000 0 6px, transparent 6px 12px)",
                    None,
                    None,
                    None,
                ),
                (
                    "linear-gradient(to right, #000, transparent), \
                     radial-gradient(circle at 80% 20%, #000 0 12px, transparent 13px)",
                    None,
                    None,
                    None,
                ),
                (
                    "linear-gradient(rgba(0,0,0,0.5), rgba(0,0,0,0.5))",
                    None,
                    None,
                    None,
                ),
                (
                    "linear-gradient(to top right, #000 30%, transparent 70%)",
                    None,
                    None,
                    None,
                ),
                (
                    "radial-gradient(ellipse at top left, #000, transparent 80%)",
                    None,
                    None,
                    None,
                ),
            ],
        ),
        grid(
            "mask_tiles",
            &[
                (dot, Some("16px 16px"), None, None),
                (dot, Some("16px 16px"), Some("center"), None),
                (dot, Some("20px 20px"), None, Some("space")),
                (dot, Some("18px 18px"), None, Some("round")),
                (
                    dot,
                    Some("24px 24px"),
                    Some("right 6px bottom 4px"),
                    Some("no-repeat"),
                ),
                (dot, Some("50% 50%"), Some("0 50%"), Some("repeat-x")),
                (
                    "linear-gradient(to right, #000, transparent)",
                    Some("30% auto"),
                    None,
                    Some("repeat-x"),
                ),
                (
                    "linear-gradient(#000, transparent)",
                    Some("cover"),
                    None,
                    None,
                ),
            ],
        ),
        grid(
            "mask_images",
            &[
                ("url(picture)", None, None, None),
                ("url(picture)", None, Some("center"), Some("no-repeat")),
                (
                    "url(picture)",
                    Some("contain"),
                    Some("center"),
                    Some("no-repeat"),
                ),
                ("url(picture)", Some("cover"), None, None),
                ("url(picture)", Some("40px 40px"), None, Some("round")),
                ("url(picture)", Some("10px 10px"), None, None),
                (
                    "url(picture), linear-gradient(to right, transparent 50%, #000 50%)",
                    Some("20px 20px, auto"),
                    None,
                    Some("space, no-repeat"),
                ),
                (
                    "url(picture)",
                    Some("auto 100%"),
                    Some("right"),
                    Some("repeat-y"),
                ),
            ],
        ),
        clipped(
            "mask_with_clip_path",
            &[
                (
                    "circle(45%)",
                    ("linear-gradient(#000, transparent)", None, None, None),
                ),
                (
                    "inset(8px round 12px)",
                    (dot, Some("16px 16px"), None, None),
                ),
                (
                    "polygon(50% 0, 100% 100%, 0 100%)",
                    (
                        "linear-gradient(to right, #000, transparent)",
                        None,
                        None,
                        None,
                    ),
                ),
                (
                    "ellipse(40% 30%)",
                    (
                        "repeating-linear-gradient(45deg, #000 0 6px, transparent 6px 12px)",
                        None,
                        None,
                        None,
                    ),
                ),
                ("circle(30% at 30% 40%)", ("url(picture)", None, None, None)),
                (
                    "inset(10% 20% round 6px)",
                    (
                        "conic-gradient(#000 0 25%, transparent 0 50%, #000 0 75%, transparent 0)",
                        None,
                        None,
                        None,
                    ),
                ),
                (
                    "circle(70%)",
                    (
                        "radial-gradient(circle, #000 40%, transparent 70%)",
                        None,
                        None,
                        None,
                    ),
                ),
                (
                    "polygon(evenodd, 0 0, 100% 0, 100% 100%, 0 100%, 20% 20%, 80% 20%, 80% 80%, 20% 80%)",
                    (
                        "linear-gradient(rgba(0,0,0,0.5), rgba(0,0,0,0.5))",
                        None,
                        None,
                        None,
                    ),
                ),
            ],
        ),
    ]
}
