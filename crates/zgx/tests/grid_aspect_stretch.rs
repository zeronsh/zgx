//! A grid item of an aspect ratio, its height and width auto, stretches to
//! its row as Chrome lays it out: its height is the row's and its width
//! comes from that height through the ratio, and the columns are sized
//! again for that width (CSS Grid §12.1), so a `1fr` column grows to hold
//! it. Aligned to the start or center it is not
//! stretched: its width is its column's. Expected values are Chrome's (157,
//! its 1/64 px layout unit within the tolerance).
use zgx::{
    compose::prelude::*,
    scene::{Align, Rect},
    widgets::Ui,
};

fn near(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 0.02,
        "{what}: {actual} != {expected}"
    );
}
fn tracks(s: &str) -> zgx::grid_tracks::GridTracks {
    s.parse().expect("tracks")
}
/// A grid 180 wide, `1fr 2fr` with a 4 px gap, holding `items`; each item's
/// bounds relative to the grid.
fn laid_out(items: Vec<View>) -> Vec<Rect> {
    let mut ui = Ui::new(400., 400.);
    let ids: Vec<String> = (0..items.len()).map(|i| format!("i{i}")).collect();
    let mut grid = div()
        .id("grid")
        .grid()
        .w(180.)
        .gap(4.)
        .grid_template_columns(tracks("1fr 2fr"));
    for (item, id) in items.into_iter().zip(&ids) {
        grid = grid.child(item.id(id.as_str()));
    }
    let view = ui.mount(column().child(grid));
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let origin = scene.bounds(view.find("grid").unwrap());
    ids.iter()
        .map(|id| {
            let b = scene.bounds(view.find(id).unwrap());
            Rect {
                x: b.x - origin.x,
                y: b.y - origin.y,
                ..b
            }
        })
        .collect()
}
fn check(rect: Rect, (x, y, w, h): (f32, f32, f32, f32), what: &str) {
    near(rect.x, x, &format!("{what} x"));
    near(rect.y, y, &format!("{what} y"));
    near(rect.width, w, &format!("{what} width"));
    near(rect.height, h, &format!("{what} height"));
}

#[test]
fn a_ratio_item_stretches_to_its_row_and_takes_its_width_from_it() {
    // The row is the first item's height (its column's width, through 1:1);
    // the second, 3:1, is as tall and three times as wide, past its column.
    // Each height through a ratio is in 64ths, truncated, as Chrome's:
    // 58.65625 for the column's 58.67, and the 3:1 item three of those.
    let r = laid_out(vec![div().aspect_ratio(1.), div().aspect_ratio(3.)]);
    let fr = 176. / 3.;
    let tall = 58.65625;
    check(r[0], (0., 0., fr, tall), "1:1");
    check(r[1], (fr + 4., 0., 3. * tall, tall), "3:1");
}

#[test]
fn a_taller_row_widens_a_stretched_ratio_items_column() {
    // A sibling 100 tall: the 2:1 item is 100 tall and 200 wide, and its
    // `1fr` column grows to 200, leaving the other none.
    let r = laid_out(vec![div().aspect_ratio(2.), div().h(100.)]);
    check(r[0], (0., 0., 200., 100.), "2:1");
    check(r[1], (204., 0., 0., 100.), "sibling");
    // So does `align-self: stretch`.
    let r = laid_out(vec![
        div().aspect_ratio(2.).align_self(Align::Stretch),
        div().h(100.),
    ]);
    check(r[0], (0., 0., 200., 100.), "align stretch");
    // Padding in a border box (zgx's, the harness's): the ratio holds for it.
    let r = laid_out(vec![div().aspect_ratio(2.).p(5.), div().h(100.)]);
    check(r[0], (0., 0., 200., 100.), "padded");
}

#[test]
fn a_ratio_item_aligned_or_sized_is_not_stretched() {
    let fr = 176. / 3.;
    // At the start or center of its row: its column's width.
    let r = laid_out(vec![
        div().aspect_ratio(2.).align_self(Align::Start),
        div().h(100.),
    ]);
    check(r[0], (0., 0., fr, fr / 2.), "start");
    check(r[1], (fr + 4., 0., 2. * fr, 100.), "beside start");
    let r = laid_out(vec![
        div().aspect_ratio(2.).align_self(Align::Center),
        div().h(100.),
    ]);
    check(r[0], (0., 50. - fr / 4., fr, fr / 2.), "center");
    // A width or a height of its own: the other through the ratio.
    let r = laid_out(vec![div().aspect_ratio(2.).w(30.), div().h(100.)]);
    check(r[0], (0., 0., 30., 15.), "width");
    let r = laid_out(vec![div().aspect_ratio(2.).h(40.), div().h(100.)]);
    check(r[0], (0., 0., 80., 40.), "height");
    check(r[1], (84., 0., 96., 100.), "beside height");
}
