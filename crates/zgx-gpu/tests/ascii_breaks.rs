//! Lines break between ASCII characters only where Chrome's do: Blink's
//! table of them (`FillAscii`) breaks after '-' and '?' and before an
//! opening bracket after punctuation, never after a URL's '/', '.' or ':'.
//! zgx took UAX #14's opportunities, which break after '/', so a URL broke
//! at each of its slashes where Chrome kept it whole.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn zgx_and_its_text_engine_break_ascii_alike() {
    for before in b'!'..=0x7F {
        for after in b'!'..=0x7F {
            assert_eq!(
                zgx::text_layout::ascii_breaks(before, after),
                cosmic_text::ascii_breaks(before, after),
                "{:?} then {:?}",
                before as char,
                after as char
            );
        }
    }
    // Pairs as Blink's table (`FillAscii`) has them.
    for (pair, breaks) in [
        ("a-b", true),
        ("a?b", true),
        ("a/b", false),
        ("a.b", false),
        ("a:b", false),
        ("a}b", false),
        ("a!b", false),
        ("a|b", false),
        (")(", true),
        ("a(", false),
    ] {
        let bytes = pair.as_bytes();
        let at = pair.len() - 1;
        assert_eq!(
            zgx::text_layout::ascii_breaks(bytes[at - 1], bytes[at]),
            breaks,
            "{pair}"
        );
    }
    let lines = zgx::text_layout::min_content_lines("see path/to/file.txt now");
    assert_eq!(lines, "see\npath/to/file.txt\nnow", "a path one word");
}

#[test]
fn a_path_moves_to_the_next_line_whole() {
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
    // Room for "xx path/" but not "xx path/to".
    let head: Arc<str> = "xx path/".into();
    let (width, _) = cache.measure_plain(&mut fonts, &head, 13., &font, None);
    let text: Arc<str> = "xx path/to".into();
    let (places, ..) = zgx_gpu::plain_glyph_places(
        &mut fonts,
        &mut cache,
        &text,
        13.,
        &font,
        width + 2.,
        100.,
        1.,
    )
    .expect("plain text");
    let y = |c: usize| places[c].2;
    assert!(y(3) > y(0), "\"path/to\" below \"xx\"");
    assert_eq!(y(8), y(3), "\"to\" with \"path/\", unbroken");
}
