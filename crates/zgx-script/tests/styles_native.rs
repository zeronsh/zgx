//! Styles a native tree gives as arrays, as the bindings write them: a
//! gradient's stops (linear or radial) and shadows, read into the scene as
//! a script's literals are.
//!
//! Its own binary: it needs the `native` feature, which the area binaries
//! are built without.
use zgx::canvas::GradientStop;
use zgx::decoration::Background;
use zgx::scene::{BoxShadow, Color, NodeId, NodeKind, QuadStyle, Transform};
use zgx::widgets::Ui;
use zgx_script::native::{
    RawBackgroundLayer, RawNode, RawProp, RawShadow, RawStop, RawStr, RawTree, kind, prop_names,
    tag,
};

fn style(name: &str) -> u16 {
    prop_names().position(|n| n == name).expect(name) as u16
}
fn num(name: &str, v: f64) -> RawProp {
    RawProp {
        prop: style(name),
        tag: tag::NUM,
        slot: 0,
        word: 0,
        a: v.to_bits(),
        b: 0,
        c: 0,
    }
}
fn array<T>(name: &str, tag: u8, items: &[T]) -> RawProp {
    RawProp {
        prop: style(name),
        tag,
        slot: 0,
        word: 0,
        a: items.as_ptr() as u64,
        b: items.len() as u64,
        c: 0,
    }
}

/// The scene's nodes, in the order the tree lists them.
fn nodes(ui: &Ui) -> Vec<NodeId> {
    let scene = ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        out.push(at);
        stack.extend(scene.children(at).iter().rev().copied());
    }
    out
}
/// Its boxes, as quads, beside their nodes.
fn quads(ui: &Ui) -> Vec<(NodeId, QuadStyle)> {
    let scene = ui.scene.borrow();
    nodes(ui)
        .into_iter()
        .filter_map(|at| match scene.kind(at) {
            NodeKind::Quad(q) | NodeKind::Panel { quad: q, .. } => Some((at, q.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn gradients_and_shadows_from_arrays_reach_the_scene() {
    let stops = [
        RawStop {
            offset: 0.,
            rgba: 0xff0000ff,
        },
        RawStop {
            offset: 1.,
            rgba: 0x0000ff80,
        },
    ];
    let shadows = [RawShadow {
        x: 2.,
        y: 4.,
        blur: 6.,
        spread: 1.,
        rgba: 0x00ff00ff,
    }];
    let shape = [0.5f32, 0., 0.8];
    let mut linear = array("gradient", tag::GRADIENT, &stops);
    linear.word = 180f32.to_bits();
    let mut radial = array("gradient", tag::RADIAL, &stops);
    radial.c = shape.as_ptr() as u64;
    let one = array("gradient", tag::GRADIENT, &stops[..1]);
    let size = || [num("w", 20.), num("h", 20.)];
    let props: Vec<Vec<RawProp>> = vec![
        [linear, array("inset_shadow", tag::SHADOWS, &shadows)].into(),
        [radial, array("shadow", tag::SHADOWS, &shadows)].into(),
        [one, array("drop_shadow", tag::SHADOWS, &shadows)].into(),
    ];
    let mut tree = (Vec::new(), Vec::new());
    for p in &props {
        tree.0.push(RawNode {
            kind: kind::DIV,
            flags: 0,
            props: tree.1.len() as u32,
            props_len: (p.len() + 2) as u32,
            kids: 0,
            kids_len: 0,
        });
        tree.1.extend(p.iter().copied().chain(size()));
    }
    let kids = [0u32, 1, 2];
    tree.0.push(RawNode {
        kind: kind::COLUMN,
        flags: 0,
        props: tree.1.len() as u32,
        props_len: 0,
        kids: 0,
        kids_len: 3,
    });
    let raw = RawTree {
        nodes: tree.0.as_ptr(),
        nodes_len: tree.0.len(),
        props: tree.1.as_ptr(),
        props_len: tree.1.len(),
        kids: kids.as_ptr(),
        kids_len: kids.len(),
    };
    let mut ui = Ui::new(400., 300.);
    // SAFETY: a whole tree, its arrays live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let quads = quads(&ui);
    let decorated: Vec<_> = quads
        .iter()
        .filter(|(_, q)| q.decoration.is_some() || q.shadow.is_some())
        .collect();
    assert_eq!(decorated.len(), 2, "{quads:#?}");
    let (red, blue) = (Color(255, 0, 0, 255), Color(0, 0, 255, 128));
    let shadow = BoxShadow {
        color: Color(0, 255, 0, 255),
        offset: Transform { x: 2., y: 4. },
        // CSS's blur, the sigma half of it.
        blur_radius: 3.,
        spread: 1.,
    };

    // A CSS angle, 180 pointing down: zgx's a quarter turn on from +x.
    let first = decorated[0].1.decoration.as_deref().unwrap();
    match &first.background {
        Some(Background::Linear { angle, stops }) => {
            assert!((angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
            assert_eq!(
                &stops[..],
                [
                    GradientStop {
                        offset: 0.,
                        color: red
                    },
                    GradientStop {
                        offset: 1.,
                        color: blue
                    }
                ]
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(first.inset_shadows.as_deref(), Some(&[shadow][..]));

    // The radial's centre and radius, as its shader reads them.
    let (second, quad) = decorated[1];
    assert_eq!(quad.shadows(), [shadow]);
    let scene = ui.scene.borrow();
    assert_eq!(
        scene.shader_uniforms(*second).params[0],
        [0.5, 0., 0.8, 0.5]
    );

    // One stop is no gradient (no third box above); the drop shadow takes
    // the first shadow.
    let all = nodes(&ui);
    let cast: Vec<_> = all.iter().filter_map(|&id| scene.drop_shadow(id)).collect();
    assert_eq!(
        cast.len(),
        1,
        "{:#?}",
        all.iter().map(|&id| scene.kind(id)).collect::<Vec<_>>()
    );
    assert_eq!(
        (
            cast[0].offset.x,
            cast[0].offset.y,
            cast[0].blur,
            cast[0].color
        ),
        (2., 4., 3., shadow.color)
    );
}

/// `bg_layers` as Odin gives them: a gradient layer with its own size and
/// repeat reaches the scene; an image by path is left out, as a native
/// tree's `bg_image` is.
#[test]
fn background_layers_from_arrays_reach_the_scene() {
    use zgx::decoration::{
        BackgroundAttachment, BackgroundRepeat, BackgroundSize, LayerLength, LayerPaint, Repeat,
    };
    let stops = [
        RawStop {
            offset: 0.,
            rgba: 0xff0000ff,
        },
        RawStop {
            offset: 1.,
            rgba: 0x0000ffff,
        },
    ];
    let none = RawStr::of("");
    let layers = [
        RawBackgroundLayer {
            angle: 90.,
            stops: stops.as_ptr(),
            stop_count: stops.len(),
            bg_image: none,
            bg_size: RawStr::of("10px 10px"),
            bg_position: none,
            bg_repeat: RawStr::of("repeat-x"),
            bg_clip: none,
            bg_origin: none,
            bg_attachment: RawStr::of("fixed"),
        },
        RawBackgroundLayer {
            angle: 0.,
            stops: std::ptr::null(),
            stop_count: 0,
            bg_image: RawStr::of("missing.png"),
            bg_size: none,
            bg_position: none,
            bg_repeat: none,
            bg_clip: none,
            bg_origin: none,
            bg_attachment: none,
        },
    ];
    let props = [
        array("bg_layers", tag::LAYERS, &layers),
        num("w", 40.),
        num("h", 20.),
    ];
    let nodes = [RawNode {
        kind: kind::DIV,
        flags: 0,
        props: 0,
        props_len: props.len() as u32,
        kids: 0,
        kids_len: 0,
    }];
    let raw = RawTree {
        nodes: nodes.as_ptr(),
        nodes_len: nodes.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        kids: std::ptr::null(),
        kids_len: 0,
    };
    let mut ui = Ui::new(400., 300.);
    // SAFETY: a whole tree, its arrays live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let quads = quads(&ui);
    let laid = quads
        .iter()
        .find_map(|(_, q)| match &q.decoration.as_deref()?.background {
            Some(Background::Layers(laid)) => Some(laid.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{quads:#?}"));
    assert_eq!(laid.layers.len(), 1, "{laid:#?}");
    let layer = &laid.layers[0];
    assert!(
        matches!(layer.paint, LayerPaint::Linear { .. }),
        "{layer:#?}"
    );
    assert_eq!(
        layer.size,
        BackgroundSize::Sized(LayerLength::Points(10.), LayerLength::Points(10.))
    );
    assert_eq!(
        layer.repeat,
        BackgroundRepeat {
            x: Repeat::Repeat,
            y: Repeat::NoRepeat
        }
    );
    assert_eq!(layer.attachment, BackgroundAttachment::Fixed);
}

/// `border_image` as Odin gives a gradient: it reaches the scene, cut as
/// `border_image_slice` says; a path draws nothing (a native tree loads
/// none).
#[test]
fn a_border_image_gradient_from_arrays_reaches_the_scene() {
    use zgx::decoration::{BorderImageSlice, LayerPaint, SliceLength};
    let stops = [
        RawStop {
            offset: 0.,
            rgba: 0xff0000ff,
        },
        RawStop {
            offset: 1.,
            rgba: 0x0000ffff,
        },
    ];
    let mut gradient = array("border_image", tag::GRADIENT, &stops);
    gradient.word = 90f32.to_bits();
    let slice = "6";
    let props = [
        gradient,
        RawProp {
            prop: style("border_image_slice"),
            tag: tag::STR,
            slot: 0,
            word: 0,
            a: slice.as_ptr() as u64,
            b: slice.len() as u64,
            c: 0,
        },
        num("border", 6.),
        num("w", 40.),
        num("h", 20.),
    ];
    let nodes = [RawNode {
        kind: kind::DIV,
        flags: 0,
        props: 0,
        props_len: props.len() as u32,
        kids: 0,
        kids_len: 0,
    }];
    let raw = RawTree {
        nodes: nodes.as_ptr(),
        nodes_len: nodes.len(),
        props: props.as_ptr(),
        props_len: props.len(),
        kids: std::ptr::null(),
        kids_len: 0,
    };
    let mut ui = Ui::new(400., 300.);
    // SAFETY: a whole tree, its arrays live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let quads = quads(&ui);
    let image = quads
        .iter()
        .find_map(|(_, q)| match &q.decoration.as_deref()?.background {
            Some(Background::Layers(laid)) => laid.border_image.clone(),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{quads:#?}"));
    assert!(
        matches!(image.paint, LayerPaint::Linear { .. }),
        "{image:#?}"
    );
    assert_eq!(
        image.slice,
        BorderImageSlice {
            sides: [SliceLength::Pixels(6.); 4],
            fill: false,
        }
    );
}

/// A transform's parts combine and single corners refine the radius set
/// beside them, whatever comes between or after: as a script's literals
/// apply (`apply_in`), though a native tree applies its styles as it reads
/// them.
#[test]
fn transforms_combine_and_corners_refine_the_radius_in_a_native_tree() {
    let colour = RawProp {
        prop: style("bg"),
        tag: tag::COLOR,
        slot: 0,
        word: 0x336699ff,
        a: 0,
        b: 0,
        c: 0,
    };
    let props: Vec<Vec<RawProp>> = vec![
        // The radius, a corner refining it, and a transform's parts with a
        // style between them.
        vec![
            num("rounded", 10.),
            num("rounded_tl", 2.),
            num("scale", 2.),
            num("opacity", 0.5),
            num("rotate", 90.),
        ],
        // The corner first: the radius after it sets every corner.
        vec![num("rounded_tl", 2.), num("rounded", 10.)],
        // A turn alone.
        vec![num("rotate", 30.)],
    ];
    let mut tree = (Vec::new(), Vec::new());
    for p in &props {
        tree.0.push(RawNode {
            kind: kind::DIV,
            flags: 0,
            props: tree.1.len() as u32,
            props_len: (p.len() + 3) as u32,
            kids: 0,
            kids_len: 0,
        });
        tree.1.extend(
            p.iter()
                .copied()
                .chain([num("w", 40.), num("h", 40.), colour]),
        );
    }
    let kids = [0u32, 1, 2];
    tree.0.push(RawNode {
        kind: kind::COLUMN,
        flags: 0,
        props: tree.1.len() as u32,
        props_len: 0,
        kids: 0,
        kids_len: 3,
    });
    let raw = RawTree {
        nodes: tree.0.as_ptr(),
        nodes_len: tree.0.len(),
        props: tree.1.as_ptr(),
        props_len: tree.1.len(),
        kids: kids.as_ptr(),
        kids_len: kids.len(),
    };
    let mut ui = Ui::new(400., 300.);
    // SAFETY: a whole tree, its arrays live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let filled: Vec<_> = quads(&ui)
        .into_iter()
        .filter(|(_, q)| q.fill == Color(0x33, 0x66, 0x99, 0xff))
        .collect();
    assert_eq!(filled.len(), 3, "{filled:#?}");
    let corners = |q: &QuadStyle| {
        q.decoration
            .as_ref()
            .and_then(|d| d.corners)
            .map(|c| (c.top_left, c.top_right, c.bottom_right, c.bottom_left))
            .unwrap_or((q.radius, q.radius, q.radius, q.radius))
    };
    assert_eq!(corners(&filled[0].1), (2., 10., 10., 10.));
    assert_eq!(corners(&filled[1].1), (10., 10., 10., 10.));
    let scene = ui.scene.borrow();
    let (refined, turned) = (
        scene.local_transform(filled[0].0),
        scene.local_transform(filled[2].0),
    );
    assert_eq!(refined.scale, (2., 2.));
    assert!(turned.rotate != 0.);
    assert!(
        (refined.rotate - 3. * turned.rotate).abs() < 1e-5,
        "{refined:?} {turned:?}"
    );
    assert_eq!(scene.local_transform(filled[1].0).scale, (1., 1.));
}
