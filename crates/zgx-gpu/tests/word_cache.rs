//! The word caches: the text cache's for plain text's words, the only
//! copy of each (cosmic-text's shape run cache, for the rest, keeps none of
//! them too), and at rest only the words shown.
use zgx::scene::*;
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::GpuRenderer;
use zgx_gpu::text::FontData;

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn a_changing_values_words_are_kept_once_and_at_rest_those_shown() {
    let mut gpu = GpuRenderer::new(400, 60).unwrap();
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(400., 60.);
    gpu.install_text(&mut scene);
    let label = scene.append(
        scene.root(),
        NodeKind::Text {
            text: "Requests 0 per second".into(),
            color: Color(0, 0, 0, 255),
            font_size: 16.,
        },
        Style::default(),
    );
    scene.set_font(
        label,
        FontStyle {
            family: FontFamily::Named("Geist".into()),
            ..Default::default()
        },
    );
    let mut most = 0;
    for frame in 1..400 {
        scene.set_text(label, format!("Requests {} per second", frame * 7919));
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        most = most.max(gpu.text_system().borrow().shape_run_cache.len());
    }
    assert_eq!(most, 0, "a plain label's words in the run cache too");
    let active = gpu.text_cache().borrow().words_held().0;
    gpu.trim();
    // "Requests", "per", "second", a blank and the last values: those of
    // the texts the text cache keeps at rest (what is shown, and a few
    // undrawn).
    let rest = gpu.text_cache().borrow().words_held().0;
    assert!(
        (5..40).contains(&rest) && rest < active,
        "{active} words, {rest} at rest"
    );
}

/// A word is shaped for its direction: one kept from a left-to-right line
/// is not served for the same text in a right-to-left run, where brackets
/// mirror. A lone bracket: in "()" the two wrong glyphs swap back into
/// what looks right (their byte ranges stay swapped, for carets).
#[test]
fn a_word_cached_left_to_right_is_shaped_again_right_to_left() {
    use cosmic_text::{Attrs, AttrsList, BufferLine, Family, FontSystem, LineEnding, Shaping};
    let gpu = GpuRenderer::new(16, 16).unwrap();
    let fonts = gpu.text_system();
    let mut fonts = fonts.borrow_mut();
    FontData::new(GEIST.to_vec()).unwrap().install(&mut fonts);
    let glyphs = |fonts: &mut FontSystem, text: &str| -> Vec<(usize, u16)> {
        let attrs = Attrs::new().family(Family::Name("Geist"));
        let mut line = BufferLine::new(
            text,
            LineEnding::None,
            AttrsList::new(&attrs),
            Shaping::Advanced,
        );
        let shape = line.shape(fonts, 8);
        shape
            .spans
            .iter()
            .flat_map(|span| &span.words)
            .flat_map(|word| &word.glyphs)
            .map(|glyph| (glyph.start, glyph.glyph_id))
            .collect()
    };
    let rtl = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} (";
    fonts.shape_run_cache = Default::default();
    let fresh = glyphs(&mut fonts, rtl);
    fonts.shape_run_cache = Default::default();
    glyphs(&mut fonts, "a (");
    assert_eq!(glyphs(&mut fonts, rtl), fresh);
}

/// A cache replaced (a renderer at rest drops its words) starts its
/// attribute ids afresh: a word shaped just after, under the same
/// attributes as before, is not kept under an id the new cache then gives
/// other attributes. Its bold is served bold.
#[test]
fn a_word_shaped_after_the_cache_is_replaced_is_kept_for_its_own_attributes() {
    use cosmic_text::{
        Attrs, AttrsList, BufferLine, Family, FontSystem, LineEnding, Shaping, Weight,
    };
    let gpu = GpuRenderer::new(16, 16).unwrap();
    let fonts = gpu.text_system();
    let mut fonts = fonts.borrow_mut();
    FontData::new(GEIST.to_vec()).unwrap().install(&mut fonts);
    let glyphs = |fonts: &mut FontSystem, weight: Weight| -> Vec<(usize, u16, u32)> {
        let attrs = Attrs::new().family(Family::Name("Geist")).weight(weight);
        let mut line = BufferLine::new(
            "Requests",
            LineEnding::None,
            AttrsList::new(&attrs),
            Shaping::Advanced,
        );
        let shape = line.shape(fonts, 8);
        shape
            .spans
            .iter()
            .flat_map(|span| &span.words)
            .flat_map(|word| &word.glyphs)
            .map(|glyph| (glyph.start, glyph.glyph_id, glyph.x_advance.to_bits()))
            .collect()
    };
    fonts.shape_run_cache = Default::default();
    let bold = glyphs(&mut fonts, Weight::BOLD);
    fonts.shape_run_cache = Default::default();
    let regular = glyphs(&mut fonts, Weight::NORMAL);
    assert_ne!(regular, bold, "the variable font draws bold wider");
    fonts.shape_run_cache = Default::default();
    glyphs(&mut fonts, Weight::NORMAL);
    assert_eq!(glyphs(&mut fonts, Weight::BOLD), bold);
}
