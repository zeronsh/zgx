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
use zgx_script::native::{RawNode, RawProp, RawShadow, RawStop, RawTree, kind, prop_names, tag};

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

/// A mask's size, place and tiling in its box, as a binding writes them
/// (`MASK`, then `MASK_SIZE`, `MASK_POSITION` and `MASK_REPEAT`), reach the
/// scene as a script's `size`, `position` and `tile` do, and `mask_mode` as
/// a script's style does; a mask without them has none.
#[test]
fn a_masks_size_and_position_from_a_binding_reach_the_scene() {
    use zgx::decoration::ImageRepeat;
    use zgx::scene::{MaskLayout, MaskMode, MaskSize};
    use zgx_script::native::areas::media::extra;
    let image = std::sync::Arc::new(zgx::image::ImageData::new(1, 1, vec![255; 4]).unwrap());
    let handle = std::sync::Arc::as_ptr(&image) as u64;
    let pack = |x: f32, y: f32| u64::from(x.to_bits()) | (u64::from(y.to_bits()) << 32);
    let extra = |prop: u16, a: u64, b: u64| RawProp {
        prop,
        tag: 0,
        slot: 0,
        word: 0,
        a,
        b,
        c: 0,
    };
    let mask = extra(extra::MASK, handle, 0);
    let props: Vec<Vec<RawProp>> = vec![
        vec![
            mask,
            extra(extra::MASK_SIZE, 2, 0),
            extra(extra::MASK_POSITION, pack(0.5, 1.), 0),
        ],
        vec![
            mask,
            extra(extra::MASK_SIZE, 1, pack(0.25, 0.5)),
            extra(extra::MASK_REPEAT, 2, 0),
        ],
        vec![mask],
        vec![mask, array("mask_mode", tag::STR, b"luminance")],
    ];
    let mut tree = (Vec::new(), Vec::new());
    for p in &props {
        tree.0.push(RawNode {
            kind: kind::DIV,
            flags: zgx_script::native::flag::AREA,
            props: tree.1.len() as u32,
            props_len: (p.len() + 2) as u32,
            kids: 0,
            kids_len: 0,
        });
        tree.1
            .extend(p.iter().copied().chain([num("w", 20.), num("h", 20.)]));
    }
    let kids = [0u32, 1, 2, 3];
    tree.0.push(RawNode {
        kind: kind::COLUMN,
        flags: 0,
        props: tree.1.len() as u32,
        props_len: 0,
        kids: 0,
        kids_len: 4,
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
    // SAFETY: a whole tree, its bitmap live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let masked: Vec<NodeId> = nodes(&ui)
        .into_iter()
        .filter(|at| scene.mask(*at).is_some())
        .collect();
    assert_eq!(masked.len(), 4);
    let layouts: Vec<_> = masked
        .iter()
        .map(|at| scene.mask_layout(*at).copied())
        .collect();
    assert_eq!(
        layouts,
        [
            Some(MaskLayout {
                size: MaskSize::Cover,
                position: Some((0.5, 1.)),
                repeat: ImageRepeat::NoRepeat,
                mode: MaskMode::Alpha,
            }),
            Some(MaskLayout {
                size: MaskSize::Fraction(0.25, 0.5),
                position: None,
                repeat: ImageRepeat::RepeatX,
                mode: MaskMode::Alpha,
            }),
            None,
            Some(MaskLayout {
                mode: MaskMode::Luminance,
                ..Default::default()
            }),
        ]
    );
}

/// Mask layers as a binding writes them (`MASK_LAYERS`, an array of
/// `RawMaskLayer`s): a bitmap, a linear gradient and a radial one, each its
/// layout, mode and composite, reach the scene in order.
#[test]
fn mask_layers_from_a_binding_reach_the_scene() {
    use zgx::decoration::{Gradient, ImageRepeat};
    use zgx::scene::{MaskBox, MaskComposite, MaskImage, MaskMode, MaskSize};
    use zgx_script::native::RawMaskLayer;
    use zgx_script::native::areas::media::extra;
    let image = std::sync::Arc::new(zgx::image::ImageData::new(1, 1, vec![255; 4]).unwrap());
    let stops = [
        RawStop {
            offset: 0.,
            rgba: 0x000000ff,
        },
        RawStop {
            offset: 1.,
            rgba: 0x00000000,
        },
    ];
    let layers = [
        RawMaskLayer {
            image: std::sync::Arc::as_ptr(&image) as u64,
            size_kind: 1,
            size: [0.5, 1.],
            repeat: 2,
            ..Default::default()
        },
        RawMaskLayer {
            stops: stops.as_ptr() as u64,
            stops_len: 2,
            angle: 180.,
            positioned: 1,
            position: [0.5, 0.25],
            luminance: 1,
            composite: 1,
            ..Default::default()
        },
        RawMaskLayer {
            stops: stops.as_ptr() as u64,
            stops_len: 2,
            radial: 1,
            center: [0.25, 0.5],
            radius: 0.5,
            composite: 3,
            origin: 2,
            clip: 1,
            ..Default::default()
        },
    ];
    let props = [
        RawProp {
            prop: extra::MASK_LAYERS,
            tag: 0,
            slot: 0,
            word: 0,
            a: layers.as_ptr() as u64,
            b: layers.len() as u64,
            c: 0,
        },
        num("w", 20.),
        num("h", 20.),
    ];
    let nodes_raw = [RawNode {
        kind: kind::DIV,
        flags: zgx_script::native::flag::AREA,
        props: 0,
        props_len: props.len() as u32,
        kids: 0,
        kids_len: 0,
    }];
    let raw = RawTree {
        nodes: nodes_raw.as_ptr(),
        nodes_len: 1,
        props: props.as_ptr(),
        props_len: props.len(),
        kids: [].as_ptr(),
        kids_len: 0,
    };
    let mut ui = Ui::new(400., 300.);
    // SAFETY: a whole tree, its bitmap and stops live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let layered: Vec<NodeId> = nodes(&ui)
        .into_iter()
        .filter(|at| scene.mask_layers(*at).is_some())
        .collect();
    assert_eq!(layered.len(), 1);
    let got = scene.mask_layers(layered[0]).unwrap();
    assert_eq!(got.len(), 3);
    assert!(matches!(got[0].image, MaskImage::Image(_)));
    assert_eq!(got[0].layout.size, MaskSize::Fraction(0.5, 1.));
    assert_eq!(got[0].layout.repeat, ImageRepeat::RepeatX);
    assert_eq!(got[0].composite, MaskComposite::Add);
    // CSS's 180 degrees (down) is zgx's quarter turn.
    match &got[1].image {
        MaskImage::Gradient(Gradient::Linear { angle, .. }) => {
            assert!(
                (angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5,
                "{angle}"
            )
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(got[1].layout.position, Some((0.5, 0.25)));
    assert_eq!(got[1].layout.mode, MaskMode::Luminance);
    assert_eq!(got[1].composite, MaskComposite::Subtract);
    assert!(matches!(
        got[2].image,
        MaskImage::Gradient(Gradient::Radial {
            center: (0.25, 0.5),
            radius: 0.5,
            ..
        })
    ));
    assert_eq!(got[2].composite, MaskComposite::Exclude);
    assert_eq!(
        (got[2].origin, got[2].clip),
        (MaskBox::Content, MaskBox::Padding)
    );
    assert_eq!(
        (got[0].origin, got[0].clip),
        (MaskBox::Border, MaskBox::Border)
    );
}
