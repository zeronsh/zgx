//! Children kept in 3D (`preserve_3d`, CSS's `transform-style:
//! preserve-3d`): a child's tilt composes with its parent's in 4×4
//! matrices, so it lands where its whole 3D map puts it, not drawn flat on
//! its parent; hidden backs are decided on that whole map, and children
//! paint from the farthest. The expected corners are Chrome's, worked out
//! in 4×4 matrices.
use zgx::{
    compose::prelude::*,
    scene::{Color, NodeId, Rect},
    widgets::Ui,
};

const BLUE: Color = Color(37, 99, 235, 255);
const GOLD: Color = Color(234, 179, 8, 255);

/// Seen from 300 points in front of a 360 by 250 window's centre, a box at
/// `at`, `size`, tilted (degrees about x, then y), keeping `children` in
/// 3D or not. Its id and its children's.
fn tilted_box(
    at: (f32, f32),
    size: (f32, f32),
    tilt: (f32, f32),
    preserve: bool,
    children: Vec<View>,
) -> (Ui, NodeId, Vec<NodeId>) {
    let mut ui = Ui::new(360., 250.);
    let view = ui.mount(
        div().w(360.).h(250.).child_perspective(300.).child(
            div()
                .absolute()
                .left(at.0)
                .top(at.1)
                .w(size.0)
                .h(size.1)
                .rotate_x(tilt.0.to_radians())
                .rotate_y(tilt.1.to_radians())
                .preserve_3d(preserve)
                .children(children),
        ),
    );
    frame(&mut ui);
    let (parent, children) = {
        let scene = ui.scene.borrow();
        let parent = scene.children(view.node())[0];
        (parent, scene.children(parent).to_vec())
    };
    (ui, parent, children)
}

fn frame(ui: &mut Ui) {
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
}

/// Where `child` shows on screen: its map in its parent's plane, then its
/// parent's.
fn on_screen(ui: &Ui, parent: NodeId, child: NodeId) -> Rect {
    let scene = ui.scene.borrow();
    let map = |within: Option<NodeId>, id: NodeId| {
        let items = scene.layer_items(within);
        let item = items.iter().find(|item| item.id == id).unwrap();
        (item.projective().unwrap_or_default(), item.bounds)
    };
    let (outer, _) = map(None, parent);
    let (inner, bounds) = map(Some(parent), child);
    inner.then(outer).bounds(bounds)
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

fn standing() -> View {
    div()
        .absolute()
        .left(30.)
        .top(15.)
        .w(60.)
        .h(50.)
        .bg(BLUE)
        .rotate_y(60_f32.to_radians())
}

#[test]
fn a_child_kept_in_3d_lands_where_its_whole_map_puts_it() {
    let (ui, parent, children) =
        tilted_box((100., 60.), (120., 80.), (50., 0.), true, vec![standing()]);
    let shown = on_screen(&ui, parent, children[0]);
    assert!(near(shown, [140.25, 64.52, 175.53, 136.06]), "{shown:?}");
    // Drawn flat on its parent instead, it is squeezed into its plane.
    let (ui, parent, children) =
        tilted_box((100., 60.), (120., 80.), (50., 0.), false, vec![standing()]);
    let shown = on_screen(&ui, parent, children[0]);
    assert!(near(shown, [142.61, 86.39, 175.3, 115.46]), "{shown:?}");
}

#[test]
fn faces_back_to_back_show_one_at_a_time_as_their_card_turns() {
    let face = |turn: f32, color| {
        div()
            .absolute()
            .left(0.)
            .top(0.)
            .w(90.)
            .h(70.)
            .bg(color)
            .rotate_y(turn.to_radians())
            .backface_hidden(true)
    };
    let card = || vec![face(0., BLUE), face(180., GOLD)];
    for (turn, front_shows) in [(20., true), (160., false)] {
        let (ui, parent, faces) = tilted_box((100., 90.), (90., 70.), (0., turn), true, card());
        let (front, back) = (
            on_screen(&ui, parent, faces[0]),
            on_screen(&ui, parent, faces[1]),
        );
        let shows = |rect: Rect| rect.width > 1. && rect.height > 1.;
        assert_eq!(shows(front), front_shows, "{turn}: {front:?}");
        assert_eq!(shows(back), !front_shows, "{turn}: {back:?}");
        let hit = ui.scene.borrow().hit_test(145., 125.);
        let wanted = if front_shows { faces[0] } else { faces[1] };
        assert_eq!(hit, Some(wanted), "{turn}");
    }
}

#[test]
fn children_kept_in_3d_paint_from_the_farthest() {
    // Two cards stood up 40 points apart along the parent's depth: the
    // nearer, written first, paints over the farther.
    let card = |color| div().absolute().left(40.).top(10.).w(40.).h(40.).bg(color);
    let (mut ui, parent, children) = tilted_box(
        (100., 60.),
        (120., 60.),
        (0., 30.),
        true,
        vec![card(BLUE), card(GOLD)],
    );
    for (child, z) in children.iter().zip([20., -20.]) {
        let css = zgx::css_transform::CssTransform {
            transform: zgx::css_transform::parse_transform(&format!("translateZ({z}px)")),
            ..Default::default()
        };
        (ui.scene.borrow_mut()).set_css_transform(*child, Some(std::sync::Arc::new(css)));
    }
    frame(&mut ui);
    let order = |ui: &Ui| {
        let scene = ui.scene.borrow();
        let items = scene.layer_items(Some(parent));
        let at = |id: NodeId| items.iter().position(|item| item.id == id).unwrap();
        at(children[0]) > at(children[1])
    };
    assert!(order(&ui), "the nearer card paints last");
    // Flat again, in order as written.
    ui.scene.borrow_mut().set_preserve_3d(parent, false);
    frame(&mut ui);
    assert!(!order(&ui));
    assert!(!ui.scene.borrow().preserves_3d(parent));
}

#[test]
fn children_in_their_parents_plane_paint_as_written() {
    // In the parent's own plane, turned either way, as Chrome orders
    // planes that lie on one another: as written.
    let child = |left: f32, color| div().absolute().left(left).top(10.).w(40.).h(40.).bg(color);
    let (mut ui, parent, children) = tilted_box(
        (100., 60.),
        (120., 60.),
        (0., 60.),
        true,
        vec![child(0., BLUE), child(80., GOLD)],
    );
    let written = |ui: &Ui| {
        let scene = ui.scene.borrow();
        let items = scene.layer_items(Some(parent));
        let at = |id: NodeId| items.iter().position(|item| item.id == id).unwrap();
        at(children[0]) < at(children[1])
    };
    assert!(written(&ui));
    ui.scene.borrow_mut().set_local_transform(
        parent,
        zgx::scene::LocalTransform {
            rotate_y: (-60_f32).to_radians(),
            ..zgx::scene::LocalTransform::IDENTITY
        },
    );
    frame(&mut ui);
    assert!(written(&ui));
}

#[test]
fn a_card_crossing_its_floor_paints_in_two_parts_around_it() {
    // A floor tipped back 50 degrees and a card standing out of it turned
    // 60 degrees about its upright middle, its right side away: its right
    // half, behind the floor, paints under it, its left half over it
    // (Chrome's BSP split).
    let floor = div().absolute().left(0.).top(0.).w(120.).h(80.).bg(GOLD);
    let (mut ui, parent, children) = tilted_box(
        (100., 60.),
        (120., 80.),
        (50., 0.),
        true,
        vec![floor, standing()],
    );
    let parts = |ui: &Ui| {
        let scene = ui.scene.borrow();
        let items = scene.layer_items(Some(parent));
        (items.iter())
            .filter(|item| children.contains(&item.id))
            .map(|item| (item.id, item.bounds))
            .collect::<Vec<_>>()
    };
    let got = parts(&ui);
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(
        (got[0].0, got[1].0, got[2].0),
        (children[1], children[0], children[1])
    );
    assert!(ui.scene.borrow().paints_in_parts(children[1]));
    assert!(!ui.scene.borrow().paints_in_parts(children[0]));
    // Each part its half of the card's 60-point box, cut down its middle.
    let (far, near, floor) = (got[0].1, got[2].1, got[1].1);
    let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert!(close(far.width, 30.) && close(near.width, 30.), "{got:?}");
    assert!(
        close(far.x - near.x, 30.) && close(far.height, 50.),
        "{got:?}"
    );
    assert!(
        close(floor.width, 120.) && close(floor.height, 80.),
        "{got:?}"
    );
    // Drawn flat on the floor, it paints whole.
    ui.scene.borrow_mut().set_preserve_3d(parent, false);
    frame(&mut ui);
    let got = parts(&ui);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(close(got[1].1.width, 60.), "{got:?}");
    assert!(!ui.scene.borrow().paints_in_parts(children[1]));
}
