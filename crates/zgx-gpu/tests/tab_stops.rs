//! A tab ends at the next tab stop as Chrome 158 places it: a stop nearer
//! than half the font's space is skipped for the one after (Blink's
//! `Font::TabWidth`), so a tab always shows. zgx
//! ended "Size" 0.6 px before a stop at that stop, and drew "Kind" against
//! it, a whole stop left of Chrome's.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_tab_skips_a_stop_nearer_than_half_a_space() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let font = FontStyle {
        family: FontFamily::Named("Geist".into()),
        ..Default::default()
    };
    // The text, and the pen's x at its last word, as Chrome draws 13 px
    // Geist with `white-space: pre` (stops 26 px apart: 8 spaces). "Readme"
    // ends 2.4 px before a stop: more than half a space (1.6), less than
    // half a "0" (4.3), so the stop is kept.
    for (text, x) in [
        ("Readme\tx", 52.),
        ("Name\tSize\tKind", 104.),
        ("a\tbb\tccc", 52.),
        ("Longer name\t12 KB\tFile", 156.),
    ] {
        let text: Arc<str> = text.into();
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, 13., &font, 1_000., 100., 1., 0.,
        )
        .expect("plain text");
        let last = text.rsplit('\t').next().unwrap().chars().count();
        let (_, start, _) = places[places.len() - last];
        assert!(
            (start - x).abs() < 0.5,
            "{text:?}: its last word at {start}, Chrome's at {x}"
        );
    }
}

/// Stops are eight of the font's space as Skia reads it, untracked: macOS's
/// interface font tracks its space (`trak`) to 564 units at 13 px, and zgx
/// put its stops 0.6 px a stop short of Chrome's (576 units: 29.25 px).
#[cfg(target_os = "macos")]
#[test]
fn a_tracked_fonts_stops_take_its_untracked_space() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let font = FontStyle::default();
    let text: Arc<str> = "\tIndented\tby tabs".into();
    let (places, ..) = zgx_gpu::plain_glyph_places(
        &mut fonts, &mut cache, &text, 13., &font, 1_000., 100., 2., 0.,
    )
    .expect("plain text");
    // The pen's x at "Indented" and at "by" in device pixels, as Chrome
    // draws them at 2x (pens snap to whole ones).
    for (index, x) in [(1, 58.5), (10, 175.5)] {
        let (_, start, _) = places[index];
        assert!(
            (start - x).abs() < 1.,
            "glyph {index} at {start}, Chrome's at {x}"
        );
    }
}
