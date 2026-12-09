//! Each line's glyphs are drawn on the baseline Chrome lays the line out on,
//! in device pixels at 1x and 2x (the parity harness's text scenes): the
//! font's ascent and descent each rounded there, the half leading above the
//! line floored. Centred unrounded, 13 px Geist in a 20 px line was drawn a
//! pixel low at 1x (15, Chrome's 14).
use std::sync::Arc;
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
    let text: Arc<str> = "Quartz".into();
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
