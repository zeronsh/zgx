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
/// `background-size`, `-position` and `-repeat` read in CSS's syntax, and a
/// gradient whose tiles are sized, placed or repeated laid as layers.
#[test]
fn background_tiles_read_css_syntax_and_are_laid_as_layers() {
    use zgx::decoration::{
        Background, BackgroundPosition as At, BackgroundRepeat, BackgroundSize as Size,
        LayerLength::*, LayerOffset, Repeat,
    };
    assert_eq!(Size::parse("cover"), Some(Size::Cover));
    assert_eq!(Size::parse("auto"), Some(Size::Sized(Auto, Auto)));
    assert_eq!(
        Size::parse("40px 50%"),
        Some(Size::Sized(Points(40.), Fraction(0.5)))
    );
    assert_eq!(Size::parse("12"), Some(Size::Sized(Points(12.), Auto)));
    for bad in ["-1px", "a", "1px 2px 3px", ""] {
        assert_eq!(Size::parse(bad), None, "{bad}");
    }
    let at = |fraction, points| LayerOffset { fraction, points };
    let both = |x, y| Some(At { x, y });
    assert_eq!(At::parse("center"), Some(At::CENTER));
    assert_eq!(At::parse("top"), both(at(0.5, 0.), at(0., 0.)));
    assert_eq!(At::parse("bottom left"), both(at(0., 0.), at(1., 0.)));
    assert_eq!(At::parse("25% 75%"), both(at(0.25, 0.), at(0.75, 0.)));
    assert_eq!(At::parse("10px top"), both(at(0., 10.), at(0., 0.)));
    assert_eq!(
        At::parse("right 10px bottom 20%"),
        both(at(1., -10.), at(0.8, 0.))
    );
    assert_eq!(
        At::parse("center bottom 5px"),
        both(at(0.5, 0.), at(1., -5.))
    );
    assert_eq!(At::parse("top 4px left"), both(at(0., 0.), at(0., 4.)));
    for bad in [
        "left left",
        "top 10px",
        "center 5px top",
        "left 1px 2px",
        "",
    ] {
        assert_eq!(At::parse(bad), None, "{bad}");
    }
    let repeat = |x, y| Some(BackgroundRepeat { x, y });
    assert_eq!(
        BackgroundRepeat::parse("repeat-x"),
        repeat(Repeat::Repeat, Repeat::NoRepeat)
    );
    assert_eq!(
        BackgroundRepeat::parse("space round"),
        repeat(Repeat::Space, Repeat::Round)
    );
    assert_eq!(
        BackgroundRepeat::parse("round"),
        repeat(Repeat::Round, Repeat::Round)
    );
    assert_eq!(BackgroundRepeat::parse("tile"), None);
    // And back to CSS, as the DOM backend writes them.
    assert_eq!(
        At::parse("right 10px bottom 20%").unwrap().css(),
        "calc(100% + -10px) 80%"
    );
    assert_eq!(Size::parse("40px").unwrap().css(), "40px auto");

    let mut ui = Ui::new(180., 140.);
    let stops = vec![
        GradientStop {
            offset: 0.,
            color: rgb(0xff0000),
        },
        GradientStop {
            offset: 1.,
            color: rgb(0x0000ff),
        },
    ];
    let view = ui.mount(
        div().child(
            div()
                .id("tiled")
                .size(100., 40.)
                .bg_gradient(0., stops)
                .bg_size(Size::parse("20px 10px").unwrap())
                .bg_repeat(BackgroundRepeat::parse("repeat-x").unwrap()),
        ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let node = view.find("tiled").unwrap();
    let (NodeKind::Panel { quad, .. } | NodeKind::Quad(quad)) =
        ui.scene.borrow().kind(node).clone()
    else {
        panic!("a quad")
    };
    let Some(Background::Layers(laid)) = quad.decoration.unwrap().background.clone() else {
        panic!("tiles as layers")
    };
    let layer = &laid.layers[0];
    assert_eq!(layer.size, Size::Sized(Points(20.), Points(10.)));
    assert_eq!(layer.position, At::default(), "CSS's: top left");
    assert_eq!(
        layer.repeat,
        repeat(Repeat::Repeat, Repeat::NoRepeat).unwrap()
    );
}
/// `background-attachment` read by CSS's names (and written back, as the
/// DOM backend does), and a gradient laid over the window laid as a layer
/// that says so.
#[test]
fn background_attachment_reads_css_names_and_is_laid_as_layers() {
    use zgx::decoration::{Background, BackgroundAttachment as Attachment};
    for (name, attachment) in [
        ("scroll", Attachment::Scroll),
        ("fixed", Attachment::Fixed),
        ("local", Attachment::Local),
    ] {
        assert_eq!(Attachment::parse(name), Some(attachment));
        assert_eq!(attachment.css(), name);
    }
    for bad in ["", "pinned", "fixed local"] {
        assert_eq!(Attachment::parse(bad), None, "{bad}");
    }
    assert_eq!(Attachment::default(), Attachment::Scroll, "CSS's");

    let mut ui = Ui::new(180., 140.);
    let stops = [0., 1.].map(|offset| GradientStop {
        offset,
        color: rgb(0xff0000),
    });
    let view = ui.mount(
        div().child(
            div()
                .id("fixed")
                .size(100., 40.)
                .bg_gradient(0., stops)
                .bg_attachment(Attachment::Fixed),
        ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let node = view.find("fixed").unwrap();
    let (NodeKind::Panel { quad, .. } | NodeKind::Quad(quad)) =
        ui.scene.borrow().kind(node).clone()
    else {
        panic!("a quad")
    };
    let Some(Background::Layers(laid)) = quad.decoration.unwrap().background.clone() else {
        panic!("laid as layers")
    };
    assert_eq!(laid.layers[0].attachment, Attachment::Fixed);
}
/// `border-image-slice`, `-width` and `-repeat` read in CSS's syntax (and
/// write it back, as the DOM backend does), and `border_image` lays a box
/// as layers with its border image, CSS's defaults where unset.
#[test]
fn border_images_read_css_syntax_and_are_laid_as_layers() {
    use zgx::decoration::{
        Background, BorderImageRepeat as Repeats, BorderImageSlice as Slice,
        BorderImageWidth as Width, EdgeRepeat, ImageWidth, LayerPaint, SliceLength,
    };
    let slice = Slice::parse("30 25% fill").unwrap();
    assert_eq!(
        slice.sides,
        [
            SliceLength::Pixels(30.),
            SliceLength::Fraction(0.25),
            SliceLength::Pixels(30.),
            SliceLength::Fraction(0.25),
        ]
    );
    assert!(slice.fill);
    assert_eq!(Slice::parse("fill 10"), Slice::parse("10 fill"));
    assert!(!Slice::parse("1 2 3").unwrap().fill);
    for bad in ["", "fill", "1 fill 2", "-1", "1 2 3 4 5", "10px"] {
        assert_eq!(Slice::parse(bad), None, "{bad}");
    }
    assert_eq!(slice.css(), "30 25% 30 25% fill");
    let width = Width::parse("1 12px 10% auto").unwrap();
    assert_eq!(
        width.sides,
        [
            ImageWidth::Border(1.),
            ImageWidth::Points(12.),
            ImageWidth::Fraction(0.1),
            ImageWidth::Auto,
        ]
    );
    assert_eq!(Width::parse("2").unwrap().css(), "2 2 2 2");
    assert_eq!(Width::parse("-1"), None);
    assert_eq!(
        Repeats::parse("round"),
        Some(Repeats {
            x: EdgeRepeat::Round,
            y: EdgeRepeat::Round
        })
    );
    assert_eq!(
        Repeats::parse("repeat space").unwrap().css(),
        "repeat space"
    );
    assert_eq!(Repeats::parse("repeat-x"), None);

    let mut ui = Ui::new(180., 140.);
    let stops: std::sync::Arc<[GradientStop]> = std::sync::Arc::from([
        GradientStop {
            offset: 0.,
            color: rgb(0xff0000),
        },
        GradientStop {
            offset: 1.,
            color: rgb(0x0000ff),
        },
    ]);
    let view = ui.mount(
        div().child(
            div()
                .id("framed")
                .size(60., 40.)
                .border(6.)
                .border_image(LayerPaint::Linear { angle: 0., stops })
                .border_image_repeat(Repeats::parse("round").unwrap()),
        ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let node = view.find("framed").unwrap();
    let (NodeKind::Panel { quad, .. } | NodeKind::Quad(quad)) =
        ui.scene.borrow().kind(node).clone()
    else {
        panic!("a quad")
    };
    let Some(Background::Layers(laid)) = quad.decoration.unwrap().background.clone() else {
        panic!("a border image as layers")
    };
    let image = laid.border_image.as_ref().expect("its border image");
    assert_eq!(image.slice, Slice::default(), "CSS's: 100%");
    assert_eq!(image.width, Width::default(), "CSS's: the border's widths");
    assert_eq!(image.repeat, Repeats::parse("round").unwrap());
}
/// `bg_layers` lays CSS's list of layers, the first on top: each takes its
/// own properties, else the box's single-layer ones, else CSS's defaults,
/// and the colour lies cut to the last one's clip.
#[test]
fn background_layers_are_laid_first_on_top() {
    use zgx::decoration::{
        Background, BackgroundBox, BackgroundRepeat, BackgroundSize, CssBackground, LayerPaint,
        LayerStyle, Repeat,
    };
    let stops = |color| std::sync::Arc::from([0., 1.].map(|offset| GradientStop { offset, color }));
    let image = std::sync::Arc::new(zgx::image::ImageData::new(2, 2, vec![255; 16]).unwrap());
    let layers = [
        LayerStyle {
            paint: LayerPaint::Linear {
                angle: 0.,
                stops: stops(rgb(0xff0000)),
            },
            css: CssBackground {
                size: BackgroundSize::parse("20px 10px"),
                ..Default::default()
            },
        },
        LayerStyle {
            paint: LayerPaint::Image(image.clone()),
            css: CssBackground {
                clip: Some(BackgroundBox::Padding),
                repeat: BackgroundRepeat::parse("space"),
                ..Default::default()
            },
        },
    ];
    let mut ui = Ui::new(180., 140.);
    let view = ui.mount(
        div().child(
            div()
                .id("layered")
                .size(100., 40.)
                .border(2.)
                .bg(rgb(0x00ff00))
                .bg_repeat(BackgroundRepeat::parse("no-repeat").unwrap())
                .bg_layers(layers),
        ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let node = view.find("layered").unwrap();
    let (NodeKind::Panel { quad, .. } | NodeKind::Quad(quad)) =
        ui.scene.borrow().kind(node).clone()
    else {
        panic!("a quad")
    };
    let Some(Background::Layers(laid)) = quad.decoration.unwrap().background.clone() else {
        panic!("layers")
    };
    assert_eq!(laid.layers.len(), 2);
    let (top, under) = (&laid.layers[0], &laid.layers[1]);
    assert!(
        matches!(top.paint, LayerPaint::Linear { .. }),
        "the first on top"
    );
    assert_eq!(top.size, BackgroundSize::parse("20px 10px").unwrap());
    let once = BackgroundRepeat {
        x: Repeat::NoRepeat,
        y: Repeat::NoRepeat,
    };
    assert_eq!(top.repeat, once, "the box's own, where the layer sets none");
    assert_eq!(top.clip, BackgroundBox::Border, "CSS's default");
    assert!(matches!(&under.paint, LayerPaint::Image(i) if std::sync::Arc::ptr_eq(i, &image)));
    assert_eq!(
        under.repeat,
        BackgroundRepeat::parse("space").unwrap(),
        "its own"
    );
    assert_eq!(under.size, BackgroundSize::default(), "an image's own size");
    assert_eq!(
        laid.clip,
        BackgroundBox::Padding,
        "the colour: the last one's clip"
    );
    assert_eq!(quad.fill, rgb(0x00ff00));
}
