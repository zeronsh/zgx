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
    RawClipPoint, RawNode, RawProp, RawShadow, RawStop, RawTree, kind, prop_names, tag,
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

/// A clip shape as a binding packs it (`tag::CLIP_SHAPE`): a circle's
/// radius in points, a fraction or to a side, its centre in points or
/// fractions; the scene has it as a script's `clip_path` gives it.
#[test]
fn a_clip_shape_from_a_binding_reaches_the_scene() {
    use zgx::layout::Length::{Percent, Px};
    use zgx::scene::{ClipShape, ShapeBox, ShapeRadius};
    let pack = |x: f32, y: f32| u64::from(x.to_bits()) | (u64::from(y.to_bits()) << 32);
    let clip = |a: f32, b: u64, at: (f32, f32)| RawProp {
        prop: style("clip_path"),
        tag: tag::CLIP_SHAPE,
        slot: 0,
        word: 0,
        a: u64::from(a.to_bits()),
        b,
        c: pack(at.0, at.1),
    };
    let corners = [
        RawClipPoint {
            x: 0.5,
            y: 0.,
            fractions: 1,
        },
        RawClipPoint {
            x: 20.,
            y: 1.,
            fractions: 2,
        },
        RawClipPoint {
            x: 0.,
            y: 10.,
            fractions: 0,
        },
    ];
    let d = "M0 0 h20 v20 z";
    // An inset's sides and radii: 2 in, the bottom by half; the top-left
    // corner 4 round, the bottom-right a tenth.
    let sides = [
        RawClipPoint {
            x: 2.,
            y: 4.,
            fractions: 0,
        },
        RawClipPoint {
            x: 2.,
            y: 0.,
            fractions: 0,
        },
        RawClipPoint {
            x: 0.5,
            y: 0.1,
            fractions: 3,
        },
        RawClipPoint {
            x: 2.,
            y: 0.,
            fractions: 0,
        },
    ];
    let props = [
        clip(0., 2 | 0x300, (0.5, 0.5)),
        clip(4., 0x200, (2., 0.)),
        clip(0.4, 1 | 0x100, (0.25, 6.)),
        clip(0., 3 | 0x300, (0.5, 0.5)),
        RawProp {
            word: 1,
            a: pack(0.5, 7.),
            ..clip(0., 1 | (3 << 16) | 0x100, (0.25, 6.))
        },
        RawProp {
            word: 2,
            a: corners.as_ptr() as usize as u64,
            b: corners.len() as u64,
            c: 1,
            ..clip(0., 0, (0., 0.))
        },
        RawProp {
            word: 3,
            a: d.as_ptr() as usize as u64,
            b: d.len() as u64,
            c: 0,
            ..clip(0., 0, (0., 0.))
        },
        // The word's second byte names the box: 2, the content box.
        RawProp {
            word: 4 | 2 << 8,
            a: sides.as_ptr() as usize as u64,
            b: 4,
            c: 0,
            ..clip(0., 0, (0., 0.))
        },
    ];
    let mut tree = (Vec::new(), Vec::new());
    for p in &props {
        tree.0.push(RawNode {
            kind: kind::DIV,
            flags: 0,
            props: tree.1.len() as u32,
            props_len: 3,
            kids: 0,
            kids_len: 0,
        });
        tree.1.extend([*p, num("w", 20.), num("h", 20.)]);
    }
    let kids = [0u32, 1, 2, 3, 4, 5, 6, 7];
    tree.0.push(RawNode {
        kind: kind::COLUMN,
        flags: 0,
        props: tree.1.len() as u32,
        props_len: 0,
        kids: 0,
        kids_len: 8,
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
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&raw) });
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let clipped: Vec<_> = nodes(&ui)
        .into_iter()
        .filter(|&at| scene.clip_shape(at).is_some())
        .collect();
    let shapes: Vec<_> = clipped
        .iter()
        .map(|&at| scene.clip_shape(at).cloned().unwrap())
        .collect();
    let boxes: Vec<_> = clipped.iter().map(|&at| scene.clip_shape_box(at)).collect();
    assert_eq!(boxes[..7], [ShapeBox::Border; 7]);
    assert_eq!(boxes[7], ShapeBox::Content);
    let middle = (Percent(0.5), Percent(0.5));
    assert_eq!(
        shapes,
        [
            ClipShape::Circle {
                radius: ShapeRadius::ClosestSide,
                at: middle,
            },
            ClipShape::Circle {
                radius: ShapeRadius::Length(Px(4.)),
                at: (Px(2.), Percent(0.)),
            },
            ClipShape::Circle {
                radius: ShapeRadius::Length(Percent(0.4)),
                at: (Percent(0.25), Px(6.)),
            },
            ClipShape::Circle {
                radius: ShapeRadius::FarthestSide,
                at: middle,
            },
            ClipShape::Ellipse {
                radii: (ShapeRadius::Length(Percent(0.5)), ShapeRadius::FarthestSide),
                at: (Percent(0.25), Px(6.)),
            },
            ClipShape::Polygon {
                points: [
                    (Percent(0.5), Px(0.)),
                    (Px(20.), Percent(1.)),
                    (Px(0.), Px(10.)),
                ]
                .into(),
                even_odd: true,
            },
            ClipShape::Path {
                path: zgx::canvas::Path::from_svg(d).unwrap(),
                even_odd: false,
            },
            ClipShape::Inset {
                inset: zgx::scene::ClipInset {
                    top: Px(2.),
                    right: Px(2.),
                    bottom: Percent(0.5),
                    left: Px(2.),
                },
                radii: [Px(4.), Px(0.), Percent(0.1), Px(0.)],
            },
        ]
    );
}
