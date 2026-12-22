//! A glyph drawn through Core Text (`core_text_glyph`, which draws the faces
//! swash can't: macOS 26's PingFang, `hvgl` only) matches swash's of the
//! same unhinted glyph where both can draw it, at subpixel offsets text
//! uses: from 18 px, the same coverage within antialiasing's differences,
//! placed alike within a tenth of a pixel; at 13 px, where Core Text draws
//! its own way (as macOS's own text does), placed within half a pixel and
//! as heavy within 12%.
use cosmic_text::{CacheKey, CacheKeyFlags, FontSystem, SwashCache, SwashImage, fontdb};

const DEJAVU: &[u8] = include_bytes!("../../../comparisons/fonts/DejaVuSans.ttf");

/// `image`'s coverage on a canvas whose top-left is (`left`, `top`) from
/// the pen (y up), `width` by `height`.
fn on_canvas(image: &SwashImage, left: i32, top: i32, width: usize, height: usize) -> Vec<f32> {
    let mut canvas = vec![0f32; width * height];
    let p = image.placement;
    for row in 0..p.height as usize {
        for column in 0..p.width as usize {
            let x = (p.left - left) as usize + column;
            let y = (top - p.top) as usize + row;
            canvas[y * width + x] = f32::from(image.data[row * p.width as usize + column]) / 255.;
        }
    }
    canvas
}

#[test]
fn core_texts_glyphs_match_swashs() {
    let mut db = fontdb::Database::new();
    db.load_font_data(DEJAVU.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("DejaVu Sans").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut swash = SwashCache::new();
    for size in [13., 18., 24., 48.] {
        for x in [0., 0.25, 0.5] {
            for c in ['a', 'g', 'W', '8', '@'] {
                let (key, _, _) = CacheKey::new(
                    id,
                    charmap.map(c),
                    size,
                    (x, 0.),
                    fontdb::Weight::NORMAL,
                    0,
                    // Unhinted: Core Text doesn't hint, and swash's hints
                    // move TrueType outlines a pixel at small sizes.
                    CacheKeyFlags::DISABLE_HINTING,
                );
                let what = format!("{c:?} at {size} px, x + {x}");
                let theirs = swash
                    .get_image_uncached(&mut fonts, key)
                    .expect("swash draws it");
                let ours = zgx_gpu::core_text_glyph(&mut fonts, key).expect("Core Text draws it");
                let (a, b) = (theirs.placement, ours.placement);
                // Placed alike: the inked part where swash has it, give or
                // take the pixel of room each leaves round its box.
                let left = a.left.min(b.left);
                let top = a.top.max(b.top);
                let right = (a.left + a.width as i32).max(b.left + b.width as i32);
                let bottom = (a.top - a.height as i32).min(b.top - b.height as i32);
                let (width, height) = ((right - left) as usize, (top - bottom) as usize);
                let theirs = on_canvas(&theirs, left, top, width, height);
                let ours = on_canvas(&ours, left, top, width, height);
                let ink: f32 = theirs.iter().sum();
                let difference: f32 = theirs.iter().zip(&ours).map(|(a, b)| (a - b).abs()).sum();
                let ours_ink: f32 = ours.iter().sum();
                assert!(ink > 1., "{what}: swash drew nothing");
                let centroid = |mask: &[f32]| {
                    let (mut x, mut y, mut total) = (0., 0., 0.);
                    for (at, coverage) in mask.iter().enumerate() {
                        x += coverage * (at % width) as f32;
                        y += coverage * (at / width) as f32;
                        total += coverage;
                    }
                    (x / total, y / total)
                };
                let (a, b) = (centroid(&theirs), centroid(&ours));
                let shift = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
                let (spread, weight) = (difference / ink, (ours_ink - ink).abs() / ink);
                if size >= 18. {
                    // Coverage within 15% of the glyph's ink, ink within
                    // 3%, placed within a tenth of a pixel.
                    assert!(
                        spread < 0.15,
                        "{what}: differs by {:.1}% of its ink",
                        100. * spread
                    );
                    assert!(weight < 0.03, "{what}: ink {ours_ink:.1} against {ink:.1}");
                    assert!(shift < 0.1, "{what}: {shift:.2} px from swash's");
                } else {
                    // Small, Core Text draws its own way (a little heavier,
                    // up to half a pixel off, as macOS's own text): placed
                    // within half a pixel, ink within 12%.
                    assert!(weight < 0.12, "{what}: ink {ours_ink:.1} against {ink:.1}");
                    assert!(shift < 0.5, "{what}: {shift:.2} px from swash's");
                }
            }
        }
    }
}

/// Text's glyphs (`text::glyph_image`) are Core Text's on macOS, as AppKit
/// and Chrome draw them: at small sizes Core Graphics covers a stem's ends
/// otherwise than swash (a 12 px line of Geist had 5% less ink than both),
/// and most of these glyphs differ from swash's.
#[test]
fn texts_glyphs_are_core_texts() {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/GeistVariable-subset.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("Geist").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut swash = SwashCache::new();
    let (mut glyphs, mut unlike_swash) = (0, 0);
    for size in [11., 12., 13., 14.] {
        for x in [0., 0.5] {
            for c in "Retained views hold".chars().filter(|c| *c != ' ') {
                let (key, _, _) = CacheKey::new(
                    id,
                    charmap.map(c),
                    size,
                    (x, 0.),
                    fontdb::Weight::NORMAL,
                    0,
                    CacheKeyFlags::empty(),
                );
                let what = format!("{c:?} at {size} px, x + {x}");
                let ours = zgx_gpu::text::glyph_image(&mut swash, &mut fonts, key).expect("drawn");
                let theirs = zgx_gpu::core_text_glyph(&mut fonts, key).expect("Core Text draws it");
                let at = |p: cosmic_text::Placement| (p.left, p.top, p.width, p.height);
                assert_eq!(
                    (at(ours.placement), &ours.data),
                    (at(theirs.placement), &theirs.data),
                    "{what}"
                );
                let swashs = swash
                    .get_image_uncached(&mut fonts, key)
                    .expect("swash draws it");
                glyphs += 1;
                unlike_swash += usize::from(
                    (at(swashs.placement), &swashs.data) != (at(ours.placement), &ours.data),
                );
            }
        }
    }
    assert!(
        unlike_swash * 2 > glyphs,
        "{unlike_swash} of {glyphs} unlike swash's"
    );
}

/// Glyphs drawn together on the system's threads (`text::glyph_images`, a
/// text's glyphs at its first miss) are each the glyph drawn alone: spaces
/// (swash's), smoothed ones and one past the kept canvas among them.
#[test]
fn glyphs_drawn_together_are_each_drawn_alone() {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/GeistVariable-subset.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("Geist").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut keys = Vec::new();
    for (size, smoothing) in [(11., 0), (13., 3), (16., 5), (300., 1)] {
        for x in [0., 0.25, 0.5] {
            for c in "Retained views hold".chars() {
                let flags = CacheKeyFlags::from_bits_retain(smoothing << 6);
                let (key, _, _) = CacheKey::new(
                    id,
                    charmap.map(c),
                    size,
                    (x, 0.),
                    fontdb::Weight::NORMAL,
                    0,
                    flags,
                );
                keys.push(key);
            }
        }
    }
    let mut swash = SwashCache::new();
    let mut together = Vec::new();
    zgx_gpu::text::glyph_images(&mut swash, &mut fonts, &keys, &mut together);
    assert_eq!(together.len(), keys.len());
    let at = |image: &Option<SwashImage>| {
        image.as_ref().map(|i| {
            let p = i.placement;
            ((p.left, p.top, p.width, p.height), i.data.clone())
        })
    };
    let mut drawn = 0;
    for (key, image) in keys.iter().zip(&together) {
        let alone = zgx_gpu::text::glyph_image(&mut swash, &mut fonts, *key);
        assert_eq!(at(image), at(&alone), "{key:?}");
        drawn += usize::from(image.as_ref().is_some_and(|i| !i.data.is_empty()));
    }
    assert!(
        drawn * 10 > keys.len() * 8,
        "{drawn} of {} drawn",
        keys.len()
    );
}

/// A batch with more sizes than the font cache keeps (64) draws each glyph
/// as it is drawn alone: finding a later size's font clears the cache, and
/// the fonts the system's threads draw the earlier sizes with are the
/// batch's own. Before, they were let go of mid-batch, and Core Text read a
/// freed font (a crash in `CTFontGetBoundingRectsForGlyphs`).
#[test]
fn a_batch_of_more_sizes_than_the_cache_keeps_draws_each_glyph() {
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("fonts/GeistVariable-subset.ttf").to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("Geist").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut keys = Vec::new();
    for step in 0..160 {
        let size = 9. + step as f32 * 0.25;
        for c in "Retained views hold".chars().filter(|c| *c != ' ') {
            let (key, _, _) = CacheKey::new(
                id,
                charmap.map(c),
                size,
                (0., 0.),
                fontdb::Weight::NORMAL,
                0,
                CacheKeyFlags::empty(),
            );
            keys.push(key);
        }
    }
    let mut swash = SwashCache::new();
    let mut together = Vec::new();
    for _ in 0..4 {
        zgx_gpu::text::glyph_images(&mut swash, &mut fonts, &keys, &mut together);
    }
    assert_eq!(together.len(), keys.len());
    for (key, image) in keys.iter().zip(&together) {
        let alone = zgx_gpu::text::glyph_image(&mut swash, &mut fonts, *key);
        let at = |image: &Option<SwashImage>| {
            image.as_ref().map(|i| {
                let p = i.placement;
                ((p.left, p.top, p.width, p.height), i.data.clone())
            })
        };
        assert_eq!(at(image), at(&alone), "{key:?}");
    }
}

/// Font smoothing (`SMOOTHING` on its key, `text::smoothing` of its colour)
/// thickens a glyph's strokes as macOS's own text: black text's, white
/// text's more; 0 draws it as before. Unless the user turned smoothing off.
#[test]
fn smoothing_thickens_glyphs() {
    let white = zgx_gpu::text::smoothing(zgx::scene::Color(255, 255, 255, 255));
    let black = zgx_gpu::text::smoothing(zgx::scene::Color(0, 0, 0, 255));
    if white == 0 {
        assert_eq!(black, 0);
        return;
    }
    assert_eq!((black, white), (1, 5));
    let mut db = fontdb::Database::new();
    db.load_font_data(DEJAVU.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("DejaVu Sans").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    for size in [13., 26.] {
        for c in ['a', 'l', 'W'] {
            let (key, _, _) = CacheKey::new(
                id,
                charmap.map(c),
                size,
                (0., 0.),
                fontdb::Weight::NORMAL,
                0,
                CacheKeyFlags::empty(),
            );
            let mut ink = |key| -> f32 {
                let image = zgx_gpu::core_text_glyph(&mut fonts, key).expect("Core Text draws it");
                image.data.iter().map(|a| f32::from(*a) / 255.).sum()
            };
            let plain = ink(key);
            let dark = ink(zgx_gpu::text::smoothed(key, black));
            let light = ink(zgx_gpu::text::smoothed(key, white));
            assert!(
                dark > plain * 1.03,
                "{c:?} at {size} px: {dark} black, {plain} not smoothed"
            );
            assert!(
                light > dark * 1.03,
                "{c:?} at {size} px: {light} white, {dark} black"
            );
        }
    }
}

/// The system's SF (`.SFNS-Regular`, the first of SFNS.ttf's 369 named
/// faces) is read as the first face of its bytes, not as one of the whole
/// file's (5 ms of every app's first frame), and draws as that face did:
/// the same glyphs at its weights and optical sizes.
#[test]
fn system_font_read_as_its_first_face_draws_alike() {
    let mut db = fontdb::Database::new();
    db.load_font_file("/System/Library/Fonts/SFNS.ttf")
        .expect("macOS's SF");
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let face = fonts.db().faces().next().expect("SF");
    assert_eq!(face.post_script_name, ".SFNS-Regular");
    let id = face.id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut keys = Vec::new();
    for size in [11., 13., 17., 28.] {
        for weight in [300, 400, 590, 700] {
            for optical in [0, 17, 28] {
                for c in "Rag8@".chars() {
                    let (key, _, _) = CacheKey::new(
                        id,
                        charmap.map(c),
                        size,
                        (0.25, 0.),
                        fontdb::Weight(weight),
                        optical,
                        CacheKeyFlags::empty(),
                    );
                    keys.push(key);
                }
            }
        }
    }
    let draw = |fonts: &mut FontSystem| {
        keys.iter()
            .map(|key| {
                let image = zgx_gpu::core_text_glyph(fonts, *key).expect("Core Text draws it");
                let p = image.placement;
                ((p.left, p.top, p.width, p.height), image.data)
            })
            .collect::<Vec<_>>()
    };
    let read = zgx_gpu::read_faces_whole(false);
    let first = draw(&mut fonts);
    assert_eq!(
        zgx_gpu::read_faces_whole(true),
        read + 1,
        "read as the first face of its bytes"
    );
    let whole = draw(&mut fonts);
    zgx_gpu::read_faces_whole(false);
    assert!(first.iter().any(|(_, data)| !data.is_empty()));
    assert!(first == whole, "drawn otherwise than the whole file's face");
}

/// A bold system-ui italic has its bold instance's strokes, as Chrome's Core
/// Text font does: SF's italic at every bold weight (600 up) with the
/// `YAXS` of `.SFNS-BoldItalic` (430, its regular's 400), its weight the
/// text's. Chrome's matches zgx's to the byte so from 600 to 900, and at its
/// default from 100 to 500: a weight from 599 to 600 thickens an "H"'s
/// crossbar (4.5 times as much ink as one from 598 to 599 adds).
#[test]
fn a_bold_system_italic_has_its_bold_instances_strokes() {
    let mut db = fontdb::Database::new();
    db.load_font_file("/System/Library/Fonts/SFNSItalic.ttf")
        .expect("macOS's SF italic");
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("SF italic").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let glyph = font.as_swash().charmap().map('H');
    let mut ink = |weight| {
        let (key, _, _) = CacheKey::new(
            id,
            glyph,
            24.,
            (0., 0.),
            fontdb::Weight(weight),
            0,
            CacheKeyFlags::empty(),
        );
        let image = zgx_gpu::core_text_glyph(&mut fonts, key).expect("Core Text draws it");
        image
            .data
            .iter()
            .map(|&alpha| f32::from(alpha))
            .sum::<f32>()
    };
    let (below, regular, bold) = (ink(598), ink(599), ink(600));
    assert!(
        bold - regular > 3. * (regular - below).abs().max(1.),
        "ink at 598, 599 and 600: {below}, {regular}, {bold}"
    );
}

/// A glyph drawn through a map (a turned text's, in device space) is Core
/// Text's too, as Chrome draws a turned text's glyphs through Core Text
/// with the turn, smoothed or not as upright text is: unturned, exactly
/// the upright glyph; a quarter turn turns it, as heavy.
#[test]
fn turned_glyphs_are_core_texts() {
    let mut db = fontdb::Database::new();
    db.load_font_data(DEJAVU.to_vec());
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let id = fonts.db().faces().next().expect("DejaVu Sans").id;
    let font = fonts.get_font(id, fontdb::Weight::NORMAL).expect("a font");
    let charmap = font.as_swash().charmap();
    let mut swash = SwashCache::new();
    let ink = |image: &SwashImage| image.data.iter().map(|&a| u32::from(a)).sum::<u32>() as f32;
    for c in ['a', 'g', 'W'] {
        for flags in [
            CacheKeyFlags::DISABLE_HINTING,
            CacheKeyFlags::from_bits_retain(2 << 6),
        ] {
            let (key, _, _) = CacheKey::new(
                id,
                charmap.map(c),
                18.,
                (0.25, 0.),
                fontdb::Weight::NORMAL,
                0,
                flags | CacheKeyFlags::DISABLE_HINTING,
            );
            let what = format!("{c:?}, {flags:?}");
            let turned = |matrix: [f32; 4], swash: &mut SwashCache, fonts: &mut FontSystem| {
                zgx_gpu::text::glyph_image_transformed(swash, fonts, key, matrix, (0.25, 0.))
                    .expect("drawn")
            };
            let upright = zgx_gpu::core_text_glyph(&mut fonts, key).expect("Core Text draws it");
            let same = turned([1., 0., 0., 1.], &mut swash, &mut fonts);
            assert_eq!(
                (same.placement.left, same.placement.top),
                (upright.placement.left, upright.placement.top),
                "{what}"
            );
            assert_eq!(
                (same.placement.width, same.placement.height),
                (upright.placement.width, upright.placement.height),
                "{what}"
            );
            assert!(
                same.data == upright.data,
                "{what}: unturned, the upright glyph"
            );
            // A quarter turn clockwise on screen (y down): its width is
            // its height, as heavy (within 5%: smoothing thickens across
            // more than down, as Core Graphics' does).
            let quarter = turned([0., 1., -1., 0.], &mut swash, &mut fonts);
            let (p, q) = (upright.placement, quarter.placement);
            assert!(
                p.width.abs_diff(q.height) <= 1 && p.height.abs_diff(q.width) <= 1,
                "{what}: {p:?} turned is {q:?}"
            );
            let (a, b) = (ink(&upright), ink(&quarter));
            assert!((a - b).abs() / a < 0.05, "{what}: {a} against {b} turned");
        }
    }
}
