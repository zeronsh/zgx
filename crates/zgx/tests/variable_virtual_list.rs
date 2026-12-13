use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use zgx::{
    compose::prelude::*,
    input::{InputEvent, Key, Modifiers, PointerButton},
    scene::{NodeId, NodeKind},
    semantics::Role,
    widgets::Ui,
};

struct DropCount(Rc<Cell<usize>>);
impl Drop for DropCount {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

fn key(ui: &mut Ui, key: Key) {
    ui.dispatch(InputEvent::KeyDown {
        key,
        modifiers: Modifiers::default(),
        repeat: false,
    });
}

fn position(ui: &Ui) -> Option<usize> {
    ui.input.focused().and_then(|node| {
        ui.semantics
            .borrow()
            .get(node)
            .and_then(|semantic| semantic.position_in_set)
    })
}

fn row(ui: &Ui, child: NodeId) -> NodeId {
    ui.scene.borrow().parent(child).unwrap()
}

#[test]
fn heterogeneous_rows_have_prefix_geometry_and_bounded_scroll_work() {
    let mut ui = Ui::new(400., 300.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 100_000, 20.);
    heights.set_height(0, 10.).unwrap();
    heights.set_height(1, 40.).unwrap();
    heights.set_height(2, 30.).unwrap();
    let key_calls = Rc::new(Cell::new(0));
    let calls = key_calls.clone();
    let builds = Rc::new(Cell::new(0));
    let created = builds.clone();
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            1,
            move |index| {
                calls.set(calls.get() + 1);
                index
            },
            move |_, index, _| {
                created.set(created.get() + 1);
                text(index.to_string()).id(format!("row-{index}"))
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let second = row(&ui, view.find("row-1").unwrap());
    let bounds = ui.scene.borrow().bounds(second);
    assert_eq!((bounds.y, bounds.height), (10., 40.));
    assert!(builds.get() <= 6);

    // Prefix heights of rows 0..1000 total 20_020 logical pixels.
    offset.set(20_023.);
    ui.prepare_frame();
    let visible = row(&ui, view.find("row-1000").unwrap());
    assert_eq!(ui.scene.borrow().bounds(visible).y, -3.);
    assert!(view.find("row-1").is_none());
    assert!(builds.get() < 20);
    assert!(key_calls.get() < 50, "scroll must not enumerate all keys");

    ui.scene.borrow_mut().flush();
    let before = builds.get();
    offset.set(20_024.);
    ui.prepare_frame();
    let report = ui.scene.borrow_mut().flush();
    assert_eq!(builds.get(), before);
    assert_eq!(report.layout_nodes, 0);
    assert!(report.composite_nodes > 0);
    assert_eq!(heights.content_height(), 2_000_020.);
}

#[test]
fn point_changes_anchor_first_visible_row_not_overscan() {
    let mut ui = Ui::new(200., 100.);
    let offset = ui.signal(45.);
    let heights = VariableHeights::new(&ui.runtime, 20, 20.);
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            2,
            |index| index,
            |_, index, _| text(index.to_string()).id(format!("row-{index}")),
        )
        .size(200., 60.),
    );
    ui.prepare_frame();
    let anchored = view.find("row-2").unwrap();
    let wrapper = row(&ui, anchored);
    assert_eq!(ui.scene.borrow().bounds(wrapper).y, -5.);
    heights.set_height(0, 50.).unwrap();
    ui.prepare_frame();
    assert_eq!(offset.get(), 75.);
    assert_eq!(view.find("row-2"), Some(anchored));
    assert_eq!(ui.scene.borrow().bounds(wrapper).y, -5.);
    heights.set_height(0, 10.).unwrap();
    ui.prepare_frame();
    assert_eq!(offset.get(), 35.);
    assert_eq!(ui.scene.borrow().bounds(wrapper).y, -5.);

    heights.set_height(2, 3.).unwrap();
    ui.prepare_frame();
    assert_eq!(offset.get(), 33_f32.next_down());
    assert_eq!(heights.row_at(offset.get()), Some(2));
    heights.set_height(0, 15.).unwrap();
    ui.prepare_frame();
    assert_eq!(heights.row_at(offset.get()), Some(2));
    assert_eq!(offset.get(), 38_f32.next_down());

    // Explicit pixel requests win over simultaneous anchor compensation,
    // regardless of write order within a reactive batch.
    ui.runtime.batch(|| {
        heights.set_height(0, 50.).unwrap();
        offset.set(10.);
    });
    ui.prepare_frame();
    assert_eq!(offset.get(), 10.);
    ui.runtime.batch(|| {
        offset.set(70.);
        heights.set_height(0, 20.).unwrap();
    });
    ui.prepare_frame();
    assert_eq!(offset.get(), 70.);
}

#[test]
fn retained_keys_keep_local_ownership_and_receive_new_indices() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 4, 20.);
    heights.set_height(1, 35.).unwrap();
    heights.set_height(2, 25.).unwrap();
    heights.set_height(3, 30.).unwrap();
    let order = ui.signal(vec![10, 11, 12, 13]);
    let read = order.clone();
    let builds = Rc::new(Cell::new(0));
    let created = builds.clone();
    let drops = Rc::new(Cell::new(0));
    let disposed = drops.clone();
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            move |index| read.with(|keys| keys[index]),
            move |index, item, cx| {
                created.set(created.get() + 1);
                cx.retain(DropCount(disposed.clone()));
                text_signal(move || index.get().to_string()).id(format!("key-{item}"))
            },
        )
        .size(200., 120.)
        .keyboard_navigation(true),
    );
    ui.prepare_frame();
    let retained = view.find("key-10").unwrap();
    let focused_row = row(&ui, retained);
    ui.input.focus(&ui.scene, Some(focused_row));
    ui.runtime.batch(|| {
        order.set(vec![11, 10, 12, 13]);
        // Heights belong to indices: the caller explicitly reorders them.
        heights.set_height(0, 35.).unwrap();
        heights.set_height(1, 20.).unwrap();
    });
    ui.prepare_frame();
    assert_eq!(view.find("key-10"), Some(retained));
    assert_eq!(ui.input.focused(), Some(focused_row));
    assert_eq!(position(&ui), Some(2));
    match ui.scene.borrow().kind(retained) {
        NodeKind::Text { text, .. } => assert_eq!(text.as_ref(), "1"),
        _ => panic!("expected retained text node"),
    }
    assert_eq!(ui.scene.borrow().bounds(focused_row).height, 20.);
    assert_eq!(builds.get(), 4);
    assert_eq!(drops.get(), 0);
    view.unmount();
    assert_eq!(drops.get(), builds.get());
    assert!(!ui.input.has_listeners(focused_row));
    let before = builds.get();
    heights.set_height(0, 99.).unwrap();
    heights.resize(2).unwrap();
    offset.set(1000.);
    order.set(vec![11, 10]);
    assert_eq!(builds.get(), before);
    assert_eq!(
        offset.get(),
        1000.,
        "disposed bindings must not clamp input"
    );
}

#[test]
fn keyboard_pages_use_pixel_prefixes_and_tall_rows_still_make_progress() {
    let mut ui = Ui::new(200., 120.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 6, 20.);
    for (index, height) in [10., 70., 20., 50., 15., 35.].into_iter().enumerate() {
        heights.set_height(index, height).unwrap();
    }
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            |index| index,
            |_, index, _| text(index.to_string()),
        )
        .size(200., 80.)
        .keyboard_navigation(true),
    );
    ui.prepare_frame();
    ui.input.focus(&ui.scene, Some(view.node()));
    key(&mut ui, Key::ArrowDown);
    assert_eq!(position(&ui), Some(1));
    // Rows 10, 70, 20, 50, 15 and 35 high in 80: Page Down goes to the
    // last row showing whole (the second), then a page on, the row it is on
    // at the view's top: the third (the second alone shows whole from 10),
    // then the fourth (from 80, the third and fourth do). Page Up from it
    // goes to the first row showing whole, the third.
    key(&mut ui, Key::PageDown);
    assert_eq!(position(&ui), Some(2));
    assert_eq!(offset.get(), 0.);
    key(&mut ui, Key::PageDown);
    assert_eq!(position(&ui), Some(3));
    assert_eq!(offset.get(), 20.);
    key(&mut ui, Key::PageDown);
    assert_eq!(position(&ui), Some(4));
    key(&mut ui, Key::PageUp);
    assert_eq!(position(&ui), Some(3));
    key(&mut ui, Key::End);
    assert_eq!(position(&ui), Some(6));
    assert_eq!(offset.get(), 120.);
    key(&mut ui, Key::Home);
    assert_eq!(position(&ui), Some(1));
    assert_eq!(offset.get(), 0.);

    heights.set_height(0, 200.).unwrap();
    ui.prepare_frame();
    key(&mut ui, Key::PageDown);
    assert_eq!(
        position(&ui),
        Some(2),
        "oversized rows must not trap PageDown"
    );
    key(&mut ui, Key::PageUp);
    assert_eq!(position(&ui), Some(1));
    assert_eq!(offset.get(), 0.);
}

#[test]
fn scrollbar_tracks_updated_extent_and_resize_clamps_and_hides() {
    let mut ui = Ui::new(240., 120.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 4, 20.);
    for (index, height) in [30., 50., 20., 100.].into_iter().enumerate() {
        heights.set_height(index, height).unwrap();
    }
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            |index| index,
            |_, index, _| text(index.to_string()),
        )
        .size(200., 80.)
        .scrollbar(true),
    );
    ui.prepare_frame();
    let bar = ui
        .semantics
        .borrow()
        .iter()
        .find(|(_, semantic)| semantic.role == Role::ScrollBar)
        .unwrap()
        .0;
    assert_eq!(ui.semantics.borrow().get(bar).unwrap().max, Some(120.));
    ui.input
        .dispatch_to(&ui.scene, bar, InputEvent::SetNumericValue(80.));
    assert_eq!(offset.get(), 80.);
    heights.set_height(0, 50.).unwrap();
    ui.prepare_frame();
    assert_eq!(offset.get(), 100.);
    assert_eq!(ui.semantics.borrow().get(bar).unwrap().max, Some(140.));
    assert_eq!(
        ui.semantics.borrow().get(bar).unwrap().numeric_value,
        Some(100.)
    );
    heights.resize(2).unwrap();
    ui.prepare_frame();
    assert_eq!(offset.get(), 20.);
    ui.input.focus(&ui.scene, Some(bar));
    heights.resize(1).unwrap();
    ui.prepare_frame();
    assert_eq!(offset.get(), 0.);
    assert!(ui.semantics.borrow().get(bar).is_none());
    assert_ne!(ui.input.focused(), Some(bar));
    heights.resize(0).unwrap();
    ui.prepare_frame();
    assert!(heights.is_empty());
    assert_eq!(offset.get(), 0.);
    assert!(view.is_mounted());
}

#[test]
fn failed_row_constructor_rolls_back_partial_rows_and_can_recover() {
    let mut ui = Ui::new(200., 100.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 100, 20.);
    let fail = Rc::new(Cell::new(true));
    let should_fail = fail.clone();
    let drops = Rc::new(Cell::new(0));
    let disposed = drops.clone();
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights,
            0,
            |index| index,
            move |_, item, cx| {
                assert!(!(item == 3 && should_fail.get()), "row construction failed");
                cx.retain(DropCount(disposed.clone()));
                text(item.to_string()).id(format!("row-{item}"))
            },
        )
        .size(200., 40.),
    );
    ui.prepare_frame();
    let original = view.find("row-0").unwrap();
    let nodes = ui.scene.borrow().len();
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| offset.set(40.)));
    assert!(failed.is_err());
    assert_eq!(view.find("row-0"), Some(original));
    assert!(view.find("row-2").is_none());
    assert_eq!(ui.scene.borrow().len(), nodes);
    assert_eq!(drops.get(), 1, "partial row ownership must be disposed");
    fail.set(false);
    offset.set(0.);
    ui.dispatch(InputEvent::Scroll {
        x: 10.,
        y: 10.,
        delta_x: 0.,
        delta_y: 20.,
    });
    assert_eq!(offset.get(), 20.);
    assert!(view.find("row-2").is_some());
}

#[test]
fn duplicate_visible_keys_preserve_existing_rows_and_ownership() {
    let mut ui = Ui::new(200., 100.);
    let heights = VariableHeights::new(&ui.runtime, 3, 20.);
    let order = ui.signal(vec![10, 11, 12]);
    let read = order.clone();
    let drops = Rc::new(Cell::new(0));
    let disposed = drops.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights,
            0,
            move |index| read.with(|keys| keys[index]),
            move |index, item, cx| {
                cx.retain(DropCount(disposed.clone()));
                text_signal(move || format!("{item}@{}", index.get())).id(format!("key-{item}"))
            },
        )
        .size(200., 60.)
        .keyboard_navigation(true),
    );
    ui.prepare_frame();
    let retained = view.find("key-10").unwrap();
    let focused = row(&ui, retained);
    ui.input.focus(&ui.scene, Some(focused));
    let node_count = ui.scene.borrow().len();
    let effect_count = ui.runtime.effect_count();
    // Repeated keys disambiguate cleanly without panicking: the first
    // occurrence retains its node and focus, the second mounts its own row,
    // and the removed key is disposed cleanly.
    order.set(vec![10, 10, 12]);
    ui.prepare_frame();
    assert_eq!(view.find("key-10"), Some(retained));
    assert!(view.find("key-11").is_none());
    assert_eq!(ui.input.focused(), Some(focused));
    assert_eq!(ui.scene.borrow().len(), node_count);
    assert_eq!(ui.runtime.effect_count(), effect_count);
    assert_eq!(drops.get(), 1);
    order.set(vec![11, 10, 12]);
    ui.prepare_frame();
    assert_eq!(view.find("key-10"), Some(retained));
    assert_eq!(position(&ui), Some(2));
    assert_eq!(drops.get(), 2);
    view.unmount();
    assert_eq!(drops.get(), 5);
}

#[test]
fn interactive_descendants_keep_editor_and_button_keyboard_behavior() {
    let mut ui = Ui::new(240., 180.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 100, 25.);
    heights.set_height(0, 40.).unwrap();
    heights.set_height(1, 55.).unwrap();
    let value = ui.signal("abc".to_string());
    let editor = value.clone();
    let calls = ui.signal(0);
    let clicked = calls.clone();
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            |index| index,
            move |_, index, _| match index {
                0 => text_input("Editor", editor.clone())
                    .size(180., 40.)
                    .id("editor"),
                1 => {
                    let clicked = clicked.clone();
                    button()
                        .size(180., 55.)
                        .id("button")
                        .child(text("Run"))
                        .on_click(move || {
                            clicked.set(clicked.get() + 1);
                        })
                }
                _ => text(index.to_string()),
            },
        )
        .size(200., 130.)
        .keyboard_navigation(true),
    );
    ui.prepare_frame();
    ui.input.focus(&ui.scene, view.find("editor"));
    // To the line's start: ⌘← on macOS, where Home scrolls instead.
    ui.dispatch(InputEvent::KeyDown {
        key: if cfg!(target_os = "macos") {
            Key::ArrowLeft
        } else {
            Key::Home
        },
        modifiers: Modifiers {
            meta: cfg!(target_os = "macos"),
            ..Modifiers::default()
        },
        repeat: false,
    });
    ui.dispatch(InputEvent::Text("x".into()));
    assert_eq!(value.get(), "xabc");
    for input in [Key::ArrowDown, Key::PageDown, Key::End] {
        key(&mut ui, input);
        assert_eq!(ui.input.focused(), view.find("editor"));
        assert_eq!(offset.get(), 0.);
    }
    ui.input.focus(&ui.scene, view.find("button"));
    for input in [Key::Home, Key::End, Key::PageDown] {
        key(&mut ui, input);
        assert_eq!(ui.input.focused(), view.find("button"));
        assert_eq!(offset.get(), 0.);
    }
    key(&mut ui, Key::Enter);
    ui.dispatch(InputEvent::KeyUp {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    });
    assert_eq!(calls.get(), 1);
    assert_eq!(ui.input.focused(), view.find("button"));
    heights.set_height(0, 60.).unwrap();
    ui.prepare_frame();
    assert_eq!(ui.input.focused(), view.find("button"));
    assert_eq!(offset.get(), 0.);
}

#[test]
fn empty_model_can_grow_and_empty_again_without_leaking_row_subscriptions() {
    let mut ui = Ui::new(200., 100.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 0, 20.);
    let builds = Rc::new(Cell::new(0));
    let created = builds.clone();
    let drops = Rc::new(Cell::new(0));
    let disposed = drops.clone();
    let effects_before_mount = ui.runtime.effect_count();
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            |index| index,
            move |index, item, cx| {
                created.set(created.get() + 1);
                cx.retain(DropCount(disposed.clone()));
                text_signal(move || index.get().to_string()).id(format!("row-{item}"))
            },
        )
        .size(200., 60.)
        .keyboard_navigation(true),
    );
    ui.prepare_frame();
    ui.input.focus(&ui.scene, Some(view.node()));
    key(&mut ui, Key::End);
    assert_eq!(ui.input.focused(), Some(view.node()));
    assert_eq!(builds.get(), 0);
    assert_eq!(
        ui.semantics.borrow().get(view.node()).unwrap().size_of_set,
        Some(0)
    );
    let empty_effects = ui.runtime.effect_count();
    heights.resize(3).unwrap();
    ui.prepare_frame();
    assert_eq!(builds.get(), 3);
    key(&mut ui, Key::ArrowDown);
    let removed = ui.input.focused().unwrap();
    assert_eq!(position(&ui), Some(1));
    heights.resize(0).unwrap();
    ui.prepare_frame();
    assert_eq!(drops.get(), 3);
    assert_eq!(ui.input.focused(), Some(view.node()));
    assert!(!ui.input.has_listeners(removed));
    assert_eq!(ui.runtime.effect_count(), empty_effects);
    assert_eq!(
        ui.semantics.borrow().get(view.node()).unwrap().size_of_set,
        Some(0)
    );
    heights.resize(2).unwrap();
    ui.prepare_frame();
    assert_eq!(builds.get(), 5);
    assert_eq!(heights.row_height(0), Some(20.));
    view.unmount();
    assert_eq!(drops.get(), builds.get());
    assert_eq!(ui.runtime.effect_count(), effects_before_mount);
    heights.set_height(0, 90.).unwrap();
    heights.resize(0).unwrap();
    heights.resize(10).unwrap();
    offset.set(999.);
    assert_eq!(offset.get(), 999.);
    assert_eq!(builds.get(), 5);
}

#[test]
fn invalid_and_equal_height_writes_do_not_notify_reactive_consumers() {
    let ui = Ui::new(200., 100.);
    let heights = VariableHeights::new(&ui.runtime, 3, 20.);
    let observed = heights.clone();
    let notifications = Rc::new(Cell::new(0));
    let count = notifications.clone();
    let effect = ui.runtime.effect(move || {
        let _ = (
            observed.len(),
            observed.is_empty(),
            observed.row_height(0),
            observed.row_offset(1),
            observed.content_height(),
            observed.row_at(0.),
        );
        count.set(count.get() + 1);
    });
    assert_eq!(notifications.get(), 1);
    assert!(!heights.set_height(1, 20.).unwrap());
    assert!(!heights.resize(3).unwrap());
    for invalid in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(heights.set_height(1, invalid).is_err());
    }
    assert!(heights.set_height(3, 20.).is_err());
    assert!(heights.resize(usize::MAX).is_err());
    assert_eq!(notifications.get(), 1);
    assert_eq!(heights.len(), 3);
    assert_eq!(heights.row_height(1), Some(20.));
    assert_eq!(heights.content_height(), 60.);
    assert!(heights.set_height(1, 30.).unwrap());
    assert_eq!(notifications.get(), 2);
    ui.runtime.batch(|| {
        heights.set_height(0, 40.).unwrap();
        heights.resize(4).unwrap();
    });
    assert_eq!(notifications.get(), 3);
    drop(effect);
    heights.resize(0).unwrap();
    assert_eq!(notifications.get(), 3);
}

#[test]
fn explicit_scroll_request_from_key_callback_is_not_overwritten() {
    let mut ui = Ui::new(200., 100.);
    let offset = ui.signal(0.);
    let request = offset.clone();
    let sent = Rc::new(Cell::new(false));
    let write_once = sent.clone();
    let heights = VariableHeights::new(&ui.runtime, 100, 20.);
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights,
            0,
            move |index| {
                if !write_once.replace(true) {
                    request.set(200.);
                }
                index
            },
            |_, index, _| text(index.to_string()).id(format!("row-{index}")),
        )
        .size(200., 40.),
    );
    ui.prepare_frame();
    assert!(sent.get());
    assert_eq!(offset.get(), 200.);
    assert!(view.find("row-10").is_some());
    assert!(view.find("row-0").is_none());
}

/// An end-anchored list's offset once it holds ten 20-point rows in a
/// 60-point view: `initial` rows first, cleared first or not, measured or
/// with known heights, anchored at its end or not.
fn grown(initial: usize, clear_first: bool, measured: bool, end: bool) -> f32 {
    let mut ui = Ui::new(200., 100.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, initial, 20.);
    let heights = if end { heights.anchor_end() } else { heights };
    let list = if measured {
        measured_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            |i| i,
            |_, _, _| div().h(20.),
        )
    } else {
        variable_virtual_list(
            offset.clone(),
            heights.clone(),
            0,
            |i| i,
            |_, _, _| div().h(20.),
        )
    };
    let _view = ui.mount(list.size(160., 60.));
    ui.try_prepare_frame().unwrap();
    if clear_first {
        heights.resize(0).unwrap();
        ui.try_prepare_frame().unwrap();
    }
    assert_eq!(offset.get(), 0.);
    heights.resize(10).unwrap();
    ui.try_prepare_frame().unwrap();
    offset.get()
}
/// A chat transcript empty at first, or cleared and filled again, sticks
/// to its last rows as they come: an empty list stays at its end.
#[test]
fn an_end_anchored_list_follows_its_first_rows_after_being_empty() {
    assert_eq!(grown(0, false, false, true), 140.);
    assert_eq!(grown(1, true, false, true), 140.);
    assert_eq!(grown(0, false, true, true), 140.);
    assert_eq!(grown(1, true, true, true), 140.);
    // As before: one with rows follows, one not anchored stays at its top.
    assert_eq!(grown(1, false, false, true), 140.);
    assert_eq!(grown(1, false, true, true), 140.);
    assert_eq!(grown(0, false, false, false), 0.);
}

/// Rows thin from the start, folded away, are never built: a thousand under
/// a hundredth of a point build none, only the rows that show.
#[test]
fn rows_folded_to_nothing_are_never_built() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 1000, 20.);
    heights
        .replace((0..1000).map(|i| if i < 3 { 20. } else { 0.001 }))
        .unwrap();
    let builds = Rc::new(Cell::new(0));
    let created = builds.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights.clone(),
            0,
            |index| index,
            move |_, index, _| {
                created.set(created.get() + 1);
                text(index.to_string())
            },
        )
        .size(200., 120.),
    );
    ui.prepare_frame();
    assert_eq!(builds.get(), 3, "folded away, never built");
    view.unmount();
}

/// Starting a drag on a row that shares its key with folded thin rows keeps
/// only the dragged occurrence mounted and never builds the folded duplicates.
#[test]
fn dragging_duplicate_row_does_not_mount_folded_duplicate_siblings() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 500, 20.);
    heights
        .replace((0..500).map(|i| if i == 0 { 20. } else { 0.001 }))
        .unwrap();
    let builds = Rc::new(Cell::new(0));
    let created = builds.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights.clone(),
            0,
            |_| "dup",
            move |_, _, _| {
                created.set(created.get() + 1);
                button()
                    .id("dragged")
                    .size(200., 20.)
                    .on_drag(|| 1u32)
                    .child(text("drag"))
            },
        )
        .size(200., 120.),
    );
    ui.prepare_frame();
    assert_eq!(builds.get(), 1);
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    let dragged = view.find("dragged").expect("dragged row mounted");
    // Folding the dragged row away keeps the dragged node without building any
    // of the 499 folded duplicate siblings.
    heights.set_height(0, 0.001).unwrap();
    ui.prepare_frame();
    assert_eq!(
        view.find("dragged"),
        Some(dragged),
        "dragged row node must stay mounted while folded"
    );
    assert_eq!(
        builds.get(),
        1,
        "folded duplicate siblings must stay unmounted during drag"
    );
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

/// Folding or unfolding an earlier duplicate row while dragging a later
/// duplicate preserves the dragged row's exact mounted node and local identity.
#[test]
fn folding_and_unfolding_earlier_duplicate_preserves_dragged_row_node() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let builds = Rc::new(Cell::new(0usize));
    let created = builds.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights.clone(),
            0,
            |_| "dup",
            move |_, _, _| {
                let id = created.get();
                created.set(id + 1);
                button()
                    .id(format!("drag-row-{id}"))
                    .size(200., 20.)
                    .on_drag(|| 1u32)
                    .child(text(format!("row-{id}")))
            },
        )
        .size(200., 120.),
    );
    ui.prepare_frame();
    assert_eq!(builds.get(), 2);
    let dragged = view.find("drag-row-1").expect("second duplicate mounted");
    // Start dragging the second duplicate row (y = 20..40).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Folding the earlier duplicate drops occurrence 0 and renumbers the
    // dragged row from occurrence 1 to 0, while preserving its exact node.
    heights.set_height(0, 0.001).unwrap();
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    assert_eq!(
        view.find("drag-row-1"),
        Some(dragged),
        "dragged duplicate node must survive folding an earlier duplicate"
    );
    assert!(
        ui.scene.borrow().contains(dragged),
        "dragged duplicate node must remain live in the scene"
    );
    assert!(
        view.find("drag-row-0").is_none(),
        "folded earlier duplicate must be removed"
    );
    assert_eq!(builds.get(), 2);
    // Folding the dragged row itself while the earlier duplicate stays folded
    // still keeps only the dragged node mounted.
    heights.set_height(1, 0.001).unwrap();
    ui.prepare_frame();
    assert_eq!(view.find("drag-row-1"), Some(dragged));
    assert_eq!(builds.get(), 2);
    // Unfolding both rows via `replace` clears `thin` and shifts the dragged
    // row from occurrence 0 back to occurrence 1 while keeping the same node.
    heights.replace([20., 20.]).unwrap();
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    assert_eq!(
        view.find("drag-row-1"),
        Some(dragged),
        "dragged duplicate node must survive unfolding an earlier duplicate"
    );
    assert!(
        view.find("drag-row-2").is_some(),
        "unfolded earlier duplicate should mount as a fresh row"
    );
    assert_eq!(builds.get(), 3);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

/// Scrolling a dragged row out of range while an earlier folded row with the
/// same key scrolls into range must not mount the folded duplicate or retarget
/// the dragged node's live index onto it.
#[test]
fn scrolling_dragged_row_out_of_range_does_not_retarget_folded_duplicate() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(160.001);
    let heights = VariableHeights::new(&ui.runtime, 20, 20.);
    heights
        .replace((0..20).map(|i| if i == 5 { 0.001 } else { 20. }))
        .unwrap();
    let built = Rc::new(RefCell::new(Vec::new()));
    let built_in = built.clone();
    let dragged_index = Rc::new(RefCell::new(None));
    let dragged_index_in = dragged_index.clone();
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights,
            0,
            |i| if i == 5 || i == 10 { 1000 } else { i },
            move |index, key, _| {
                let current = index.with_untracked(|i| *i);
                built_in.borrow_mut().push(current);
                if key == 1000 {
                    *dragged_index_in.borrow_mut() = Some(index);
                    button()
                        .id("dup-node")
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .child(text("dup"))
                } else {
                    div().size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    assert!(view.find("dup-node").is_some(), "row 10 mounted in view");
    assert!(!built.borrow().contains(&5), "folded row 5 not built");
    let live_index = dragged_index
        .borrow()
        .clone()
        .expect("dragged row index signal captured");
    assert_eq!(live_index.with_untracked(|i| *i), 10);
    // Start dragging row 10 (y = 20..40 in the viewport).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Scroll upward so folded row 5 (y = 100..100.001) enters the viewport
    // while row 10 (y = 180.001..200.001) leaves it.
    offset.set(40.);
    ui.prepare_frame();
    assert_eq!(
        live_index.with_untracked(|i| *i),
        10,
        "dragged node's live index must not be retargeted to folded row 5"
    );
    assert!(
        view.find("dup-node").is_none(),
        "folded duplicate row 5 must stay unmounted"
    );
    assert!(
        !built.borrow().contains(&5),
        "folded duplicate row 5 must never be built"
    );
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

/// Scrolling a dragged row out of range while an ordinary-height duplicate
/// enters range retires the dragged node without rewriting its live index and
/// mounts the in-range duplicate as a separate node. A uniquely keyed row that
/// actually moves during a drag still reuses its node and updates its index.
#[test]
fn scrolling_dragged_row_out_of_range_does_not_rebind_ordinary_height_duplicate() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(180.);
    let heights = VariableHeights::new(&ui.runtime, 20, 20.);
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            heights,
            0,
            |i| if i == 5 || i == 10 { 1000 } else { i },
            move |index, key, _| {
                if key == 1000 {
                    let seq = mounted_in.borrow().len();
                    mounted_in.borrow_mut().push(index);
                    button()
                        .id(format!("dup-{seq}"))
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .child(text("dup"))
                } else {
                    div().size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row10_node = view.find("dup-0").expect("row 10 mounted");
    let row10_index = mounted.borrow()[0].clone();
    assert_eq!(row10_index.with_untracked(|i| *i), 10);
    // Start dragging row 10 (y = 20..40 when offset = 180).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Scroll upward so ordinary-height row 5 (y = 100..120) enters view while
    // row 10 (y = 200..220) scrolls out of view.
    offset.set(40.);
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    assert_eq!(
        row10_index.with_untracked(|i| *i),
        10,
        "retired drag source must keep its original live index"
    );
    assert!(
        !ui.scene.borrow().contains(row10_node),
        "scrolled-out drag source node must be retired rather than rebound"
    );
    let row5_node = view
        .find("dup-1")
        .expect("in-range duplicate row 5 must mount separately");
    assert_ne!(row5_node, row10_node);
    assert_eq!(mounted.borrow()[1].with_untracked(|i| *i), 5);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    view.unmount();

    // A uniquely keyed row that actually moves during a drag still keeps its
    // node and updates its live index.
    let offset = ui.signal(180.);
    let moved_heights = VariableHeights::new(&ui.runtime, 20, 20.);
    let keys = ui.signal((0..20usize).collect::<Vec<_>>());
    let keys_for_lookup = keys.clone();
    let moved_index = Rc::new(RefCell::new(None));
    let moved_index_in = moved_index.clone();
    let moved_view = ui.mount(
        variable_virtual_list(
            offset.clone(),
            moved_heights,
            0,
            move |i| keys_for_lookup.with(|list| list[i]),
            move |index, key, _| {
                if key == 10 {
                    *moved_index_in.borrow_mut() = Some(index);
                    button()
                        .id("moved-10")
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .child(text("moved"))
                } else {
                    div().size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let moved_node = moved_view.find("moved-10").expect("row 10 mounted");
    let moved_live = moved_index.borrow().clone().expect("index captured");
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Move unique key 10 from index 10 to index 5 and scroll up to show index 5.
    ui.runtime.batch(|| {
        keys.update(|list| list.swap(5, 10));
        offset.set(40.);
    });
    ui.prepare_frame();
    assert_eq!(
        moved_view.find("moved-10"),
        Some(moved_node),
        "uniquely keyed moved row must keep its dragged node"
    );
    assert_eq!(moved_live.with_untracked(|i| *i), 5);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    moved_view.unmount();
}

/// Replacing the first of two visible duplicates during a drag retires the
/// dragged row without retargeting its index and preserves the surviving
/// duplicate's mounted node and local ownership.
#[test]
fn replacing_first_of_two_visible_duplicates_retires_drag_and_preserves_survivor() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let keys = ui.signal(vec!["dup", "dup"]);
    let read_keys = keys.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let drops = [Rc::new(Cell::new(0usize)), Rc::new(Cell::new(0usize))];
    let drops_in = drops.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights,
            0,
            move |i| read_keys.with(|list| list[i]),
            move |index, key, cx| {
                if key == "dup" {
                    let seq = mounted_in.borrow().len();
                    mounted_in.borrow_mut().push(index);
                    if let Some(counter) = drops_in.get(seq) {
                        cx.retain(DropCount(counter.clone()));
                    }
                    button()
                        .id(format!("dup-{seq}"))
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .child(text(format!("dup-{seq}")))
                } else {
                    div().id("other-row").size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let first_node = view.find("dup-0").expect("first duplicate mounted");
    let second_node = view.find("dup-1").expect("second duplicate mounted");
    let first_index = mounted.borrow()[0].clone();
    let second_index = mounted.borrow()[1].clone();
    // Start dragging the first duplicate (y = 0..20).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Replace only the first row so [dup, dup] becomes [other, dup].
    keys.set(vec!["other", "dup"]);
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    assert!(
        !ui.scene.borrow().contains(first_node),
        "replaced drag source must be retired"
    );
    assert_eq!(drops[0].get(), 1, "replaced drag source must be dropped");
    assert_eq!(
        first_index.with_untracked(|i| *i),
        0,
        "retired drag source index must not be rewritten to survivor's index"
    );
    assert_eq!(
        view.find("dup-1"),
        Some(second_node),
        "surviving duplicate must keep its exact mounted node"
    );
    assert_eq!(
        drops[1].get(),
        0,
        "surviving duplicate's local state must not be dropped"
    );
    assert_eq!(second_index.with_untracked(|i| *i), 1);
    assert!(view.find("other-row").is_some());
    assert_eq!(mounted.borrow().len(), 2, "survivor must not be rebuilt");
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    view.unmount();
    assert_eq!(drops[1].get(), 1);
}

/// Remembering duplicate-key ambiguity across the lifetime of a drag prevents
/// the variable list's thin-row fallback from mounting a folded sibling after
/// that sibling unmounts and the dragged row's key is later replaced.
#[test]
fn drag_remembers_duplicate_ambiguity_after_folded_sibling_unmounts() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let keys = ui.signal(vec!["dup", "dup"]);
    let read_keys = keys.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let second_drops = Rc::new(Cell::new(0usize));
    let drops_in = second_drops.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights.clone(),
            0,
            move |i| read_keys.with(|list| list[i]),
            move |index, key, cx| {
                if key == "dup" {
                    let seq = mounted_in.borrow().len();
                    let initial = index.with_untracked(|i| *i);
                    mounted_in.borrow_mut().push(index);
                    if initial == 1 {
                        cx.retain(DropCount(drops_in.clone()));
                    }
                    button()
                        .id(format!("dup-{seq}"))
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .child(text("dup"))
                } else {
                    div().id("other-row").size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let second_node = view.find("dup-1").expect("second duplicate mounted");
    let second_index = mounted.borrow()[1].clone();
    // Start dragging the second duplicate (y = 20..40).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Fold row 0 so row 1 collapses to occurrence 0 while keeping its node.
    heights.set_height(0, 0.001).unwrap();
    ui.prepare_frame();
    assert_eq!(view.find("dup-1"), Some(second_node));
    assert_eq!(second_drops.get(), 0);
    // Replace row 1's key while row 0 stays folded: folded row 0 must NOT be
    // retained by the thin-row fallback and row 1 must retire with index 1.
    keys.set(vec!["dup", "other"]);
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    assert!(!ui.scene.borrow().contains(second_node));
    assert_eq!(second_drops.get(), 1);
    assert_eq!(second_index.with_untracked(|i| *i), 1);
    assert!(view.find("dup-0").is_none());
    assert!(view.find("dup-2").is_none());
    assert_eq!(
        mounted.borrow().len(),
        2,
        "folded sibling must not be built"
    );
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

/// Replacing the first of two visible duplicates synchronously inside an
/// `on_drop` callback still sees the ending drag session, retiring the dragged
/// node with its original index (delivered to `on_drag_end`) and preserving
/// the surviving duplicate's mounted node.
#[test]
fn drop_callback_replacing_first_duplicate_retires_drag_and_preserves_survivor() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let keys = ui.signal(vec!["dup", "dup"]);
    let read_keys = keys.clone();
    let drop_keys = keys.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let end_seen_index = Rc::new(Cell::new(None::<usize>));
    let end_seen_in = end_seen_index.clone();
    let drops = [Rc::new(Cell::new(0usize)), Rc::new(Cell::new(0usize))];
    let drops_in = drops.clone();
    let view = ui.mount(
        column()
            .size(200., 160.)
            .child(
                variable_virtual_list(
                    ui.signal(0.),
                    heights,
                    0,
                    move |i| read_keys.with(|list| list[i]),
                    move |index, key, cx| {
                        if key == "dup" {
                            let seq = mounted_in.borrow().len();
                            mounted_in.borrow_mut().push(index.clone());
                            if let Some(counter) = drops_in.get(seq) {
                                cx.retain(DropCount(counter.clone()));
                            }
                            let end_index = index.clone();
                            let end_seen = end_seen_in.clone();
                            button()
                                .id(format!("dup-{seq}"))
                                .size(200., 20.)
                                .on_drag(|| 1u32)
                                .on_drag_end(move |_: &u32, accepted| {
                                    assert!(accepted);
                                    if seq == 0 {
                                        end_seen.set(Some(end_index.with_untracked(|i| *i)));
                                    }
                                })
                                .child(text(format!("dup-{seq}")))
                        } else {
                            div().id("other-row").size(200., 20.)
                        }
                    },
                )
                .size(200., 80.),
            )
            .child(
                div()
                    .id("drop-zone")
                    .size(200., 60.)
                    .on_drop(move |_: &u32, _| {
                        drop_keys.set(vec!["other", "dup"]);
                    }),
            ),
    );
    ui.prepare_frame();
    let first_node = view.find("dup-0").expect("first duplicate mounted");
    let second_node = view.find("dup-1").expect("second duplicate mounted");
    let first_index = mounted.borrow()[0].clone();
    let second_index = mounted.borrow()[1].clone();
    // Start dragging row 0 (y = 0..20) and move over the drop zone (y = 80..140).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 110. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Dropping synchronously replaces [dup, dup] with [other, dup] before End.
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 110.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert!(
        !ui.scene.borrow().contains(first_node),
        "replaced drag source must be retired during drop"
    );
    assert_eq!(drops[0].get(), 1);
    assert_eq!(
        first_index.with_untracked(|i| *i),
        0,
        "dragged source index must not be rebound to survivor during drop"
    );
    assert_eq!(
        end_seen_index.get(),
        Some(0),
        "on_drag_end must see the original dragged row index"
    );
    assert_eq!(
        view.find("dup-1"),
        Some(second_node),
        "surviving duplicate must keep its exact mounted node"
    );
    assert_eq!(drops[1].get(), 0);
    assert_eq!(second_index.with_untracked(|i| *i), 1);
    view.unmount();
    assert_eq!(drops[1].get(), 1);
}

/// Folding a dragged row below `THINNEST_ROW` inside `on_drag_end` keeps the
/// row alive while callbacks run and unmounts it automatically once the drag
/// session finishes, without requiring another scroll or data write.
#[test]
fn folding_dragged_row_in_on_drag_end_unmounts_after_drag_finishes() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let fold_heights = heights.clone();
    let drops = Rc::new(Cell::new(0usize));
    let drops_in = drops.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights,
            0,
            |i| i,
            move |_, i, cx| {
                if i == 0 {
                    cx.retain(DropCount(drops_in.clone()));
                    let fold = fold_heights.clone();
                    button()
                        .id("drag-0")
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .on_drag_end(move |_: &u32, _| {
                            fold.set_height(0, 0.001).unwrap();
                        })
                        .child(text("drag-0"))
                } else {
                    div().id("row-1").size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0 = view.find("drag-0").expect("row 0 mounted");
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Releasing ends the drag; `on_drag_end` folds row 0 to 0.001. Without any
    // further scroll or data write, row 0 must unmount once the session clears.
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert!(
        view.find("drag-0").is_none(),
        "folded drag source must unmount once the drag session finishes"
    );
    assert!(!ui.scene.borrow().contains(row0));
    assert_eq!(drops.get(), 1);
    view.unmount();
}

/// Folding the first of two visible duplicate rows during a drag keeps both
/// mounted while the drag is active, then retires the folded source on release
/// while promoting the surviving duplicate's original mounted node to slot 0.
#[test]
fn folding_first_duplicate_during_drag_retires_source_and_preserves_survivor_on_release() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 3, 20.);
    let drops = [Rc::new(Cell::new(0usize)), Rc::new(Cell::new(0usize))];
    let drops_in = drops.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights.clone(),
            0,
            |i| if i <= 1 { 1000 } else { i },
            move |index, key, cx| {
                if key == 1000 {
                    let seq = mounted_in.borrow().len();
                    mounted_in.borrow_mut().push(index);
                    cx.retain(DropCount(drops_in[seq].clone()));
                    button()
                        .id(format!("dup-{seq}"))
                        .size(200., 20.)
                        .on_drag(move || seq as u32)
                        .child(text(format!("dup-{seq}")))
                } else {
                    div().id(format!("row-{key}")).size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0 = view.find("dup-0").expect("duplicate 0 mounted");
    let row1 = view.find("dup-1").expect("duplicate 1 mounted");
    let row1_index = mounted.borrow()[1].clone();

    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());

    // Fold the dragged first duplicate below THINNEST_ROW while leaving the
    // second duplicate visible.
    heights.set_height(0, 0.001).unwrap();
    ui.prepare_frame();
    assert_eq!(view.find("dup-0"), Some(row0));
    assert_eq!(view.find("dup-1"), Some(row1));
    assert_eq!(drops[0].get(), 0);
    assert_eq!(drops[1].get(), 0);

    // Releasing without scrolling or writing heights/keys must retire dup-0
    // and keep dup-1's exact mounted node and local state intact.
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert!(
        view.find("dup-0").is_none(),
        "folded drag source must unmount on release"
    );
    assert!(!ui.scene.borrow().contains(row0));
    assert_eq!(drops[0].get(), 1);
    assert_eq!(
        view.find("dup-1"),
        Some(row1),
        "surviving duplicate must keep its exact mounted node"
    );
    assert_eq!(drops[1].get(), 0);
    assert_eq!(row1_index.with_untracked(|i| *i), 1);

    view.unmount();
    assert_eq!(drops[1].get(), 1);
}

/// If a drag's End callback panics while a folded source row is awaiting
/// session-end cleanup, reactive effects stay out of the unwind and the next
/// `prepare_frame` unmounts the folded row without another model write.
#[test]
fn panicking_on_drag_end_defers_folded_row_unmount_until_next_frame() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let drops = Rc::new(Cell::new(0usize));
    let drops_in = drops.clone();
    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights.clone(),
            0,
            |i| i,
            move |_, i, cx| {
                if i == 0 {
                    cx.retain(DropCount(drops_in.clone()));
                    button()
                        .id("drag-0")
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .on_drag_end(|_: &u32, _| {
                            panic!("simulated panic in on_drag_end");
                        })
                        .child(text("drag-0"))
                } else {
                    div().id("row-1").size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0 = view.find("drag-0").expect("row 0 mounted");

    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());

    // Fold row 0 during the active drag; it stays mounted and arms end notify.
    heights.set_height(0, 0.001).unwrap();
    ui.prepare_frame();
    assert_eq!(view.find("drag-0"), Some(row0));
    assert_eq!(drops.get(), 0);

    // Catch the End callback panic; teardown must clear the drag session
    // without running reactive effects during the unwind.
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ui.dispatch(InputEvent::PointerUp {
            x: 40.,
            y: 10.,
            button: PointerButton::Primary,
        });
    }));
    assert!(caught.is_err(), "on_drag_end panic must be caught");
    assert!(!ui.input.is_dragging());
    assert_eq!(
        view.find("drag-0"),
        Some(row0),
        "reactive cleanup must not run while unwinding"
    );
    assert_eq!(drops.get(), 0);

    // Next safe UI turn drains the deferred invalidation and unmounts row 0
    // without any further scroll or model write.
    ui.prepare_frame();
    assert!(
        view.find("drag-0").is_none(),
        "next frame must unmount the folded drag source after caught unwind"
    );
    assert!(!ui.scene.borrow().contains(row0));
    assert_eq!(drops.get(), 1);
    view.unmount();
}

/// A nested `on_drag_when` start on the same dispatcher (in another list) that
/// triggers a reactive pass on the outer list and then declines must not mask
/// the outer starting session or unmount its folded source row.
#[test]
fn nested_declined_drag_on_same_dispatcher_keeps_outer_folded_source_mounted() {
    let mut ui = Ui::new(240., 160.);
    let heights_a = VariableHeights::new(&ui.runtime, 2, 20.);
    let heights_b = VariableHeights::new(&ui.runtime, 2, 20.);
    let bump_a = ui.signal(0u32);
    let bump_a_read = bump_a.clone();
    let bump_a_write = bump_a.clone();
    let fold_a = heights_a.clone();
    let drops_a = Rc::new(Cell::new(0usize));
    let drops_a_in = drops_a.clone();
    let nested_input = ui.input.clone();
    let nested_scene = ui.scene.clone();
    let nested_target = Rc::new(Cell::new(None));
    let nested_target_in = nested_target.clone();
    let nested_ran = Rc::new(Cell::new(false));
    let nested_ran_in = nested_ran.clone();

    let list_a = variable_virtual_list(
        ui.signal(0.),
        heights_a,
        0,
        move |i| {
            let _ = bump_a_read.get();
            i
        },
        move |_, i, cx| {
            if i == 0 {
                cx.retain(DropCount(drops_a_in.clone()));
                let fold = fold_a.clone();
                let input = nested_input.clone();
                let scene = nested_scene.clone();
                let target = nested_target_in.clone();
                button()
                    .id("a-row-0")
                    .size(120., 20.)
                    .on_drag(move || {
                        // Fold row 0 while its starting session is active,
                        // then trigger a nested declined drag on List B on the
                        // same dispatcher.
                        fold.set_height(0, 0.001).unwrap();
                        let b_node = target.get().expect("list B row 0 mounted");
                        input.dispatch_to(
                            &scene,
                            b_node,
                            InputEvent::PointerDown {
                                x: 140.,
                                y: 10.,
                                button: PointerButton::Primary,
                            },
                        );
                        input.dispatch_to(
                            &scene,
                            b_node,
                            InputEvent::PointerMove { x: 160., y: 10. },
                        );
                        1u32
                    })
                    .child(text("a-0"))
            } else {
                div().id("a-row-1").size(120., 20.)
            }
        },
    )
    .size(120., 100.);

    let list_b = variable_virtual_list(
        ui.signal(0.),
        heights_b,
        0,
        |i| i,
        move |_, i, _| {
            if i == 0 {
                let bump = bump_a_write.clone();
                let ran = nested_ran_in.clone();
                button()
                    .id("b-row-0")
                    .size(120., 20.)
                    .on_drag_when(move || {
                        ran.set(true);
                        // Force List A to reconcile while List B's nested
                        // starting session is active on the same dispatcher.
                        bump.set(1);
                        Option::<u32>::None
                    })
                    .child(text("b-0"))
            } else {
                div().id("b-row-1").size(120., 20.)
            }
        },
    )
    .size(120., 100.);

    let view = ui.mount(
        zgx::compose::row()
            .size(240., 100.)
            .child(list_a)
            .child(list_b),
    );
    ui.prepare_frame();
    let a_row0 = view.find("a-row-0").expect("list A row 0 mounted");
    nested_target.set(view.find("b-row-0"));

    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();

    assert!(nested_ran.get(), "nested drag callback on list B must run");
    assert!(
        ui.input.is_dragging(),
        "outer drag on list A must succeed after nested drag on list B declines"
    );
    assert_eq!(
        view.find("a-row-0"),
        Some(a_row0),
        "outer folded source row must stay mounted while its drag is active"
    );
    assert_eq!(drops_a.get(), 0);

    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert!(
        view.find("a-row-0").is_none(),
        "outer folded source row must unmount once the outer drag ends"
    );
    assert!(!ui.scene.borrow().contains(a_row0));
    assert_eq!(drops_a.get(), 1);
    view.unmount();
}

/// Even within the same variable list, a nested declined drag on another row
/// while an outer folded row's `on_drag` is suspended must keep the outer
/// folded source mounted so the outer drag still begins and later unmounts on
/// release.
#[test]
fn same_list_nested_declined_drag_keeps_outer_folded_source_mounted() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 3, 20.);
    let bump = ui.signal(0u32);
    let bump_read = bump.clone();
    let bump_write = bump.clone();
    let fold_heights = heights.clone();
    let drops0 = Rc::new(Cell::new(0usize));
    let drops0_in = drops0.clone();
    let nested_input = ui.input.clone();
    let nested_scene = ui.scene.clone();
    let nested_target = Rc::new(Cell::new(None));
    let nested_target_in = nested_target.clone();
    let nested_ran = Rc::new(Cell::new(false));
    let nested_ran_in = nested_ran.clone();

    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights,
            0,
            move |i| {
                let _ = bump_read.get();
                i
            },
            move |_, i, cx| {
                if i == 0 {
                    cx.retain(DropCount(drops0_in.clone()));
                    let fold = fold_heights.clone();
                    let input = nested_input.clone();
                    let scene = nested_scene.clone();
                    let target = nested_target_in.clone();
                    button()
                        .id("row-0")
                        .size(200., 20.)
                        .on_drag(move || {
                            fold.set_height(0, 0.001).unwrap();
                            let row1 = target.get().expect("row 1 mounted");
                            input.dispatch_to(
                                &scene,
                                row1,
                                InputEvent::PointerDown {
                                    x: 20.,
                                    y: 30.,
                                    button: PointerButton::Primary,
                                },
                            );
                            input.dispatch_to(
                                &scene,
                                row1,
                                InputEvent::PointerMove { x: 40., y: 30. },
                            );
                            1u32
                        })
                        .child(text("row-0"))
                } else if i == 1 {
                    let bump = bump_write.clone();
                    let ran = nested_ran_in.clone();
                    button()
                        .id("row-1")
                        .size(200., 20.)
                        .on_drag_when(move || {
                            ran.set(true);
                            bump.set(1);
                            Option::<u32>::None
                        })
                        .child(text("row-1"))
                } else {
                    div().id("row-2").size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0 = view.find("row-0").expect("row 0 mounted");
    nested_target.set(view.find("row-1"));

    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();

    assert!(nested_ran.get(), "nested drag callback on row 1 must run");
    assert!(
        ui.input.is_dragging(),
        "outer drag on row 0 must succeed after nested drag on row 1 declines"
    );
    assert_eq!(view.find("row-0"), Some(row0));
    assert_eq!(drops0.get(), 0);

    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert!(view.find("row-0").is_none());
    assert!(!ui.scene.borrow().contains(row0));
    assert_eq!(drops0.get(), 1);
    view.unmount();
}

/// An outer drag source that folds below `THINNEST_ROW` for the first time
/// inside a nested same-list drag's payload callback must remain mounted until
/// its own drag session ends, so the outer drag still starts after the inner
/// drag finishes/declines.
#[test]
fn outer_row_first_folded_during_nested_same_list_drag_stays_mounted() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 3, 20.);
    let fold_in_nested = heights.clone();
    let drops0 = Rc::new(Cell::new(0usize));
    let drops0_in = drops0.clone();
    let nested_input = ui.input.clone();
    let nested_scene = ui.scene.clone();
    let nested_target = Rc::new(Cell::new(None));
    let nested_target_in = nested_target.clone();
    let nested_ran = Rc::new(Cell::new(false));
    let nested_ran_in = nested_ran.clone();

    let view = ui.mount(
        variable_virtual_list(
            ui.signal(0.),
            heights,
            0,
            |i| i,
            move |_, i, cx| {
                if i == 0 {
                    cx.retain(DropCount(drops0_in.clone()));
                    let input = nested_input.clone();
                    let scene = nested_scene.clone();
                    let target = nested_target_in.clone();
                    button()
                        .id("row-0")
                        .size(200., 20.)
                        .on_drag(move || {
                            // Do NOT fold row 0 beforehand: row 1's nested
                            // payload callback will fold row 0 for the first
                            // time while row 1 is the newest starting session.
                            let row1 = target.get().expect("row 1 mounted");
                            input.dispatch_to(
                                &scene,
                                row1,
                                InputEvent::PointerDown {
                                    x: 20.,
                                    y: 30.,
                                    button: PointerButton::Primary,
                                },
                            );
                            input.dispatch_to(
                                &scene,
                                row1,
                                InputEvent::PointerMove { x: 40., y: 30. },
                            );
                            1u32
                        })
                        .child(text("row-0"))
                } else if i == 1 {
                    let fold = fold_in_nested.clone();
                    let ran = nested_ran_in.clone();
                    button()
                        .id("row-1")
                        .size(200., 20.)
                        .on_drag_when(move || {
                            ran.set(true);
                            // First time row 0 folds: happens while row 1 is
                            // the newest starting session on the same list.
                            fold.set_height(0, 0.001).unwrap();
                            Option::<u32>::None
                        })
                        .child(text("row-1"))
                } else {
                    div().id("row-2").size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0 = view.find("row-0").expect("row 0 mounted");
    nested_target.set(view.find("row-1"));

    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();

    assert!(nested_ran.get(), "nested drag callback on row 1 must run");
    assert!(
        ui.input.is_dragging(),
        "outer drag on row 0 must succeed when row 0 first folded during nested drag"
    );
    assert_eq!(
        view.find("row-0"),
        Some(row0),
        "outer row 0 must stay mounted while its drag is active"
    );
    assert_eq!(drops0.get(), 0);

    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert!(
        view.find("row-0").is_none(),
        "outer folded row 0 must unmount once its drag finishes"
    );
    assert!(!ui.scene.borrow().contains(row0));
    assert_eq!(drops0.get(), 1);
    view.unmount();
}

/// If a folded row's drag-end notification triggers a callback that
/// synchronously starts a replacement drag B on the same dispatcher, drag A's
/// finish path must not restore A's post-drop hover after B cleared hover.
#[test]
fn drag_end_notification_starting_replacement_drag_does_not_restore_old_hover() {
    let mut ui = Ui::new(240., 180.);
    let heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let armed = Rc::new(Cell::new(false));
    let armed_in = armed.clone();
    let started_b = Rc::new(Cell::new(false));
    let started_b_in = started_b.clone();
    let hovered = Rc::new(Cell::new(false));
    let hovered_in = hovered.clone();
    let input_cb = ui.input.clone();
    let scene_cb = ui.scene.clone();
    let b_node = Rc::new(Cell::new(None));
    let b_node_in = b_node.clone();

    let list = variable_virtual_list(
        ui.signal(0.),
        heights.clone(),
        0,
        move |i| {
            // Fires synchronously when drag A's folded-row end notification
            // bumps `mounted_revision` after A finishes (row 0 is now filtered
            // out as thin, so row 1's key callback runs).
            if i == 1 && armed_in.get() && !input_cb.is_dragging() && !started_b_in.get() {
                started_b_in.set(true);
                let target = b_node_in.get().expect("drag-b mounted");
                input_cb.dispatch(
                    &scene_cb,
                    InputEvent::PointerDown {
                        x: 20.,
                        y: 120.,
                        button: PointerButton::Primary,
                    },
                );
                let _ = target;
                input_cb.dispatch(&scene_cb, InputEvent::PointerMove { x: 40., y: 120. });
            }
            i
        },
        move |_, i, _| {
            if i == 0 {
                button()
                    .id("drag-a")
                    .size(200., 20.)
                    .on_drag(|| 1u32)
                    .child(text("a"))
            } else {
                div().id("row-1").size(200., 20.)
            }
        },
    )
    .size(200., 60.);

    let hover_zone = div()
        .id("hover-zone")
        .size(200., 40.)
        .on_event(move |cx| match cx.event {
            InputEvent::PointerEnter => hovered_in.set(true),
            InputEvent::PointerLeave => hovered_in.set(false),
            _ => {}
        });

    let drag_b = button()
        .id("drag-b")
        .size(200., 40.)
        .on_drag(|| 2u32)
        .child(text("b"));

    let view = ui.mount(
        zgx::compose::column()
            .size(200., 160.)
            .child(list)
            .child(hover_zone)
            .child(drag_b),
    );
    ui.prepare_frame();
    b_node.set(view.find("drag-b"));

    // Start dragging A (y = 0..20) and fold A below THINNEST_ROW so release
    // triggers A's session-end notification.
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    heights.set_height(0, 0.001).unwrap();
    ui.prepare_frame();
    assert!(view.find("drag-a").is_some());

    // Move over hover-zone (y = 60..100), arm the replacement drag B, and drop A.
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 80. });
    armed.set(true);
    ui.input.dispatch(
        &ui.scene,
        InputEvent::PointerUp {
            x: 40.,
            y: 80.,
            button: PointerButton::Primary,
        },
    );

    assert!(
        started_b.get(),
        "key callback must start replacement drag B"
    );
    assert!(ui.input.is_dragging(), "replacement drag B must be active");
    assert!(
        !hovered.get(),
        "old drag A must not restore hover over its release point after drag B started"
    );

    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 120.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert!(view.find("drag-a").is_none());
    view.unmount();
}

/// Deferred height estimation processes newest rows first across both primary
/// and duplicate occurrences.
#[test]
fn measured_rows_estimates_newest_rows_first_across_duplicates_and_uniques() {
    let mut ui = Ui::new(240., 160.);
    let heights = VariableHeights::new(&ui.runtime, 0, 20.);
    let order = Rc::new(RefCell::new(Vec::new()));
    let recorded = order.clone();
    let view = ui.mount(
        measured_rows(
            ui.signal(0.),
            heights,
            0,
            || vec!["dup", "dup", "newest-unique"],
            move |_, i| {
                recorded.borrow_mut().push(i);
                30. + i as f32
            },
            |_, key, _| text(key).h(20.),
        )
        .size(200., 120.),
    );
    ui.prepare_frame();
    assert_eq!(*order.borrow(), vec![2, 1, 0]);
    view.unmount();
}

/// `measured_rows` handles duplicate keys on both initial mount and reactive
/// updates without panicking, preserving each occurrence's measured and
/// estimated height even after duplicates scroll offscreen and unrelated rows
/// are appended.
#[test]
fn measured_rows_disambiguates_duplicate_keys_without_panicking() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(0.);
    let heights = VariableHeights::new(&ui.runtime, 0, 20.);
    let mut initial: Vec<String> = vec!["dup".into(), "dup".into()];
    for i in 0..16 {
        initial.push(format!("row-{i}"));
    }
    let keys = ui.signal(initial.clone());
    let read = keys.clone();
    let builds = Rc::new(Cell::new(0));
    let drops = Rc::new(Cell::new(0));
    let built = builds.clone();
    let disposed = drops.clone();
    let view = ui.mount(
        measured_rows(
            offset.clone(),
            heights.clone(),
            0,
            move || read.get(),
            |all, i| {
                // Distinct offscreen estimates for repeated `"est"` keys.
                if all[i] == "est" {
                    if i == all.len() - 1 { 55. } else { 35. }
                } else {
                    f32::NAN
                }
            },
            move |index, key, cx| {
                built.set(built.get() + 1);
                cx.retain(DropCount(disposed.clone()));
                let h = if index.with_untracked(|i| *i) == 1 {
                    40.
                } else {
                    20.
                };
                text_signal(move || format!("{key}#{}", index.get())).h(h)
            },
        )
        .size(200., 120.),
    );
    ui.prepare_frame();
    ui.prepare_frame();
    assert_eq!(heights.row_height(0), Some(20.));
    assert_eq!(heights.row_height(1), Some(40.));

    // Scroll far enough down that both `"dup"` rows unmount offscreen.
    offset.set(240.);
    ui.prepare_frame();
    assert!(drops.get() >= 2, "both duplicate rows unmounted offscreen");

    // Append unrelated rows (plus two offscreen `"est"` duplicates with
    // distinct estimates): the offscreen `"dup"` rows must keep [20., 40.]
    // rather than collapsing to [40., 40.], and the new `"est"` duplicates
    // must receive their own distinct estimates [35., 55.].
    let extent_before = heights.content_height();
    let mut appended = initial.clone();
    appended.push("tail".into());
    appended.push("est".into());
    appended.push("est".into());
    keys.set(appended);
    ui.prepare_frame();
    assert_eq!(heights.row_height(0), Some(20.));
    assert_eq!(heights.row_height(1), Some(40.));
    assert_eq!(heights.row_height(18), Some(20.));
    assert_eq!(heights.row_height(19), Some(35.));
    assert_eq!(heights.row_height(20), Some(55.));
    assert_eq!(heights.content_height(), extent_before + 20. + 35. + 55.);

    // Scroll back to top, measure [dup(20), dup(40), ...] again, then in a
    // single reactive batch replace [dup, dup, ...] with [other, dup, ...]
    // while scrolling away so both old duplicate nodes unmount: the stale
    // old `(dup, 1)` measurement (40px) must not overwrite index 1's
    // preserved `(dup, 0)` height (20px).
    offset.set(0.);
    keys.set(initial.clone());
    ui.prepare_frame();
    ui.prepare_frame();
    assert_eq!(heights.row_height(0), Some(20.));
    assert_eq!(heights.row_height(1), Some(40.));
    let mut shifted = initial;
    shifted[0] = "other".into();
    ui.runtime.batch(|| {
        keys.set(shifted);
        offset.set(240.);
    });
    ui.prepare_frame();
    assert_eq!(
        heights.row_height(1),
        Some(20.),
        "stale measurement from old (dup, 1) must not overwrite (dup, 0)'s preserved height"
    );

    // Inverse transition: a previously unique `"dup"` at index 1 (measured at
    // 40px) becomes the second occurrence when `[other, dup, ...]` changes to
    // `[dup, dup, ...]` in the same batch that scrolls both out of view.
    // Occurrence 0 at index 0 inherits 40px and the new occurrence 1 at
    // index 1 keeps its 20px default estimate without being overwritten by the
    // stale node's 40px observation.
    let mut unique_then_dup: Vec<String> = vec!["other".into(), "dup".into()];
    for i in 0..16 {
        unique_then_dup.push(format!("row-{i}"));
    }
    offset.set(0.);
    keys.set(unique_then_dup.clone());
    ui.prepare_frame();
    ui.prepare_frame();
    assert_eq!(heights.row_height(0), Some(20.));
    assert_eq!(heights.row_height(1), Some(40.));
    let mut gained_dup = unique_then_dup;
    gained_dup[0] = "dup".into();
    ui.runtime.batch(|| {
        keys.set(gained_dup);
        offset.set(240.);
    });
    ui.prepare_frame();
    assert_eq!(
        heights.row_height(0),
        Some(40.),
        "(dup, 0) inherits the previous unique dup's 40px height"
    );
    assert_eq!(
        heights.row_height(1),
        Some(20.),
        "stale observation from the old unique dup must not overwrite new (dup, 1)'s 20px estimate"
    );

    // Scroll back to top, add a third `"dup"`, then remove duplicates.
    offset.set(0.);
    ui.prepare_frame();
    keys.set(vec![
        "dup".into(),
        "other".into(),
        "dup".into(),
        "dup".into(),
    ]);
    ui.prepare_frame();
    let drops_before = drops.get();
    keys.set(vec!["other".into(), "dup".into()]);
    ui.prepare_frame();
    assert_eq!(drops.get(), drops_before + 2);
    view.unmount();
    assert_eq!(drops.get(), builds.get());
}

/// Tabbing out of a mounted virtual list row into an unmounted row whose view
/// mounts a nested virtual list must not panic with a re-entrant `list_reveals`
/// `RefCell` borrow.
#[test]
fn tab_to_row_mounting_nested_virtual_list_does_not_reborrow_list_reveals() {
    let mut ui = Ui::new(240., 120.);
    let heights = VariableHeights::new(&ui.runtime, 2, 40.);
    let outer_offset = ui.signal(0.);
    let inner_heights = VariableHeights::new(&ui.runtime, 2, 20.);
    let inner_offset = ui.signal(0.);
    let view = ui.mount(
        column()
            .size(240., 120.)
            .child(
                variable_virtual_list(
                    outer_offset,
                    heights,
                    0,
                    |index| index,
                    move |_, key, _| {
                        if key == 0 {
                            button().id("row-0-btn").h(40.).child(text("Row 0"))
                        } else {
                            column()
                                .h(40.)
                                .child(button().id("row-1-btn").h(20.).child(text("Row 1")))
                                .child(
                                    variable_virtual_list(
                                        inner_offset.clone(),
                                        inner_heights.clone(),
                                        0,
                                        |i| i,
                                        |_, i, _| text(format!("Inner {i}")).h(20.),
                                    )
                                    .size(200., 20.),
                                )
                        }
                    },
                )
                .size(200., 40.),
            )
            .child(button().id("after-list").h(20.).child(text("After"))),
    );
    ui.prepare_frame();
    let first = view.find("row-0-btn").expect("row 0 mounted");
    assert!(view.find("row-1-btn").is_none(), "row 1 not yet mounted");
    ui.input.focus(&ui.scene, Some(first));
    ui.dispatch(InputEvent::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    ui.prepare_frame();
    let second = view.find("row-1-btn").expect("row 1 mounted on Tab");
    assert_eq!(ui.input.focused(), Some(second));
    view.unmount();
}
