//! On macOS, Linux and Windows a text's glyphs keep its place within the pixel, by
//! quarters, as Chrome's there do (Skia's subpixel glyphs): a label a quarter pixel
//! along (a flex item after others of fractional widths) is drawn a
//! quarter pixel along, not rounded to the nearest whole pixel with every
//! glyph in it. Each glyph is on the quarter nearest its own place.
use zgx::scene::*;
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

/// The middle of the ink of "l" drawn from `x`, at 1x: its columns'
/// coverage weighed by where they are.
fn ink_middle(x: f32) -> f32 {
    ink_middle_of("l", x, 0)
}

/// The middle of the ink of `text` drawn from `x`, at 1x, of the columns
/// from `from` on.
fn ink_middle_of(text: &str, x: f32, from: usize) -> f32 {
    ink_middle_at(text, x, from, 1.)
}

/// The middle of the ink of `text` drawn from `x` at `scale`, in device
/// pixels, of the columns from `from` on.
fn ink_middle_at(text: &str, x: f32, from: usize, scale: f32) -> f32 {
    let (w, h) = (60, 40);
    let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut scene = Scene::new(w as f32 / scale, h as f32 / scale);
    gpu.install_text(&mut scene);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let node = scene.append(
        scene.root(),
        NodeKind::Text {
            text: text.into(),
            font_size: 13.,
            color: Color(255, 255, 255, 255),
        },
        Style {
            width: Some(20.),
            height: Some(20.),
            ..Default::default()
        },
    );
    scene.set_font(
        node,
        zgx::text_layout::FontStyle {
            family: "Geist".into(),
            ..Default::default()
        },
    );
    scene.set_transform(node, Transform { x, y: 4. });
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    // The glyph's own coverage, with Chrome's contrast for white text taken
    // back off where zgx gives it (Linux): the contrast lifts faint edges
    // more than whole columns, moving the ink's middle (0.63 px for 0.75)
    // where the glyph's place didn't.
    let coverage = |drawn: u8| -> f32 {
        use zgx_gpu::text::{ChromeText, chrome_contrast, luminance_class};
        match ChromeText::HERE {
            Some(platform) => {
                let level = luminance_class(Color(255, 255, 255, 255));
                (0..=255u8)
                    .find(|&a| chrome_contrast(a, level, platform) >= drawn)
                    .unwrap_or(255) as f32
            }
            None => drawn as f32,
        }
    };
    let (mut sum, mut weighed) = (0., 0.);
    for row in 0..h as usize {
        for column in from..w as usize {
            let ink = coverage(pixels[(row * w as usize + column) * 4 + 1]);
            sum += ink;
            weighed += ink * (column as f32 + 0.5);
        }
    }
    assert!(sum > 0., "ink drawn");
    weighed / sum
}

/// Each glyph lands on the quarter nearest its own place, as Skia rounds
/// it, not its text's quarter added to its own within the text rounded
/// already (up to a quarter more off): the last "l" of "l   l" from any
/// place is drawn as a lone "l" from where that glyph lies.
#[test]
fn each_glyph_is_on_the_quarter_nearest_its_own_place() {
    let advance = {
        let fonts = zgx_gpu::TextServices::new().text_system();
        let mut fonts = fonts.borrow_mut();
        FontData::new(GEIST.to_vec()).unwrap().install(&mut fonts);
        let font = zgx::text_layout::FontStyle {
            family: "Geist".into(),
            ..Default::default()
        };
        let shaped = zgx_gpu::text::ShapedText::with_font(&mut fonts, "l   l", 13., None, &font);
        zgx::text_layout::TextLayout::caret(&shaped, 4).x
    };
    assert!(advance.fract() != 0., "the second glyph off the pixel grid");
    for sixteenth in 0..16 {
        let at = 10. + sixteenth as f32 / 16.;
        // The last glyph's columns, well past the first's.
        let from = (at + advance).floor() as usize - 1;
        let second = ink_middle_of("l   l", at, from);
        let alone = ink_middle_of("l", at + advance, from);
        assert!(
            (second - alone).abs() < 0.05,
            "from {at}: drawn at {second}, alone at {alone}"
        );
    }
}

#[test]
fn a_text_a_quarter_pixel_along_is_drawn_a_quarter_pixel_along() {
    let whole = ink_middle(10.);
    for along in [0.25, 0.5, 0.75, 1.25] {
        let moved = ink_middle(10. + along) - whole;
        assert!(
            (moved - along).abs() < 0.1,
            "drawn {moved} px along for {along}"
        );
    }
}

/// At a fractional scale a box's place falls between device pixels: a text
/// 10 px along is 12.5 device pixels along at 1.25x and 17.5 at 1.75x,
/// where Chrome draws its glyphs, not on the whole pixel either side.
#[test]
fn a_text_between_pixels_at_a_fractional_scale_is_drawn_there() {
    for scale in [1.25_f32, 1.75] {
        let device = 10. * scale;
        assert_eq!(device.fract(), 0.5);
        let whole = ink_middle_at("l", device.floor() / scale, 0, scale);
        let between = ink_middle_at("l", 10., 0, scale);
        let moved = between - whole;
        assert!(
            (moved - 0.5).abs() < 0.1,
            "at {scale}x drawn {moved} device px past the whole pixel for 0.5"
        );
    }
}

/// "minimum" drawn from each of `places` in turn by one renderer: its last
/// frame, and a fresh renderer's of the last place.
fn moved_through(places: &[f32]) -> (Vec<u8>, Vec<u8>) {
    let (w, h) = (90, 30);
    let font = || FontData::new(GEIST.to_vec()).unwrap();
    let scene_at = |gpu: &mut GpuRenderer, x: f32| {
        let mut scene = Scene::new(w as f32, h as f32);
        gpu.install_text(&mut scene);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let node = scene.append(
            scene.root(),
            NodeKind::Text {
                text: "minimum".into(),
                font_size: 13.,
                color: Color(255, 255, 255, 255),
            },
            Style {
                width: Some(70.),
                height: Some(20.),
                ..Default::default()
            },
        );
        scene.set_font(
            node,
            zgx::text_layout::FontStyle {
                family: "Geist".into(),
                ..Default::default()
            },
        );
        scene.set_transform(node, Transform { x, y: 4. });
        scene.flush();
        scene
    };
    let whole = [Rect::new(0., 0., w as f32, h as f32)];
    let mut gpu = GpuRenderer::new(w, h).expect("a GPU adapter");
    font().install(&mut gpu.text_system().borrow_mut());
    for &x in places {
        let scene = scene_at(&mut gpu, x);
        gpu.render(&scene, &whole).unwrap();
    }
    let mut fresh = GpuRenderer::new(w, h).expect("a GPU adapter");
    font().install(&mut fresh.text_system().borrow_mut());
    let scene = scene_at(&mut fresh, *places.last().unwrap());
    fresh.render(&scene, &whole).unwrap();
    (gpu.readback().unwrap(), fresh.readback().unwrap())
}

#[test]
fn a_text_moved_back_within_the_pixel_is_drawn_where_a_fresh_one_is() {
    for places in [[5.75, 5.25], [5.5, 5.], [5.25, 5.75], [5., 6.75]] {
        let (moved, fresh) = moved_through(&places);
        assert!(moved == fresh, "moved through {places:?}");
    }
}

/// A run of a line after its first starts where Blink starts an inline
/// item: the line before it as wide as it is up to the next 64th of a
/// pixel (`ShapeResult::SnappedWidth`). "Before " in 16 px Geist is 52.368
/// pixels, so a run after it starts at 52.375: its "j" in the quarter at
/// 52.5, as Chrome draws it (the parity harness's decoration scenes), not
/// at 52.25 where its own place rounds, and every glyph of the run moved
/// as far ("p" at 79.25, not 79).
#[cfg(not(windows))]
#[test]
fn a_run_starts_on_the_64th_past_the_runs_before_it() {
    use zgx::rich_text::{RichText, TextRun};
    let services = zgx_gpu::TextServices::new();
    let (fonts, cache) = (services.text_system(), services.text_cache());
    let (mut fonts, mut cache) = (fonts.borrow_mut(), cache.borrow_mut());
    FontData::new(GEIST.to_vec()).unwrap().install(&mut fonts);
    let font = zgx::text_layout::FontStyle {
        family: "Geist".into(),
        ..Default::default()
    };
    let text = "Before jumpy";
    let run = |range: std::ops::Range<usize>| TextRun {
        range,
        font: font.clone(),
        font_size: 16.,
        ..Default::default()
    };
    // The places of "j" and "p" (its first and fourth): whole pixel and quarter.
    let mut places = |runs: Vec<TextRun>| {
        let rich = RichText::new(text, runs).unwrap();
        let (glyphs, _, _) =
            zgx_gpu::rich_glyph_places(&mut fonts, &mut cache, &rich, 1_000., 100., 1., 0.);
        let place = |i: usize| glyphs[i].1 + glyphs[i].0.x_bin as u8 as f32 / 4.;
        (place(7), place(10))
    };
    assert_eq!(places(vec![run(0..12)]), (52.25, 79.), "one run");
    assert_eq!(places(vec![run(0..7), run(7..12)]), (52.5, 79.25), "two");
}
