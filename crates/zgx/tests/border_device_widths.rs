//! Border widths rest on whole device pixels once the host sets a pixel
//! scale, as Chrome's do: a non-zero width under one device pixel is one,
//! any other floored to whole ones. They lay out that way (what a box holds
//! moves in by the rounded width) and paint that way; unset, exact.
use std::sync::Arc;

use zgx::{
    compose::prelude::*,
    decoration::Decoration,
    scene::{DeviceBorders, Insets, QuadStyle, device_border_width},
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
    let kept = &mut DeviceBorders::default();
    let style = QuadStyle {
        border_width: 0.5,
        ..Default::default()
    };
    let snapped = style
        .on_device_pixels(1., Some(kept))
        .expect("rounded at 1x");
    assert_eq!(snapped.border_width, 1.);
    assert!(
        style.on_device_pixels(2., Some(kept)).is_none(),
        "whole at 2x already"
    );
    assert!(style.on_device_pixels(0., Some(kept)).is_none(), "unset");
}

#[test]
fn per_side_widths_are_rounded_once_while_their_box_holds_them() {
    let kept = &mut DeviceBorders::default();
    let style = QuadStyle {
        decoration: Some(Arc::new(Decoration {
            border_widths: Some(Insets {
                top: 0.5,
                right: 1.5,
                bottom: 2.,
                left: 2.25,
            }),
            ..Default::default()
        })),
        ..Default::default()
    };
    let rounded = |kept: &mut DeviceBorders| {
        style
            .on_device_pixels(1., Some(kept))
            .and_then(|style| style.decoration)
            .expect("rounded at 1x")
    };
    let first = rounded(kept);
    assert_eq!(
        first.border_widths,
        Some(Insets {
            top: 1.,
            right: 1.,
            bottom: 2.,
            left: 2.
        })
    );
    // Painted again (each frame), the one kept: no new decoration.
    kept.sweep(1.);
    assert!(Arc::ptr_eq(&first, &rounded(kept)), "kept");
    // Once its box no longer holds it, it is forgotten.
    let held = Arc::downgrade(style.decoration.as_ref().unwrap());
    drop(style);
    kept.sweep(1.);
    assert!(held.upgrade().is_none(), "forgotten with its box");
}

/// A style whose per-side widths are `widths`, in a decoration of its own.
fn sided(widths: Insets) -> QuadStyle {
    QuadStyle {
        decoration: Some(Arc::new(Decoration {
            border_widths: Some(widths),
            ..Default::default()
        })),
        ..Default::default()
    }
}

#[test]
fn a_new_decoration_where_a_forgotten_one_was_rounds_its_own_widths() {
    let kept = &mut DeviceBorders::default();
    let first = Insets {
        top: 0.5,
        right: 0.5,
        bottom: 0.5,
        left: 0.5,
    };
    let second = Insets {
        top: 2.5,
        right: 3.5,
        bottom: 2.5,
        left: 3.5,
    };
    let widths = |style: &QuadStyle, kept: &mut DeviceBorders| {
        style
            .on_device_pixels(1., Some(kept))
            .and_then(|style| style.decoration)
            .and_then(|detail| detail.border_widths)
    };
    let at = |style: &QuadStyle| Arc::as_ptr(style.decoration.as_ref().unwrap());
    let old = sided(first);
    let address = at(&old);
    assert_eq!(widths(&old, kept).map(|w| w.top), Some(1.));
    drop(old);
    // Kept, it still holds the old one: nothing new lands there yet.
    let pool: Vec<_> = (0..256).map(|_| sided(second)).collect();
    assert!(pool.iter().all(|style| at(style) != address), "held");
    drop(pool);
    // Forgotten, its place is free: each new one rounds its own widths,
    // the one the allocator puts there too (where it does: threads of
    // other tests may take the place first, so not asserted).
    kept.sweep(1.);
    let pool: Vec<_> = (0..1024).map(|_| sided(second)).collect();
    for new in &pool {
        assert_eq!(
            widths(new, kept),
            Some(Insets {
                top: 2.,
                right: 3.,
                bottom: 2.,
                left: 3.
            }),
            "its own widths, at the old one's place: {}",
            at(new) == address
        );
    }
}
