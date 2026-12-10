use zgx::{
    compose::prelude::*,
    scene::{Insets, NodeKind},
    widgets::Ui,
};
#[test]
fn fluent_paint_cascade_retains_layout_and_solid_background_clears_gradient() {
    let mut ui = Ui::new(180., 140.);
    let gradient = ui.signal(true);
    let view = ui.mount(
        div()
            .id("card")
            .size(100., 80.)
            .rounded_corners(Corners {
                top_left: 20.,
                ..Default::default()
            })
            .border_edges(Insets {
                left: 8.,
                right: 2.,
                top: 4.,
                bottom: 6.,
            })
            .border_color(rgb(0xffffff))
            .reactive_style({
                let gradient = gradient.clone();
                move || {
                    if gradient.get() {
                        Styles::new().bg_gradient(
                            0.,
                            vec![
                                GradientStop {
                                    offset: 0.,
                                    color: rgb(0xff0000),
                                },
                                GradientStop {
                                    offset: 1.,
                                    color: rgb(0x0000ff),
                                },
                            ],
                        )
                    } else {
                        Styles::new().bg(rgb(0x00ff00))
                    }
                }
            }),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let node = view.find("card").unwrap();
    let NodeKind::Panel { quad, .. } = ui.scene.borrow().kind(node).clone() else {
        panic!()
    };
    assert!(quad.decoration.unwrap().background.is_some());
    gradient.set(false);
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow_mut().flush().layout_nodes, 0);
    let NodeKind::Panel { quad, .. } = ui.scene.borrow().kind(node).clone() else {
        panic!()
    };
    assert_eq!(quad.fill, rgb(0x00ff00));
    let detail = quad.decoration.unwrap();
    assert!(detail.background.is_none());
    assert_eq!(detail.border_widths.unwrap().left, 8.);
}

/// `BackgroundLayout::place`: a background on whole device pixels as Blink
/// snaps its dest rect (its origin, then its far edge from there), save
/// each way it tiles, where it lies and its size as they are.
#[test]
fn a_background_snaps_save_the_ways_it_tiles() {
    use zgx::decoration::{BackgroundLayout, ImageRepeat};
    use zgx::scene::Rect;
    use zgx::style::ObjectFit;
    let bounds = Rect::new(10., 10., 76., 50.);
    let layout = |repeat| BackgroundLayout {
        position: (0.5, 0.5),
        size: Some((50.5, 12.5)),
        repeat,
    };
    let at = |repeat, scale| layout(repeat).place(ObjectFit::None, (8., 8.), bounds, scale);
    // Unsnapped: x 22.75, y 28.75. Once: 23 and 23 + 50.5 to 74 (51 wide),
    // 29 and 29 + 12.5 to 42 (13 high).
    assert_eq!(at(ImageRepeat::NoRepeat, 1.), Rect::new(23., 29., 51., 13.));
    // Across: its x and width as they are; its y and height snapped.
    assert_eq!(
        at(ImageRepeat::RepeatX, 1.),
        Rect::new(22.75, 29., 50.5, 13.)
    );
    assert_eq!(
        at(ImageRepeat::Repeat, 1.),
        Rect::new(22.75, 28.75, 50.5, 12.5)
    );
    // At 2x, on half points: 22.75 × 2 = 45.5 goes to 46.
    assert_eq!(
        at(ImageRepeat::NoRepeat, 2.),
        Rect::new(23., 29., 50.5, 12.5)
    );
}
