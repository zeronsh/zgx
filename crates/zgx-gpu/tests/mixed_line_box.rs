//! Rich text whose runs differ in size takes CSS's line box: each run's
//! inline box, its own line height's half-leading about its font's ascent
//! and descent, stands on the shared baseline, and the line reaches as far
//! above and below as any does (Blink's `LineBoxFragmentBuilder`). A 22 px
//! word in 14 px text at a 28 px line height makes the line 30.84 px of
//! Geist, not 28: zgx took the tallest run's line height alone, so the line
//! (and a selection's wash, which fills the line box in both, Blink's
//! `ComputeLocalSelectionRectForText`) was 3 px shorter than Chrome's.
use zgx::{compose::prelude::*, scene::Color, style::rgb, widgets::Ui};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
const SCALE: f32 = 2.;
const W: f32 = 200.;
const H: f32 = 80.;
/// Geist's hhea ascent and descent, a unit of its em.
const ASCENT: f32 = 1.005;
const DESCENT: f32 = 0.295;

/// How far a run `size` large on a `line` px line reaches above and below
/// its baseline: its ascent and descent, each with half its leading.
fn reach(size: f32, line: f32) -> (f32, f32) {
    let half = (line - size * (ASCENT + DESCENT)) / 2.;
    (size * ASCENT + half, size * DESCENT + half)
}

#[test]
fn a_larger_run_grows_its_line_as_css_and_a_selection_fills_it() {
    let (w, h) = ((W * SCALE) as u32, (H * SCALE) as u32);
    let mut gpu = GpuRenderer::new(w, h).unwrap();
    gpu.set_scale_factor(SCALE);
    FontData::new(GEIST.to_vec())
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut ui = Ui::new(W, H);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let handle = ui.mount(
        column().size(W, H).pt(10.).pl(10.).bg(rgb(0x000000)).child(
            View::from(
                rich_text()
                    .selectable(true)
                    .selection_color(Color(255, 0, 0, 255))
                    .selection_radius(0.)
                    .child(text_span("HH "))
                    .child(text_span("HH").text_size(22.)),
            )
            .id("p")
            .w(150.)
            .font_family("Geist")
            .text_size(14.)
            .line_height(28.)
            .text_color(rgb(0xffffff)),
        ),
    );
    ui.prepare_frame();
    let paragraph = handle.find("p").expect("the paragraph");
    let (small, large) = (reach(14., 28.), reach(22., 28.));
    let line = small.0.max(large.0) + small.1.max(large.1);
    assert!(line > 30.8, "taller than the 28 px line height: {line}");
    let height = ui.scene.borrow().bounds(paragraph).height;
    assert!(
        (height - line).abs() < 0.01,
        "the line is CSS's line box, {line} px, not {height}"
    );

    assert!(ui.select_all_text(paragraph), "the paragraph selects");
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    gpu.render(&ui.scene.borrow(), &[zgx::scene::Rect::new(0., 0., W, H)])
        .unwrap();
    let pixels = gpu.readback().unwrap();
    let washed: Vec<usize> = pixels
        .chunks(w as usize * 4)
        .enumerate()
        .filter(|(_, row)| row.chunks(4).any(|p| p[0] > 200 && p[1] < 40 && p[2] < 40))
        .map(|(y, _)| y)
        .collect();
    let (top, bottom) = (washed[0] as f32, *washed.last().unwrap() as f32 + 1.);
    assert_eq!(top, 10. * SCALE, "the wash starts at the line box's top");
    assert!(
        (bottom - (10. + line) * SCALE).abs() <= 1.,
        "the wash reaches the line box's bottom, {} device px, not {bottom}",
        (10. + line) * SCALE
    );
}
