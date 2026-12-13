//! Lines break between ASCII characters only where Chrome's do: Blink's
//! table of them (`FillAscii`) breaks after '-' and '?' and before an
//! opening bracket after punctuation, never after a URL's '/', '.' or ':'.
//! zgx took UAX #14's opportunities, which break after '/', so a URL broke
//! at each of its slashes where Chrome kept it whole. Its line-break tables
//! (zgx-unicode-linebreak) now hold Blink's, and a word new to the shape
//! cache is shaped in UAX #14's pieces, as it was.
use std::sync::Arc;
use zgx::text_layout::{FontFamily, FontStyle};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

#[test]
fn ascii_breaks_as_blinks_table() {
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
            unicode_linebreak::ascii_breaks(bytes[at - 1], bytes[at]),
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
        0.,
    )
    .expect("plain text");
    let y = |c: usize| places[c].2;
    assert!(y(3) > y(0), "\"path/to\" below \"xx\"");
    assert_eq!(y(8), y(3), "\"to\" with \"path/\", unbroken");
    // Shaped as UAX #14's pieces, "path/" and "to", one word: glyph after
    // glyph along one line, as the line shaped whole by cosmic-text has them.
    let (wide, ..) = zgx_gpu::plain_glyph_places(
        &mut fonts, &mut cache, &text, 13., &font, 1000., 100., 1., 0.,
    )
    .expect("plain text");
    let pens: Vec<(f32, f32)> = wide.iter().map(|&(_, x, y)| (x, y)).collect();
    assert_eq!(pens.len(), text.len());
    assert!(
        pens.windows(2).all(|p| p[1].0 > p[0].0 && p[1].1 == p[0].1),
        "{pens:?}"
    );
}

/// Every printable ASCII pair in a few contexts: the breaks UAX #14 finds
/// there (`pieces`), less those between two printable ASCII characters
/// Blink's table doesn't break (`ascii_breaks`), each as the byte it breaks
/// before.
fn reference_breaks() -> Vec<(String, Vec<usize>)> {
    let mut cases = Vec::new();
    for pre in ["", "a", "1", "a ", "x/", "-"] {
        for post in ["", "a", "1", " a", "."] {
            for a in b'!'..0x7F {
                for b in b'!'..0x7F {
                    let text = format!("{pre}{}{}{post}", a as char, b as char);
                    let bytes = text.as_bytes();
                    let printable = |c: u8| (b'!'..0x7F).contains(&c);
                    let breaks = unicode_linebreak::pieces(&text)
                        .map(|(end, _)| end)
                        .filter(|&end| {
                            end == 0
                                || end == bytes.len()
                                || !(printable(bytes[end - 1]) && printable(bytes[end]))
                                || unicode_linebreak::ascii_breaks(bytes[end - 1], bytes[end])
                        })
                        .collect();
                    cases.push((text, breaks));
                }
            }
        }
    }
    cases
}

#[test]
fn every_break_between_ascii_is_blinks() {
    for (text, breaks) in reference_breaks() {
        let found: Vec<usize> = zgx::text_layout::break_opportunities(&text).collect();
        assert_eq!(found, breaks, "zgx, {text:?}");
        // cosmic-text's plain words: a word (not blank) starts at each break
        // but the end; a line it leaves to shaping (two punctuation marks a
        // break apart), none.
        let mut starts = Vec::new();
        let plain = cosmic_text::line_words(&text, |range, blank| {
            if !blank {
                starts.push(range.start);
            }
        });
        if plain {
            let ends: Vec<usize> = breaks
                .iter()
                .copied()
                .filter(|&at| at < text.len())
                .collect();
            let starts: Vec<usize> = starts.into_iter().filter(|&at| at > 0).collect();
            assert_eq!(starts, ends, "cosmic-text's plain words, {text:?}");
        }
    }
}

#[test]
fn a_shaped_line_breaks_between_ascii_as_blink() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let fonts = gpu.text_system();
    let mut fonts = fonts.borrow_mut();
    let attrs = cosmic_text::Attrs::new().family(cosmic_text::Family::Name("Geist"));
    for (text, breaks) in reference_breaks() {
        // Between letters: the contexts whose shaping (font fallback) is
        // cheap, every pair still met.
        if !(text.starts_with('a') && text.ends_with('a') && !text.ends_with(" a")) {
            continue;
        }
        let line = cosmic_text::ShapeLine::new(
            &mut fonts,
            &text,
            &cosmic_text::AttrsList::new(&attrs),
            cosmic_text::Shaping::Advanced,
            8,
        );
        let starts: Vec<usize> = (line.spans.iter())
            .flat_map(|span| &span.words)
            .filter(|word| !word.blank)
            .filter_map(|word| word.glyphs.iter().map(|glyph| glyph.start).min())
            .filter(|&at| at > 0)
            .collect();
        // (A break between two punctuation marks the font draws as one
        // glyph, "->" an arrow, cosmic-text's own ligature probe keeps.)
        let bytes = text.as_bytes();
        let ligature =
            |at: usize| bytes[at - 1].is_ascii_punctuation() && bytes[at].is_ascii_punctuation();
        let ends: Vec<usize> = (breaks.into_iter())
            .filter(|&at| at < text.len() && (starts.contains(&at) || !ligature(at)))
            .collect();
        assert_eq!(starts, ends, "{text:?}");
    }
}

/// A word Blink keeps whole and UAX #14 breaks, new to the shape cache, is
/// shaped as its pieces were when each was a word: their glyphs, from the
/// cache, one after another, kerned only within a piece; and so alone, as
/// zgx's word cache shapes a line's words (`ShapeWord::plain`).
#[test]
fn a_path_is_shaped_in_its_pieces() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let fonts = gpu.text_system();
    let mut fonts = fonts.borrow_mut();
    let attrs = cosmic_text::Attrs::new().family(cosmic_text::Family::Name("Geist"));
    let glyphs = |fonts: &mut cosmic_text::FontSystem, text: &str| {
        let line = cosmic_text::ShapeLine::new(
            fonts,
            text,
            &cosmic_text::AttrsList::new(&attrs),
            cosmic_text::Shaping::Advanced,
            8,
        );
        let words: Vec<Vec<(u16, f32, usize)>> = (line.spans.iter())
            .flat_map(|span| &span.words)
            .map(|word| {
                (word.glyphs.iter())
                    .map(|glyph| (glyph.glyph_id, glyph.x_advance, glyph.start))
                    .collect()
            })
            .collect();
        words
    };
    for (text, pieces) in [
        ("Wy/To", &["Wy/", "To"][..]),
        ("AV!Ty", &["AV!", "Ty"]),
        ("a/b/Vo", &["a/", "b/", "Vo"]),
        ("x!=y", &["x!=y"]),
    ] {
        let whole = glyphs(&mut fonts, text);
        assert_eq!(whole.len(), 1, "{text:?} one word");
        let mut expected = Vec::new();
        let mut at = 0;
        for piece in pieces {
            let [alone] = &glyphs(&mut fonts, piece)[..] else {
                panic!("{piece:?} one word");
            };
            expected.extend(alone.iter().map(|&(id, x, start)| (id, x, start + at)));
            at += piece.len();
        }
        assert_eq!(whole[0], expected, "{text:?}");
        let list = cosmic_text::AttrsList::new(&attrs);
        let alone = cosmic_text::ShapeWord::plain(&mut fonts, text, &list, false);
        let alone: Vec<_> = (alone.glyphs.iter())
            .map(|glyph| (glyph.glyph_id, glyph.x_advance, glyph.start))
            .collect();
        assert_eq!(alone, expected, "{text:?} alone");
    }
}

/// cosmic-text shapes a word of printable ASCII in pieces where its bytes
/// say (`piece_end`): at each break UAX #14 has and Blink doesn't
/// (`pieces`, glued) but those between two marks, in every word of every
/// pair in its contexts.
#[test]
fn a_words_pieces_are_uax_breaks_blink_keeps() {
    for (text, breaks) in reference_breaks() {
        let bytes = text.as_bytes();
        let glued: Vec<usize> = unicode_linebreak::pieces(&text)
            .filter(|&(at, glued)| {
                glued && !(bytes[at - 1].is_ascii_punctuation() && bytes[at].is_ascii_punctuation())
            })
            .map(|(at, _)| at)
            .collect();
        let mut start = 0;
        for end in breaks {
            let word = text[start..end].trim_end();
            let mut found = Vec::new();
            let mut from = 0;
            while from < word.len() {
                from = cosmic_text::piece_end(word, from);
                found.extend((from < word.len()).then_some(start + from));
            }
            let expected: Vec<usize> = (glued.iter().copied())
                .filter(|&at| at > start && at < start + word.len())
                .collect();
            assert_eq!(found, expected, "{text:?}, {word:?}");
            start = end;
        }
    }
}

/// Every byte at every place of a word of letters, up to 24 long: the scan
/// a word new to the word cache takes first (eight bytes at a time) flags it
/// just where a byte is past ASCII or a mark Blink keeps a line whole after,
/// so a word of letters goes straight to the shaper, and no path or inline
/// box ever does.
#[test]
fn a_new_word_is_flagged_just_where_a_byte_is_past_ascii_or_a_mark() {
    let flagged = cosmic_text::word_may_hold_box_or_pieces;
    for n in 0..=24 {
        let letters: Vec<u8> = (0..n).map(|i| b'a' + (i % 26) as u8).collect();
        assert!(!flagged(std::str::from_utf8(&letters).unwrap()));
        for at in 0..n {
            for b in 0..=0x7F_u8 {
                let mut word = letters.clone();
                word[at] = b;
                let word = std::str::from_utf8(&word).unwrap();
                let mark = matches!(b, b'!' | b'/' | b'|' | b'}');
                assert_eq!(flagged(word), mark, "{word:?}");
            }
            let mut word = letters.clone();
            word.splice(at..=at, "\u{FFFC}".bytes());
            assert!(flagged(std::str::from_utf8(&word).unwrap()));
        }
    }
}
