//! A text that doesn't wrap, in a box narrower than its line, is still
//! drawn wrapped at the box's width (renderers wrap at it, as CSS does): its
//! box is as tall as those lines, not one line high with the rest drawn
//! below it.
use zgx::{compose::prelude::*, scene::Rect, widgets::Ui};

const WORDS: &str = "Retained views lay out once and repaint only what changed, so an idle window does no work at all while it waits.";

/// `view`'s box, mounted in a 260 by 300 page, and how many lines its text
/// is drawn in.
fn laid_out(view: View) -> (Rect, usize) {
    let mut ui = Ui::new(260., 300.);
    let mounted = ui.mount(div().w(260.).h(300.).child(view.id("t")));
    ui.prepare_frame();
    let node = mounted.find("t").unwrap();
    let scene = ui.scene.borrow();
    (scene.bounds(node), scene.text_lines(node).unwrap().len())
}

#[test]
fn an_absolute_paragraph_is_as_tall_as_its_drawn_lines() {
    let (bounds, lines) = laid_out(
        text(WORDS)
            .absolute()
            .left(10.)
            .top(10.)
            .w(220.)
            .text_size(14.),
    );
    assert!(lines > 1, "drawn wrapped");
    let (wrapped, _) = laid_out(
        text(WORDS)
            .absolute()
            .left(10.)
            .top(10.)
            .w(220.)
            .text_size(14.)
            .text_wrap(true),
    );
    assert_eq!(bounds, wrapped, "as tall as when it wraps");
}

#[test]
fn a_paragraph_in_flow_or_capped_is_as_tall_as_its_drawn_lines() {
    let one_line = laid_out(text("Short").text_size(14.)).0.height;
    for view in [
        text(WORDS).w(220.).text_size(14.),
        text(WORDS).max_w(220.).text_size(14.),
        text(WORDS).w_full().max_w(180.).text_size(14.),
    ] {
        let (bounds, lines) = laid_out(view);
        assert!(lines > 1, "drawn wrapped");
        assert_eq!(bounds.height, lines as f32 * one_line, "{lines} lines");
    }
}

#[test]
fn a_short_text_in_a_wide_box_keeps_its_one_line() {
    let (bounds, lines) = laid_out(text("Short").w(220.).text_size(14.));
    assert_eq!(lines, 1);
    assert_eq!(bounds.width, 220.);
    assert_eq!(
        bounds.height,
        laid_out(text("Short").text_size(14.)).0.height
    );
}

/// Its box and line count once laid out again.
fn relaid(ui: &mut Ui, node: zgx::scene::NodeId) -> (Rect, usize) {
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    (scene.bounds(node), scene.text_lines(node).unwrap().len())
}

#[test]
fn a_wrapped_text_keeps_its_lines_as_its_text_and_width_change() {
    let one_line = laid_out(text("Short").text_size(14.)).0.height;
    let mut ui = Ui::new(260., 300.);
    let mounted = ui.mount(
        div()
            .w(260.)
            .h(300.)
            .child(text(WORDS).w(220.).text_size(14.).id("t")),
    );
    let node = mounted.find("t").unwrap();
    let tall = |(bounds, lines): (Rect, usize)| {
        assert!(lines > 1, "drawn wrapped");
        assert_eq!(bounds.height, lines as f32 * one_line, "{lines} lines");
    };
    tall(relaid(&mut ui, node));

    // Another text as long (measured by `set_text` itself, unwrapped).
    let same_length: String = WORDS.chars().rev().collect();
    ui.scene.borrow_mut().set_text(node, same_length);
    tall(relaid(&mut ui, node));

    // A wider width, then a narrower one.
    for (width, lines) in [(2000., Some(1)), (120., None)] {
        let mut style = ui.scene.borrow().style(node);
        style.width = Some(width);
        ui.scene.borrow_mut().set_style(node, style);
        let laid = relaid(&mut ui, node);
        match lines {
            Some(1) => assert_eq!((laid.0.height, laid.1), (one_line, 1)),
            _ => tall(laid),
        }
    }
}
