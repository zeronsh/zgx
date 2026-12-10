//! Border widths rest on whole device pixels once the host sets a pixel
//! scale, as Chrome's do: a non-zero width under one device pixel is one,
//! any other floored to whole ones. They lay out that way (what a box holds
//! moves in by the rounded width) and paint that way; unset, exact. The
//! scene rounds a box's widths as its kind is given, as Chrome does
//! computing style, and keeps what it was given for the next scale; an
//! outline's width and offset too.
use std::sync::Arc;

use zgx::{
    compose::prelude::*,
    decoration::Decoration,
    scene::{
        Color, Insets, Layout, NodeId, NodeKind, Outline, QuadStyle, Scene, Style,
        device_border_width,
    },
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

/// A style bordered `width` all round, or per side `sides`.
fn bordered(width: f32, sides: Option<Insets>) -> QuadStyle {
    QuadStyle {
        border_width: width,
        border_color: Color(0, 0, 0, 255),
        decoration: sides.map(|sides| {
            Arc::new(Decoration {
                border_widths: Some(sides),
                ..Default::default()
            })
        }),
        ..Default::default()
    }
}
fn panel(quad: QuadStyle) -> NodeKind {
    NodeKind::Panel {
        layout: Layout::Overlay,
        quad,
    }
}
/// `id`'s border widths as its kind holds them: all round, and per side.
fn held(scene: &Scene, id: NodeId) -> (f32, Option<Insets>) {
    let (NodeKind::Panel { quad, .. } | NodeKind::Quad(quad)) = &scene.kind(id) else {
        panic!("a box")
    };
    (
        quad.border_width,
        quad.decoration.as_ref().and_then(|d| d.border_widths),
    )
}
const SIDES: Insets = Insets {
    top: 0.4,
    right: 1.5,
    bottom: 2.25,
    left: 1.,
};

#[test]
fn a_box_holds_its_border_rounded_at_each_scale_from_what_it_was_given() {
    let mut scene = Scene::new(200., 200.);
    let root = scene.root();
    let all = scene.append(root, panel(bordered(1.5, None)), Style::default());
    let sides = scene.append(root, panel(bordered(0., Some(SIDES))), Style::default());
    assert_eq!(held(&scene, all), (1.5, None), "unset: as given");
    assert_eq!(held(&scene, sides).1, Some(SIDES));
    scene.set_pixel_scale(1.);
    assert_eq!(held(&scene, all).0, 1.);
    assert_eq!(
        held(&scene, sides).1,
        Some(Insets {
            top: 1.,
            right: 1.,
            bottom: 2.,
            left: 1.
        })
    );
    // Again from what it was given, not from 1x's.
    scene.set_pixel_scale(2.);
    assert_eq!(held(&scene, all).0, 1.5);
    assert_eq!(
        held(&scene, sides).1,
        Some(Insets {
            top: 0.5,
            right: 1.5,
            bottom: 2.,
            left: 1.
        })
    );
    scene.set_pixel_scale(0.);
    assert_eq!(held(&scene, all), (1.5, None), "unset again: as given");
    assert_eq!(held(&scene, sides).1, Some(SIDES));
    // Given or appended with a scale set, rounded then.
    scene.set_pixel_scale(1.);
    scene.set_kind(all, panel(bordered(0.5, None)));
    let new = scene.append(root, panel(bordered(2.25, None)), Style::default());
    assert_eq!((held(&scene, all).0, held(&scene, new).0), (1., 2.));
    scene.set_pixel_scale(2.);
    assert_eq!((held(&scene, all).0, held(&scene, new).0), (0.5, 2.));
}

#[test]
fn scales_one_after_another_end_where_a_fresh_scene_at_the_last_begins() {
    let widths = [0.5, 1.5, 0.3];
    let mut scene = Scene::new(200., 200.);
    let ids: Vec<_> = widths
        .iter()
        .map(|&width| scene.append(scene.root(), panel(bordered(width, None)), Style::default()))
        .collect();
    for scale in [1., 2., 1., 1.5] {
        scene.set_pixel_scale(scale);
    }
    let mut fresh = Scene::new(200., 200.);
    fresh.set_pixel_scale(1.5);
    for (id, width) in ids.into_iter().zip(widths) {
        let new = fresh.append(fresh.root(), panel(bordered(width, None)), Style::default());
        assert_eq!(held(&scene, id), held(&fresh, new), "{width}");
        assert_eq!(
            held(&scene, id).0,
            device_border_width(width, 1.5),
            "{width}"
        );
    }
}

#[test]
fn the_same_decoration_given_again_keeps_its_rounding() {
    let mut scene = Scene::new(200., 200.);
    scene.set_pixel_scale(1.);
    let style = bordered(0., Some(SIDES));
    let id = scene.append(scene.root(), panel(style.clone()), Style::default());
    let rounded = |scene: &Scene| match &scene.kind(id) {
        NodeKind::Panel { quad, .. } => quad.decoration.clone().unwrap(),
        _ => unreachable!(),
    };
    let first = rounded(&scene);
    // A new fill each frame, the same decoration: the same rounded one.
    for frame in 0..4u8 {
        let mut again = style.clone();
        again.fill = Color(frame, 0, 0, 255);
        scene.set_kind(id, panel(again));
        assert!(Arc::ptr_eq(&first, &rounded(&scene)), "frame {frame}");
    }
    // What it was given goes with the box.
    let given = Arc::downgrade(style.decoration.as_ref().unwrap());
    drop(style);
    scene.remove(id);
    scene.flush();
    drop(first);
    assert!(given.upgrade().is_none(), "forgotten with its box");
}

#[test]
fn a_box_made_a_text_and_a_box_again_rounds_afresh() {
    let mut scene = Scene::new(200., 200.);
    scene.set_pixel_scale(1.);
    let style = bordered(0., Some(SIDES));
    let id = scene.append(scene.root(), panel(style.clone()), Style::default());
    scene.set_kind(
        id,
        NodeKind::Text {
            text: "a".into(),
            color: Color(0, 0, 0, 255),
            font_size: 12.,
        },
    );
    // A text at the new scale has no border to round, and keeps nothing
    // of the box it was: the same decoration given again rounds at 2x,
    // not as 1x had it.
    scene.set_pixel_scale(2.);
    scene.set_kind(id, panel(style));
    assert_eq!(
        held(&scene, id).1,
        Some(Insets {
            top: 0.5,
            right: 1.5,
            bottom: 2.,
            left: 1.
        })
    );
}

#[test]
fn the_same_fractional_border_given_again_lays_out_and_paints_nothing() {
    for scale in [1., 1.5, 2.] {
        let mut scene = Scene::new(200., 200.);
        scene.set_pixel_scale(scale);
        let all_round = bordered(0.3, None);
        let sides = bordered(0., Some(SIDES));
        let a = scene.append(scene.root(), panel(all_round.clone()), Style::default());
        let b = scene.append(scene.root(), panel(sides.clone()), Style::default());
        let child = scene.append(b, NodeKind::Rect(Color(0, 0, 0, 255)), Style::default());
        scene.flush();
        let laid = (scene.bounds(a), scene.bounds(b), scene.bounds(child));
        // The kinds as given, and equal ones made anew (a script's style
        // read again builds its decoration again): nothing to do.
        scene.set_kind(a, panel(all_round));
        scene.set_kind(b, panel(sides));
        let report = scene.flush();
        assert_eq!(
            (report.layout_nodes, report.paint_nodes),
            (0, 0),
            "{scale}x, the same kinds"
        );
        scene.set_kind(a, panel(bordered(0.3, None)));
        scene.set_kind(b, panel(bordered(0., Some(SIDES))));
        let report = scene.flush();
        assert_eq!(
            (report.layout_nodes, report.paint_nodes),
            (0, 0),
            "{scale}x, equal kinds made anew"
        );
        assert_eq!(
            laid,
            (scene.bounds(a), scene.bounds(b), scene.bounds(child))
        );
    }
}

/// A box outlined `width` wide `offset` out.
fn outlined(width: f32, offset: f32) -> QuadStyle {
    QuadStyle {
        outline: Some(Outline {
            width,
            color: Color(0, 0, 0, 255),
            offset,
        }),
        ..Default::default()
    }
}
/// `id`'s outline as its kind holds it: (width, offset).
fn outline(scene: &Scene, id: NodeId) -> (f32, f32) {
    let (NodeKind::Panel { quad, .. } | NodeKind::Quad(quad)) = &scene.kind(id) else {
        panic!("a box")
    };
    let outline = quad.outline.expect("an outline");
    (outline.width, outline.offset)
}

/// As Chrome holds an outline (`OutlineInfo`): its width rounded as a
/// border's, its offset whole device pixels, under one one and any other
/// cut toward none; from what it was given at each scale, as a border is.
#[test]
fn an_outline_is_held_on_whole_device_pixels_from_what_it_was_given() {
    let mut scene = Scene::new(200., 200.);
    let root = scene.root();
    let out = scene.append(root, panel(outlined(1.5, 2.5)), Style::default());
    let near = scene.append(root, panel(outlined(0.5, -0.3)), Style::default());
    assert_eq!(outline(&scene, out), (1.5, 2.5), "unset: as given");
    scene.set_pixel_scale(1.);
    assert_eq!(outline(&scene, out), (1., 2.));
    assert_eq!(outline(&scene, near), (1., -1.));
    scene.set_pixel_scale(2.);
    assert_eq!(outline(&scene, out), (1.5, 2.5));
    assert_eq!(outline(&scene, near), (0.5, -0.5));
    scene.set_pixel_scale(0.);
    assert_eq!(outline(&scene, near), (0.5, -0.3), "unset again: as given");
    // Appended with a scale set, rounded then; given again, nothing to do.
    scene.set_pixel_scale(1.);
    let new = scene.append(root, panel(outlined(2.25, 1.75)), Style::default());
    assert_eq!(outline(&scene, new), (2., 1.));
    scene.flush();
    scene.set_kind(new, panel(outlined(2.25, 1.75)));
    let report = scene.flush();
    assert_eq!((report.layout_nodes, report.paint_nodes), (0, 0));
}
