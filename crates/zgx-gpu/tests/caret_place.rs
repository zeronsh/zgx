//! A field's caret is a bar centred on its place, as Blink's is
//! (`ComputeLogicalCaretRectAtTextOffset`: `caret_left -= caret_width / 2`),
//! no further back than the line's start, then on whole device pixels: the
//! columns Chrome draws it on in the parity harness's `field_caret` and
//! `field_caret_start` scenes.
use zgx::{compose::prelude::*, scene::Color, widgets::Ui};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");

/// The dark columns of row `y` of a field holding "Retained views" in Geist
/// at 16 (`field_caret`'s), focused with its caret at `at`, at `scale`.
fn dark_columns(scale: f32, at: usize) -> Vec<usize> {
    let s = scale as usize;
    let (w, h) = (240 * s, 56 * s);
    let mut gpu = GpuRenderer::new(w as u32, h as u32).unwrap();
    gpu.set_scale_factor(scale);
    // In place of an installed Geist, whose outlines may differ.
    FontData::new(GEIST.to_vec())
        .unwrap()
        .replace_in(&mut gpu.text_system().borrow_mut());
    let mut ui = Ui::new(240., 56.);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let grey = Color(156, 163, 175, 255);
    let paper = Color(255, 255, 255, 255);
    let view = ui.mount(
        div().size(240., 56.).bg(paper).child(
            text_input("Name", ui.signal("Retained views".to_string()))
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
                .font_family("Geist")
                .text_size(16.)
                .text_color(Color(24, 24, 27, 255)),
        ),
    );
    ui.prepare_frame();
    ui.input.focus(&ui.scene, view.find("field"));
    let editor = ui.focused_editor().expect("the field focused");
    editor.editor.borrow_mut().set_selection(at, at);
    editor.refresh();
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let y = 28 * s;
    (0..w)
        .filter(|x| {
            let p = &pixels[(y * w + x) * 4..][..3];
            p.iter().map(|&v| u32::from(v)).sum::<u32>() < 300
        })
        .collect()
}

#[test]
fn a_fields_caret_sits_on_chromes_columns() {
    // After its text: its last columns, the caret past `s`'s ink. Before
    // its text: its first, the caret at the line's start, not half before.
    for (scale, end, start) in [
        (1., vec![130], vec![19]),
        (2., vec![259, 260], vec![38, 39]),
    ] {
        let after = dark_columns(scale, 14);
        assert_eq!(
            after[after.len() - end.len()..],
            end[..],
            "after its text at {scale}x"
        );
        let before = dark_columns(scale, 0);
        assert_eq!(
            before[..start.len()],
            start[..],
            "before its text at {scale}x"
        );
    }
}
