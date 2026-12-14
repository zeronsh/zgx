//! A line's runs start where Blink's line puts them: each bidi run after
//! the first starts where the one before it ended, that run's shaped width
//! taken up to the next 64th of a pixel (`LayoutUnit::FromFloatCeil`, as
//! `ShapeResult::SnappedWidth` gives an item's). Glyphs placed in fractions
//! of a pixel then land in the same quarter of a pixel as Chrome's: at
//! 0.02 px apart, a Latin word after a Hebrew one fell a quarter short.
//! A run's glyphs stand at its left, what its width gains to their right,
//! and a line is as wide as its runs. The 64ths are a device pixel's, as
//! Blink lays a line out at a device scale's zoom.
use cosmic_text::{Attrs, Buffer, Family, Hinting, Metrics, Shaping};

const HEBREW: &[u8] = include_bytes!("fonts/FixedHebrew-subset.ttf");
const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

/// The first line of `text` laid out at 13.3 px, `width` wide: its width,
/// and its runs left to right, where each one's glyphs start and how wide
/// they are side by side.
fn runs(text: &str, width: Option<f32>) -> (f32, Vec<(f32, f32)>) {
    runs_at(text, width, 1.)
}

/// `runs`, drawn at `scale` device pixels a pixel.
fn runs_at(text: &str, width: Option<f32>, scale: f32) -> (f32, Vec<(f32, f32)>) {
    let mut db = cosmic_text::fontdb::Database::new();
    db.load_font_data(GEIST.to_vec());
    db.load_font_data(HEBREW.to_vec());
    let mut fonts = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
    assert_eq!(
        fonts.set_device_scale(scale),
        scale != 1.,
        "laid out again at {scale}"
    );
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(13.3, 18.));
    buffer.set_hinting(Hinting::Disabled);
    buffer.set_size(width, None);
    buffer.set_text(
        text,
        &Attrs::new().family(Family::Name("Geist")),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    // Each a level's glyphs side by side.
    let mut runs: Vec<(f32, f32)> = Vec::new();
    let mut level = None;
    for glyph in run.glyphs {
        if level == Some(glyph.level) {
            let last = runs.last_mut().unwrap();
            last.0 = last.0.min(glyph.x);
            last.1 += glyph.w;
        } else {
            runs.push((glyph.x, glyph.w));
            level = Some(glyph.level);
        }
    }
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    (run.line_w, runs)
}

fn ceil(width: f32) -> f32 {
    ceil_at(width, 64.)
}

fn ceil_at(width: f32, grid: f32) -> f32 {
    (width * grid).ceil() / grid
}

#[test]
fn a_run_after_another_starts_a_whole_64th_on() {
    let text = "Order 42: \u{5e9}\u{5dc}\u{5d5}\u{5dd} (3 items) shipped.";
    let (_, runs) = runs(text, Some(600.));
    // "Order 42: ", Hebrew, " (", "3" (a number after Hebrew: level 2) and
    // the rest.
    assert_eq!(runs.len(), 5, "{runs:?}");
    assert!(
        runs.iter().any(|&(_, width)| (width * 64.).fract() > 0.01),
        "a run of a width not a whole 64th: {runs:?}"
    );
    for pair in runs.windows(2) {
        let ((start, width), (next, _)) = (pair[0], pair[1]);
        assert!(
            (next - (start + ceil(width))).abs() < 1e-3,
            "the run after one at {start}, {width} wide, starts at {next}, not {}",
            start + ceil(width)
        );
    }
}

#[test]
fn a_right_to_left_line_is_as_wide_as_its_runs_each_at_its_left() {
    // Hebrew, a number (level 2), Hebrew: laid from the right.
    let text = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} 123 \u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    let (line, runs) = runs(text, None);
    assert_eq!(runs.len(), 3, "{runs:?}");
    assert!(
        runs.iter().any(|&(_, width)| (width * 64.).fract() > 0.01),
        "a run of a width not a whole 64th: {runs:?}"
    );
    let whole: f32 = runs.iter().map(|&(_, width)| ceil(width)).sum();
    assert!(
        (line - whole).abs() < 1e-3,
        "{line} wide, its runs {whole}: {runs:?}"
    );
    // From the line's right: each run a whole number of 64ths wide, its
    // glyphs at its left, the leftmost at the line's start.
    let mut right = line;
    for &(start, width) in runs.iter().rev() {
        right -= ceil(width);
        assert!(
            (start - right).abs() < 1e-3,
            "a run {width} wide starts at {start}, not {right}: {runs:?}"
        );
    }
    assert!(right.abs() < 1e-3, "{runs:?}");
}

#[test]
fn at_twice_the_scale_a_run_after_another_starts_a_whole_128th_on() {
    let text = "Order 42: \u{5e9}\u{5dc}\u{5d5}\u{5dd} (3 items) shipped.";
    let (_, runs) = runs_at(text, Some(600.), 2.);
    assert_eq!(runs.len(), 5, "{runs:?}");
    // A run a 128th past a 64th: not where 64ths of a pixel would put it.
    assert!(
        runs.iter()
            .any(|&(_, width)| ceil_at(width, 128.) != ceil(width)),
        "every run as wide in 64ths as in 128ths: {runs:?}"
    );
    for pair in runs.windows(2) {
        let ((start, width), (next, _)) = (pair[0], pair[1]);
        let at = start + ceil_at(width, 128.);
        assert!(
            (next - at).abs() < 1e-3,
            "the run after one at {start}, {width} wide, starts at {next}, not {at}"
        );
    }
}
