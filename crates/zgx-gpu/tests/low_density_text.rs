//! Text below 2x goes on whole device pixels on Windows, as Windows' own
//! text does: a glyph repeated along a line lands on the same pixel phase
//! each time, so it is one image in the atlas. At 2x it keeps its
//! quarter-pixel places, one image per place, and on macOS and Linux at 1x
//! too, as Chrome's text there (on Linux, hinting slightly as fontconfig
//! says by default).
use zgx::scene::*;
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

/// Glyph images uploaded drawing `text` in Geist at `scale`.
fn uploads(text: &str, scale: f32) -> usize {
    let mut gpu =
        GpuRenderer::new((400. * scale) as u32, (40. * scale) as u32).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(400., 40.);
    gpu.install_text(&mut scene);
    let node = scene.append(
        scene.root(),
        NodeKind::Text {
            text: text.into(),
            font_size: 13.,
            color: Color(255, 255, 255, 255),
        },
        Style {
            width: Some(400.),
            height: Some(40.),
            ..Default::default()
        },
    );
    scene.set_font(
        node,
        zgx::text_layout::FontStyle {
            family: "Geist".into(),
            ..Default::default()
        },
    );
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap().glyph_uploads
}

#[cfg(windows)]
#[test]
fn a_glyph_repeated_along_a_line_is_one_image_below_2x() {
    let line = "l".repeat(24);
    assert_eq!(uploads(&line, 1.), 1, "one place, one image at 1x");
    assert_eq!(uploads(&line, 1.5), 1, "one place, one image at 1.5x");
    assert!(
        uploads(&line, 2.) > 1,
        "at 2x a glyph keeps its quarter-pixel places"
    );
}

/// A centred line whose box grows, so only its start moves, keeps its spacing
/// below 2x: each column of its ink the same, frame after frame, not a letter
/// a pixel nearer its neighbour as the line's start passes each half pixel.
#[cfg(windows)]
#[test]
fn a_line_that_only_moves_keeps_its_spacing_below_2x() {
    use zgx::text_layout::{FontStyle, TextAlign};
    let scale = 1.;
    let mut gpu = GpuRenderer::new(400, 40).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut lines = Vec::new();
    for step in 0..16 {
        let mut scene = Scene::new(400., 40.);
        gpu.install_text(&mut scene);
        let node = scene.append(
            scene.root(),
            NodeKind::Text {
                text: "minimum illicit".into(),
                font_size: 13.,
                color: Color(255, 255, 255, 255),
            },
            Style {
                width: Some(300. + step as f32 * 0.25),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_font(
            node,
            FontStyle {
                family: "Geist".into(),
                align: TextAlign::Center,
                ..Default::default()
            },
        );
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let columns: Vec<u32> = (0..400)
            .map(|x| (0..40).map(|y| pixels[(y * 400 + x) * 4] as u32).sum())
            .collect();
        let first = columns.iter().position(|ink| *ink > 0).unwrap();
        let last = columns.iter().rposition(|ink| *ink > 0).unwrap();
        lines.push(columns[first..=last].to_vec());
    }
    assert!(lines.iter().all(|line| *line == lines[0]));
}

/// On macOS and Linux a glyph keeps its quarter-pixel place at 1x, as
/// Chrome's does there (AppKit's, by thirds; on Linux, under fontconfig's
/// default slight hinting): a centred `o` whose box grows half a pixel at a
/// time moves its ink a quarter pixel at a time, drawn from its own image
/// at each place. On whole pixels, two places in four drew alike.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_glyph_keeps_its_quarter_pixel_place_at_1x() {
    use zgx::text_layout::{FontStyle, TextAlign};
    let line = "l".repeat(24);
    assert!(
        uploads(&line, 1.) > 1,
        "a place a quarter, an image a place"
    );
    let mut gpu = GpuRenderer::new(80, 30).expect("a GPU adapter");
    gpu.set_scale_factor(1.);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut centres = Vec::new();
    for step in 0..5 {
        let mut scene = Scene::new(80., 30.);
        gpu.install_text(&mut scene);
        let node = scene.append(
            scene.root(),
            NodeKind::Text {
                text: "o".into(),
                font_size: 13.,
                color: Color(255, 255, 255, 255),
            },
            Style {
                width: Some(40. + step as f32 * 0.5),
                height: Some(30.),
                ..Default::default()
            },
        );
        scene.set_font(
            node,
            FontStyle {
                family: "Geist".into(),
                align: TextAlign::Center,
                ..Default::default()
            },
        );
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let (mut sum, mut ink) = (0., 0.);
        for y in 0..30 {
            for x in 0..80 {
                let v = f32::from(pixels[(y * 80 + x) * 4]);
                sum += v * x as f32;
                ink += v;
            }
        }
        centres.push(sum / ink);
    }
    for (step, pair) in centres.windows(2).enumerate() {
        let moved = pair[1] - pair[0];
        assert!(
            (moved - 0.25).abs() < 0.06,
            "step {step} to {}: ink moved {moved} ({centres:?})",
            step + 1
        );
    }
}

/// A line of Geist in `text` on `ground` at `scale`: each pixel's share of
/// the way from `ground` to `text`, summed.
fn ink(scale: f32, ground: Color, text: Color) -> f32 {
    let (width, height) = ((400. * scale) as u32, (40. * scale) as u32);
    let mut gpu = GpuRenderer::new(width, height).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(400., 40.);
    gpu.install_text(&mut scene);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let box_ = Style {
        width: Some(400.),
        height: Some(40.),
        ..Default::default()
    };
    scene.append(scene.root(), NodeKind::Rect(ground), box_.clone());
    let node = scene.append(
        scene.root(),
        NodeKind::Text {
            text: "minimum illicit filling".into(),
            font_size: 13.,
            color: text,
        },
        box_,
    );
    scene.set_font(
        node,
        zgx::text_layout::FontStyle {
            family: "Geist".into(),
            ..Default::default()
        },
    );
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let span = text.0 as f32 - ground.0 as f32;
    gpu.readback()
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| (px[0] as f32 - ground.0 as f32) / span)
        .sum()
}
/// Below 2x on Windows a mask's edges firm by how light its text is, as
/// Windows' own text does: white on black gains weight, near-black on white
/// keeps its own. At 2x neither changes. On macOS, Core Text thickens light
/// text at every scale, as macOS's own font smoothing does
/// (`light_text_is_thickened_on_macos`); on Linux neither is firmed
/// (`text_keeps_its_own_coverage_on_linux`).
#[cfg(windows)]
#[test]
fn only_light_text_is_firmed_below_2x() {
    let (black, white) = (Color(0, 0, 0, 255), Color(255, 255, 255, 255));
    let (light, dark) = (ink(1., black, white), ink(1., white, black));
    assert!(light > dark * 1.1, "{light} on black, {dark} on white");
    let (light, dark) = (ink(2., black, white), ink(2., white, black));
    assert!(
        (light - dark).abs() < dark * 0.002,
        "{light} and {dark} at 2x"
    );
}

/// On macOS, light text on a dark ground is drawn heavier than dark text on
/// a light one at 1x and at 2x alike, as Core Text thickens macOS's own text
/// by its colour (font smoothing: all text, light text most); with the
/// user's smoothing off, alike.
#[cfg(target_os = "macos")]
#[test]
fn light_text_is_thickened_on_macos() {
    let (black, white) = (Color(0, 0, 0, 255), Color(255, 255, 255, 255));
    let smoothing = zgx_gpu::text::smoothing(white) > 0;
    for scale in [1., 2.] {
        let (light, dark) = (ink(scale, black, white), ink(scale, white, black));
        match smoothing {
            true => assert!(
                light > dark * 1.05,
                "{light} on black, {dark} on white at {scale}x"
            ),
            false => assert!(
                (light - dark).abs() < dark * 0.002,
                "{light} and {dark} at {scale}x"
            ),
        }
    }
}

/// On Linux neither is firmed at any scale: light text on black and dark text
/// on white carry the same ink, as Chrome's greyscale text there does.
#[cfg(target_os = "linux")]
#[test]
fn text_keeps_its_own_coverage_on_linux() {
    let (black, white) = (Color(0, 0, 0, 255), Color(255, 255, 255, 255));
    for scale in [1., 2.] {
        let (light, dark) = (ink(scale, black, white), ink(scale, white, black));
        assert!(
            (light - dark).abs() < dark * 0.002,
            "{light} and {dark} at {scale}x"
        );
    }
}

/// On Linux, a glyph's flat top lands on a whole row at 1x: a cap height or
/// x-height that falls within a pixel is moved to its edge, so the bar
/// atop an `E` or a `z` is one firm row, not a faint one over a firm one.
/// So Chrome hints there under fontconfig's default slight hinting
/// (FreeType's light autohinter). Unhinted, Geist's capitals at 13 px
/// topped out at a quarter of a pixel's ink. (Stems stay where they fall
/// across: a bar, not a stem's top, is whole pixels wide.)
#[cfg(target_os = "linux")]
#[test]
fn a_flat_top_lands_on_a_whole_row_on_linux() {
    use std::sync::Arc;
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    FontData::new(GEIST.to_vec()).unwrap().install(&mut fonts);
    let font = zgx::text_layout::FontStyle {
        family: "Geist".into(),
        ..Default::default()
    };
    let mut swash = cosmic_text::SwashCache::new();
    let mut faint = Vec::new();
    for size in [12f32, 13., 14., 15., 16.] {
        let text: Arc<str> = "ETZz".into();
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, size, &font, 10_000., 100., 1., 0.,
        )
        .expect("plain text");
        assert_eq!(places.len(), 4);
        for ((key, ..), letter) in places.into_iter().zip(text.chars()) {
            let image = zgx_gpu::glyph_image(&mut swash, &mut fonts, key).expect("an image");
            let width = image.placement.width as usize;
            let top = image.data[..width].iter().max().copied().unwrap_or(0);
            if top < 230 {
                faint.push((size, letter, top));
            }
        }
    }
    assert!(
        faint.is_empty(),
        "faint tops (size, letter, ink): {faint:?}"
    );
}
