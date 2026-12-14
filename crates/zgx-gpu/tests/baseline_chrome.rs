//! Each line's glyphs are drawn on the baseline Chrome lays the line out on,
//! in device pixels at 1x and 2x (the parity harness's text scenes): the
//! font's ascent and descent each rounded there, the half leading above the
//! line floored. Centred unrounded, 13 px Geist in a 20 px line was drawn a
//! pixel low at 1x (15, Chrome's 14).
use zgx::text_layout::{FontFamily, FontStyle, LineHeight};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn glyphs_sit_on_chromes_baseline() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let text: zgx::TextStr = "Quartz".into();
    // Size, line height (`None`: normal), scale, and the baseline's device
    // row from the text's top, as Chrome has it.
    for (size, line, scale, baseline) in [
        (13., Some(20.), 1., 14.),
        (11., Some(16.), 1., 12.),
        (15., Some(22.), 1., 16.),
        (13., Some(20.), 2., 29.),
        (32., Some(40.), 2., 62.),
        (24., Some(30.), 2., 47.),
        (20., Some(26.), 2., 40.),
        (13., None, 1., 13.),
        (18., None, 2., 36.),
    ] {
        let font = FontStyle {
            family: FontFamily::Named("Geist".into()),
            line_height: line.map_or(LineHeight::default(), LineHeight::px),
            ..Default::default()
        };
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, size, &font, 1_000., 100., scale, 0.,
        )
        .expect("plain text");
        for (_, _, y) in places {
            assert_eq!(y, baseline, "{size} px in {line:?} at {scale}x");
        }
    }
}

/// On macOS Chrome gives Times (serif), Helvetica and Courier 15% more
/// ascent, as Safari does (their Windows counterparts' metrics), and the
/// baseline in a set line height sits lower by half of it: 13 px serif in
/// an 18 px line was drawn a pixel high at 1x, 20 px in 28 three device
/// pixels high at 2x. Chrome rounds the ascent and descent at the device's
/// scale first, then adds the lift of the two rounded: 20 px in 28 at 1.5x
/// is 23 and 8 there, lifted 28, on 31 (with the lift unrounded, 30). The
/// rows are Chrome 158's (text_generic_families).
#[cfg(target_os = "macos")]
#[test]
fn a_lifted_faces_baseline_is_chromes() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let text: zgx::TextStr = "Quartz".into();
    for (size, line, scale, baseline) in [
        (13., 18., 1., 13.),
        (20., 28., 1., 20.),
        (13., 18., 2., 26.),
        (20., 28., 2., 41.),
        (13., 18., 1.5, 20.),
        (20., 28., 1.5, 31.),
    ] {
        let font = FontStyle {
            family: FontFamily::Serif,
            line_height: LineHeight::px(line),
            ..Default::default()
        };
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, size, &font, 1_000., 100., scale, 0.,
        )
        .expect("plain text");
        for (_, _, y) in places {
            assert_eq!(y, baseline, "{size} px in {line} at {scale}x");
        }
    }
}
