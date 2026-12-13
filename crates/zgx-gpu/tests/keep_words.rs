//! Text that keeps its words whole (`FontFeatures::keep_words`, CSS's
//! `overflow-wrap: normal`) breaks only between words: a word wider than
//! its line runs out of it, as Chrome draws it. zgx broke it between its
//! graphemes, as it still does by default (`overflow-wrap: anywhere`).
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontFeatures, FontStyle};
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
            features: FontFeatures::default().with_keep_words(keep_words),
            ..Default::default()
        };
        let (places, ..) = zgx_gpu::plain_glyph_places(
            &mut fonts, &mut cache, &text, 13., &font, 120., 100., 1., 0.,
        )
        .expect("plain text");
        let (first, last) = (places[0].2, places[word - 1].2);
        let after = places[word].2;
        if keep_words {
            // One line for the word, past the box's right edge; "is long" on
            // the next.
            assert_eq!(last, first, "the word whole on its first line");
            assert!(places[word - 1].1 > 120., "the word runs out of its box");
            assert!(after > first, "the words after it on the next line");
            // Measured as wide as the word, so a change repaints all of it
            // (the scene's ink of a text is its lines as measured).
            let (width, _) = cache.measure_plain(&mut fonts, &text, 13., &font, Some(120.));
            assert!(width > 250., "measured {width} wide, as wide as the word");
        } else {
            assert!(last > first, "by default the word breaks inside");
        }
    }
}

/// The word drawn past its box's right edge, as Chrome draws it: zgx cut
/// it at the box, its own clip.
#[test]
fn a_kept_word_draws_past_its_box() {
    use zgx::compose::prelude::*;
    use zgx::scene::Color;
    use zgx::widgets::Ui;
    const SCALE: f32 = 2.;
    let (w, h) = (300., 40.);
    let (dw, dh) = ((w * SCALE) as u32, (h * SCALE) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(SCALE);
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(SCALE);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let _handle = ui.mount(
        div().w(w).h(h).bg(Color(255, 255, 255, 255)).child(
            text("Supercalifragilisticexpialidocious")
                .absolute()
                .left(4.)
                .top(4.)
                .w(60.)
                .text_wrap(true)
                .font_features(FontFeatures::default().with_keep_words(true))
                .text_size(16.)
                .text_color(Color(0, 0, 0, 255)),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let ink = |x: u32, y: u32| pixels[((y * dw + x) * 4) as usize] < 128;
    // Columns with ink from 8 px past the box's right edge (64 px).
    let past = ((72. * SCALE) as u32..dw)
        .filter(|&x| (0..dh).any(|y| ink(x, y)))
        .count();
    assert!(past > 100, "{past} device columns of ink past the box");
}
