//! Justified text is drawn as Chrome draws `text-align: justify`: each line
//! but the last widened at its spaces to the full width, the last at the
//! start. The renderer laid plain text out from its words, which have no
//! justification, and drew every line at the left.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle, LineHeight, TextAlign};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
const PARAGRAPH: &str = "Retained views lay out once and repaint only what changed, so an idle window does no work at all while it waits.";

#[test]
fn justified_lines_fill_the_width_but_the_last() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let font = FontStyle {
        family: FontFamily::Named("Geist".into()),
        line_height: LineHeight::px(18.),
        align: TextAlign::Justify,
        ..Default::default()
    };
    let text: Arc<str> = PARAGRAPH.into();
    let (places, ..) = zgx_gpu::plain_glyph_places(
        &mut fonts, &mut cache, &text, 13., &font, 190., 100., 1., 0.,
    )
    .expect("plain text");
    // Each line's glyphs, by their baseline.
    let mut lines: Vec<Vec<f32>> = Vec::new();
    let mut baseline = f32::NAN;
    for &(_, x, y) in &places {
        if y != baseline {
            lines.push(Vec::new());
            baseline = y;
        }
        lines.last_mut().unwrap().push(x);
    }
    assert_eq!(lines.len(), 4, "four lines: {places:?}");
    // The last word's start on lines 1, 3 and 4 as Chrome draws 13 px
    // Geist justified in 190 px: the full lines' at the right, the last
    // line's left as it is.
    for (line, word, x) in [(0, "once", 161.), (2, "work", 160.14), (3, "waits.", 78.13)] {
        let glyphs = &lines[line];
        let start = glyphs[glyphs.len() - word.len()];
        assert!(
            (start - x).abs() < 0.5,
            "{word:?} at {start}, Chrome's at {x}"
        );
    }
}
