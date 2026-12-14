//! A field's caret is a bar centred on its place, as Blink's is
//! (`ComputeLogicalCaretRectAtTextOffset`: `caret_left -= caret_width / 2`),
//! no further back than the line's start, rounded to a whole pixel of the
//! text's own box (`ClampAndRound`); then, as its selection is, on whole
//! device pixels where it lies (`ToPixelSnappedRect`), a half rounding down
//! and right. These are the columns and rows Chrome draws them on in the
//! parity harness's `field_caret`, `field_caret_start` and
//! `field_selection` scenes, at whole and fractional scales: at 1.25x and
//! 1.75x the field's text box starts on a half pixel, and at 1.5x its line.
use zgx::{
    compose::prelude::*,
    scene::{Color, Direction},
    widgets::Ui,
};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");
/// Four Hebrew letters (`שלום`) and a space, each as wide.
const HEBREW_FONT: &[u8] = include_bytes!("fonts/FixedHebrew-subset.ttf");

const WASH: Color = Color(191, 219, 254, 255);

/// A frame of a field holding "Retained views" in Geist at 16
/// (`field_caret`'s), focused with `from..to` selected (in [`WASH`],
/// square), at `scale`: its RGBA pixels and its width.
fn field(scale: f32, from: usize, to: usize) -> (Vec<u8>, usize) {
    field_in(LATIN, scale, from, to)
}

/// What a field holds: its text, its font's family, its direction.
type Holds = (&'static str, &'static str, Direction);
const LATIN: Holds = ("Retained views", "Geist", Direction::Ltr);
const HEBREW: Holds = ("שלום שלום", "Fixed Hebrew Test", Direction::Rtl);

/// [`field`], holding `holds`.
fn field_in(
    (text, family, direction): Holds,
    scale: f32,
    from: usize,
    to: usize,
) -> (Vec<u8>, usize) {
    let (w, h) = (
        (240. * scale).ceil() as usize,
        (56. * scale).ceil() as usize,
    );
    let mut gpu = GpuRenderer::new(w as u32, h as u32).unwrap();
    gpu.set_scale_factor(scale);
    // In place of an installed Geist, whose outlines may differ.
    FontData::new(GEIST.to_vec())
        .unwrap()
        .replace_in(&mut gpu.text_system().borrow_mut());
    FontData::new(HEBREW_FONT.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut ui = Ui::new(240., 56.);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let grey = Color(156, 163, 175, 255);
    let paper = Color(255, 255, 255, 255);
    let view = ui.mount(
        div().size(240., 56.).bg(paper).child(
            text_input("Name", ui.signal(text.to_string()))
                .id("field")
                .absolute()
                .left(10.)
                .top(10.)
                .w(220.)
                .h(36.)
                .px(8.)
                .bg(paper)
                .border(1.)
                .border_color(grey)
                .rounded(4.)
                .focus(|s| s.border_color(grey))
                .font_family(family)
                .text_size(16.)
                .text_color(Color(24, 24, 27, 255))
                .selection_color(WASH)
                .selection_radius(0.)
                .direction(direction),
        ),
    );
    ui.prepare_frame();
    ui.input.focus(&ui.scene, view.find("field"));
    let editor = ui.focused_editor().expect("the field focused");
    editor.editor.borrow_mut().set_selection(from, to);
    editor.refresh();
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    (gpu.readback().unwrap(), w)
}

/// The caret of [`field`] with it at `at`: the columns dark down most of
/// its line (no glyph is), and the rows dark down the last of them.
fn caret(scale: f32, at: usize) -> (Vec<usize>, (usize, usize)) {
    caret_in(LATIN, scale, at)
}

/// [`caret`] in a field holding `holds`.
fn caret_in(holds: Holds, scale: f32, at: usize) -> (Vec<usize>, (usize, usize)) {
    let (pixels, w) = field_in(holds, scale, at, at);
    let dark = |x: usize, y: usize| {
        let p = &pixels[(y * w + x) * 4..][..3];
        p.iter().map(|&v| u32::from(v)).sum::<u32>() < 200
    };
    let line = (18. * scale) as usize..(38. * scale) as usize;
    let columns: Vec<usize> = ((14. * scale) as usize..(232. * scale) as usize)
        .filter(|&x| line.clone().filter(|&y| dark(x, y)).count() as f32 > 16. * scale)
        .collect();
    let x = *columns.last().expect("a caret");
    let rows: Vec<usize> = (0..pixels.len() / 4 / w).filter(|&y| dark(x, y)).collect();
    (columns, (rows[0], rows[rows.len() - 1]))
}

/// The box of [`WASH`] in [`field`] with its first word selected: its first
/// and last columns, then rows.
fn wash(scale: f32) -> (usize, usize, usize, usize) {
    let (pixels, w) = field(scale, 0, 8);
    let washed: Vec<(usize, usize)> = (0..pixels.len() / 4)
        .filter(|i| pixels[i * 4..][..3] == [WASH.0, WASH.1, WASH.2])
        .map(|i| (i % w, i / w))
        .collect();
    let xs = || washed.iter().map(|p| p.0);
    let ys = || washed.iter().map(|p| p.1);
    (
        xs().min().unwrap(),
        xs().max().unwrap(),
        ys().min().unwrap(),
        ys().max().unwrap(),
    )
}

#[test]
fn a_fields_caret_sits_on_chromes_columns() {
    // After its text, past `s`'s ink; before it, at the line's start, not
    // half before it.
    for (scale, end, start) in [
        (1., vec![130], vec![19]),
        (1.25, vec![162], vec![24]),
        (1.5, vec![194, 195], vec![28, 29]),
        (1.75, vec![227], vec![33]),
        (2., vec![259, 260], vec![38, 39]),
    ] {
        assert_eq!(caret(scale, 14).0, end, "after its text at {scale}x");
        assert_eq!(caret(scale, 0).0, start, "before its text at {scale}x");
    }
}

#[test]
fn a_fields_caret_and_selection_sit_on_chromes_rows() {
    // (At 1.5x and 2x a field's normal line is a device pixel taller than
    // Chrome's until its lines are laid out at the device scale.)
    for (scale, rows, washed) in [
        (1., (18, 38), (19, 83, 18, 38)),
        (1.25, (22, 47), (24, 104, 22, 47)),
        (1.75, (31, 66), (33, 146, 31, 66)),
    ] {
        assert_eq!(caret(scale, 14).1, rows, "the caret's rows at {scale}x");
        assert_eq!(wash(scale), washed, "the selection at {scale}x");
    }
}

/// A right-to-left field's text ends at its padding, as an input's text
/// aligns where a div's does (Blink keeps no caret's room past it), and its
/// caret rounds in the line's box: the text's own, plus how far the aligned
/// line lies into the field. zgx kept a point's room past the end, so its
/// text and caret were a point left of Chrome's, and rounded from the
/// text's start, a device pixel more at 1.25x and 2x. Chrome's columns for
/// `dir="rtl"` in the same face (offsets in UTF-16 there: 0, 3 and 9).
/// (At 1.5x and 1.75x the field's box snaps a device pixel wider than
/// Chrome's content box, which moves the line's right end with it.)
#[test]
fn a_right_to_left_fields_caret_sits_on_chromes_columns() {
    for (scale, start, middle, end) in [
        (1., vec![220], vec![180], vec![100]),
        (1.25, vec![275], vec![226], vec![126]),
        (2., vec![440, 441], vec![361, 362], vec![200, 201]),
    ] {
        let at = |at| caret_in(HEBREW, scale, at).0;
        assert_eq!(at(0), start, "at its start, its right, at {scale}x");
        assert_eq!(at(6), middle, "after its first three letters at {scale}x");
        assert_eq!(at(17), end, "at its end, its left, at {scale}x");
    }
}
