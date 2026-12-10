//! A word too wide for its box breaks between characters (zgx's default,
//! CSS's `overflow-wrap: break-word`), overflows it on one line (`Normal`,
//! a browser's default), or breaks anywhere, its min-content shrinking to a
//! character (`Anywhere`). Measured as a renderer measures text.
use zgx::{
    compose::prelude::*, scene::Rect, size_calc::SizeCalc, text_layout::OverflowWrap, widgets::Ui,
};

const WORD: &str = "Overflowing";

/// The bounds of the box `b` and the text `t` in `view`, laid out with
/// the renderer's text services.
fn laid(view: View) -> (Rect, Rect) {
    let mut ui = Ui::new(400., 300.);
    let text = zgx_gpu::TextServices::new();
    text.install(&mut ui.scene.borrow_mut());
    let handle = ui.mount(column().w(400.).items_start().child(view));
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let at = |id: &str| scene.layout_bounds(handle.find(id).unwrap());
    (at("b"), at("t"))
}
fn boxed(width: Option<f32>, wrap: Option<OverflowWrap>) -> View {
    let mut b = column()
        .id("b")
        .text_wrap(true)
        .child(text(WORD).text_size(16.).id("t"));
    if let Some(width) = width {
        b = b.w(width);
    }
    if let Some(wrap) = wrap {
        b = b.overflow_wrap(wrap);
    }
    b
}
fn min_content(wrap: Option<OverflowWrap>) -> View {
    let size: SizeCalc = "min-content".parse().unwrap();
    boxed(None, wrap).w_calc(size)
}

#[test]
fn a_word_too_wide_breaks_unless_its_wrap_is_normal() {
    let (_, line) = laid(boxed(None, None));
    // Inherited from the box: its text breaks, or not.
    let (_, broken) = laid(boxed(Some(40.), None));
    assert!(broken.height > line.height * 1.5, "{broken:?} {line:?}");
    let (_, broken) = laid(boxed(Some(40.), Some(OverflowWrap::BreakWord)));
    assert!(broken.height > line.height * 1.5, "{broken:?} {line:?}");
    let (b, whole) = laid(boxed(Some(40.), Some(OverflowWrap::Normal)));
    assert_eq!(whole.height, line.height, "one line, overflowing");
    assert_eq!(b.width, 40.);
}

#[test]
fn only_anywhere_lowers_min_content_below_the_word() {
    let (_, line) = laid(boxed(None, None));
    for wrap in [
        None,
        Some(OverflowWrap::BreakWord),
        Some(OverflowWrap::Normal),
    ] {
        let (b, t) = laid(min_content(wrap));
        assert_eq!(b.width, line.width, "{wrap:?}: its word");
        assert_eq!(t.height, line.height, "{wrap:?}: on one line");
    }
    let (b, t) = laid(min_content(Some(OverflowWrap::Anywhere)));
    assert!(b.width < line.width / 4., "a character: {b:?}");
    assert!(t.height > line.height * 4., "a character a line: {t:?}");
}

/// Text of at most three lines (`line_clamp`), laid out by its own
/// clamped layout: its words break as unclamped text's do.
fn clamped(wrap: Option<OverflowWrap>) -> View {
    let mut b = column().id("b").w(40.).text_wrap(true).child(
        text(format!("{WORD} words"))
            .text_size(16.)
            .line_clamp(3)
            .id("t"),
    );
    if let Some(wrap) = wrap {
        b = b.overflow_wrap(wrap);
    }
    b
}

#[test]
fn clamped_text_breaks_inside_a_word_unless_its_wrap_is_normal() {
    let (_, line) = laid(boxed(None, None));
    let lines = |t: Rect| t.height / line.height;
    for wrap in [None, Some(OverflowWrap::BreakWord)] {
        let (_, t) = laid(clamped(wrap));
        assert_eq!(lines(t), 3., "{wrap:?}: the word broken, clamped: {t:?}");
    }
    // The word on a line of its own, overflowing it, and the next word on
    // the next, as a browser's -webkit-line-clamp lays them out.
    let (_, t) = laid(clamped(Some(OverflowWrap::Normal)));
    assert_eq!(lines(t), 2., "{t:?}");
}
