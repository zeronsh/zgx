//! Underlines and line-throughs are drawn where and as thick as Chrome draws
//! them, in device pixels at 1x and 2x (the parity harness's decoration
//! scenes): an underline a pixel below the baseline, or half its thickness
//! where that is more; a line-through centred a third of the font's ascent
//! above it; each on whole rows, its thickness rounded down. Before, an
//! underline sat a tenth of the font size below the baseline and a
//! line-through three tenths above, at fractions of a pixel, each drawn as
//! two rows at part strength.
use std::sync::Arc;
use zgx::rich_text::{
    Decoration, LineStyle, LineThickness, RichText, SkipInk, TextRun, UnderlinePosition,
};
use zgx::scene::{Color, NodeKind, Scene, Style};
use zgx::text_layout::{FontFamily, FontStyle, LineHeight, TextUnderline};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

fn geist(line: Option<f32>) -> FontStyle {
    FontStyle {
        family: FontFamily::Named("Geist".into()),
        line_height: line.map_or(LineHeight::default(), LineHeight::px),
        ..Default::default()
    }
}

#[test]
fn plain_underlines_sit_where_chrome_draws_them() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let text: zgx::TextStr = "Retained".into();
    // Size, line height (`None`: normal), scale, offset, and the line's top
    // row and rows below the text's top, as Chrome draws
    // `text-decoration: underline` (`text-underline-offset`).
    for (size, line, scale, offset, top, rows) in [
        (13., None, 1., None, 14., 1.),
        (16., None, 1., None, 17., 1.),
        (28., None, 1., None, 30., 2.),
        (13., Some(20.), 1., None, 15., 1.),
        (18., None, 2., None, 38., 3.),
        (32., Some(40.), 2., None, 66., 6.),
        (13., None, 1., Some(3.), 16., 1.),
        (16., None, 2., Some(3.), 38., 3.),
    ] {
        let font = FontStyle {
            underline: Some(TextUnderline::new(offset)),
            ..geist(line)
        };
        let (_, underlines, _) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, size, &font, 1_000., 100., scale, 0.,
        )
        .expect("plain text");
        let at = |v: f32| (v * scale * 1000.).round() / 1000.;
        let got: Vec<_> = underlines
            .iter()
            .map(|d| (at(d.bounds.y), at(d.bounds.height)))
            .collect();
        assert_eq!(
            got,
            vec![(top, rows)],
            "{size} px in {line:?} at {scale}x, offset {offset:?}"
        );
    }
}

#[test]
fn rich_lines_sit_where_chrome_draws_them() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    // Size, scale, thickness, strike, and the line's top and rows from the
    // baseline, as Chrome draws `text-decoration-thickness` px of each.
    for (size, scale, thickness, strike, top, rows) in [
        (16., 1., 1., false, 1., 1.),
        (16., 2., 1., false, 1., 2.),
        (16., 1., 2., false, 1., 2.),
        (16., 1., 3., false, 2., 3.),
        (24., 2., 2., false, 2., 4.),
        // Geist's ascent is 1.005 em: 16 px is 16 pixels' ascent.
        (16., 1., 1., true, -6., 1.),
        (16., 2., 1., true, -12., 2.),
        (32., 1., 3., true, -12., 3.),
        (24., 1., 2., true, -9., 2.),
    ] {
        let line = Decoration::new(thickness);
        let rich = RichText::new(
            "Retained",
            vec![TextRun {
                range: 0..8,
                font: geist(None),
                font_size: size,
                underline: (!strike).then_some(line),
                strikethrough: strike.then_some(line),
                ..Default::default()
            }],
        )
        .unwrap();
        let (glyphs, decorations, _) =
            zgx_gpu::rich_glyph_places(&mut fonts, &mut cache, &rich, 1_000., 100., scale, 0.);
        let baseline = glyphs[0].2;
        let at = |v: f32| (v * scale * 1000.).round() / 1000.;
        let got: Vec<_> = decorations
            .iter()
            .map(|d| (at(d.bounds.y) - baseline, at(d.bounds.height)))
            .collect();
        assert_eq!(
            got,
            vec![(top, rows)],
            "{size} px at {scale}x, {thickness} thick, strike {strike}"
        );
    }
}

/// A double line's second line starts a pixel past the first.
#[test]
fn a_double_underline_leaves_a_pixel_between_its_lines() {
    let mut gpu = GpuRenderer::new(120, 40).unwrap();
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let rows = |pixels: &[u8]| {
        (0..40)
            .filter(|y| (4..60).all(|x| pixels[(y * 120 + x) * 4 + 3] == 255))
            .collect::<Vec<usize>>()
    };
    let mut scene = Scene::new(120., 40.);
    gpu.install_text(&mut scene);
    let rich = RichText::new(
        "HHHHHHHH",
        vec![TextRun {
            range: 0..8,
            font: geist(None),
            font_size: 16.,
            color: Color(255, 255, 255, 255),
            underline: Some(Decoration::new(1.).line(LineStyle::Double)),
            ..Default::default()
        }],
    )
    .unwrap();
    scene.append(
        scene.root(),
        NodeKind::RichText {
            text: Arc::new(rich),
        },
        Style {
            width: Some(120.),
            height: Some(40.),
            ..Default::default()
        },
    );
    let d = scene.flush().damage;
    gpu.render(&scene, &d).unwrap();
    let lit = rows(&gpu.readback().unwrap());
    // Geist's 16 px baseline is row 16 (its ascent rounded): the lines on
    // rows 17 and 19, whole, a row between.
    assert_eq!(lit, vec![17, 19], "the two lines' rows, wholly lit");
}

/// An underline is drawn on whole rows, wholly lit: a line at a fraction
/// of a pixel came out as two rows at part strength.
#[test]
fn an_underline_lights_whole_rows() {
    for (scale, want) in [(1., vec![17]), (2., vec![34, 35, 36])] {
        let (w, h) = ((120. * scale) as u32, (40. * scale) as u32);
        let mut gpu = GpuRenderer::new(w, h).unwrap();
        gpu.set_scale_factor(scale);
        FontData::new(GEIST.to_vec())
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut());
        let mut scene = Scene::new(120., 40.);
        scene.set_pixel_scale(scale);
        gpu.install_text(&mut scene);
        let node = scene.append(
            scene.root(),
            NodeKind::Text {
                text: "HHHHHHHH".into(),
                font_size: 16.,
                color: Color(255, 255, 255, 255),
            },
            Style {
                width: Some(120.),
                height: Some(40.),
                ..Default::default()
            },
        );
        scene.set_font(
            node,
            FontStyle {
                underline: Some(TextUnderline::new(None)),
                ..geist(None)
            },
        );
        let d = scene.flush().damage;
        gpu.render(&scene, &d).unwrap();
        let pixels = gpu.readback().unwrap();
        let (w, h) = (w as usize, h as usize);
        let lit: Vec<usize> = (0..h)
            .filter(|y| {
                (4 * scale as usize..60 * scale as usize)
                    .all(|x| pixels[(y * w + x) * 4 + 3] == 255)
            })
            .collect();
        assert_eq!(lit, want, "the underline's rows at {scale}x, wholly lit");
    }
}

/// `HHHHHHHH` underlined in `line`, white on black, in Geist 16 at
/// `scale`: the readback's alpha, and its width.
fn underlined(line: LineStyle, scale: f32) -> (Vec<u8>, usize) {
    underlined_at(line, scale, 0., 0..8)
}

/// `underlined`, its text `left` points in and only its glyphs `lined`
/// underlined.
fn underlined_at(
    line: LineStyle,
    scale: f32,
    left: f32,
    lined: std::ops::Range<usize>,
) -> (Vec<u8>, usize) {
    let (w, h) = ((120. * scale) as u32, (40. * scale) as u32);
    let mut gpu = GpuRenderer::new(w, h).unwrap();
    gpu.set_scale_factor(scale);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(120., 40.);
    scene.set_pixel_scale(scale);
    gpu.install_text(&mut scene);
    let rich = RichText::new(
        "HHHHHHHH",
        [0..lined.start, lined.clone(), lined.end..8]
            .into_iter()
            .filter(|range| !range.is_empty())
            .map(|range| TextRun {
                underline: (range == lined).then(|| Decoration::new(1.).line(line)),
                range,
                font: geist(None),
                font_size: 16.,
                color: Color(255, 255, 255, 255),
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    scene.append(
        scene.root(),
        NodeKind::RichText {
            text: Arc::new(rich),
        },
        Style {
            width: Some(120. - left),
            height: Some(40.),
            margin: zgx::scene::Insets {
                left,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let d = scene.flush().damage;
    gpu.render(&scene, &d).unwrap();
    let pixels = gpu.readback().unwrap();
    (pixels.chunks(4).map(|p| p[3]).collect(), w as usize)
}

/// A dotted line up to 3 pixels thick is square dots, wholly lit, as long
/// and as far apart as it is thick, as Chrome strokes it (round dots only
/// past 3 pixels).
#[test]
fn a_thin_dotted_underline_is_square_dots() {
    for scale in [1., 2.] {
        let (alpha, w) = underlined(LineStyle::Dotted, scale);
        let s = scale as usize;
        // Below the glyphs (Geist's 16 px baseline is row 16), the line's.
        let lit: Vec<u8> = (16 * s + 1..alpha.len() / w)
            .flat_map(|y| (2 * s..80 * s).map(move |x| (y, x)))
            .map(|(y, x)| alpha[y * w + x])
            .filter(|&a| a > 0)
            .collect();
        let full = lit.iter().filter(|&&a| a == 255).count();
        assert!(
            full >= 30 * s * s && full * 10 >= lit.len() * 9,
            "its dots whole and wholly lit at {scale}x: {full} whole pixels of {}",
            lit.len()
        );
    }
}

/// A wavy line repeats every `1 + 2 * round(2 * thickness + 0.5)` device
/// pixels, as Chrome's (`MakeWave`): 7 at 1x, 11 at 2x, a pixel thick.
#[test]
fn a_wavy_underline_repeats_as_chromes() {
    for (scale, period) in [(1., 7), (2., 11)] {
        let (alpha, w) = underlined(LineStyle::Wavy, scale);
        let h = alpha.len() / w;
        let s = scale as usize;
        // Each column's centre of ink below the glyphs.
        let below = 17 * s;
        let centre = |x: usize| {
            let (mut sum, mut weight) = (0., 0.);
            for y in below..h {
                let a = f32::from(alpha[y * w + x]);
                sum += a * y as f32;
                weight += a;
            }
            sum / weight.max(1.)
        };
        let centres: Vec<f32> = (4 * s..100 * s).map(centre).collect();
        let off = |p: usize| -> f32 {
            centres
                .iter()
                .zip(&centres[p..])
                .map(|(a, b)| (a - b).abs())
                .sum::<f32>()
                / (centres.len() - p) as f32
        };
        let best = (4..14).min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap();
        assert_eq!(best, period, "the wave's period at {scale}x");
    }
}

/// An underline set below its text's box draws there, as CSS's does (a
/// decoration overflows its box): it was cut at the box's bottom.
#[test]
fn an_underline_below_its_box_still_draws() {
    let mut gpu = GpuRenderer::new(120, 60).unwrap();
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(120., 60.);
    gpu.install_text(&mut scene);
    let node = scene.append(
        scene.root(),
        NodeKind::Text {
            text: "HHHHHHHH".into(),
            font_size: 16.,
            color: Color(255, 255, 255, 255),
        },
        Style {
            width: Some(120.),
            ..Default::default()
        },
    );
    scene.set_font(
        node,
        FontStyle {
            underline: Some(TextUnderline::new(Some(10.))),
            ..geist(None)
        },
    );
    scene.flush();
    let bottom = {
        let b = scene.bounds(node);
        b.y + b.height
    };
    gpu.render(&scene, &[zgx::scene::Rect::new(0., 0., 120., 60.)])
        .unwrap();
    let pixels = gpu.readback().unwrap();
    let lit: Vec<usize> = (0..60)
        .filter(|y| (4..60).all(|x| pixels[(y * 120 + x) * 4 + 3] == 255))
        .collect();
    // Geist's 16 px baseline is row 16: the line ten rows below it, past
    // the box's 21 rows.
    assert_eq!(bottom, 21., "the box ends above the line");
    assert_eq!(lit, vec![26], "the underline's row");
}

/// An overline (`Decoration::lines`) is drawn where Chrome draws
/// `text-decoration: overline`: its thickness in whole rows above the text's
/// top, its ascent rounded above the baseline, past the text's box; a double
/// one's second line above the first, and one drawn with an underline both.
/// Chrome's rows, from the parity harness's `overline` scene.
#[test]
fn overlines_sit_where_chrome_draws_them() {
    // Scale, thickness, style, an underline too, and the rows lit wholly
    // across, the text's box 10 points down.
    for (scale, thickness, style, under, want) in [
        (1., 1., LineStyle::Solid, false, vec![9]),
        (2., 1., LineStyle::Solid, false, vec![18, 19]),
        (1., 2., LineStyle::Solid, true, vec![8, 9, 27, 28]),
        (
            2.,
            2.,
            LineStyle::Solid,
            true,
            vec![16, 17, 18, 19, 54, 55, 56, 57],
        ),
        (1., 1., LineStyle::Double, false, vec![7, 9]),
        (2., 1., LineStyle::Double, false, vec![15, 16, 18, 19]),
    ] {
        let (w, h) = ((120. * scale) as u32, (40. * scale) as u32);
        let mut gpu = GpuRenderer::new(w, h).unwrap();
        gpu.set_scale_factor(scale);
        FontData::new(GEIST.to_vec())
            .unwrap()
            .replace_in(&mut gpu.text_system().borrow_mut());
        let mut scene = Scene::new(120., 40.);
        scene.set_pixel_scale(scale);
        gpu.install_text(&mut scene);
        let rich = RichText::new(
            "HHHHHHHH",
            vec![TextRun {
                range: 0..8,
                font: geist(None),
                font_size: 16.,
                color: Color(255, 255, 255, 255),
                underline: Some(Decoration::new(thickness).line(style).lines(under, true)),
                ..Default::default()
            }],
        )
        .unwrap();
        let node = scene.append(
            scene.root(),
            NodeKind::RichText {
                text: Arc::new(rich),
            },
            Style {
                width: Some(120.),
                ..Default::default()
            },
        );
        scene.set_transform(node, zgx::scene::Transform { x: 0., y: 10. });
        let d = scene.flush().damage;
        gpu.render(&scene, &d).unwrap();
        let pixels = gpu.readback().unwrap();
        let (w, h) = (w as usize, h as usize);
        let lit: Vec<usize> = (0..h)
            .filter(|y| {
                (4 * scale as usize..60 * scale as usize)
                    .all(|x| pixels[(y * w + x) * 4 + 3] == 255)
            })
            .collect();
        assert_eq!(
            lit, want,
            "{style:?} {thickness} thick at {scale}x, an underline too: {under}"
        );
    }
}

/// An overline's top is its thickness above the text's top, the font's
/// ascent rounded as Blink rounds it, whichever way that rounds: Geist's
/// ascent is 1.005 em, 16.08 pixels at 16 px and 100.5 at 100.
#[test]
fn an_overline_stands_on_the_rounded_ascent() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .replace_in(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    // Size, thickness, and the line's top and rows from the baseline.
    for (size, thickness, top, rows) in [
        (16., 1., -17., 1.),
        (100., 1., -102., 1.),
        (100., 3., -104., 3.),
    ] {
        let rich = RichText::new(
            "Retained",
            vec![TextRun {
                range: 0..8,
                font: geist(None),
                font_size: size,
                underline: Some(Decoration::new(thickness).lines(false, true)),
                ..Default::default()
            }],
        )
        .unwrap();
        let (glyphs, decorations, _) =
            zgx_gpu::rich_glyph_places(&mut fonts, &mut cache, &rich, 10_000., 1_000., 1., 0.);
        let baseline = glyphs[0].2;
        let got: Vec<_> = decorations
            .iter()
            .map(|d| (d.bounds.y - baseline, d.bounds.height))
            .collect();
        assert_eq!(got, vec![(top, rows)], "{size} px, {thickness} thick");
    }
}

/// `text-decoration-thickness: auto | from-font` and
/// `text-underline-position: under | from-font` (`Decoration::thickness_from`,
/// `Decoration::position`) put an underline on Chrome's rows: Geist's `post`
/// underline is 0.1 em down and 0.05 em thick, its em box 0.227 em below
/// the baseline. Chrome's rows, from the parity harness's `underline_modes`
/// scene; before, each was drawn as `auto` at the length it was made with.
#[test]
fn underline_thickness_and_position_modes_sit_where_chrome_draws_them() {
    use LineThickness::{Auto, FromFont, Length};
    use UnderlinePosition::{Auto as Near, FromFont as Post, Under};
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .replace_in(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    // Size, scale, thickness (2 px as a length), position, and the line's
    // top and rows from the baseline.
    for (size, scale, thick, position, top, rows) in [
        (16., 1., Auto, Near, 1., 1.),
        (16., 1., FromFont, Near, 1., 1.),
        (16., 1., Auto, Under, 4., 1.),
        (16., 1., Length, Post, 2., 2.),
        (22., 1., Auto, Under, 6., 2.),
        (28., 1., FromFont, Post, 3., 1.),
        (16., 2., Auto, Near, 2., 3.),
        (16., 2., FromFont, Near, 1., 1.),
        (16., 2., Auto, Under, 8., 3.),
        (16., 2., Length, Post, 3., 4.),
        (22., 2., Auto, Under, 10., 4.),
        (28., 2., FromFont, Post, 6., 2.),
    ] {
        let rich = RichText::new(
            "Retained",
            vec![TextRun {
                range: 0..8,
                font: geist(None),
                font_size: size,
                underline: Some(Decoration::new(2.).thickness_from(thick).position(position)),
                ..Default::default()
            }],
        )
        .unwrap();
        let (glyphs, decorations, _) =
            zgx_gpu::rich_glyph_places(&mut fonts, &mut cache, &rich, 1_000., 100., scale, 0.);
        let baseline = glyphs[0].2;
        let at = |v: f32| (v * scale * 1000.).round() / 1000.;
        let got: Vec<_> = decorations
            .iter()
            .map(|d| (at(d.bounds.y) - baseline, at(d.bounds.height)))
            .collect();
        assert_eq!(
            got,
            vec![(top, rows)],
            "{size} px at {scale}x, {thick:?} thick, {position:?}"
        );
    }
}

/// An underline leaves out where descenders cross it, as Chrome's does
/// (`text-decoration-skip-ink: auto`, its default), each glyph's ink there
/// and its thickness either side: Chrome's own row under `Typography,
/// jumping quickly` in Geist 16 at 1x. It ran through them.
#[test]
fn an_underline_skips_the_ink_of_descenders() {
    let mut gpu = GpuRenderer::new(340, 40).unwrap();
    // In place of an installed Geist, whose outlines may differ.
    FontData::new(GEIST.to_vec())
        .unwrap()
        .replace_in(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(340., 40.);
    gpu.install_text(&mut scene);
    let node = scene.append(
        scene.root(),
        NodeKind::Text {
            text: "Typography, jumping quickly".into(),
            font_size: 16.,
            color: Color(255, 255, 255, 255),
        },
        Style {
            width: Some(320.),
            ..Default::default()
        },
    );
    scene.set_transform(node, zgx::scene::Transform { x: 10., y: 10. });
    scene.set_font(
        node,
        FontStyle {
            underline: Some(TextUnderline::new(None)),
            ..geist(None)
        },
    );
    scene.flush();
    gpu.render(&scene, &[zgx::scene::Rect::new(0., 0., 340., 40.)])
        .unwrap();
    let pixels = gpu.readback().unwrap();
    // Chrome's row: `#` the line, `.` nothing (a cut, past a glyph), `?`
    // a glyph's own edge, left out.
    let chrome = "########.??#?.##.??.###############.?#??#?..##############.??..\
                  #############..???....?..##.?#?..######################.??.####\
                  ###############.?#??#?..#########.?#?.##########################";
    // On Linux Geist is drawn autohinted, as Chrome hints a web font there,
    // and a descender's hinted ink at the line ends a pixel sooner on its
    // right: there the line comes back a pixel before macOS's Chrome
    // brings it back, as Linux's Chrome does too. Those five pixels go
    // either way.
    let linux_ends: &[usize] = if cfg!(target_os = "linux") {
        &[43, 82, 87, 95, 149]
    } else {
        &[]
    };
    let chrome: String = chrome
        .chars()
        .enumerate()
        .map(|(i, c)| if linux_ends.contains(&i) { '?' } else { c })
        .collect();
    let row: String = (10..200)
        .zip(chrome.chars())
        .map(|(x, want)| match (want, pixels[(27 * 340 + x) * 4 + 3]) {
            ('#', a) if a < 192 => 'o',
            // (A line's pixel is whole; a glyph's edge, here white on
            // nothing, can read heavier than Chrome's ink on paper.)
            ('.', a) if a > 224 => 'x',
            _ => want,
        })
        .collect();
    assert_eq!(
        row, chrome,
        "o: no line where Chrome draws it; x: one where it cuts"
    );
}

/// `text-decoration-skip-ink: none` cuts nothing and `all` cuts CJK glyphs
/// too, which `auto` leaves alone (`Decoration::skip_ink`): the line under
/// Geist's descenders, and one set into ZgxKana's boxes (every glyph a box
/// on the baseline 0.8 em tall).
#[test]
fn skip_ink_none_and_all_say_what_is_cut() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .replace_in(&mut gpu.text_system().borrow_mut());
    FontData::new(include_bytes!("fonts/ZgxKana.ttf").to_vec())
        .unwrap()
        .replace_in(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    // Text, family, an offset into the glyphs, the mode, and how many
    // pieces the line is left in.
    for (text, family, offset, skip, cut) in [
        ("Typography", "Geist", None, SkipInk::Auto, true),
        ("Typography", "Geist", None, SkipInk::None, false),
        ("今日は駅で", "ZgxKana", Some(-4.), SkipInk::Auto, false),
        ("今日は駅で", "ZgxKana", Some(-4.), SkipInk::All, true),
        ("今日は駅で", "ZgxKana", Some(-4.), SkipInk::None, false),
    ] {
        let mut line = Decoration::new(1.).skip_ink(skip);
        if let Some(offset) = offset {
            line = line.offset(offset);
        }
        let rich = RichText::new(
            text,
            vec![TextRun {
                range: 0..text.len(),
                font: FontStyle {
                    family: FontFamily::Named(family.into()),
                    ..Default::default()
                },
                font_size: 16.,
                underline: Some(line),
                ..Default::default()
            }],
        )
        .unwrap();
        let (_, decorations, _) =
            zgx_gpu::rich_glyph_places(&mut fonts, &mut cache, &rich, 1_000., 100., 1., 0.);
        assert!(!decorations.is_empty(), "{text} {skip:?}: a line");
        assert_eq!(
            decorations.len() > 1,
            cut,
            "{text} {skip:?}: cut, in {} pieces",
            decorations.len()
        );
    }
}

/// A dotted, dashed, wavy or double underline is cut where descenders
/// cross it, as Chrome cuts each (`ClipDecorationLine` clips them all), and
/// what is left of it is where it was: its pattern laid along the whole
/// line, not again from each cut. Each column it keeps lit is as lit as with
/// `skip-ink: none`.
#[test]
fn a_cut_dotted_or_wavy_line_keeps_its_pattern() {
    for (style, thickness) in [
        (LineStyle::Wavy, 1.),
        (LineStyle::Dotted, 2.),
        (LineStyle::Dashed, 1.),
        (LineStyle::Double, 1.),
    ] {
        let draw = |skip: SkipInk| {
            let mut gpu = GpuRenderer::new(240, 40).unwrap();
            FontData::new(GEIST.to_vec())
                .unwrap()
                .replace_in(&mut gpu.text_system().borrow_mut());
            let mut scene = Scene::new(240., 40.);
            gpu.install_text(&mut scene);
            let text = "Typography, jumping";
            let rich = RichText::new(
                text,
                vec![TextRun {
                    range: 0..text.len(),
                    font: geist(None),
                    font_size: 16.,
                    // The glyphs drawn clear: the line's pixels alone.
                    color: Color(255, 255, 255, 0),
                    underline: Some(
                        Decoration::new(thickness)
                            .line(style)
                            .skip_ink(skip)
                            .color(Color(255, 255, 255, 255)),
                    ),
                    ..Default::default()
                }],
            )
            .unwrap();
            scene.append(
                scene.root(),
                NodeKind::RichText {
                    text: Arc::new(rich),
                },
                Style {
                    width: Some(240.),
                    ..Default::default()
                },
            );
            let d = scene.flush().damage;
            gpu.render(&scene, &d).unwrap();
            gpu.readback().unwrap()
        };
        let (whole, cut) = (draw(SkipInk::None), draw(SkipInk::Auto));
        // The line's rows, below the glyphs' baseline (row 16) and above
        // the descenders' ends, which the line leaves out.
        let (mut kept, mut left_out) = (0, 0);
        for y in 17..24 {
            for x in 0..240 {
                let (w, c) = (whole[(y * 240 + x) * 4 + 3], cut[(y * 240 + x) * 4 + 3]);
                match c {
                    0 if w > 0 => left_out += 1,
                    _ => {
                        assert_eq!(c, w, "{style:?} at ({x}, {y}): as uncut");
                        kept += usize::from(c > 0);
                    }
                }
            }
        }
        assert!(left_out > 20, "{style:?}: cut, {left_out} pixels left out");
        assert!(kept > left_out, "{style:?}: {kept} pixels kept");
    }
}
/// A wavy line starting part way along its text, at a fraction of a device
/// pixel, has its tiles on whole pixels, as Chrome's shader repeats its
/// tile from the pixel nearest the line's start: each column of its wave
/// one of the wave's own columns, not two blended into a blur.
#[test]
fn a_wavy_line_started_within_a_pixel_stays_crisp() {
    for scale in [1., 1.25, 2.] {
        let column = |alpha: &[u8], w: usize, x: usize| -> Vec<u8> {
            (17 * scale as usize..alpha.len() / w)
                .map(|y| alpha[y * w + x])
                .collect()
        };
        let (whole, w) = underlined(LineStyle::Wavy, scale);
        let own: Vec<Vec<u8>> = (0..w).map(|x| column(&whole, w, x)).collect();
        let (started, w) = underlined_at(LineStyle::Wavy, scale, 0., 3..8);
        let from = (40. * scale) as usize;
        let blended = (from..from + 40)
            .filter(|&x| !own.contains(&column(&started, w, x)))
            .count();
        assert_eq!(blended, 0, "columns not the wave's own at {scale}x");
    }
}

/// A line is drawn from where its text truly starts, as Blink draws it,
/// not from the device pixel its glyphs' origin lies in: at 1.25x a text
/// 10.2 points in starts 12.75 pixels in, its underline lit from the 13th
/// pixel as its glyphs are placed past the 12th.
#[test]
fn a_line_starts_where_its_text_does_within_a_pixel() {
    let scale = 1.25;
    let (alpha, w) = underlined_at(LineStyle::Solid, scale, 10.2, 0..8);
    // The underline's row: below the glyphs, the one most lit.
    let row = (20..alpha.len() / w)
        .max_by_key(|&y| (0..w).filter(|&x| alpha[y * w + x] > 127).count())
        .unwrap();
    let lit = (0..w).find(|&x| alpha[row * w + x] > 127);
    assert_eq!(lit, Some(13), "the underline's first lit pixel");
}

/// A plain text's underline starting within a pixel covers that pixel in
/// part, as Chrome's antialiased rect does: 10.2 points in at 1x, its first
/// pixel 0.8 covered, the next wholly; before, a plain text's one colour lit
/// it wholly or not at all.
#[test]
fn a_plain_underline_starting_within_a_pixel_covers_it_in_part() {
    let mut gpu = GpuRenderer::new(120, 40).unwrap();
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(120., 40.);
    gpu.install_text(&mut scene);
    let node = scene.append(
        scene.root(),
        NodeKind::Text {
            text: "HHHHHHHH".into(),
            font_size: 16.,
            color: Color(255, 255, 255, 255),
        },
        Style {
            width: Some(100.),
            margin: zgx::scene::Insets {
                left: 10.2,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    scene.set_font(
        node,
        FontStyle {
            underline: Some(TextUnderline::new(None)),
            ..geist(None)
        },
    );
    let d = scene.flush().damage;
    gpu.render(&scene, &d).unwrap();
    let pixels = gpu.readback().unwrap();
    let alpha = |x: usize, y: usize| pixels[(y * 120 + x) * 4 + 3];
    // Geist's 16 px underline is row 17 (`plain_underlines_sit_where_chrome_draws_them`).
    let row: Vec<u8> = (9..13).map(|x| alpha(x, 17)).collect();
    assert_eq!(row[0], 0, "nothing before the line: {row:?}");
    assert!(
        (194..=214).contains(&row[1]),
        "its first pixel 0.8 covered: {row:?}"
    );
    assert_eq!(row[2..], [255, 255], "then whole: {row:?}");
}
