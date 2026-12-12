//! Rows built ahead of a list's view in spare time, and kept as it scrolls
//! away (`zgx::spare`).
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
use zgx::{
    compose::prelude::*,
    input::{InputEvent, PointerButton},
    reactive::Signal,
    scene::NodeId,
    widgets::Ui,
};

/// All the spare time asked for.
fn spare(ui: &Ui) {
    let mut turns = 0;
    while ui.spare_work_wanted() {
        ui.run_spare_work(Instant::now(), Duration::from_secs(60))
            .unwrap();
        turns += 1;
        assert!(turns < 10_000, "spare work never ends");
    }
}

fn hosted() -> Ui {
    let ui = Ui::new(400., 100.);
    ui.host_spare_time();
    ui
}

/// Rows built so far and those still alive, by index.
#[derive(Clone, Default)]
struct Rows {
    built: Rc<RefCell<Vec<usize>>>,
    alive: Rc<Cell<usize>>,
}
struct Alive(Rc<Cell<usize>>);
impl Drop for Alive {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}
impl Rows {
    fn row(&self, index: usize, height: f32, cx: &mut Context) -> View {
        self.built.borrow_mut().push(index);
        self.alive.set(self.alive.get() + 1);
        cx.retain(Alive(self.alive.clone()));
        div().w_full().h(height)
    }
    fn take(&self) -> Vec<usize> {
        let mut built = self.built.take();
        built.sort_unstable();
        built
    }
}

/// A measured list of `count` rows of `height`, estimated at 10.
fn measured(
    ui: &mut Ui,
    count: usize,
    height: f32,
) -> (Signal<f32>, VariableHeights, Rows, NodeId) {
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, count, 10.);
    let rows = Rows::default();
    let built = rows.clone();
    let list = ui.mount(
        measured_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            |i| i,
            move |_, i, cx| built.row(i, height, cx),
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(ui, &offset);
    (offset, heights, rows, list.node())
}

fn fixed(ui: &mut Ui, count: usize) -> (Signal<f32>, Rows) {
    let offset = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            move || count,
            |i| i,
            move |_, i, cx| built.row(i, 20., cx),
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(ui, &offset);
    (offset, rows)
}

/// A list builds ahead once its view has moved.
fn moves(ui: &Ui, offset: &Signal<f32>) {
    offset.set(1.);
    ui.prepare_frame();
    offset.set(0.);
    ui.prepare_frame();
}

fn scroll_to(ui: &Ui, offset: &Signal<f32>, to: f32) {
    offset.set(to);
    ui.prepare_frame();
}

#[test]
fn rows_a_viewport_beyond_the_view_are_built_before_they_show() {
    let mut ui = hosted();
    let (offset, _, rows, _) = measured(&mut ui, 1000, 20.);
    // (A row's height settling can build it twice, as ever.)
    let mut at_first = rows.take();
    at_first.dedup();
    assert!(at_first.len() < 12, "the view's rows: {at_first:?}");
    spare(&ui);
    let ahead = rows.take();
    assert!(!ahead.is_empty());
    assert!(
        (ahead.iter().max().copied().unwrap() as f32 + 1.) * 20. >= 200.,
        "a viewport beyond the view, measured: {ahead:?}"
    );
    // Within what was built, the frame builds nothing.
    scroll_to(&ui, &offset, 90.);
    assert_eq!(rows.take(), Vec::<usize>::new());
}

#[test]
fn building_ahead_goes_the_way_the_view_went_first() {
    let mut ui = hosted();
    let (offset, rows) = fixed(&mut ui, 1000);
    scroll_to(&ui, &offset, 4000.);
    spare(&ui);
    rows.take();
    // Back up, a long way: the rows above come first.
    scroll_to(&ui, &offset, 2000.);
    rows.built.borrow_mut().clear();
    ui.run_spare_work(Instant::now(), Duration::from_secs(60))
        .ok();
    let built = rows.built.borrow().clone();
    assert!(built.first().is_some_and(|row| *row < 100), "{built:?}");
}

#[test]
fn scrolling_back_builds_nothing() {
    for list in ["measured", "fixed"] {
        let mut ui = hosted();
        let (offset, rows) = match list {
            "measured" => {
                let (offset, _, rows, _) = measured(&mut ui, 1000, 20.);
                (offset, rows)
            }
            _ => fixed(&mut ui, 1000),
        };
        spare(&ui);
        for to in [100., 200., 300.] {
            scroll_to(&ui, &offset, to);
            spare(&ui);
        }
        rows.take();
        for to in [200., 100., 0., 100., 200., 300.] {
            scroll_to(&ui, &offset, to);
        }
        assert_eq!(rows.take(), Vec::<usize>::new(), "{list}");
    }
}

thread_local! {
    static KEYS_HASHED: Cell<usize> = const { Cell::new(0) };
}
/// A row's key that counts how often it is hashed: what a list looks its
/// rows up by.
#[derive(Clone, PartialEq, Eq)]
struct Hashed(usize);
impl std::hash::Hash for Hashed {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        KEYS_HASHED.with(|n| n.set(n.get() + 1));
        self.0.hash(state);
    }
}

#[test]
fn a_pass_looks_each_kept_row_up_once() {
    // Scrolled a point a frame among the rows it keeps, a list's pass looks
    // each row it goes through up by its key a few times, as many as it
    // keeps (tens) and every frame: once each to see it is still mounted,
    // not again to count its nodes, weigh it against the rows kept, ask
    // for its pictures or keep it from the focus.
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 1000, 10.);
    let alive = Rows::default();
    let built = alive.clone();
    ui.mount(
        measured_virtual_list(offset.clone(), heights, 0, Hashed, move |_, key, cx| {
            built.row(key.0, 20., cx)
        })
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    spare(&ui);
    for to in [200., 400., 600.] {
        scroll_to(&ui, &offset, to);
        spare(&ui);
    }
    let rows = alive.alive.get();
    assert!(rows > 30, "rows kept around the view: {rows}");
    let before = KEYS_HASHED.with(Cell::get);
    for to in 601..=640 {
        scroll_to(&ui, &offset, to as f32);
    }
    let per_row = (KEYS_HASHED.with(Cell::get) - before) as f32 / 40. / rows as f32;
    // (Under four, with the pass's own: it marks each row, then places it,
    // and a pass finding what it keeps unchanged looks none of those up.
    // Each pass looked a kept row up three times, and one in view twice:
    // near seven.)
    assert!(per_row < 4., "{per_row} lookups a row a pass, {rows} rows");
}

#[test]
fn a_scroll_within_its_rows_works_out_what_a_list_keeps_once_a_row() {
    // A point a frame over rows of 20: what a pass keeps follows from the
    // rows in view and the rings around them, which change once a row, so
    // the passes between go through the rows the last one kept.
    let mut ui = hosted();
    let (offset, rows) = fixed(&mut ui, 10_000);
    spare(&ui);
    for to in [100., 200., 300., 400.] {
        scroll_to(&ui, &offset, to);
        spare(&ui);
    }
    rows.take();
    let alive = rows.alive.get();
    let before = zgx::spare::kept_unchanged_passes();
    for to in 401..=440 {
        scroll_to(&ui, &offset, to as f32);
    }
    let unchanged = zgx::spare::kept_unchanged_passes() - before;
    assert!(
        unchanged >= 36,
        "{unchanged} of 40 passes found what they keep unchanged"
    );
    // And what they keep is what working it out keeps: nothing built,
    // nothing dropped short of the rings.
    assert_eq!(rows.take(), Vec::<usize>::new());
    assert_eq!(rows.alive.get(), alive);
    // Back where it was, the same: then on, as every pass worked it out.
    scroll_to(&ui, &offset, 400.);
    assert_eq!(rows.take(), Vec::<usize>::new());
    scroll_to(&ui, &offset, 100_000.);
    assert!(
        rows.alive.get() <= 6,
        "a jump drops all it keeps: {}",
        rows.alive.get()
    );
}

#[test]
fn rows_past_the_distance_kept_are_dropped_farthest_first() {
    let mut ui = hosted();
    let (offset, rows) = fixed(&mut ui, 10_000);
    spare(&ui);
    let near = rows.alive.get();
    // Rows of 20 in a view of 100: 1 + 1 + 4 viewports below, at most.
    assert!(near <= 11, "{near}");
    scroll_to(&ui, &offset, 400.);
    spare(&ui);
    let kept = rows.alive.get();
    assert!(kept > near, "rows left behind stay: {kept}");
    scroll_to(&ui, &offset, 100_000.);
    assert!(
        rows.alive.get() <= 6,
        "a jump drops all it keeps: {}",
        rows.alive.get()
    );
}

#[test]
fn a_list_keeps_at_most_so_many_rows() {
    let mut ui = Ui::new(400., 4000.);
    ui.host_spare_time();
    let offset = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    ui.mount(
        virtual_list(
            offset.clone(),
            2.,
            0,
            || 100_000,
            |i| i,
            move |_, i, cx| built.row(i, 2., cx),
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    let mut to = 0.;
    for _ in 0..80 {
        to += 10.;
        scroll_to(&ui, &offset, to);
        spare(&ui);
    }
    // (Counted before a pass's new row.)
    assert!(rows.alive.get() <= 257, "{}", rows.alive.get());
}

#[test]
fn a_list_that_never_scrolled_builds_nothing_ahead() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    ui.mount(
        virtual_list(
            offset,
            20.,
            2,
            || 1000,
            |i| i,
            move |_, i, cx| built.row(i, 20., cx),
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    spare(&ui);
    // What shows and its overscan: what a list with no spare time holds.
    assert_eq!(rows.take(), vec![0, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn a_host_sees_a_list_moved_by_its_offset_alone() {
    // No input: an animation, say, setting the offset. A host holds what
    // the scroll draws from while this changes.
    let mut ui = hosted();
    let (offset, _rows) = fixed(&mut ui, 10_000);
    let rest = ui.lists_moved();
    scroll_to(&ui, &offset, 0.);
    assert_eq!(ui.lists_moved(), rest, "not moved");
    scroll_to(&ui, &offset, 100.);
    let moved = ui.lists_moved();
    assert_ne!(moved, rest);
    scroll_to(&ui, &offset, 200.);
    assert_ne!(ui.lists_moved(), moved);
}

#[test]
fn at_rest_a_list_goes_back_and_frees_what_it_let_go_of_with_no_frame() {
    let mut ui = hosted();
    let (offset, rows) = fixed(&mut ui, 10_000);
    spare(&ui);
    for to in [100., 200., 300., 400.] {
        scroll_to(&ui, &offset, to);
        spare(&ui);
    }
    assert!(rows.alive.get() > 10, "{}", rows.alive.get());
    let nodes = ui.scene.borrow().len();
    // No frame: as a covered window's.
    ui.release_kept_rows().unwrap();
    assert!(rows.alive.get() <= 6, "what shows: {}", rows.alive.get());
    assert!(ui.scene.borrow().len() < nodes);
    assert!(!ui.reclaiming());
    assert!(!ui.spare_work_wanted(), "nothing wakes it");
    // Moved again, it builds ahead again.
    scroll_to(&ui, &offset, 500.);
    assert!(ui.spare_work_wanted());
}

#[test]
fn a_row_that_does_not_fit_waits_for_a_frame_it_fits() {
    let mut ui = hosted();
    let (_, rows) = fixed(&mut ui, 1000);
    rows.take();
    // A frame over its budget already builds nothing and asks for another.
    let late = Instant::now() - Duration::from_millis(100);
    let left = ui.run_spare_work(late, Duration::from_millis(8)).unwrap();
    assert_eq!(left, Duration::ZERO);
    assert_eq!(rows.take(), Vec::<usize>::new());
    assert!(ui.spare_work_wanted());
    // A frame with room builds, and says what is left once done.
    let left = ui
        .run_spare_work(Instant::now(), Duration::from_secs(60))
        .unwrap();
    assert!(!rows.take().is_empty());
    assert!(left > Duration::ZERO);
    assert!(!ui.spare_work_wanted());
}

#[test]
fn a_row_too_long_for_any_budget_still_gets_its_turn() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 1000,
            |i| i,
            move |_, i, cx| {
                // Longer than half this test's refresh.
                std::thread::sleep(Duration::from_millis(3));
                built.row(i, 20., cx)
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    rows.take();
    let interval = Duration::from_millis(4);
    // The first is built on trust; then what it cost says it doesn't fit.
    ui.run_spare_work(Instant::now(), interval).unwrap();
    assert_eq!(rows.take().len(), 1);
    let mut built = 0;
    for _ in 0..6 {
        ui.run_spare_work(Instant::now(), interval).unwrap();
        built += rows.take().len();
    }
    assert!(built >= 1, "it waits a few frames, not for ever");
    assert!(built <= 2, "and doesn't take every frame: {built}");
}

#[test]
fn a_list_can_say_it_builds_nothing_ahead() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 1000,
            |i| i,
            move |_, i, cx| built.row(i, 20., cx),
        )
        .list_ahead(0.)
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    assert!(!ui.spare_work_wanted());
    scroll_to(&ui, &offset, 1000.);
    assert!(rows.alive.get() <= 6, "{}", rows.alive.get());
}

#[test]
fn without_a_host_of_spare_time_a_list_is_as_it_was() {
    let mut ui = Ui::new(400., 100.);
    let (offset, rows) = fixed(&mut ui, 1000);
    assert!(!ui.spare_work_wanted());
    scroll_to(&ui, &offset, 1000.);
    assert!(rows.alive.get() <= 6, "{}", rows.alive.get());
}

#[test]
fn rows_measured_ahead_keep_what_shows_where_it_is() {
    let mut ui = hosted();
    let (offset, heights, _, list) = measured(&mut ui, 1000, 20.);
    // Far down, by estimates: rows above are 10 tall until measured.
    scroll_to(&ui, &offset, 2000.);
    ui.prepare_frame();
    let shown_row = heights.row_at(offset.get()).unwrap();
    let shown_within = offset.get() - heights.row_offset(shown_row);
    spare(&ui);
    // Rows above it were measured 20 tall: the view moved with them.
    assert_eq!(heights.row_at(offset.get()), Some(shown_row));
    assert!(
        (offset.get() - heights.row_offset(shown_row) - shown_within).abs() < 0.01,
        "the row in view stays put"
    );
    assert_eq!(heights.row_height(shown_row.saturating_sub(1)), Some(20.));
    assert!(ui.scene.borrow().contains(list));
}

#[test]
fn rows_kept_find_their_places_when_rows_come_in_above() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let keys = ui.signal((0..100_u32).collect::<Vec<u32>>());
    let heights = VariableHeights::new(&ui.runtime, 0, 20.);
    let rows = Rows::default();
    let built = rows.clone();
    let places: Rc<RefCell<std::collections::HashMap<u32, Signal<usize>>>> = Rc::default();
    let seen = places.clone();
    let order = keys.clone();
    ui.mount(
        measured_rows(
            offset.clone(),
            heights.clone(),
            0,
            move || order.get(),
            |_, _| f32::NAN,
            move |index, key, cx| {
                seen.borrow_mut().insert(key, index);
                built.row(key as usize, 20., cx)
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    spare(&ui);
    scroll_to(&ui, &offset, 400.);
    spare(&ui);
    rows.take();
    // Two rows above everything: the rows kept are two further on, unbuilt.
    keys.update(|keys| {
        keys.insert(0, 1001);
        keys.insert(0, 1000);
    });
    ui.prepare_frame();
    let kept_below = places.borrow()[&30].with_untracked(|index| *index);
    assert_eq!(kept_below, 32, "a row kept out of view follows its key");
    let kept_above = places.borrow()[&10].with_untracked(|index| *index);
    assert_eq!(kept_above, 12);
    let built = rows.take();
    assert!(!built.contains(&30) && !built.contains(&10), "{built:?}");
}

#[test]
fn a_row_written_in_place_keeps_rows_kept() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let keys = ui.signal((0..100_u32).collect::<Vec<u32>>());
    let heights = VariableHeights::new(&ui.runtime, 0, 20.);
    let rows = Rows::default();
    let built = rows.clone();
    let order = keys.clone();
    ui.mount(
        measured_rows(
            offset.clone(),
            heights,
            0,
            move || order.get(),
            |_, _| f32::NAN,
            move |_, key, cx| built.row(key as usize, 20., cx),
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    spare(&ui);
    rows.take();
    let alive = rows.alive.get();
    keys.update(|_| {});
    ui.prepare_frame();
    assert_eq!(rows.alive.get(), alive);
    assert_eq!(rows.take(), Vec::<usize>::new());
}

#[test]
fn rows_read_in_order_with_those_kept_among_them() {
    let mut ui = hosted();
    let (offset, heights, _, list) = measured(&mut ui, 1000, 20.);
    spare(&ui);
    scroll_to(&ui, &offset, 200.);
    spare(&ui);
    ui.prepare_frame();
    // Every row at its place, top to bottom, in order.
    let scene = ui.scene.borrow();
    let mut tops = Vec::new();
    collect_rows(&scene, list, &mut tops);
    assert!(tops.len() > 5);
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
    assert_eq!(heights.row_height(0), Some(20.));
}

/// The tops of the list's rows: the children of its deepest column of
/// overlays, as its viewport holds its content.
fn collect_rows(scene: &zgx::scene::Scene, node: NodeId, tops: &mut Vec<f32>) {
    let children = scene.children(node);
    if children.len() > 3 {
        tops.extend(children.iter().map(|row| scene.bounds(*row).y));
        return;
    }
    for child in children.iter().copied() {
        collect_rows(scene, child, tops);
    }
}

#[test]
fn a_new_width_drops_rows_out_of_view_to_be_built_again() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 1000, 10.);
    let rows = Rows::default();
    let built = rows.clone();
    ui.mount(
        measured_virtual_list(
            offset.clone(),
            heights,
            0,
            |i| i,
            move |_, i, cx| built.row(i, 20., cx),
        )
        .w_full()
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    spare(&ui);
    let all = rows.alive.get();
    assert!(all >= 10, "{all}");
    ui.scene.borrow_mut().resize(300., 100.);
    ui.prepare_frame();
    assert!(rows.alive.get() < all, "{} of {all}", rows.alive.get());
    assert!(ui.spare_work_wanted(), "and built again in spare time");
    spare(&ui);
    assert!(rows.alive.get() >= 10);
}

#[test]
fn a_row_with_a_popover_open_goes_as_it_leaves() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let open = ui.signal(false);
    let rows = Rows::default();
    let built = rows.clone();
    let showing = open.clone();
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 1000,
            |i| i,
            move |_, i, cx| {
                built.row(i, 20., cx);
                if i != 0 {
                    return div().w_full().h(20.);
                }
                popover(
                    "Details",
                    showing.clone(),
                    button().id("anchor").size(100., 20.).child(text("Open")),
                )
                .id("popup")
                .size(100., 40.)
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    spare(&ui);
    let anchor = view.find("anchor").unwrap();
    ui.input.focus(&ui.scene, Some(anchor));
    open.set(true);
    ui.prepare_frame();
    assert!(view.find("popup").is_some());
    // Well within what would be kept.
    scroll_to(&ui, &offset, 200.);
    assert!(view.find("popup").is_none());
}

#[test]
fn a_list_in_a_scroll_view_builds_ahead_of_what_that_view_shows() {
    let mut ui = hosted();
    let rows = Rows::default();
    let built = rows.clone();
    let offset = ui.signal(0.);
    let inner = ui.signal(0.);
    ui.mount(
        scroll(offset.clone())
            .child(
                virtual_list(
                    inner,
                    20.,
                    0,
                    || 1000,
                    |i| i,
                    move |_, i, cx| built.row(i, 20., cx),
                )
                .virtualize_in_ancestor()
                .w(400.),
            )
            .w(400.)
            .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    let at_first = rows.take();
    assert!(at_first.len() <= 6, "{at_first:?}");
    spare(&ui);
    let ahead = rows.take();
    assert!(ahead.contains(&9), "a viewport below: {ahead:?}");
    assert!(!ahead.contains(&30), "{ahead:?}");
    // Over what was built, the view's scroll builds nothing.
    offset.set(90.);
    ui.prepare_frame();
    assert_eq!(rows.take(), Vec::<usize>::new());
}

#[test]
fn overscan_is_built_in_spare_time_with_any_to_spare() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    // Rows taller than the view: 3 of them go further than a viewport.
    ui.mount(
        virtual_list(
            offset.clone(),
            500.,
            3,
            || 1000,
            |i| i,
            move |_, i, cx| built.row(i, 500., cx),
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    assert_eq!(rows.take(), vec![0], "the frame builds what shows");
    spare(&ui);
    assert_eq!(rows.take(), vec![1, 2, 3]);
    assert!(!ui.spare_work_wanted());
    // Scrolled onto them, the frame builds nothing.
    scroll_to(&ui, &offset, 600.);
    assert_eq!(rows.take(), Vec::<usize>::new());
    spare(&ui);
    assert_eq!(rows.take(), vec![4]);
}

/// The files the kept pictures below decoded, by name, in order.
static DECODED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// Held by a test of pictures decoded ahead: the decodes waiting to be made
/// ahead are the process's (`AHEAD_MOST`), so two such tests at once would
/// take each other's room.
static PICTURES: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn pictures_alone() -> std::sync::MutexGuard<'static, ()> {
    PICTURES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
/// The names decoded so far (whatever a failed test left them).
fn decoded_names() -> Vec<String> {
    DECODED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}
/// A 300 by 300 picture's file (larger than `SYNC_PIXELS`, so decoded off
/// the main thread), its name kept as it decodes.
fn picture(bytes: &[u8]) -> Result<std::sync::Arc<[u8]>, String> {
    DECODED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(String::from_utf8_lossy(bytes).into_owned());
    Ok([90, 120, 200, 255].repeat(300 * 300).into())
}
/// Whether `row`'s picture has decoded, waiting for it a while.
fn decoded(row: usize) -> bool {
    let name = format!("row {row}");
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if decoded_names().contains(&name) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

/// A picture in a row built ahead, out of view, starts decoding in spare
/// time, so it is there as the row shows: the rows the view goes towards,
/// nearest first, a few at a time (`AHEAD_MOST`), the rest once there's
/// room again. One in view decodes as it is drawn, never ahead.
#[test]
fn pictures_in_rows_built_ahead_decode_before_they_show() {
    use std::sync::Arc;
    use zgx::image::{AHEAD_MOST, ImageData};
    let _alone = pictures_alone();
    let mut ui = hosted();
    let pictures: Vec<Arc<ImageData>> = (0..1000)
        .map(|row| {
            let file: Arc<[u8]> = format!("row {row}").into_bytes().into();
            Arc::new(ImageData::kept(300, 300, file, picture).unwrap())
        })
        .collect();
    let offset = ui.signal(0.);
    ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            move || 1000,
            |i| i,
            move |_, i, _| {
                div()
                    .w_full()
                    .h(20.)
                    .child(image("", pictures[i].clone()).w(400.).h(20.))
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    spare(&ui);
    // Rows 0 to 4 show; 5 to 9 are a viewport ahead.
    for row in 5..5 + AHEAD_MOST {
        assert!(
            decoded(row),
            "row {row}'s picture, ahead: {:?}",
            decoded_names()
        );
    }
    let asked = decoded_names();
    assert!(
        (0..5).all(|row| !asked.contains(&format!("row {row}"))),
        "a picture in view decoded ahead: {asked:?}"
    );
    // The view moves on; the next turn asks for the next row's.
    scroll_to(&ui, &offset, 20.);
    spare(&ui);
    assert!(decoded(9), "row 9's picture: {:?}", decoded_names());
}

/// Set, a decode `held_picture` makes goes on.
static HELD_GO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set once `held_picture` has begun: the decoding thread is busy with it.
static HELD_BEGUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A 300 by 300 picture that decodes once `HELD_GO` is set (or after ten
/// seconds), holding the decoding thread till then.
fn held_picture(_: &[u8]) -> Result<std::sync::Arc<[u8]>, String> {
    use std::sync::atomic::Ordering;
    HELD_BEGUN.store(true, Ordering::Relaxed);
    let until = Instant::now() + Duration::from_secs(10);
    while !HELD_GO.load(Ordering::Relaxed) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok([90, 120, 200, 255].repeat(300 * 300).into())
}
/// Until `done` says so, or ten seconds.
fn wait_until(what: &str, done: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A list whose last row built ahead found no room for its pictures (the
/// process's decodes ahead were all waiting) asks for no spare time at rest
/// once room comes back: what it let go of is no longer its to ask for.
#[test]
fn at_rest_a_list_asks_no_spare_time_when_room_for_pictures_comes_back() {
    use std::sync::{Arc, atomic::Ordering};
    use zgx::image::{AHEAD_MOST, ImageData, ahead_room};
    let _alone = pictures_alone();
    wait_until("a decode ahead left over", ahead_room);
    let mut ui = hosted();
    let (offset, _rows) = fixed(&mut ui, 10_000);
    spare(&ui);
    for to in [100., 200., 300.] {
        scroll_to(&ui, &offset, to);
        spare(&ui);
    }
    // No room ahead: one decode holds the decoding thread, `AHEAD_MOST` wait.
    HELD_GO.store(false, Ordering::Relaxed);
    HELD_BEGUN.store(false, Ordering::Relaxed);
    let held: Vec<Arc<ImageData>> = (0..=AHEAD_MOST)
        .map(|i| {
            let file: Arc<[u8]> = format!("held {i}").into_bytes().into();
            Arc::new(ImageData::kept(300, 300, file, held_picture).unwrap())
        })
        .collect();
    let first = held[0].decode_ahead((300, 300)).expect("asked ahead");
    wait_until("the held decode to begin", || {
        HELD_BEGUN.load(Ordering::Relaxed)
    });
    let waiting: Vec<_> = held[1..]
        .iter()
        .map(|image| image.decode_ahead((300, 300)))
        .collect();
    assert!(waiting.iter().all(Option::is_some), "all asked ahead");
    assert!(!ahead_room());
    // Its last row built ahead: no room to ask for its pictures.
    scroll_to(&ui, &offset, 400.);
    spare(&ui);
    // Room comes back while it rests.
    HELD_GO.store(true, Ordering::Relaxed);
    wait_until("room ahead again", ahead_room);
    ui.release_kept_rows().unwrap();
    assert!(!ui.spare_work_wanted(), "nothing wakes it at rest");
    drop((first, waiting));
}

/// A list scrolled by the view around it (`virtualize_in_ancestor`), its rows
/// of their own heights, builds ahead as that view scrolls, as one that
/// scrolls itself does: its view's moves are a scroll's, not rows settling.
#[test]
fn a_list_scrolled_by_the_view_around_it_builds_ahead_too() {
    let mut ui = hosted();
    let panel = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    let heights = VariableHeights::new(&ui.runtime, 1000, 20.);
    ui.mount(
        scroll(panel.clone()).w(400.).h(100.).child(
            column().w_full().child(
                variable_virtual_list(
                    ui.signal(0.),
                    heights,
                    0,
                    |i| i,
                    move |_, i, cx| built.row(i, 20., cx),
                )
                .virtualize_in_ancestor()
                .w_full(),
            ),
        ),
    );
    ui.prepare_frame();
    moves(&ui, &panel);
    let mut at_first = rows.take();
    at_first.dedup();
    assert!(at_first.len() < 12, "the view's rows: {at_first:?}");
    spare(&ui);
    let ahead = rows.take();
    assert!(
        ahead
            .iter()
            .max()
            .is_some_and(|last| (*last as f32 + 1.) * 20. >= 200.),
        "a viewport beyond the view, built in spare time: {ahead:?}"
    );
    // Within what was built, the frame builds nothing.
    scroll_to(&ui, &panel, 90.);
    assert_eq!(
        rows.take(),
        Vec::<usize>::new(),
        "built by the scroll's frame"
    );
}

/// A list scrolled by the view around it, that view moving while the rows
/// it shows stay the same: its pass does nothing (it asks no row's key).
/// Rows coming into view, or rows' heights changing, run it again.
#[test]
fn a_list_scrolled_by_the_view_around_it_skips_passes_that_show_the_same_rows() {
    let mut ui = Ui::new(400., 100.);
    let panel = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    let asked = Rc::new(Cell::new(0_usize));
    let counted = asked.clone();
    let heights = VariableHeights::new(&ui.runtime, 1000, 20.);
    let resized = heights.clone();
    ui.mount(
        scroll(panel.clone()).w(400.).h(100.).child(
            column().w_full().child(
                variable_virtual_list(
                    ui.signal(0.),
                    heights,
                    0,
                    move |i| {
                        counted.set(counted.get() + 1);
                        i
                    },
                    move |_, i, cx| built.row(i, 20., cx),
                )
                .virtualize_in_ancestor()
                .w_full(),
            ),
        ),
    );
    ui.prepare_frame();
    // Rows 0 to 5 show (row 5 in part).
    scroll_to(&ui, &panel, 2.);
    rows.take();
    asked.set(0);
    for to in [3., 4., 5., 6.] {
        scroll_to(&ui, &panel, to);
    }
    assert_eq!(asked.get(), 0, "passes over the same rows");
    assert_eq!(rows.take(), Vec::<usize>::new());
    // Row 6 comes into view.
    scroll_to(&ui, &panel, 30.);
    assert!(asked.get() > 0);
    assert_eq!(rows.take(), vec![6]);
    // Row 6 grows, pushing row 7 past the view: a pass, the same rows.
    asked.set(0);
    resized.set_height(6, 40.).unwrap();
    ui.prepare_frame();
    assert!(asked.get() > 0, "a height changed");
    // And row 0's place in view still built as the view comes back.
    scroll_to(&ui, &panel, 0.);
    assert!(rows.take().contains(&0));
}

/// A list scrolled by the view around it keeps an anchor with no position
/// (NaN): scrolled, its heights changed, its window resized and the list
/// mounted again, its own offset stays where it was, finite, and it builds
/// the rows that view shows.
#[test]
fn a_list_scrolled_by_the_view_around_it_keeps_a_finite_place() {
    let mut ui = hosted();
    let heights = VariableHeights::new(&ui.runtime, 1000, 20.);
    for _ in 0..2 {
        let panel = ui.signal(0.);
        let own = ui.signal(0.);
        let rows = Rows::default();
        let built = rows.clone();
        let tree = ui.mount(
            scroll(panel.clone()).w_full().h_full().child(
                column().w_full().child(
                    variable_virtual_list(
                        own.clone(),
                        heights.clone(),
                        0,
                        |i| i,
                        move |_, i, cx| built.row(i, 20., cx),
                    )
                    .virtualize_in_ancestor()
                    .w_full(),
                ),
            ),
        );
        ui.prepare_frame();
        scroll_to(&ui, &panel, 300.);
        // Rows 0 to 4 grow: rows settle, the view stays at 300.
        heights.set_heights(&[(0, 40.), (1, 40.), (2, 40.), (3, 40.), (4, 40.)]);
        ui.prepare_frame();
        ui.scene.borrow_mut().resize(400., 200.);
        ui.prepare_frame();
        spare(&ui);
        assert_eq!(own.get(), 0., "its own offset, untouched");
        let all = rows.take();
        // 300 to 500 shows rows 10 to 19 (rows 0 to 4 are 40 tall).
        assert!(
            all.contains(&10) && all.contains(&19),
            "the rows shown: {all:?}"
        );
        assert!(own.get().is_finite());
        tree.unmount();
        ui.prepare_frame();
        ui.scene.borrow_mut().resize(400., 100.);
        heights.set_heights(&[(0, 20.), (1, 20.), (2, 20.), (3, 20.), (4, 20.)]);
    }
}

/// Duplicate keys are never kept offscreen as spare rows via their primary
/// node: scrolling two rows that share a key out of view (still within the
/// keep ring) releases focus and closes popovers held by either occurrence,
/// in both fixed and variable virtual lists.
#[test]
fn duplicate_offscreen_rows_evict_focus_and_popovers_for_all_occurrences() {
    for focused_row in [1usize, 0usize] {
        for with_popover in [false, true] {
            // Fixed virtual_list.
            {
                let mut ui = hosted();
                let offset = ui.signal(0.);
                let open = ui.signal(false);
                let rows = Rows::default();
                let built = rows.clone();
                let showing = open.clone();
                let view = ui.mount(
                    virtual_list(
                        offset.clone(),
                        20.,
                        0,
                        || 1000,
                        |i| if i <= 1 { 0 } else { i },
                        move |index, _, cx| {
                            let i = index.with_untracked(|i| *i);
                            built.row(i, 20., cx);
                            if i != focused_row {
                                return div().w_full().h(20.);
                            }
                            let control = button().id("anchor").size(100., 20.).child(text("Open"));
                            if with_popover {
                                popover("Details", showing.clone(), control)
                                    .id("popup")
                                    .size(100., 40.)
                            } else {
                                control
                            }
                        },
                    )
                    .keyboard_navigation(!with_popover)
                    .w(400.)
                    .h(100.),
                );
                ui.prepare_frame();
                moves(&ui, &offset);
                spare(&ui);
                let anchor = view.find("anchor").expect("anchor mounted");
                ui.input.focus(&ui.scene, Some(anchor));
                if with_popover {
                    open.set(true);
                    ui.prepare_frame();
                    assert!(view.find("popup").is_some());
                } else {
                    assert_eq!(ui.input.focused(), Some(anchor));
                }
                // Scroll both duplicate rows out of view while staying well inside the keep ring.
                scroll_to(&ui, &offset, 200.);
                if with_popover {
                    assert!(
                        view.find("popup").is_none(),
                        "fixed list kept popup on duplicate row {focused_row}"
                    );
                }
                assert!(
                    view.find("anchor").is_none(),
                    "fixed list kept offscreen duplicate row {focused_row} (popover={with_popover})"
                );
                assert_ne!(
                    ui.input.focused(),
                    Some(anchor),
                    "fixed list kept focus on offscreen duplicate row {focused_row}"
                );
            }

            // Variable virtual_list.
            {
                let mut ui = hosted();
                let offset = ui.signal(0.);
                let heights = VariableHeights::new(&ui.runtime, 1000, 20.);
                let open = ui.signal(false);
                let rows = Rows::default();
                let built = rows.clone();
                let showing = open.clone();
                let view = ui.mount(
                    variable_virtual_list(
                        offset.clone(),
                        heights,
                        0,
                        |i| if i <= 1 { 0 } else { i },
                        move |index, _, cx| {
                            let i = index.with_untracked(|i| *i);
                            built.row(i, 20., cx);
                            if i != focused_row {
                                return div().w_full().h(20.);
                            }
                            let control = button().id("anchor").size(100., 20.).child(text("Open"));
                            if with_popover {
                                popover("Details", showing.clone(), control)
                                    .id("popup")
                                    .size(100., 40.)
                            } else {
                                control
                            }
                        },
                    )
                    .keyboard_navigation(!with_popover)
                    .w(400.)
                    .h(100.),
                );
                ui.prepare_frame();
                moves(&ui, &offset);
                spare(&ui);
                let anchor = view.find("anchor").expect("anchor mounted");
                ui.input.focus(&ui.scene, Some(anchor));
                if with_popover {
                    open.set(true);
                    ui.prepare_frame();
                    assert!(view.find("popup").is_some());
                } else {
                    assert_eq!(ui.input.focused(), Some(anchor));
                }
                scroll_to(&ui, &offset, 200.);
                if with_popover {
                    assert!(
                        view.find("popup").is_none(),
                        "variable list kept popup on duplicate row {focused_row}"
                    );
                }
                assert!(
                    view.find("anchor").is_none(),
                    "variable list kept offscreen duplicate row {focused_row} (popover={with_popover})"
                );
                assert_ne!(
                    ui.input.focused(),
                    Some(anchor),
                    "variable list kept focus on offscreen duplicate row {focused_row}"
                );
            }
        }
    }
}

/// On a same-width structural move, offscreen rows with unique keys remain
/// retained while offscreen rows that newly collide on the same key are both
/// evicted.
#[test]
fn structural_move_keeps_unique_offscreen_rows_and_evicts_newly_duplicated_ones() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let count = ui.signal(1000usize);
    let duplicate_offscreen = ui.signal(false);
    let rows = Rows::default();
    let built = rows.clone();
    let len = count.clone();
    let dup = duplicate_offscreen.clone();
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            move || len.get(),
            move |i| {
                if dup.get() && (i == 2 || i == 3) {
                    2
                } else {
                    i
                }
            },
            move |_, k, cx| {
                built.row(k, 20., cx);
                div().id(format!("row-{k}")).w_full().h(20.)
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    spare(&ui);
    // Scroll down so rows 0..10 are offscreen inside the keep ring, rows 10..15 in view.
    scroll_to(&ui, &offset, 200.);
    assert!(view.find("row-2").is_some(), "unique row 2 stays kept");
    assert!(view.find("row-4").is_some(), "unique row 4 stays kept");

    // Structural move (`count` changes, same width) with all keys still unique.
    count.set(1001);
    ui.prepare_frame();
    assert!(view.find("row-2").is_some(), "unique row 2 survives move");
    assert!(view.find("row-4").is_some(), "unique row 4 survives move");

    // Structural move where offscreen rows 2 and 3 collide on key `2`.
    duplicate_offscreen.set(true);
    count.set(1002);
    ui.prepare_frame();
    assert!(
        view.find("row-2").is_none(),
        "colliding offscreen rows for key 2 are evicted"
    );
    assert!(
        view.find("row-4").is_some(),
        "unaffected unique row 4 stays kept"
    );
}

/// Visible duplicate-key rows count their real scene-node subtrees toward the
/// spare-row node budget (`KEPT_NODES`), evicting eligible offscreen unique
/// rows once the combined node count exceeds the budget.
#[test]
fn visible_duplicate_rows_count_toward_spare_node_budget() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 1000,
            |i| if i == 20 || i == 21 { 999 } else { i },
            |index, k, _| {
                let i = index.with_untracked(|i| *i);
                if k == 999 {
                    // Two heavy duplicate rows together exceed `KEPT_NODES` (8_000).
                    div()
                        .id(format!("dup-{i}"))
                        .w_full()
                        .h(20.)
                        .children((0..4_000).map(|_| div()))
                } else if i == 10 {
                    // Unique row outside the build ring once scrolled to row 20.
                    div()
                        .id("offscreen-unique")
                        .w_full()
                        .h(20.)
                        .children((0..200).map(|_| div()))
                } else {
                    div().w_full().h(20.)
                }
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    // Visit row 10 so `offscreen-unique` is mounted and retained in the keep ring.
    scroll_to(&ui, &offset, 200.);
    assert!(view.find("offscreen-unique").is_some());
    // Scroll to rows 20..25 (the two heavy duplicates), keeping row 10 outside
    // the build ring (15..30) but inside the keep ring (0..45).
    scroll_to(&ui, &offset, 400.);
    assert!(view.find("dup-20").is_some());
    assert!(view.find("dup-21").is_some());
    // Next pass measures the mounted duplicates' subtrees and enforces `KEPT_NODES`.
    scroll_to(&ui, &offset, 404.);
    assert!(
        view.find("offscreen-unique").is_none(),
        "heavy visible duplicate rows must count toward KEPT_NODES and evict offscreen-unique"
    );
}

/// While dragging the heavy second occurrence of a duplicate key and scrolling
/// the cheap first occurrence out of view, spare-row budgeting prices the
/// surviving heavy node by row index rather than the cheap slot-0 node.
#[test]
fn dragged_heavy_duplicate_is_budgeted_by_index_and_evicts_offscreen_row() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 1000,
            |i| if i == 20 || i == 21 { 999 } else { i },
            |index, k, _| {
                let i = index.with_untracked(|i| *i);
                if k == 999 && i == 21 {
                    button()
                        .id("heavy-dup-21")
                        .size(400., 20.)
                        .on_drag(|| 1u32)
                        .children((0..7_900).map(|_| div()))
                } else if k == 999 {
                    div().id("cheap-dup-20").w_full().h(20.)
                } else if i == 10 {
                    div()
                        .id("offscreen-unique")
                        .w_full()
                        .h(20.)
                        .children((0..200).map(|_| div()))
                } else {
                    div().w_full().h(20.)
                }
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    // Visit row 10 so `offscreen-unique` (200 nodes) is mounted in the keep ring.
    scroll_to(&ui, &offset, 200.);
    assert!(view.find("offscreen-unique").is_some());
    // Scroll to rows 20..25: cheap row 20 at y = 0..20, heavy row 21 at y = 20..40.
    scroll_to(&ui, &offset, 400.);
    assert!(view.find("cheap-dup-20").is_some());
    let heavy = view.find("heavy-dup-21").expect("heavy row 21 mounted");
    // Start dragging row 21 (y = 20..40) without another scroll pass first.
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Scroll from 400 to 420 so cheap row 20 leaves the shown range while heavy
    // row 21 remains shown: budgeting row 21 by index counts ~7,900 + 200 > 8,000
    // and evicts `offscreen-unique` immediately on this pass.
    scroll_to(&ui, &offset, 420.);
    assert_eq!(view.find("heavy-dup-21"), Some(heavy));
    assert!(
        view.find("offscreen-unique").is_none(),
        "heavy dragged duplicate must be priced by index and evict offscreen-unique"
    );
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

/// Reordering a uniquely keyed dragged row with a large mounted subtree to a
/// different visible index charges its retained subtree toward `KEPT_NODES`
/// and evicts eligible offscreen spare rows on that pass.
#[test]
fn moved_heavy_unique_dragged_row_charges_retained_subtree_and_evicts_spare() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let moved = ui.signal(false);
    let moved_in = moved.clone();
    let dragged_index = Rc::new(RefCell::new(None));
    let dragged_index_in = dragged_index.clone();
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 1000,
            move |i| {
                if moved_in.get() {
                    match i {
                        20 => 22,
                        22 => 999,
                        _ => i,
                    }
                } else if i == 20 {
                    999
                } else {
                    i
                }
            },
            move |index, k, _| {
                if k == 999 {
                    *dragged_index_in.borrow_mut() = Some(index);
                    button()
                        .id("heavy-unique")
                        .size(400., 20.)
                        .on_drag(|| 1u32)
                        .children((0..7_900).map(|_| div()))
                } else if k == 10 {
                    div()
                        .id("offscreen-unique")
                        .w_full()
                        .h(20.)
                        .children((0..200).map(|_| div()))
                } else {
                    div().w_full().h(20.)
                }
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    moves(&ui, &offset);
    // Visit row 10 so `offscreen-unique` (200 nodes) is retained in the keep ring.
    scroll_to(&ui, &offset, 200.);
    assert!(view.find("offscreen-unique").is_some());
    // Scroll to rows 20..25: `heavy-unique` mounts at index 20 (y = 0..20); on
    // this initial mount pass `heavy-unique` is not yet in `entries`, so
    // `offscreen-unique` remains retained until the next pass.
    scroll_to(&ui, &offset, 400.);
    let heavy = view.find("heavy-unique").expect("heavy row 20 mounted");
    assert!(
        view.find("offscreen-unique").is_some(),
        "offscreen-unique should still be kept before the reorder pass"
    );
    // Start dragging `heavy-unique` at row 20 without running another list pass.
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Reorder `heavy-unique` from index 20 to index 22 while dragging:
    // reconciliation reuses its mounted subtree, and budgeting must charge its
    // ~7,900 nodes on this same pass, evicting `offscreen-unique`.
    moved.set(true);
    ui.prepare_frame();
    assert_eq!(
        view.find("heavy-unique"),
        Some(heavy),
        "unique dragged row must retain its exact mounted subtree on reorder"
    );
    assert_eq!(
        dragged_index
            .borrow()
            .as_ref()
            .unwrap()
            .with_untracked(|i| *i),
        22
    );
    assert!(
        view.find("offscreen-unique").is_none(),
        "moved heavy unique dragged row must charge its retained subtree and evict offscreen-unique"
    );
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

/// A rejected duplicate key in the build ring must be skipped rather than
/// halting build-ahead for eligible unique rows farther out in the ring, and
/// spare work must stop once no buildable candidate remains.
#[test]
fn duplicate_key_in_build_ring_does_not_stall_farther_unique_spare_rows() {
    let mut ui = hosted();
    let offset = ui.signal(0.);
    let rows = Rows::default();
    let built = rows.clone();
    // 50 rows of 20px in a 100px viewport. Jumping from the top to the end
    // (offset 900) evicts rows 0..5, displays rows 45..50, and puts rows 40..45
    // in the build ring above. Row 44 builds first (key 44); row 43 collides on
    // key 44; unique rows 42, 41, 40 farther up must still build in spare time.
    ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 50,
            |i| if i == 43 { 44 } else { i },
            move |index, _, cx| {
                let i = index.with_untracked(|i| *i);
                built.row(i, 20., cx)
            },
        )
        .w(400.)
        .h(100.),
    );
    ui.prepare_frame();
    // Scroll to the end of the list so build-ahead searches upward from row 44.
    scroll_to(&ui, &offset, 900.);
    rows.take();
    spare(&ui);
    let ahead = rows.take();
    assert!(
        ahead.contains(&44),
        "nearest offscreen row built: {ahead:?}"
    );
    assert!(
        !ahead.contains(&43),
        "duplicate row colliding with kept row 44 must be skipped: {ahead:?}"
    );
    assert!(
        ahead.contains(&42) && ahead.contains(&41) && ahead.contains(&40),
        "unique rows farther up in the build ring must still build in spare time: {ahead:?}"
    );
    assert!(
        !ui.spare_work_wanted(),
        "list must stop requesting spare turns once no buildable candidate remains"
    );
    // Scrolling up to reveal row 42 must not rebuild it during the frame.
    scroll_to(&ui, &offset, 840.);
    let built_on_scroll = rows.take();
    assert!(
        !built_on_scroll.contains(&42),
        "row 42 was already built in spare time: {built_on_scroll:?}"
    );
}
