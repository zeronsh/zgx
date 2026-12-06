//! Text advances in whole device pixels on Linux, as Chrome there does
//! (no subpixel positioning): a glyph's own advance rounded at its size
//! times its window's scale. Each window lays out at its own scale though
//! they share fonts and caches, and a window whose scale changes lays its
//! text out again. Elsewhere the scale changes nothing.
use zgx::scene::{Color, NodeKind, Scene, Style};
use zgx::text_layout::{FontFamily, FontFeatures, FontStyle};
use zgx_gpu::{TextScale, TextServices};

const FAMILY: &str = "zgx whole advances";

fn services() -> TextServices {
    let services = TextServices::new();
    let fonts = services.text_system();
    let mut fonts = fonts.borrow_mut();
    let db = fonts.db_mut();
    db.load_font_data(include_bytes!("fonts/Geist-500-subset.ttf").to_vec());
    let id = db.faces().last().expect("Geist").id;
    let mut face = db.face(id).expect("Geist").clone();
    face.families = vec![(FAMILY.into(), face.families[0].1)];
    db.push_face_info(face);
    drop(fonts);
    services
}

fn window(services: &TextServices, scale: f32) -> (Scene, TextScale) {
    let at = TextScale::default();
    at.set(scale);
    let mut scene = Scene::new(600., 200.);
    services.install_at(&mut scene, &at);
    (scene, at)
}

fn font(exact: bool) -> FontStyle {
    FontStyle {
        family: FontFamily::Named(FAMILY.into()),
        weight: 500,
        features: if exact {
            FontFeatures::new([(FontFeatures::EXACT_ADVANCES, 1)])
        } else {
            FontFeatures::default()
        },
        ..FontStyle::default()
    }
}

const TEXTS: [&str; 4] = ["iiiiiiii", "nnnnnnnn", "Hello world", "AVATAR Toyota, lit."];
const SIZES: [f32; 4] = [11., 13., 14.5, 17.];

/// What Chrome on Linux lays a run of `glyph` `n` times out at: the
/// glyph's own advance rounded (half up) at its device size, what kerning
/// adds after each but the last, and that sum rounded.
fn whole_run(scene: &Scene, glyph: &str, n: usize, size: f32, scale: f32) -> f32 {
    let exact = |text: &str| {
        scene
            .measure_text_with_font(text, size, None, &font(true))
            .0
    };
    let own = exact(glyph);
    let kern = exact(&glyph.repeat(2)) - 2. * own;
    let whole = (own * scale + 0.5).floor();
    ((n - 1) as f32 * (whole + kern * scale).round() + whole) / scale
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn each_window_lays_its_text_out_at_its_own_scale() {
    let services = services();
    let (one, _one) = window(&services, 1.);
    let (two, _two) = window(&services, 2.);
    let mut differs = false;
    for size in SIZES {
        // The two windows in turn, sharing the font system and the caches.
        for _ in 0..2 {
            for text in TEXTS {
                let exact = one.measure_text_with_font(text, size, None, &font(true)).0;
                for (scene, scale) in [(&one, 1.), (&two, 2.)] {
                    let laid = scene.shape_text_with_font(text, size, None, &font(false));
                    let width = laid.size().0;
                    if !cfg!(target_os = "linux") {
                        assert_eq!(width, exact, "{text:?} at {size} and {scale}x");
                        continue;
                    }
                    // Every glyph starts on a device pixel.
                    for (offset, _) in text.char_indices().chain([(text.len(), ' ')]) {
                        let x = laid.caret(offset).x * scale;
                        assert!(
                            (x - x.round()).abs() < 1e-3,
                            "{text:?} at {size} and {scale}x: caret {offset} at {x} device px"
                        );
                    }
                    let first = &text[..1];
                    if text.chars().all(|c| c.to_string() == first) {
                        let whole = whole_run(&one, first, text.len(), size, scale);
                        assert!(
                            close(width, whole),
                            "{text:?} at {size} and {scale}x: {width}, not {whole} (exactly {exact})"
                        );
                    }
                }
                let widths = [&one, &two].map(|scene| {
                    scene
                        .measure_text_with_font(text, size, None, &font(false))
                        .0
                });
                differs |= widths[0] != widths[1];
            }
        }
    }
    assert_eq!(
        differs,
        cfg!(target_os = "linux"),
        "1x and 2x lay out apart on Linux alone"
    );
}

/// A text node's laid out width in `scene`.
fn node(scene: &mut Scene, text: &str, size: f32) -> zgx::scene::NodeId {
    let id = scene.append(
        scene.root(),
        NodeKind::Text {
            text: text.into(),
            color: Color(0, 0, 0, 255),
            font_size: size,
        },
        Style::default(),
    );
    scene.set_font(id, font(false));
    scene.flush();
    id
}

#[test]
fn a_window_whose_scale_changes_lays_its_text_out_again() {
    let services = services();
    let (text, size) = ("iiiiiiii", 13.);
    let (mut scene, scale) = window(&services, 1.);
    let id = node(&mut scene, text, size);
    let at_one = scene.bounds(id).width;
    let (mut reference, _two) = window(&services, 2.);
    let there = node(&mut reference, text, size);
    let changed = scale.set(2.);
    assert_eq!(changed, cfg!(target_os = "linux"));
    if changed {
        scene.relayout_text();
    }
    scene.flush();
    let at_two = scene.bounds(id).width;
    assert_eq!(
        at_two,
        reference.bounds(there).width,
        "laid out as a 2x window's"
    );
    if cfg!(target_os = "linux") {
        let exact = scene
            .measure_text_with_font(text, size, None, &font(true))
            .0;
        assert_eq!(at_one, whole_run(exact, 8, 1.));
        assert_eq!(at_two, whole_run(exact, 8, 2.));
        assert_ne!(at_one, at_two, "the scale change moved its width");
    } else {
        assert_eq!(at_one, at_two);
    }
}
