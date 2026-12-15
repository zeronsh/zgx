//! CSS's `transform`, `transform-origin` and the individual `translate`,
//! `rotate` and `scale` as strings (`css_transform` and the like). The
//! boxes expected are Chrome's: each map's cover of a 100 by 50 box at the
//! window's origin.
use zgx::{
    compose::prelude::*,
    scene::{NodeId, Rect},
    style::Styles,
    widgets::Ui,
};

/// A 100 by 50 box styled `style`, laid out and flushed: its id.
fn mount(ui: &mut Ui, style: Styles) -> NodeId {
    let view = ui.mount(
        div()
            .w(300.)
            .h(200.)
            .child(div().w(100.).h(50.).style(style)),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    ui.scene.borrow().children(view.node())[0]
}

/// Where the box shows: its map's cover of its box.
fn shown(ui: &Ui, id: NodeId) -> Rect {
    let scene = ui.scene.borrow();
    let items = scene.layer_items(None);
    let item = items.iter().find(|item| item.id == id).expect("painted");
    item.projective()
        .map_or(item.bounds, |map| map.bounds(item.bounds))
}

fn near(rect: Rect, [left, top, right, bottom]: [f32; 4]) -> bool {
    [
        (rect.x, left),
        (rect.y, top),
        (rect.x + rect.width, right),
        (rect.y + rect.height, bottom),
    ]
    .iter()
    .all(|(got, wanted)| (got - wanted).abs() < 0.05)
}

fn shows(style: Styles, chrome: [f32; 4]) -> NodeId {
    let mut ui = Ui::new(300., 200.);
    let id = mount(&mut ui, style);
    let shown = shown(&ui, id);
    assert!(near(shown, chrome), "{shown:?}, not {chrome:?}");
    id
}

#[test]
fn a_flat_transform_is_the_boxs_own_parts() {
    let mut ui = Ui::new(300., 200.);
    let id = mount(
        &mut ui,
        Styles::new().css_transform("translate(10px, 5px) rotate(90deg)"),
    );
    // Its scale, turn and move, as `rotate` and `translate` set them:
    // animated as they are, none made at its size.
    let scene = ui.scene.borrow();
    assert!((scene.local_transform(id).rotate - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!((scene.transform(id).x, scene.transform(id).y), (10., 5.));
    assert!(scene.css_transform(id).is_none());
    drop(scene);
    assert!(near(shown(&ui, id), [35., -20., 85., 80.]));
}

#[test]
fn each_function_maps_as_chromes() {
    let cases: [(&str, [f32; 4]); 10] = [
        ("translateX(20px)", [20., 0., 120., 50.]),
        ("translateY(-10px)", [0., -10., 100., 40.]),
        ("scale(2)", [-50., -25., 150., 75.]),
        ("scaleX(0.5)", [25., 0., 75., 50.]),
        ("scale(50%, 2)", [25., -25., 75., 75.]),
        ("rotate(0.5turn)", [0., 0., 100., 50.]),
        // A skew along x of 45 degrees moves the top left and the bottom
        // right by half the height.
        ("skewX(45deg)", [-25., 0., 125., 50.]),
        ("skewY(45deg)", [0., -50., 100., 100.]),
        ("matrix(1, 0, 0, 1, 30, 40)", [30., 40., 130., 90.]),
        // Without a perspective, a turn about y only narrows.
        ("rotateY(60deg)", [25., 0., 75., 50.]),
    ];
    for (css, chrome) in cases {
        let mut ui = Ui::new(300., 200.);
        let id = mount(&mut ui, Styles::new().css_transform(css));
        let shown = shown(&ui, id);
        assert!(near(shown, chrome), "{css}: {shown:?}, not {chrome:?}");
    }
}

/// Made at its size, it takes the pointer where it shows, not where it
/// was laid out.
#[test]
fn a_transform_made_at_its_size_is_hit_where_it_shows() {
    let mut ui = Ui::new(300., 200.);
    let id = mount(
        &mut ui,
        Styles::new().css_transform("translate(100%, 50%) rotate(180deg)"),
    );
    let scene = ui.scene.borrow();
    assert!(scene.css_transform(id).is_some());
    assert_eq!(scene.hit_test(150., 50.), Some(id));
    assert_ne!(scene.hit_test(50., 25.), Some(id));
}

#[test]
fn a_percentage_moves_by_the_boxs_size() {
    let id = shows(
        Styles::new().css_transform("translate(50%, -100%)"),
        [50., -50., 150., 0.],
    );
    let _ = id;
    // As the individual property.
    shows(
        Styles::new().css_translate("-25% 10px"),
        [-25., 10., 75., 60.],
    );
}

#[test]
fn origins_take_keywords_and_points() {
    // Turned half about its top left, it lies up and left of it.
    shows(
        Styles::new()
            .css_transform("rotate(180deg)")
            .css_transform_origin("left top"),
        [-100., -50., 0., 0.],
    );
    // Scaled about a point 20 in and 10 down.
    shows(
        Styles::new()
            .css_transform("scale(2)")
            .css_transform_origin("20px 10px"),
        [-20., -10., 180., 90.],
    );
    shows(
        Styles::new()
            .css_transform("scale(2)")
            .css_transform_origin("bottom right"),
        [-100., -50., 100., 50.],
    );
}

#[test]
fn individual_properties_apply_before_the_list() {
    // CSS: translate, then rotate, then scale, then `transform`, each
    // taking the box after what follows it. Moved 10 right by the list,
    // then turned a quarter about its centre (50, 25).
    shows(
        Styles::new()
            .css_transform("translate(10px, 0)")
            .css_rotate("90deg"),
        [25., -15., 75., 85.],
    );
    // Laid over another style's, each property its own: the list kept.
    let mut style = Styles::new().css_transform("translate(10px, 0)");
    style.merge(&Styles::new().css_rotate("90deg"));
    shows(style, [25., -15., 75., 85.]);
    shows(Styles::new().css_scale("2 1"), [-50., 0., 150., 50.]);
}

#[test]
fn a_depth_is_seen_in_its_own_perspective() {
    // Turned 60 degrees about y and seen from 200 away about its centre:
    // its right side away (smaller), its left near (larger). Chrome's
    // numbers: x from 50 - 25 · 200 / (200 - 43.3) to 50 + 25 · 200 /
    // (200 + 43.3); the near edge 25 · 200 / 156.7 = 31.9 tall each way.
    shows(
        Styles::new().css_transform("perspective(200px) rotateY(60deg)"),
        [18.09, -6.91, 70.55, 56.91],
    );
    // A depth alone, without a perspective, moves nothing.
    shows(
        Styles::new().css_transform("translateZ(50px)"),
        [0., 0., 100., 50.],
    );
}

#[test]
fn what_chrome_drops_moves_nothing() {
    let mut ui = Ui::new(300., 200.);
    let id = mount(
        &mut ui,
        Styles::new()
            .css_transform("rotate(10deg)")
            .css_transform("translate(10, 20)"),
    );
    // The invalid one dropped, the one before it stands.
    let scene = ui.scene.borrow();
    assert!((scene.local_transform(id).rotate - 10f32.to_radians()).abs() < 1e-5);
}

/// A CSS transform with depth that flattens to an upright scale (moved
/// back in perspective, `translateZ`) rasterizes at the scale it shows at,
/// smaller too, as Chrome's composited layer does; turned out of the plane
/// or kept in perspective, at its own; in the plane alone, it has no depth
/// and keeps its transform's own scale.
#[test]
fn a_box_moved_back_in_depth_rasterizes_at_the_scale_it_shows() {
    let mut ui = Ui::new(300., 200.);
    for (css, deep, scale) in [
        ("perspective(200px) translateZ(-60px)", true, 200. / 260.),
        ("perspective(200px) translateZ(40px)", true, 200. / 160.),
        ("rotateX(60deg)", true, 1.),
        ("perspective(200px) rotateY(30deg)", true, 1.),
        ("scale(0.6)", false, 0.6),
    ] {
        let id = mount(&mut ui, Styles::new().css_transform(css));
        let scene = ui.scene.borrow();
        assert_eq!(scene.composited_in_depth(id), deep, "{css}");
        let raster = scene.raster_transform(id);
        assert!(
            (raster.scale.0 - scale).abs() < 1e-3 && raster.scale.0 == raster.scale.1,
            "{css}: {:?}",
            raster.scale
        );
    }
}

/// A box a CSS transform maps counts as transformed while it is, its map
/// changed included, and no longer once it is gone: what draws a
/// transformed layer's edges asks (`Scene::any_transformed`), and removing
/// it took one off a count it was never added to.
#[test]
fn a_css_transformed_box_counts_as_transformed_until_removed() {
    let mut ui = Ui::new(300., 200.);
    let id = mount(
        &mut ui,
        Styles::new().css_transform("perspective(200px) rotateY(50deg)"),
    );
    assert!(ui.scene.borrow().any_transformed());
    let turned = |degrees: f32| {
        std::sync::Arc::new(zgx::css_transform::CssTransform {
            transform: zgx::css_transform::parse_transform(&format!(
                "perspective(200px) rotateY({degrees}deg)"
            )),
            ..Default::default()
        })
    };
    for degrees in [30., 60.] {
        let mut scene = ui.scene.borrow_mut();
        scene.set_css_transform(id, Some(turned(degrees)));
        scene.flush();
        assert!(scene.any_transformed(), "{degrees}");
    }
    let mut scene = ui.scene.borrow_mut();
    scene.remove(id);
    scene.flush();
    assert!(!scene.any_transformed());
}
