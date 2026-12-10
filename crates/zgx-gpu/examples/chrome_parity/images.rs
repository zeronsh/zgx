//! The `images` category: an image's `object-fit` and `object-position`,
//! `image-rendering` drawn larger, an image drawn much smaller (how it's
//! filtered down), images rounded and bordered, SVG images at sizes that
//! aren't whole multiples, background images and a nine-piece frame
//! (`border-image`). Run it at 1x, 1.5x and 2x.
use super::*;
use std::sync::Arc;
use zgx::image::{ImageData, ImageRendering};
use zgx::style::ObjectFit;

/// An image as zgx's and as a PNG for the page.
type Picture = (Arc<ImageData>, String);

fn picture(w: u32, h: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Picture {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            px.extend_from_slice(&pixel(x, y));
        }
    }
    let mut png = Vec::new();
    image::RgbaImage::from_raw(w, h, px.clone())
        .unwrap()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    (Arc::new(ImageData::new(w, h, px).unwrap()), base64(&png))
}

/// A 64 by 40 photo: a diagonal blue to orange sweep, a white line every 8
/// pixels and a red disc with a soft edge, so a fit shows in its edges, its
/// lines and its shape.
fn photo() -> Picture {
    picture(64, 40, |x, y| {
        let t = (x + y) as f32 / 102.;
        let mix = |a: f32, b: f32| (a + (b - a) * t).round() as u8;
        let (dx, dy) = (x as f32 + 0.5 - 40., y as f32 + 0.5 - 20.);
        let disc = (12. - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0., 1.);
        if x % 8 == 0 || y % 8 == 0 {
            return [255, 255, 255, 255];
        }
        let base = [mix(37., 249.), mix(99., 115.), mix(235., 22.)];
        let c = |k: usize, red: f32| (base[k] as f32 + (red - base[k] as f32) * disc).round() as u8;
        [c(0, 220.), c(1, 38.), c(2, 38.), 255]
    })
}

/// An 8 by 8 face in four colours, pixel art.
fn sprite() -> Picture {
    const ROWS: [&str; 8] = [
        "..yyyy..", ".yyyyyy.", "yykyykyy", "yyyyyyyy", "ykyyyyky", "yykkkkyy", ".yyyyyy.",
        "..yyyy..",
    ];
    picture(8, 8, |x, y| match ROWS[y as usize].as_bytes()[x as usize] {
        b'y' => [250, 204, 21, 255],
        b'k' => [17, 24, 39, 255],
        _ => [0, 0, 0, 0],
    })
}

/// 256 pixels square of fine detail: black and white columns a pixel wide
/// on its left half, rings two pixels apart on its right: what drawing it
/// much smaller aliases unless it's filtered down well.
fn fine() -> Picture {
    picture(256, 256, |x, y| {
        let on = if x < 128 {
            x.is_multiple_of(2)
        } else {
            let (dx, dy) = (x as f32 - 192., y as f32 - 128.);
            (((dx * dx + dy * dy).sqrt() / 2.) as u32).is_multiple_of(2)
        };
        if on {
            [17, 24, 39, 255]
        } else {
            [255, 255, 255, 255]
        }
    })
}

/// A 48-pixel frame for nine pieces: 12-pixel corners, each its own colour,
/// edges in stripes along their side, a pale middle.
fn frame() -> Picture {
    picture(48, 48, |x, y| {
        let (left, right, top, bottom) = (x < 12, x >= 36, y < 12, y >= 36);
        match (left || right, top || bottom) {
            (true, true) => match (left, top) {
                (true, true) => [220, 38, 38, 255],
                (false, true) => [22, 163, 74, 255],
                (false, false) => [37, 99, 235, 255],
                (true, false) => [234, 179, 8, 255],
            },
            (true, false) if y % 4 < 2 => [17, 24, 39, 255],
            (false, true) if x % 4 < 2 => [17, 24, 39, 255],
            (true, false) | (false, true) => [156, 163, 175, 255],
            _ => [239, 246, 255, 255],
        }
    })
}

/// `picture` in a `w` by `h` box at (`x`, `y`), zgx's image through `style`
/// and the page's `<img>` with `css`.
#[allow(clippy::too_many_arguments)]
fn shown(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    picture: &Picture,
    style: impl FnOnce(View) -> View,
    css: &str,
) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let img = image("picture", picture.0.clone()).w(w).h(h);
    (
        v.child(style(img)),
        format!(
            "<div style=\"{s}\"><img src=\"data:image/png;base64,{}\" style=\"display:block;box-sizing:border-box;width:{w}px;height:{h}px;{css}\"></div>",
            picture.1
        ),
    )
}

fn fit_name(fit: ObjectFit) -> &'static str {
    match fit {
        ObjectFit::Fill => "fill",
        ObjectFit::Contain => "contain",
        ObjectFit::Cover => "cover",
        ObjectFit::None => "none",
        ObjectFit::ScaleDown => "scale-down",
    }
}

const FITS: [ObjectFit; 5] = [
    ObjectFit::Fill,
    ObjectFit::Contain,
    ObjectFit::Cover,
    ObjectFit::None,
    ObjectFit::ScaleDown,
];
const WELL: Color = Color(226, 232, 240, 255);

pub(super) fn scenes() -> Vec<Scene> {
    let (photo, sprite, fine, frame) = (photo(), sprite(), fine(), frame());
    let well = |v: View| v.bg(WELL);
    let well_css = format!("background:{};", css(WELL));
    vec![
        // Each fit in a box taller than the photo, and in one wider.
        scene("image_fit", "images", (430., 150.), PAPER, {
            let mut items = Vec::new();
            for (k, fit) in FITS.into_iter().enumerate() {
                let x = 10. + 84. * k as f32;
                let css = format!("{well_css}object-fit:{}", fit_name(fit));
                items.push(shown(
                    x,
                    10.,
                    50.,
                    70.,
                    &photo,
                    |v| well(v).object_fit(fit),
                    &css,
                ));
                items.push(shown(
                    x,
                    90.,
                    76.,
                    50.,
                    &photo,
                    |v| well(v).object_fit(fit),
                    &css,
                ));
            }
            items
        }),
        // Corners and a point between, cropped (`cover`) and letterboxed
        // (`contain`).
        scene("image_position", "images", (350., 150.), PAPER, {
            let mut items = Vec::new();
            for (k, (px, py)) in [(0., 0.), (1., 1.), (0.25, 0.75), (1., 0.)]
                .into_iter()
                .enumerate()
            {
                let x = 10. + 84. * k as f32;
                let pos = format!("object-position:{}% {}%", px * 100., py * 100.);
                for (row, fit) in [ObjectFit::Cover, ObjectFit::Contain]
                    .into_iter()
                    .enumerate()
                {
                    let css = format!("{well_css}object-fit:{};{pos}", fit_name(fit));
                    items.push(shown(
                        x,
                        10. + 70. * row as f32,
                        70.,
                        60.,
                        &photo,
                        |v| well(v).object_fit(fit).object_position(px, py),
                        &css,
                    ));
                }
            }
            items
        }),
        // Pixel art drawn larger, smooth and pixelated, by whole and by
        // fractional factors.
        scene("image_rendering", "images", (370., 160.), PAPER, {
            let mut items = Vec::new();
            for (k, size) in [32., 44., 50., 64.].into_iter().enumerate() {
                let x = 10. + 90. * k as f32;
                items.push(shown(x, 10., size, size, &sprite, |v| v, ""));
                items.push(shown(
                    x,
                    84.,
                    size,
                    size,
                    &sprite,
                    |v| v.image_rendering(ImageRendering::Pixelated),
                    "image-rendering:pixelated",
                ));
            }
            items
        }),
        // Fine detail drawn much smaller: how it's filtered down.
        scene("image_downscale", "images", (330., 90.), PAPER, {
            [64., 50., 37., 24.]
                .into_iter()
                .enumerate()
                .map(|(k, size)| shown(10. + 80. * k as f32, 10., size, size, &fine, |v| v, ""))
                .collect()
        }),
        // Rounded, bordered, both, and cropped into a circle.
        scene("image_rounded", "images", (350., 90.), PAPER, {
            let border = Color(17, 24, 39, 255);
            vec![
                shown(
                    10.,
                    10.,
                    76.,
                    60.,
                    &photo,
                    |v| v.rounded(12.),
                    "border-radius:12px",
                ),
                shown(
                    96.,
                    10.,
                    76.,
                    60.,
                    &photo,
                    |v| v.border(3.).border_color(border),
                    &format!("border:3px solid {}", css(border)),
                ),
                shown(
                    182.,
                    10.,
                    76.,
                    60.,
                    &photo,
                    |v| v.rounded(14.).border(3.).border_color(border),
                    &format!("border-radius:14px;border:3px solid {}", css(border)),
                ),
                shown(
                    268.,
                    10.,
                    60.,
                    60.,
                    &photo,
                    |v| v.rounded(30.).object_fit(ObjectFit::Cover),
                    "border-radius:30px;object-fit:cover",
                ),
            ]
        }),
        // An icon's SVG at its size and at sizes that aren't multiples of
        // it.
        scene("svg_image", "images", (330., 70.), PAPER, {
            let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><circle cx=\"12\" cy=\"12\" r=\"9\" fill=\"none\" stroke=\"#111827\" stroke-width=\"1.5\"/><path d=\"M8 12.5l2.5 2.5L16 9.5\" fill=\"none\" stroke=\"#16a34a\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/><rect x=\"3\" y=\"20\" width=\"18\" height=\"1\" fill=\"#dc2626\"/></svg>";
            let data = Arc::new(zgx::svg::SvgData::new(svg.as_bytes().to_vec()).unwrap());
            let b64 = base64(svg.as_bytes());
            [24., 30., 37., 50.]
                .into_iter()
                .enumerate()
                .map(|(k, size)| {
                    let (v, s) = placed(10. + 70. * k as f32, 10., size, size);
                    (
                        v.child(zgx::compose::svg("icon", data.clone()).w(size).h(size)),
                        format!(
                            "<div style=\"{s}\"><img src=\"data:image/svg+xml;base64,{b64}\" style=\"display:block;width:{size}px;height:{size}px\"></div>"
                        ),
                    )
                })
                .collect()
        }),
        // A box's background image, sized as each fit, centred, once.
        scene("background_image", "images", (350., 70.), PAPER, {
            [
                (ObjectFit::Cover, "cover"),
                (ObjectFit::Contain, "contain"),
                (ObjectFit::Fill, "100% 100%"),
                (ObjectFit::None, "auto"),
            ]
            .into_iter()
            .enumerate()
            .map(|(k, (fit, size))| {
                let (v, s) = placed(10. + 84. * k as f32, 10., 76., 50.);
                (
                    v.bg(WELL).bg_image(photo.0.clone(), fit),
                    el(&format!(
                        "{s}background:{} url(data:image/png;base64,{}) center / {size} no-repeat",
                        css(WELL),
                        photo.1
                    )),
                )
            })
            .collect()
        }),
        // A frame in nine pieces at three sizes (`border-image` with
        // `fill`, stretched).
        scene("border_image", "images", (330., 110.), PAPER, {
            [(48., 48.), (90., 60.), (140., 90.)]
                .into_iter()
                .scan(10., |x, (w, h)| {
                    let at = *x;
                    *x += w + 20.;
                    Some((at, w, h))
                })
                .map(|(x, w, h)| {
                    let (v, s) = placed(x, 10., w, h);
                    let img = image("frame", frame.0.clone())
                        .w(w)
                        .h(h)
                        .image_slice([12.; 4], [12.; 4]);
                    (
                        v.child(img),
                        el(&format!(
                            "{s}border:12px solid transparent;border-image:url(data:image/png;base64,{}) 12 fill stretch",
                            frame.1
                        )),
                    )
                })
                .collect()
        }),
    ]
}
