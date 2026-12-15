//! Children seen from their parent's perspective (`child_perspective`,
//! CSS's `perspective` and `perspective-origin` on the parent) and hidden
//! back faces (`backface_hidden`, CSS's `backface-visibility`). The boxes
//! expected are Chrome's, worked out in 4×4 matrices: the parent's eye,
//! then each card's own turn about its centre.
use zgx::{
    compose::prelude::*,
    scene::{NodeId, Rect},
    widgets::Ui,
};

/// A row of four 66-point cards, 18 apart, 10 in from a 340 by 110 box at
/// (10, 10) (so at x 20, 104, 188 and 272), turned `turns` degrees about
/// y, seen from `distance` away looking from `origin` of the row's box.
/// The row's id and the cards'.
fn row(
    ui: &mut Ui,
    distance: f32,
    origin: (f32, f32),
    turns: [f32; 4],
    hidden: bool,
) -> (NodeId, Vec<NodeId>) {
    let card = |turn: f32| {
        div()
            .w(66.)
            .h(66.)
            .bg(zgx::scene::Color(37, 99, 235, 255))
            .rotate_y(turn.to_radians())
            .backface_hidden(hidden)
    };
    let view = ui.mount(
        div().w(360.).h(250.).child(
            div()
                .absolute()
                .left(10.)
                .top(10.)
                .w(340.)
                .h(110.)
                .flex_row()
                .gap(18.)
                .p(10.)
                .child_perspective(distance)
                .perspective_origin(origin.0, origin.1)
                .children(turns.map(card)),
        ),
    );
    frame(ui);
    let scene = ui.scene.borrow();
    let parent = scene.children(view.node())[0];
    (parent, scene.children(parent).to_vec())
}

/// Lay out and flush, as a frame does.
fn frame(ui: &mut Ui) {
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
}

/// Where each card shows: its map's cover of its box (`None`: as laid out).
fn shown(ui: &Ui, cards: &[NodeId]) -> Vec<Option<Rect>> {
    let scene = ui.scene.borrow();
    let items = scene.layer_items(None);
    cards
        .iter()
        .map(|id| {
            let item = items.iter().find(|item| item.id == *id)?;
            Some(item.projective()?.bounds(item.bounds))
        })
        .collect()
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

#[test]
fn children_are_seen_from_their_parents_eye() {
    let mut ui = Ui::new(360., 250.);
    let (_, cards) = row(&mut ui, 300., (0.5, 0.5), [40.; 4], false);
    // Alike, but each narrower than the one before as it lies farther to
    // the right of the eye at x 180.
    let chrome = [
        [16.13, 16.58, 85.0, 87.6],
        [106.53, 16.58, 163.45, 87.6],
        [196.92, 16.58, 241.9, 87.6],
        [287.31, 16.58, 320.36, 87.6],
    ];
    for (shown, chrome) in shown(&ui, &cards).into_iter().zip(chrome) {
        let shown = shown.expect("in perspective");
        assert!(near(shown, chrome), "{shown:?}, not {chrome:?}");
    }
}

#[test]
fn a_childs_plane_may_run_behind_the_eye_where_the_child_is_not() {
    // Turned 100 degrees and seen from the right edge 150 away, the right
    // two cards' planes reach behind the eye at the window's origin.
    let mut ui = Ui::new(360., 250.);
    let (_, cards) = row(&mut ui, 150., (1., 0.5), [100.; 4], false);
    let chrome = [
        [-21.83, 7.55, 101.18, 91.81],
        [85.4, 7.55, 170.22, 91.81],
        [192.64, 7.55, 239.26, 91.81],
        [299.87, 7.55, 308.3, 91.81],
    ];
    for (shown, chrome) in shown(&ui, &cards).into_iter().zip(chrome) {
        let shown = shown.expect("in perspective");
        assert!(near(shown, chrome), "{shown:?}, not {chrome:?}");
    }
}

#[test]
fn without_a_perspective_a_turn_only_narrows() {
    let mut ui = Ui::new(360., 250.);
    let (parent, cards) = row(&mut ui, 300., (0.5, 0.5), [40.; 4], false);
    ui.scene.borrow_mut().set_child_perspective(parent, None);
    frame(&mut ui);
    let half = 33. * 40f32.to_radians().cos();
    for (shown, x) in shown(&ui, &cards).into_iter().zip([20., 104., 188., 272.]) {
        let shown = shown.expect("turned");
        let middle = x + 33.;
        assert!(
            near(shown, [middle - half, 20., middle + half, 86.]),
            "{shown:?}"
        );
    }
}

#[test]
fn a_hidden_back_shows_nothing_and_is_not_hit() {
    let mut ui = Ui::new(360., 250.);
    // From the right edge, the cards turned left (negative) show their
    // backs; those turned right their faces, even past a quarter.
    let (_, cards) = row(&mut ui, 150., (1., 0.5), [80., -80., 100., -100.], true);
    let shown = shown(&ui, &cards);
    let face = |index: usize| shown[index].unwrap();
    assert!(near(face(0), [-36.46, 7.55, 110.6, 91.81]), "{:?}", face(0));
    assert!(
        near(face(2), [192.64, 7.55, 239.26, 91.81]),
        "{:?}",
        face(2)
    );
    for (index, x) in [(1, 104.), (3, 272.)] {
        let rect = face(index);
        assert!(rect.width == 0. && rect.height == 0., "{rect:?}");
        let hit = ui.scene.borrow().hit_test(x + 33., 53.);
        assert_ne!(hit, Some(cards[index]));
    }
    assert_eq!(ui.scene.borrow().hit_test(215., 53.), Some(cards[2]));
    // Shown again once its back may be.
    ui.scene.borrow_mut().set_backface_hidden(cards[1], false);
    frame(&mut ui);
    let width = self::shown(&ui, &cards[1..2])[0].map_or(0., |rect| rect.width);
    assert!(width > 10., "{width}");
}

#[test]
fn a_parent_taken_away_leaves_nothing_seen() {
    let mut ui = Ui::new(360., 250.);
    let (parent, _) = row(&mut ui, 300., (0.5, 0.5), [40.; 4], true);
    ui.scene.borrow_mut().remove(parent);
    frame(&mut ui);
    let scene = ui.scene.borrow();
    assert_eq!(scene.child_perspective(parent), None);
}
