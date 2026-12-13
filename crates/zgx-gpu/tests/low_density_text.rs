//! Text keeps its subpixel places at every scale, as Chrome's does on
//! macOS (by quarters), Linux (hinting slightly, as fontconfig says by
//! default) and Windows (DirectWrite's, by sixths): one image per place in
//! the atlas. Below 2x on Windows a mask takes Chrome's text contrast for
//! its colour.
use zgx::scene::*;
use zgx_gpu::{GpuRenderer, text::FontData};

/// How much more ink white text on black carries than black on white on
/// Linux, at least (`light_text_takes_chromes_contrast_on_linux`).
#[cfg(target_os = "linux")]
const LINUX_LIGHT_OVER_DARK: f32 = 1.02;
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

/// A glyph keeps its quarter-pixel place at 1x, as Chrome's does on macOS
/// (AppKit's, by thirds), Linux (under fontconfig's default slight hinting)
/// and Windows (Chrome asks DirectWrite for subpixel places): a centred `o`
/// whose box grows half a pixel at a time moves its ink a quarter pixel at a
/// time, drawn from its own image at each place. On whole pixels, two places
/// in four drew alike. DirectWrite's ClearType takes an offset down to a
/// sixth of a pixel, as it does Chrome's: on Windows the quarters land at 0,
/// 1/6, 1/2 and 2/3.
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
    let place = |step: usize| {
        let quarter = step as f32 * 0.25;
        match cfg!(windows) {
            true => (quarter * 6.).floor() / 6.,
            false => quarter,
        }
    };
    for (step, pair) in centres.windows(2).enumerate() {
        let (moved, want) = (pair[1] - pair[0], place(step + 1) - place(step));
        assert!(
            (moved - want).abs() < 0.06,
            "step {step} to {}: ink moved {moved}, not {want} ({centres:?})",
            step + 1
        );
    }
}

/// A text keeps the place within its pixel of the box it lies in at 1.25x,
/// as Chrome's does on macOS and Windows: a box moved along a quarter of a
/// device pixel at a time moves its ink a quarter at a time. On Windows
/// every quarter moves it, by between a tenth and a half: DirectWrite draws
/// the glyph anew at each place (at sixths of a pixel), so its ink's centre
/// moves unevenly (0.35, 0.20, 0.31 and 0.14 on CI's WARP). A box 12.4 CSS
/// pixels in lies 15.5 device pixels in at 1.25x; rounded to 16, every glyph
/// in it drew half a pixel right of Chrome's, and the ink moved 0, 1, 0, 0.
/// On Linux text starts on a whole pixel.
#[test]
fn a_text_keeps_its_boxs_place_within_a_pixel_at_1_25x() {
    use zgx::text_layout::FontStyle;
    let (width, height) = (100usize, 38usize);
    let mut gpu = GpuRenderer::new(width as u32, height as u32).expect("a GPU adapter");
    gpu.set_scale_factor(1.25);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut centres = Vec::new();
    for step in 0..5 {
        let mut scene = Scene::new(80., 30.);
        gpu.install_text(&mut scene);
        let box_ = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Overlay),
            Style {
                width: Some(80.),
                height: Some(30.),
                padding_edges: Some(Insets {
                    top: 0.,
                    right: 0.,
                    bottom: 0.,
                    left: 12. + step as f32 * 0.2,
                }),
                ..Default::default()
            },
        );
        let node = scene.append(
            box_,
            NodeKind::Text {
                text: "o".into(),
                font_size: 13.,
                color: Color(255, 255, 255, 255),
            },
            Style {
                width: Some(40.),
                height: Some(30.),
                ..Default::default()
            },
        );
        scene.set_font(
            node,
            FontStyle {
                family: "Geist".into(),
                ..Default::default()
            },
        );
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let (mut sum, mut ink) = (0., 0.);
        for y in 0..height {
            for x in 0..width {
                let v = f32::from(pixels[(y * width + x) * 4]);
                sum += v * x as f32;
                ink += v;
            }
        }
        centres.push(sum / ink);
    }
    if cfg!(target_os = "linux") {
        let moved = centres[4] - centres[0];
        assert!((moved - 1.).abs() < 0.06, "{centres:?}");
        for pair in centres.windows(2) {
            let moved = pair[1] - pair[0];
            assert!(
                moved.abs() < 0.06 || (moved - 1.).abs() < 0.06,
                "{centres:?}"
            );
        }
        return;
    }
    if cfg!(windows) {
        let moved = centres[4] - centres[0];
        assert!((moved - 1.).abs() < 0.06, "{centres:?}");
        for (step, pair) in centres.windows(2).enumerate() {
            let moved = pair[1] - pair[0];
            assert!(
                (0.1..0.5).contains(&moved),
                "step {step} to {}: ink moved {moved} ({centres:?})",
                step + 1
            );
        }
        return;
    }
    for (step, pair) in centres.windows(2).enumerate() {
        let moved = pair[1] - pair[0];
        assert!(
            (moved - 0.25).abs() < 0.06,
            "step {step} to {}: ink moved {moved}, not a quarter ({centres:?})",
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
/// A text whose colour changes takes the new colour's glyphs (its class's
/// contrast, macOS's thickening) without being shaped again: drawn as a
/// text given that colour from the start, the frame its colour changes.
#[test]
fn a_recoloured_text_draws_as_one_drawn_in_its_colour() {
    let (black, white) = (Color(0, 0, 0, 255), Color(255, 255, 255, 255));
    let draw = |colors: &[Color]| {
        let mut gpu = GpuRenderer::new(400, 40).expect("a GPU adapter");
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
        scene.append(
            scene.root(),
            NodeKind::Rect(Color(40, 40, 40, 255)),
            box_.clone(),
        );
        let text = |color| NodeKind::Text {
            text: "minimum illicit filling".into(),
            font_size: 13.,
            color,
        };
        let node = scene.append(scene.root(), text(colors[0]), box_);
        scene.set_font(
            node,
            zgx::text_layout::FontStyle {
                family: "Geist".into(),
                ..Default::default()
            },
        );
        let mut shaped = 0;
        for (frame, &color) in colors.iter().enumerate() {
            if frame > 0 {
                scene.set_kind(node, text(color));
            }
            let damage = scene.flush().damage;
            shaped = gpu.render(&scene, &damage).unwrap().shaped_nodes;
        }
        (gpu.readback().unwrap(), shaped)
    };
    let (recoloured, shaped) = draw(&[black, white]);
    assert_eq!(shaped, 0, "a colour alone shapes nothing again");
    let (fresh, _) = draw(&[white]);
    assert!(
        recoloured == fresh,
        "white text recoloured from black draws as white text does"
    );
    let (back, _) = draw(&[black, white, black]);
    assert!(
        back == draw(&[black]).0,
        "and back again as black text does"
    );
}
/// On Windows text takes Chrome's text contrast at every scale, as Skia
/// gives it there: white on black gains weight, black on white loses a
/// little. On macOS, Core Text thickens light text at every
/// scale, as macOS's own font smoothing does
/// (`light_text_is_thickened_on_macos`); on Linux Chrome's contrast there
/// (`light_text_takes_chromes_contrast_on_linux`).
#[cfg(windows)]
#[test]
fn light_text_takes_chromes_contrast_on_windows() {
    use zgx_gpu::text::smoothing;
    let (black, white) = (Color(0, 0, 0, 255), Color(255, 255, 255, 255));
    for scale in [1., 1.5, 2.] {
        let (light, dark) = (ink(scale, black, white), ink(scale, white, black));
        assert!(
            light > dark * 1.1,
            "{light} on black, {dark} on white at {scale}x"
        );
    }
    // Skia's luminance classes.
    assert_eq!(smoothing(white), 7);
    assert_eq!(smoothing(Color(156, 163, 175, 255)), 5);
    assert_eq!(smoothing(Color(156, 156, 156, 255)), 4);
    assert_eq!(smoothing(Color(120, 120, 120, 255)), 3);
    assert_eq!(smoothing(Color(24, 24, 27, 255)), 0);
    assert_eq!(smoothing(black), 0);
}

/// Chrome's text contrast on Windows (`chrome_contrast`), as its text was
/// measured there over DirectWrite's coverage: white text's is sRGB-encoded
/// (a half-covered pixel 188, a twentieth 64), grey (156, 163, 175)'s raised
/// less, and near-black (24, 24, 27)'s lowered in the middle (a stem's edge
/// at 52 of 230 drawn at 46) and raised near whole (218 at 222). Worked out
/// on every platform, though only Windows draws with Windows' table.
#[test]
fn chromes_text_contrast_follows_skias_table() {
    use zgx_gpu::text::{ChromeText, chrome_contrast};
    let chrome_contrast = |a, level| chrome_contrast(a, level, ChromeText::Windows);
    assert_eq!(chrome_contrast(128, 7), 188);
    assert_eq!(chrome_contrast(13, 7), 64);
    let grey = chrome_contrast(128, 5);
    assert!((158..=168).contains(&grey), "{grey}");
    // In coverage of 255: 52 of 230 is 58, 218 of 230 is 242.
    let (edge, whole) = (chrome_contrast(58, 0), chrome_contrast(242, 0));
    assert!((50..=53).contains(&edge), "{edge}");
    assert!((245..=247).contains(&whole), "{whole}");
    for level in 0..=7 {
        assert_eq!(chrome_contrast(0, level), 0);
        assert_eq!(chrome_contrast(255, level), 255);
        for a in 1..=255 {
            assert!(
                chrome_contrast(a, level) >= chrome_contrast(a - 1, level),
                "{a} at {level}"
            );
        }
    }
    // Light classes only raise coverage.
    for a in 0..=255 {
        assert!(chrome_contrast(a, 7) >= a, "{a}");
    }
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

/// On Linux text takes Chrome's text contrast there at every scale (gamma
/// 1.2, a fifth of Windows' contrast): white on black gains a little weight,
/// black on white loses less, both far less than on Windows.
#[cfg(target_os = "linux")]
#[test]
fn light_text_takes_chromes_contrast_on_linux() {
    use zgx_gpu::text::smoothing;
    let (black, white) = (Color(0, 0, 0, 255), Color(255, 255, 255, 255));
    for scale in [1., 2.] {
        let (light, dark) = (ink(scale, black, white), ink(scale, white, black));
        assert!(
            light > dark * LINUX_LIGHT_OVER_DARK,
            "{light} on black, {dark} on white at {scale}x"
        );
    }
    assert_eq!(smoothing(white), 7);
    assert_eq!(smoothing(Color(50, 200, 30, 255)), 5);
    assert_eq!(smoothing(black), 0);
}

/// Chrome's text contrast on Linux (`chrome_contrast`), Skia's table with
/// gamma 1.2 and contrast 0.2: white text's half-covered pixel 144, black
/// text's 124, its stem edge (58) at 57 and nearly whole coverage (242)
/// firmed to 237. Skia's luminance classes take each channel's top 3 bits
/// first (`luminance_class`).
#[test]
fn chromes_text_contrast_on_linux_follows_skias_table() {
    use zgx_gpu::text::{ChromeText, chrome_contrast, luminance_class};
    let linux = |a, level| chrome_contrast(a, level, ChromeText::Linux);
    assert_eq!(linux(128, 7), 144);
    assert_eq!(linux(13, 7), 21);
    assert_eq!(linux(128, 0), 124);
    assert_eq!((linux(58, 0), linux(242, 0)), (57, 237));
    assert_eq!(linux(128, 5), 136);
    for level in 0..=7 {
        assert_eq!(linux(0, level), 0);
        assert_eq!(linux(255, level), 255);
        for a in 1..=255 {
            assert!(linux(a, level) >= linux(a - 1, level), "{a} at {level}");
        }
    }
    // Black text drawn lighter (by at most 7 levels), white heavier (17).
    for a in 0..=255 {
        let (black, white) = (linux(a, 0), linux(a, 7));
        assert!(black <= a && a - black <= 7, "{a}: {black}");
        assert!(white >= a && white - a <= 17, "{a}: {white}");
    }
    let class = |r, g, b| luminance_class(Color(r, g, b, 255));
    assert_eq!(class(255, 255, 255), 7);
    assert_eq!(class(0, 0, 0), 0);
    assert_eq!(class(156, 163, 175), 5);
    assert_eq!(class(156, 156, 156), 4);
    // Its own channels' luminance is 155, class 4; Skia's channels cut to
    // 3 bits first give 164, class 5.
    assert_eq!(class(50, 200, 30), 5);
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
