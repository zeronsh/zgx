//! Images drawn larger and smaller than they are (CSS's default
//! `image-rendering`, `pixelated`, `crisp-edges`), and fitted to their boxes
//! (`object-fit`, `object-position`), against Chrome's `<img>`.
use super::{Scene, base64, placed, scene};
use std::sync::Arc;
use zgx::compose::prelude::*;
use zgx::image::{ImageData, ImageRendering};
use zgx::scene::Color;
use zgx::style::ObjectFit;

/// A test picture `w` by `h`: colour blocks with hard edges on the left,
/// one-pixel stripes in the middle, rings (which alias when shrunk) and a
/// smooth ramp on the right. Opaque, so straight and premultiplied agree.
fn picture(w: u32, h: u32) -> (Arc<ImageData>, String) {
    const BLOCKS: [[u8; 3]; 4] = [[220, 38, 38], [37, 99, 235], [22, 163, 74], [245, 158, 11]];
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let third = w / 3;
            let px = if x < third {
                let block = (x * 2 / third.max(1)) as usize % 2 + 2 * ((y * 2 / h) as usize % 2);
                BLOCKS[block]
            } else if x < 2 * third {
                // Stripes a pixel wide, then rings about the middle third's
                // centre.
                if y < h / 3 {
                    if (x + y / 3) % 2 == 0 {
                        [24, 24, 27]
                    } else {
                        [255, 255, 255]
                    }
                } else {
                    let (cx, cy) = (1.5 * third as f32, (2 * h) as f32 / 3.);
                    let r = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy)) * 1.7;
                    let v = (127.5 + 127.5 * (r * r * 0.05).cos()) as u8;
                    [v, v, v]
                }
            } else {
                let fx = (x - 2 * third) as f32 / (w - 2 * third).max(1) as f32;
                let fy = y as f32 / h as f32;
                [(255. * fx) as u8, (255. * fy) as u8, 160]
            };
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
    }
    // Each picture its own: Chrome keeps one upload of an image (at the
    // largest size it's drawn), and a page's equal data URLs are one image.
    // A texel of the ramp's corner tells them apart.
    static MADE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let last = rgba.len() - 4;
    rgba[last + 2] = 160u8.wrapping_add(made % 64);
    let mut png = Vec::new();
    image::RgbaImage::from_raw(w, h, rgba.clone())
        .expect("its size")
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a png");
    let data = ImageData::new(w, h, rgba).expect("an image");
    (
        Arc::new(data),
        format!("data:image/png;base64,{}", base64(&png)),
    )
}

/// How one picture is shown in its box.
#[derive(Clone, Copy)]
struct Shown<'a> {
    fit: (&'a str, ObjectFit),
    position: Option<(&'a str, (f32, f32))>,
    rendering: Option<(&'a str, ImageRendering)>,
}
const FILL: Shown<'static> = Shown {
    fit: ("fill", ObjectFit::Fill),
    position: None,
    rendering: None,
};

/// `picture` in a box at (`x`, `y`), `w` by `h`, over `ground`, shown as
/// `shown` says.
fn shown(
    (data, url): &(Arc<ImageData>, String),
    (x, y, w, h): (f32, f32, f32, f32),
    ground: Color,
    shown: Shown<'_>,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let mut img = image("", data.clone())
        .w_full()
        .h_full()
        .object_fit(shown.fit.1);
    let mut style = format!(
        "display:block;width:100%;height:100%;object-fit:{}",
        shown.fit.0
    );
    if let Some((css, (px, py))) = shown.position {
        img = img.object_position(px, py);
        style.push_str(&format!(";object-position:{css}"));
    }
    if let Some((css, rendering)) = shown.rendering {
        img = img.image_rendering(rendering);
        style.push_str(&format!(";image-rendering:{css}"));
    }
    (
        v.bg(ground).child(img),
        format!(
            "<div style=\"{s}background:{}\"><img src=\"{url}\" style=\"{style}\"></div>",
            super::css(ground)
        ),
    )
}

pub(super) fn scenes() -> Vec<Scene> {
    let ground = Color(243, 244, 246, 255);
    let small = picture(16, 16);
    let mid = picture(48, 32);
    // A picture of its own for each box it is shrunk in: zgx keeps one
    // texture of an image, at the largest size it's drawn.
    let big = || picture(192, 128);
    let pixelated = |css, r| Shown {
        rendering: Some((css, r)),
        ..FILL
    };
    let fit = |css, f| Shown {
        fit: (css, f),
        ..FILL
    };
    let at = |css, f, p| Shown {
        fit: (css, f),
        position: Some(p),
        rendering: None,
    };
    vec![
        scene(
            "image_enlarged",
            "images",
            (360., 200.),
            super::PAPER,
            vec![
                // `contain`, 2.8125 times, its left edge half a pixel in.
                shown(
                    &small,
                    (10., 10., 160., 45.),
                    ground,
                    fit("contain", ObjectFit::Contain),
                ),
                shown(&mid, (190., 10., 120., 80.), ground, FILL),
                shown(&mid, (10.25, 70.5, 101.3, 67.6), ground, FILL),
                shown(&small, (130.5, 100.25, 50.5, 50.5), ground, FILL),
                shown(&mid, (200., 110., 150., 75.), ground, FILL),
            ],
        ),
        scene(
            "image_shrunk",
            "images",
            (360., 200.),
            super::PAPER,
            vec![
                shown(&big(), (10., 10., 144., 96.), ground, FILL),
                shown(&big(), (170., 10., 86.4, 57.6), ground, FILL),
                shown(&big(), (270., 10., 57.6, 38.4), ground, FILL),
                shown(&big(), (170.5, 80.25, 38.4, 25.6), ground, FILL),
                shown(&big(), (10., 120., 120., 70.), ground, FILL),
                shown(&big(), (150., 120., 100., 72.), ground, FILL),
                shown(&big(), (270., 120., 24., 16.), ground, FILL),
            ],
        ),
        scene(
            "image_rendering",
            "images",
            (360., 140.),
            super::PAPER,
            vec![
                shown(
                    &small,
                    (10., 10., 88., 88.),
                    ground,
                    pixelated("pixelated", ImageRendering::Pixelated),
                ),
                shown(
                    &small,
                    (110.5, 10.25, 90.3, 90.3),
                    ground,
                    pixelated("pixelated", ImageRendering::Pixelated),
                ),
                shown(
                    &mid,
                    (215., 10., 130., 70.),
                    ground,
                    pixelated("pixelated", ImageRendering::Pixelated),
                ),
                shown(
                    &big(),
                    (215., 90., 72., 48.),
                    ground,
                    pixelated("pixelated", ImageRendering::Pixelated),
                ),
                shown(
                    &mid,
                    (10., 105., 70., 30.),
                    ground,
                    pixelated("auto", ImageRendering::Auto),
                ),
            ],
        ),
        scene(
            "image_fit",
            "images",
            (360., 220.),
            super::PAPER,
            vec![
                shown(
                    &mid,
                    (10., 10., 80., 60.),
                    ground,
                    fit("contain", ObjectFit::Contain),
                ),
                shown(
                    &mid,
                    (100., 10., 80., 60.),
                    ground,
                    fit("cover", ObjectFit::Cover),
                ),
                shown(
                    &mid,
                    (190., 10., 80., 60.),
                    ground,
                    fit("none", ObjectFit::None),
                ),
                shown(
                    &mid,
                    (280., 10., 70., 60.),
                    ground,
                    fit("scale-down", ObjectFit::ScaleDown),
                ),
                shown(
                    &big(),
                    (10., 80., 80., 60.),
                    ground,
                    fit("scale-down", ObjectFit::ScaleDown),
                ),
                shown(
                    &mid,
                    (100., 80., 80., 60.),
                    ground,
                    at("cover", ObjectFit::Cover, ("100% 0%", (1., 0.))),
                ),
                shown(
                    &mid,
                    (190., 80., 80., 60.),
                    ground,
                    at("contain", ObjectFit::Contain, ("0% 100%", (0., 1.))),
                ),
                shown(
                    &mid,
                    (280., 80., 70., 60.),
                    ground,
                    at("none", ObjectFit::None, ("25% 75%", (0.25, 0.75))),
                ),
                shown(
                    &small,
                    (10., 150., 63., 61.),
                    ground,
                    fit("contain", ObjectFit::Contain),
                ),
                shown(
                    &mid,
                    (100.5, 150.5, 75.3, 60.6),
                    ground,
                    fit("cover", ObjectFit::Cover),
                ),
            ],
        ),
    ]
}
