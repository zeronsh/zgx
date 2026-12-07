//! Border widths rest on whole device pixels once the host sets a pixel
//! scale, as Chrome's do: a non-zero width under one device pixel is one,
//! any other floored to whole ones. They lay out that way (what a box holds
//! moves in by the rounded width) and paint that way; unset, exact.
use zgx::{
    compose::prelude::*,
    scene::{QuadStyle, device_border_width},
    widgets::Ui,
};

#[test]
fn a_border_width_is_whole_device_pixels_as_chromes() {
    // As Chrome drew them (scripts/parity, borders_fractional).
    for (width, scale, want) in [
        (0.5, 1., 1.),
        (0.4, 1., 1.),
        (0.75, 1., 1.),
        (1.25, 1., 1.),
        (1.5, 1., 1.),
        (2.25, 1., 2.),
        (0.5, 2., 0.5),
        (0.4, 2., 0.5),
        (1.25, 2., 1.),
        (1.5, 2., 1.5),
        (2.25, 2., 2.),
        (2.5, 2., 2.5),
        (1., 1.5, 2. / 3.),
    ] {
        assert_eq!(
            device_border_width(width, scale),
            want,
            "{width} at {scale}x"
        );
    }
    // None stays none; unset, exact.
    assert_eq!(device_border_width(0., 2.), 0.);
    assert_eq!(device_border_width(1.5, 0.), 1.5);
}

/// The first child's place inside a bordered panel, after a frame.
fn inside(ui: &mut Ui, root: zgx::scene::NodeId) -> (f32, f32) {
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let scene = ui.scene.borrow();
    let panel = scene.children(root)[0];
    let child = scene.children(panel)[0];
    let (outer, inner) = (scene.bounds(panel), scene.bounds(child));
    (inner.x - outer.x, inner.y - outer.y)
}

#[test]
fn what_a_bordered_box_holds_moves_in_by_its_rounded_border() {
    let mut ui = Ui::new(200., 200.);
    let view = ui.mount(
        column().child(
            div()
                .size(100., 60.)
                .border(1.5)
                .border_color(zgx::scene::Color(0, 0, 0, 255))
                .child(div().size(10., 10.)),
        ),
    );
    let root = view.node();
    assert_eq!(inside(&mut ui, root), (1.5, 1.5), "no pixel scale: exact");
    ui.scene.borrow_mut().set_pixel_scale(1.);
    assert_eq!(inside(&mut ui, root), (1., 1.), "1x: one pixel");
    ui.scene.borrow_mut().set_pixel_scale(2.);
    assert_eq!(inside(&mut ui, root), (1.5, 1.5), "2x: three device pixels");
}

#[test]
fn a_style_paints_its_border_on_device_pixels() {
    let style = QuadStyle {
        border_width: 0.5,
        ..Default::default()
    };
    let snapped = style.on_device_pixels(1.).expect("rounded at 1x");
    assert_eq!(snapped.border_width, 1.);
    assert!(style.on_device_pixels(2.).is_none(), "whole at 2x already");
    assert!(style.on_device_pixels(0.).is_none(), "unset");
}
