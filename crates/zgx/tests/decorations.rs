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
/// A gradient inside a border lies as CSS's does (`Background::Layers`):
/// over the padding box, repeated under the border. With no border it stays
/// a plain `Linear` over the box, which the renderer draws as a ramp.
#[test]
fn a_bordered_gradient_is_laid_as_css_lays_it() {
    use zgx::decoration::{Background, BackgroundBox, LayerPaint};
    let mut ui = Ui::new(180., 140.);
    let stops = || {
        vec![
            GradientStop {
                offset: 0.,
                color: rgb(0xff0000),
            },
            GradientStop {
                offset: 1.,
                color: rgb(0x0000ff),
            },
        ]
    };
    let view = ui.mount(
        div()
            .child(
                div()
                    .id("bordered")
                    .size(100., 40.)
                    .border(4.)
                    .border_color(rgb(0xffffff))
                    .bg_gradient(0., stops()),
            )
            .child(div().id("plain").size(100., 40.).bg_gradient(0., stops())),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let background = |id: &str| {
        let node = view.find(id).unwrap();
        match ui.scene.borrow().kind(node).clone() {
            NodeKind::Panel { quad, .. } | NodeKind::Quad(quad) => {
                quad.decoration.unwrap().background.clone().unwrap()
            }
            other => panic!("{other:?}"),
        }
    };
    let Background::Layers(laid) = background("bordered") else {
        panic!("a bordered gradient as layers")
    };
    assert_eq!(laid.layers.len(), 1);
    assert!(matches!(laid.layers[0].paint, LayerPaint::Linear { .. }));
    assert_eq!(
        (laid.layers[0].clip, laid.layers[0].origin, laid.clip),
        (
            BackgroundBox::Border,
            BackgroundBox::Padding,
            BackgroundBox::Border
        )
    );
    assert!(matches!(background("plain"), Background::Linear { .. }));
}
