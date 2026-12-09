//! A tab ends at the next tab stop as Chrome places it: a stop nearer than
//! half the font's "0" is skipped for the one after (Blink's
//! `Font::TabWidth`, `TabStopThresholdCh`), so a tab always shows. zgx
//! ended "Size" 0.6 px before a stop at that stop, and drew "Kind" against
//! it, a whole stop left of Chrome's.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_tab_skips_a_stop_nearer_than_half_a_zero() {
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
    // Geist with `white-space: pre` (stops 26 px apart: 8 spaces).
    for (text, x) in [
        ("Name\tSize\tKind", 104.),
        ("a\tbb\tccc", 52.),
        ("Longer name\t12 KB\tFile", 156.),
    ] {
        let text: Arc<str> = text.into();
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, 13., &font, 1_000., 100., 1.,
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
