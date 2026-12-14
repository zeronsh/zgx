//! A paragraph of rich text in a right-to-left box runs right to left from
//! its first word, as a plain text does (CSS's `direction` sets the bidi
//! paragraph level of every block): "H." drawn as ".H", its "." at the left
//! where Chrome draws it. zgx took a rich paragraph's level from its first
//! strong character and drew "H." at the left of the box.
use zgx::compose::prelude::*;
use zgx::scene::{Color, Direction};
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const SCALE: f32 = 2.;

/// Rich "H." drawn black on white at 2x in a box running `direction`: each
/// stretch of columns with ink, left to right, with how many rows it covers.
fn shapes(direction: Direction) -> Vec<(u32, u32)> {
    let (w, h) = (60., 30.);
    let (dw, dh) = ((w * SCALE) as u32, (h * SCALE) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(SCALE);
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(SCALE);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let _handle = ui.mount(
        div()
            .w(w)
            .h(h)
            .bg(Color(255, 255, 255, 255))
            .direction(direction)
            .child(
                div().absolute().left(4.).top(4.).w(50.).child(
                    rich_text()
                        .child(text_span("H.").text_color(Color(0, 0, 0, 255)))
                        .text_size(16.),
                ),
            ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let ink = |x: u32, y: u32| pixels[((y * dw + x) * 4) as usize] < 128;
    let rows = |x: u32| (0..dh).filter(|&y| ink(x, y)).collect::<Vec<_>>();
    let mut found = Vec::new();
    let mut x = 0;
    while x < dw {
        if rows(x).is_empty() {
            x += 1;
            continue;
        }
        let (start, mut top, mut bottom) = (x, dh, 0);
        while x < dw && !rows(x).is_empty() {
            let r = rows(x);
            top = top.min(r[0]);
            bottom = bottom.max(r[r.len() - 1]);
            x += 1;
        }
        found.push((start, bottom - top + 1));
    }
    found
}

#[test]
fn a_rich_paragraph_in_a_right_to_left_box_runs_right_to_left() {
    for (direction, first_is_stop) in [(Direction::Ltr, false), (Direction::Rtl, true)] {
        let found = shapes(direction);
        assert_eq!(found.len(), 2, "an H and a full stop: {found:?}");
        let (left, right) = (found[0].1, found[1].1);
        assert_eq!(
            left < right,
            first_is_stop,
            "{direction:?}: the shape at the left {left} rows tall, at the right {right}"
        );
    }
    // Right to left, it starts at the box's right: its ink ends there.
    let ltr = shapes(Direction::Ltr);
    let rtl = shapes(Direction::Rtl);
    assert!(
        rtl[1].0 > ltr[1].0 + 40,
        "{rtl:?} at the right, {ltr:?} at the left"
    );
}
