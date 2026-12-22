//! CSS's `mask-image` (`mask`, `mask_gradient`) and zgx's edge fades
//! (`fade_edges`, as a gradient mask over a clipped box), against Chrome's.
use super::{PAPER, Scene, base64, css, placed, scene};
use std::sync::Arc;
use zgx::canvas::GradientStop;
use zgx::compose::prelude::*;
use zgx::decoration::Gradient;
use zgx::image::ImageData;
use zgx::scene::Color;

/// Red, green, blue and gold, for a mask's edges to cross.
const STRIPES: [Color; 4] = [
    Color(220, 38, 38, 255),
    Color(22, 163, 74, 255),
    Color(37, 99, 235, 255),
    Color(234, 179, 8, 255),
];

/// Four stripes across a box `w` by `h` at (`x`, `y`), `extra` added to
/// its CSS; the view to style further.
fn striped((x, y, w, h): (f32, f32, f32, f32), extra: &str) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let stripe = w / 4.;
    let mut view = v.flex_row();
    let mut html = format!("<div style=\"{s}display:flex;flex-direction:row;{extra}\">");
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
/// Bands down a box `w` by `h` at (`x`, `y`), clipped, twice as tall as it
/// (or across one twice as wide, `across`): what a fade's edges cut;
/// `extra` added to its CSS.
fn banded((x, y, w, h): (f32, f32, f32, f32), across: bool, extra: &str) -> (View, String) {
    let (v, s) = placed(x, y, w, h);
    let (direction, band) = match across {
        true => ("row", w / 2.),
        false => ("column", h / 2.),
    };
    let mut view = match across {
        true => v.flex_row(),
        false => v.flex_col(),
    }
    .overflow_hidden();
    let mut html = format!(
        "<div style=\"{s}display:flex;flex-direction:{direction};overflow:hidden;{extra}\">"
    );
    for c in STRIPES {
        let (bw, bh) = match across {
            true => (band, h),
            false => (w, band),
        };
        view = view.child(div().w(bw).h(bh).flex_shrink(0.).bg(c));
        html.push_str(&format!(
            "<div style=\"width:{bw}px;height:{bh}px;flex:none;background:{}\"></div>",
            css(c)
        ));
    }
    html.push_str("</div>");
    (view, html)
}
/// An image `w` by `h` whose alpha `alpha` gives at each pixel, as zgx's
/// mask and as a PNG data URL for Chrome's.
fn mask_image(w: u32, h: u32, alpha: impl Fn(u32, u32) -> u8) -> (Arc<ImageData>, String) {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[0, 0, 0, alpha(x, y)]);
        }
    }
    let mut png = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut png),
        &rgba,
        w,
        h,
        image::ExtendedColorType::Rgba8,
    )
    .expect("a mask encodes");
    let image = ImageData::new(w, h, rgba).expect("a mask's pixels");
    (
        Arc::new(image),
        format!("data:image/png;base64,{}", base64(&png)),
    )
}
/// A linear gradient mask at `degrees` (CSS's) through alphas `stops`.
fn linear(degrees: f32, stops: &[(f32, u8)]) -> (Gradient, String) {
    let list: Vec<GradientStop> = stops
        .iter()
        .map(|&(offset, a)| GradientStop {
            offset,
            color: Color(0, 0, 0, a),
        })
        .collect();
    let css_stops: Vec<String> = stops
        .iter()
        .map(|&(o, a)| format!("rgba(0,0,0,{}) {}%", f32::from(a) / 255., o * 100.))
        .collect();
    (
        Gradient::Linear {
            angle: (degrees - 90.).to_radians(),
            stops: list.into(),
        },
        format!("linear-gradient({degrees}deg,{})", css_stops.join(",")),
    )
}
/// CSS's mask for a fade over `start` and `end` points at a box's edges
/// along `to` (`bottom` or `right`).
/// A mask fading in over `start` and out over `end` as `fade_edges` does:
/// each band eases (smoothstep), drawn here in stops a sixteenth of it apart.
fn fade_css(to: &str, start: f32, end: f32) -> String {
    let ease = |t: f32| t * t * (3. - 2. * t);
    let mut stops = Vec::new();
    for i in 0..=16 {
        let t = i as f32 / 16.;
        if start > 0. {
            stops.push(format!("rgba(0,0,0,{:.4}) {:.3}px", ease(t), t * start));
        }
    }
    if start == 0. {
        stops.push("black 0".into());
    }
    for i in 0..=16 {
        let t = i as f32 / 16.;
        if end > 0. {
            let at = (1. - t) * end;
            stops.push(format!(
                "rgba(0,0,0,{:.4}) calc(100% - {at:.3}px)",
                ease(1. - t)
            ));
        }
    }
    if end == 0. {
        stops.push("black 100%".into());
    }
    format!("mask-image:linear-gradient(to {to},{})", stops.join(","))
}

pub(super) fn scenes() -> Vec<Scene> {
    // A checker of whole, half and no alpha, 5 points a cell, drawn over
    // its box; and a soft disc 40 points across, placed in from a corner.
    let (checker, checker_url) = mask_image(20, 12, |x, y| match (x + y) % 3 {
        0 => 255,
        1 => 128,
        _ => 0,
    });
    let (disc, disc_url) = mask_image(40, 40, |x, y| {
        let d = ((x as f32 - 19.5).hypot(y as f32 - 19.5) / 20.).min(1.);
        ((1. - d) * 255.).round() as u8
    });
    let (across, across_css) = linear(90., &[(0., 0), (1., 255)]);
    let (down, down_css) = linear(180., &[(0., 255), (0.5, 64), (1., 0)]);
    vec![
        scene(
            "masks_image",
            "masks",
            (240., 150.),
            PAPER,
            vec![
                {
                    let style = format!(
                        "mask-image:url({checker_url});mask-size:100px 60px;mask-repeat:no-repeat"
                    );
                    let (v, html) = striped((10., 10., 100., 60.), &style);
                    (v.mask(checker, (100., 60.)), html)
                },
                {
                    let style = format!(
                        "mask-image:url({disc_url});mask-size:40px 40px;mask-position:30px 10px;mask-repeat:no-repeat"
                    );
                    let (v, html) = striped((130., 10., 100., 60.), &style);
                    (v.mask(disc, (40., 40.)).mask_offset(30., 10.), html)
                },
                {
                    let style = format!("mask-image:{across_css}");
                    let (v, html) = striped((10., 80., 100., 60.), &style);
                    (v.mask_gradient(across), html)
                },
                {
                    let style = format!("mask-image:{down_css}");
                    let (v, html) = striped((130., 80., 100., 60.), &style);
                    (v.mask_gradient(down), html)
                },
            ],
        ),
        scene(
            "masks_fade",
            "masks",
            (240., 150.),
            PAPER,
            vec![
                {
                    let (v, html) =
                        banded((10., 10., 100., 60.), false, &fade_css("bottom", 12., 12.));
                    (v.fade_edges(12., 12.), html)
                },
                {
                    let (v, html) =
                        banded((130., 10., 100., 60.), true, &fade_css("right", 16., 16.));
                    (v.fade_edges_x(16., 16.), html)
                },
                {
                    let (v, html) =
                        banded((10., 80., 100., 60.), false, &fade_css("bottom", 0., 20.));
                    (v.fade_edges(0., 20.), html)
                },
                {
                    let (v, html) =
                        banded((130., 80., 100., 60.), true, &fade_css("right", 0., 32.));
                    (v.fade_edges_x(0., 32.), html)
                },
            ],
        ),
    ]
}
