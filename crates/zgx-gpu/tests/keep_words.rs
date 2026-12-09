//! Text that keeps its words whole (`FontStyle::keep_words`, CSS's
//! `overflow-wrap: normal`) breaks only between words: a word wider than
//! its line runs out of it, as Chrome draws it. zgx broke it between its
//! graphemes, as it still does by default (`overflow-wrap: anywhere`).
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_word_wider_than_its_line_runs_out_of_it_whole() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let (fonts, cache) = (gpu.text_system(), gpu.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    let text: Arc<str> = "Pneumonoultramicroscopicsilicovolcanoconiosis is long".into();
    let word = text.split(' ').next().unwrap().chars().count();
    for keep_words in [true, false] {
        let font = FontStyle {
            family: FontFamily::Named("Geist".into()),
            keep_words,
            ..Default::default()
        };
        let (places, ..) =
            zgx_gpu::plain_glyph_places(&mut fonts, &mut cache, &text, 13., &font, 120., 100., 1.)
                .expect("plain text");
        let (first, last) = (places[0].2, places[word - 1].2);
        let after = places[word].2;
        if keep_words {
            // One line for the word, past the box's right edge; "is long" on
            // the next.
            assert_eq!(last, first, "the word whole on its first line");
            assert!(places[word - 1].1 > 120., "the word runs out of its box");
            assert!(after > first, "the words after it on the next line");
        } else {
            assert!(last > first, "by default the word breaks inside");
        }
    }
}
