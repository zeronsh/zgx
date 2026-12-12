//! A field's line of normal height is its text node's at the scene's pixel
//! scale, as Chrome rounds a font's metrics at the device's pixels: 16 px
//! Geist is 21 points at 1x, 20.8 at 1.25x, 20.5 at 2x. The caret and the
//! line centred in the field are that line. The editor laid its text out at
//! 21 at every scale, so at 2x its text stood half a point above Chrome's
//! and its caret was a device pixel taller. Where the caret is drawn, on
//! device pixels, is `caret_place`'s.
use zgx::compose::prelude::*;
use zgx::scene::{NodeId, NodeKind, Rect, Scene};
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");

/// The field's text node and caret, laid out at `scale`.
fn field_at(scale: f32) -> (Rect, Rect) {
    let (w, h) = (240., 56.);
    let mut gpu = GpuRenderer::new((w * scale) as u32, (h * scale) as u32).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    zgx_gpu::text::FontData::new(GEIST)
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let handle = ui.mount(
        component(|cx| text_input("Name", cx.state("Retained views".to_string())))
            .id("field")
            .absolute()
            .left(10.)
            .top(10.)
            .w(220.)
            .h(36.)
            .px(8.)
            .border(1.)
            .font_family("Geist")
            .text_size(16.),
    );
    ui.prepare_frame();
    let field = handle.find("field").expect("the field");
    ui.input.focus(&ui.scene, Some(field));
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    fn find(scene: &Scene, id: NodeId, text: &mut Option<Rect>, caret: &mut Option<Rect>) {
        match scene.kind(id) {
            NodeKind::Text { .. } => *text = Some(scene.bounds(id)),
            NodeKind::Rect(_) => *caret = Some(scene.bounds(id)),
            _ => {}
        }
        for &child in scene.children(id) {
            find(scene, child, text, caret);
        }
    }
    let (mut text, mut caret) = (None, None);
    find(&scene, field, &mut text, &mut caret);
    (text.expect("its text"), caret.expect("its caret"))
}

#[test]
fn a_fields_normal_line_is_its_text_nodes_at_the_pixel_scale() {
    // Chrome's line of normal height for 16 px Geist at each scale (its
    // ascent 16.08 and descent 4.72 points, each rounded in device pixels).
    for (scale, line) in [(1., 21.), (1.25, 20.8), (2., 20.5)] {
        let (text, caret) = field_at(scale);
        assert!(
            (text.height - line).abs() < 1e-3,
            "{scale}x: text {text:?}, a {line} line"
        );
        // Centred in the field's 34 points inside its border.
        let top = 11. + (34. - line) / 2.;
        assert!(
            (text.y - top).abs() < 1e-3,
            "{scale}x: text {text:?} at {top}"
        );
        // The caret is that line tall. Where it is drawn, its edges on
        // device pixels as Blink snaps them, `caret_place` checks against
        // Chrome's rows.
        assert!(
            (caret.height - line).abs() < 1e-3,
            "{scale}x: caret {caret:?}, a {line} line"
        );
    }
}
