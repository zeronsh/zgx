use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use zgx::{
    compose::prelude::*,
    input::{InputEvent, PointerButton},
    scene::NodeKind,
    widgets::Ui,
};

struct DropCount(Rc<Cell<usize>>);
impl Drop for DropCount {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
#[test]
fn virtual_rows_are_bounded_retain_keys_and_dispose_offscreen_state() {
    let mut ui = Ui::new(400., 300.);
    let offset = ui.signal(0.);
    let builds = Rc::new(Cell::new(0));
    let drops = Rc::new(Cell::new(0));
    let key_calls = Rc::new(Cell::new(0));
    let builds2 = builds.clone();
    let drops2 = drops.clone();
    let calls = key_calls.clone();
    let handle = ui.mount(provide(
        String::from("row"),
        virtual_list(
            offset.clone(),
            20.,
            1,
            || 100_000,
            move |i| {
                calls.set(calls.get() + 1);
                i
            },
            move |index, key, cx| {
                builds2.set(builds2.get() + 1);
                cx.retain(DropCount(drops2.clone()));
                let prefix = cx.service::<String>();
                text_signal(move || format!("{prefix} {}", index.get())).id(format!("row-{key}"))
            },
        )
        .w(200.)
        .h(100.),
    ));
    ui.prepare_frame();
    assert_eq!(builds.get(), 6);
    let retained = handle.find("row-1").unwrap();
    offset.set(20.);
    ui.prepare_frame();
    assert_eq!(handle.find("row-1"), Some(retained));
    assert_eq!(builds.get(), 7);
    offset.set(20_000.);
    ui.prepare_frame();
    assert!(handle.find("row-1").is_none());
    assert_eq!(builds.get() - drops.get(), 7);
    assert!(
        key_calls.get() < 50,
        "key work must scale with viewport, not count"
    );
    handle.unmount();
    assert_eq!(builds.get(), drops.get());
    let before = builds.get();
    offset.set(0.);
    assert_eq!(builds.get(), before);
}
#[test]
fn reorder_updates_index_without_rebuilding_key_and_resize_expands_range() {
    let mut ui = Ui::new(400., 300.);
    let offset = ui.signal(0.);
    let order = ui.signal(vec![10, 11, 12, 13, 14]);
    let count = order.clone();
    let keys = order.clone();
    let height = ui.signal(40.);
    let style_height = height.clone();
    let handle = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            move || count.with(Vec::len),
            move |i| keys.with(|v| v[i]),
            move |index, key, _| text_signal(move || index.get().to_string()).id(format!("{key}")),
        )
        .w(200.)
        .reactive_style(move || Styles::new().h(style_height.get())),
    );
    ui.prepare_frame();
    let original = handle.find("10").unwrap();
    order.set(vec![11, 10, 12, 13, 14]);
    assert_eq!(handle.find("10"), Some(original));
    match ui.scene.borrow().kind(original) {
        NodeKind::Text { text, .. } => assert_eq!(text.as_ref(), "1"),
        _ => panic!(),
    }
    height.set(80.);
    ui.prepare_frame();
    assert!(handle.find("13").is_some());
    assert!(handle.find("14").is_none());
    offset.set(1000.);
    ui.prepare_frame();
    assert_eq!(offset.get(), 20.);
    order.set(vec![]);
    ui.prepare_frame();
    assert_eq!(offset.get(), 0.);
    assert!(handle.find("10").is_none());
}
#[test]
fn wheel_scrolls_and_failed_constructor_preserves_existing_rows() {
    let mut ui = Ui::new(200., 100.);
    let offset = ui.signal(0.);
    let fail = Rc::new(Cell::new(true));
    let fail_build = fail.clone();
    let handle = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 100,
            |i| i,
            move |_, key, _| {
                assert!(!(key == 3 && fail_build.get()), "row construction failed");
                text(format!("{key}")).id(format!("{key}"))
            },
        )
        .w(200.)
        .h(40.),
    );
    ui.prepare_frame();
    let first = handle.find("0").unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| offset.set(40.)));
    assert!(result.is_err());
    assert_eq!(handle.find("0"), Some(first));
    assert!(
        handle.find("2").is_none(),
        "partially constructed row is cleaned up"
    );
    fail.set(false);
    offset.set(0.);
    ui.dispatch(zgx::input::InputEvent::Scroll {
        x: 10.,
        y: 10.,
        delta_x: 0.,
        delta_y: 20.,
    });
    assert_eq!(offset.get(), 20.);
    assert!(handle.find("2").is_some());
    offset.set(f32::NAN);
    assert_eq!(offset.get(), 0.);
}
#[test]
fn scrolling_with_same_visible_rows_changes_only_composition() {
    let mut ui = Ui::new(200., 100.);
    let offset = ui.signal(1.);
    ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            1,
            || 100,
            |i| i,
            |_, key, _| text(key.to_string()),
        )
        .w(200.)
        .h(40.),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    offset.set(2.);
    ui.prepare_frame();
    let report = ui.scene.borrow_mut().flush();
    assert_eq!(report.layout_nodes, 0);
    assert!(report.composite_nodes > 0);
}

#[test]
fn virtual_list_initial_disabled_semantics_and_wheel_agree() {
    use zgx::{input::InputEvent, semantics::Role};
    let mut ui = Ui::new(400., 300.);
    let offset = ui.signal(0.);
    let mounted = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            1,
            || 100,
            |i| i,
            |_, i, _| text(i.to_string()),
        )
        .disabled(true),
    );
    ui.prepare_frame();
    let root = mounted.node();
    let semantics = ui.semantics.borrow().get(root).unwrap().clone();
    assert_eq!(semantics.role, Role::ScrollView);
    assert!(semantics.disabled);
    ui.input.dispatch_to(
        &ui.scene,
        root,
        InputEvent::Scroll {
            x: 10.,
            y: 10.,
            delta_x: 0.,
            delta_y: 50.,
        },
    );
    assert_eq!(offset.get(), 0.);
    offset.set(50.);
    ui.prepare_frame();
    assert_eq!(offset.get(), 50.);
    assert!(ui.semantics.borrow().get(root).unwrap().disabled);
}

#[test]
fn callback_scroll_requests_survive_stale_range_writeback() {
    for from_key in [true, false] {
        let mut ui = Ui::new(400., 300.);
        let offset = ui.signal(0.);
        let once = Rc::new(Cell::new(false));
        let key_once = once.clone();
        let key_offset = offset.clone();
        let build_offset = offset.clone();
        let handle = ui.mount(
            virtual_list(
                offset.clone(),
                20.,
                0,
                || 100,
                move |index| {
                    if from_key && !key_once.replace(true) {
                        key_offset.set(200.);
                    }
                    index
                },
                move |_, index, _| {
                    if !from_key && !once.replace(true) {
                        build_offset.set(200.);
                    }
                    text(format!("Row {index}")).id(format!("callback-row-{index}"))
                },
            )
            .w(200.)
            .h(60.)
            .keyboard_navigation(true),
        );
        ui.prepare_frame();
        assert_eq!(offset.get(), 200., "from_key={from_key}");
        assert!(handle.find("callback-row-10").is_some());
        assert!(handle.find("callback-row-0").is_none());
    }
}

#[test]
fn a_virtual_list_sizes_as_a_scroll_view_does() {
    // Unsized, 320 by 240; stretched by its column, as wide as it; its own
    // size holds.
    let mut ui = Ui::new(600., 600.);
    let offsets: Vec<_> = (0..3).map(|_| ui.signal(0_f32)).collect();
    let list = |at: usize, id: &str| {
        virtual_list(
            offsets[at].clone(),
            20.,
            1,
            || 50,
            |i| i,
            |_, i, _| text(format!("{i}")),
        )
        .id(id.to_owned())
    };
    let view = ui.mount(
        column()
            .w(500.)
            .child(row().child(list(0, "alone")))
            .child(list(1, "stretched"))
            .child(list(2, "sized").w(200.).h(100.)),
    );
    ui.prepare_frame();
    let size = |id: &str| {
        let b = ui.scene.borrow().bounds(view.find(id).unwrap());
        (b.width, b.height)
    };
    assert_eq!(size("alone"), (320., 240.));
    assert_eq!(size("stretched"), (500., 240.));
    assert_eq!(size("sized"), (200., 100.));
}

#[test]
fn duplicate_visible_keys_disambiguate_without_panicking() {
    let mut ui = Ui::new(240., 120.);
    let keys = ui.signal(vec![10, 10, 12]);
    let count = keys.clone();
    let read = keys.clone();
    let builds = Rc::new(Cell::new(0));
    let drops = Rc::new(Cell::new(0));
    let built = builds.clone();
    let disposed = drops.clone();
    let view = ui.mount(
        virtual_list(
            ui.signal(0.),
            20.,
            0,
            move || count.with(Vec::len),
            move |index| read.with(|v| v[index]),
            move |index, key, cx| {
                built.set(built.get() + 1);
                cx.retain(DropCount(disposed.clone()));
                text_signal(move || format!("{key}:{}", index.get())).id(format!("row-{key}"))
            },
        )
        .w(200.)
        .h(60.),
    );
    ui.prepare_frame();
    assert_eq!(builds.get(), 3);
    let first = view.find("row-10").unwrap();
    // Updating to a different duplicate arrangement retains the first
    // occurrence's node and disposes only removed occurrences.
    keys.set(vec![10, 12, 10]);
    ui.prepare_frame();
    assert_eq!(view.find("row-10"), Some(first));
    assert_eq!(builds.get(), 3);
    assert_eq!(drops.get(), 0);
    keys.set(vec![12, 10]);
    ui.prepare_frame();
    assert_eq!(view.find("row-10"), Some(first));
    assert_eq!(drops.get(), 1);
    view.unmount();
    assert_eq!(drops.get(), builds.get());
}

#[test]
fn scrolling_dragged_row_out_of_range_does_not_rebind_duplicate() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(180.);
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 20,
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
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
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
}

#[test]
fn replacing_first_of_two_visible_duplicates_retires_drag_and_preserves_survivor() {
    let mut ui = Ui::new(240., 160.);
    let keys = ui.signal(vec!["dup", "dup"]);
    let count_keys = keys.clone();
    let read_keys = keys.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let drops = [Rc::new(Cell::new(0usize)), Rc::new(Cell::new(0usize))];
    let drops_in = drops.clone();
    let view = ui.mount(
        virtual_list(
            ui.signal(0.),
            20.,
            0,
            move || count_keys.with(Vec::len),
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
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    keys.set(vec!["other", "dup"]);
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    assert!(!ui.scene.borrow().contains(first_node));
    assert_eq!(drops[0].get(), 1);
    assert_eq!(first_index.with_untracked(|i| *i), 0);
    assert_eq!(view.find("dup-1"), Some(second_node));
    assert_eq!(drops[1].get(), 0);
    assert_eq!(second_index.with_untracked(|i| *i), 1);
    assert!(view.find("other-row").is_some());
    assert_eq!(mounted.borrow().len(), 2);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    view.unmount();
    assert_eq!(drops[1].get(), 1);
}

#[test]
fn panicking_key_callback_during_drag_preserves_mounted_row_tracking() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(180.);
    let panic_on_row10 = Rc::new(Cell::new(false));
    let should_panic = panic_on_row10.clone();
    let row10_drops = Rc::new(Cell::new(0usize));
    let drops_in = row10_drops.clone();
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 20,
            move |i| {
                if i == 10 && should_panic.get() {
                    panic!("simulated key callback failure");
                }
                if i == 5 || i == 10 { 1000 } else { i }
            },
            move |index, key, cx| {
                if key == 1000 {
                    if index.with_untracked(|i| *i) == 10 {
                        cx.retain(DropCount(drops_in.clone()));
                    }
                    button()
                        .id(format!("dup-at-{}", index.with_untracked(|i| *i)))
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
    let row10_node = view.find("dup-at-10").expect("row 10 mounted");
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Scroll row 10 out of range while duplicate row 5 enters, and have
    // `key(10)` panic during drag reconciliation.
    panic_on_row10.set(true);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        offset.set(40.);
    }));
    assert!(failed.is_err(), "expected key callback panic");
    panic_on_row10.set(false);
    // Original row 10 must remain mounted and tracked (not leaked untracked).
    assert!(ui.scene.borrow().contains(row10_node));
    assert_eq!(row10_drops.get(), 0);
    // A subsequent healthy pass that moves away from row 10 must cleanly
    // dispose the original row 10 node and its retained state.
    offset.set(0.);
    ui.prepare_frame();
    assert!(
        !ui.scene.borrow().contains(row10_node),
        "original dragged row must remain tracked and be disposed on later pass"
    );
    assert_eq!(row10_drops.get(), 1);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

#[test]
fn drag_remembers_duplicate_ambiguity_after_sibling_unmounts() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(100.);
    let keys = ui.signal(
        (0..15usize)
            .map(|i| if i == 5 || i == 8 { 1000 } else { i })
            .collect::<Vec<_>>(),
    );
    let count_keys = keys.clone();
    let read_keys = keys.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let row8_drops = Rc::new(Cell::new(0usize));
    let drops_in = row8_drops.clone();
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            move || count_keys.with(Vec::len),
            move |i| read_keys.with(|list| list[i]),
            move |index, key, cx| {
                if key == 1000 {
                    let seq = mounted_in.borrow().len();
                    let initial = index.with_untracked(|i| *i);
                    mounted_in.borrow_mut().push(index);
                    if initial == 8 {
                        cx.retain(DropCount(drops_in.clone()));
                    }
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
    let row8_node = view.find("dup-1").expect("row 8 mounted");
    let row8_index = mounted.borrow()[1].clone();
    assert_eq!(row8_index.with_untracked(|i| *i), 8);
    // Start dragging row 8 (y = 60..80 when offset = 100).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 70.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 70. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    // Scroll just enough to unmount row 5 while keeping row 8 visible,
    // collapsing row 8 from occurrence 1 to occurrence 0.
    offset.set(120.);
    ui.prepare_frame();
    assert_eq!(view.find("dup-1"), Some(row8_node));
    assert_eq!(row8_drops.get(), 0);
    // In one batch, replace row 8's key and scroll back so row 5 is the sole
    // remaining target with key 1000.
    ui.runtime.batch(|| {
        keys.update(|list| list[8] = 8888);
        offset.set(100.);
    });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());
    assert!(
        !ui.scene.borrow().contains(row8_node),
        "replaced drag source must be retired rather than rebound to row 5"
    );
    assert_eq!(row8_drops.get(), 1);
    assert_eq!(
        row8_index.with_untracked(|i| *i),
        8,
        "retired drag source index must remain 8"
    );
    let row5_node = view.find("dup-2").expect("row 5 mounted separately");
    assert_ne!(row5_node, row8_node);
    assert_eq!(mounted.borrow()[2].with_untracked(|i| *i), 5);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 70.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

#[test]
fn declined_drag_does_not_leak_ambiguity_to_subsequent_direct_drag() {
    let mut ui = Ui::new(240., 160.);
    let keys = ui.signal(vec!["dup", "dup", "other"]);
    let count_keys = keys.clone();
    let read_keys = keys.clone();
    let decline_keys = keys.clone();
    let arm_direct = Rc::new(Cell::new(false));
    let arm_in = arm_direct.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let view = ui.mount(
        virtual_list(
            ui.signal(0.),
            20.,
            0,
            move || count_keys.with(Vec::len),
            move |i| read_keys.with(|list| list[i]),
            move |index, key, _| {
                if key == "dup" {
                    let seq = mounted_in.borrow().len();
                    mounted_in.borrow_mut().push(index);
                    let decline_keys = decline_keys.clone();
                    let direct_drag = arm_in.clone();
                    let direct_event = arm_in.clone();
                    button()
                        .id(format!("dup-{seq}"))
                        .size(200., 20.)
                        .on_drag_when(move || {
                            if !direct_drag.get() {
                                // Remove the sibling while starting so the list
                                // reconciles under the declined session id.
                                decline_keys.set(vec!["dup", "other-1", "other"]);
                            }
                            None::<u32>
                        })
                        .on_event(move |cx| {
                            if direct_event.get()
                                && matches!(cx.event, InputEvent::PointerMove { .. })
                            {
                                cx.start_drag_from(1u32, 20., 10.);
                            }
                        })
                        .child(text("dup"))
                } else {
                    div().size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0_node = view.find("dup-0").expect("row 0 mounted");
    let row0_index = mounted.borrow()[0].clone();
    // Attempt a drag that removes the duplicate sibling during `on_drag_when`
    // and then declines.
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    assert!(!ui.input.is_dragging());
    // Without an intervening list pass, start a direct drag on the same node
    // via `start_drag_from` and move the now-unique key from index 0 to 1.
    arm_direct.set(true);
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    assert!(ui.input.is_dragging());
    keys.set(vec!["other-1", "dup", "other"]);
    ui.prepare_frame();
    assert_eq!(
        view.find("dup-0"),
        Some(row0_node),
        "direct drag must get a fresh session id and retain the moved unique row"
    );
    assert_eq!(row0_index.with_untracked(|i| *i), 1);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

#[test]
fn starting_drag_in_one_window_does_not_affect_duplicate_list_in_another_window() {
    let mut ui_b = Ui::new(240., 160.);
    let offset_b = ui_b.signal(180.);
    let b_mounted = Rc::new(RefCell::new(Vec::new()));
    let b_mounted_in = b_mounted.clone();
    let view_b = ui_b.mount(
        virtual_list(
            offset_b.clone(),
            20.,
            0,
            || 20,
            |i| if i == 5 || i == 10 { 1000 } else { i },
            move |index, key, _| {
                if key == 1000 {
                    let seq = b_mounted_in.borrow().len();
                    b_mounted_in.borrow_mut().push(index);
                    button()
                        .id(format!("b-dup-{seq}"))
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
    ui_b.prepare_frame();
    let b_row10_node = view_b.find("b-dup-0").expect("window B row 10 mounted");

    let mut ui_a = Ui::new(240., 160.);
    let offset_a = ui_a.signal(180.);
    let scroll_b = offset_b.clone();
    let view_a = ui_a.mount(
        virtual_list(
            offset_a,
            20.,
            0,
            || 20,
            |i| if i == 5 || i == 10 { 1000 } else { i },
            move |_, key, _| {
                if key == 1000 {
                    let scroll_b = scroll_b.clone();
                    button()
                        .id("a-dup-0")
                        .size(200., 20.)
                        .on_drag(move || {
                            // Synchronously scroll window B's list while window A's
                            // drag is starting.
                            scroll_b.set(40.);
                            1u32
                        })
                        .child(text("dup"))
                } else {
                    div().size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui_a.prepare_frame();
    let a_row10_node = view_a.find("a-dup-0").expect("window A row 10 mounted");
    assert_eq!(
        a_row10_node, b_row10_node,
        "identical window layouts should collide on scene-local NodeId"
    );

    // Start dragging in window A; window B has no drag and must keep normal
    // occurrence reuse rather than retiring its row 10 node.
    ui_a.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 30.,
        button: PointerButton::Primary,
    });
    ui_a.dispatch(InputEvent::PointerMove { x: 40., y: 30. });
    ui_a.prepare_frame();
    ui_b.prepare_frame();
    assert!(ui_a.input.is_dragging());
    assert!(!ui_b.input.is_dragging());
    assert_eq!(
        view_b.find("b-dup-0"),
        Some(b_row10_node),
        "window B must not mistake window A's starting drag for its own"
    );
    assert_eq!(b_mounted.borrow().len(), 1);
    assert_eq!(b_mounted.borrow()[0].with_untracked(|i| *i), 5);
    ui_a.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 30.,
        button: PointerButton::Primary,
    });
    view_a.unmount();
    view_b.unmount();
}

#[test]
fn accepted_drag_request_stays_visible_to_later_pointer_move_listeners() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(0.);
    let scroll_after_drag = offset.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let view = ui.mount(
        virtual_list(
            offset.clone(),
            20.,
            0,
            || 20,
            |i| if i <= 1 { 1000 } else { i },
            move |index, key, _| {
                if key == 1000 {
                    let seq = mounted_in.borrow().len();
                    mounted_in.borrow_mut().push(index);
                    let scroll = scroll_after_drag.clone();
                    button()
                        .id(format!("dup-{seq}"))
                        .size(200., 20.)
                        .on_drag(|| 1u32)
                        .on_event(move |cx| {
                            // Runs right after `on_drag` accepts on the same
                            // PointerMove, before `begin_drag` installs it.
                            if seq == 0
                                && cx.default_prevented()
                                && matches!(cx.event, InputEvent::PointerMove { .. })
                            {
                                scroll.set(20.);
                            }
                        })
                        .child(text("dup"))
                } else {
                    div().size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0_node = view.find("dup-0").expect("row 0 mounted");
    let row1_node = view.find("dup-1").expect("row 1 mounted");
    let row0_index = mounted.borrow()[0].clone();
    let row1_index = mounted.borrow()[1].clone();
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(
        !ui.input.is_dragging(),
        "retired row 0 must not start a drag on a recycled node"
    );
    assert!(!ui.scene.borrow().contains(row0_node));
    assert_eq!(row0_index.with_untracked(|i| *i), 0);
    assert_eq!(
        view.find("dup-1"),
        Some(row1_node),
        "surviving row 1 must keep its exact mounted node"
    );
    assert_eq!(row1_index.with_untracked(|i| *i), 1);
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    view.unmount();
}

#[test]
fn nested_drag_start_in_second_window_preserves_outer_windows_starting_session() {
    let mut ui_a = Ui::new(240., 160.);
    let offset_a = ui_a.signal(0.);
    let a_mounted = Rc::new(RefCell::new(Vec::new()));
    let a_mounted_in = a_mounted.clone();

    let mut ui_b = Ui::new(240., 160.);
    let scroll_a_from_b = offset_a.clone();
    let view_b = ui_b.mount(
        button()
            .id("b-drag")
            .size(200., 40.)
            .on_drag(move || {
                // While window B's payload callback runs inside window A's
                // payload callback, synchronously scroll window A so row 0
                // leaves and only row 1 remains.
                scroll_a_from_b.set(20.);
                2u32
            })
            .child(text("b")),
    );
    ui_b.prepare_frame();
    // Arm a press on window B's draggable button.
    ui_b.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    let b_input = ui_b.input.clone();
    let b_scene = ui_b.scene.clone();

    let view_a = ui_a.mount(
        virtual_list(
            offset_a,
            20.,
            0,
            || 20,
            |i| if i <= 1 { 1000 } else { i },
            move |index, key, _| {
                if key == 1000 {
                    let seq = a_mounted_in.borrow().len();
                    a_mounted_in.borrow_mut().push(index);
                    let b_input = b_input.clone();
                    let b_scene = b_scene.clone();
                    button()
                        .id(format!("a-dup-{seq}"))
                        .size(200., 20.)
                        .on_drag(move || {
                            if seq == 0 {
                                b_input
                                    .dispatch(&b_scene, InputEvent::PointerMove { x: 40., y: 10. });
                            }
                            1u32
                        })
                        .child(text("a"))
                } else {
                    div().size(200., 20.)
                }
            },
        )
        .size(200., 100.),
    );
    ui_a.prepare_frame();
    let a_row0_node = view_a.find("a-dup-0").expect("window A row 0 mounted");
    let a_row1_node = view_a.find("a-dup-1").expect("window A row 1 mounted");
    let a_row0_index = a_mounted.borrow()[0].clone();
    let a_row1_index = a_mounted.borrow()[1].clone();

    // Start dragging window A's row 0, triggering a nested drag start in B that
    // scrolls A's list while both starting sessions are active.
    ui_a.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui_a.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui_a.prepare_frame();
    ui_b.prepare_frame();
    assert!(ui_b.input.is_dragging());
    assert!(
        !ui_a.input.is_dragging(),
        "window A row 0 was scrolled out during start and must not rebind to row 1"
    );
    assert!(!ui_a.scene.borrow().contains(a_row0_node));
    assert_eq!(a_row0_index.with_untracked(|i| *i), 0);
    assert_eq!(
        view_a.find("a-dup-1"),
        Some(a_row1_node),
        "window A row 1 must keep its exact mounted node"
    );
    assert_eq!(a_row1_index.with_untracked(|i| *i), 1);
    ui_a.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui_b.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    view_a.unmount();
    view_b.unmount();
}

/// A nested drag on another row in the same fixed virtual list must not reset
/// the outer drag session's recorded duplicate-key ambiguity history; if the
/// duplicate disappears during the inner drag and the outer key later moves to
/// a replacement row before End delivers, the outer source node retires rather
/// than reusing its node for the replacement row.
#[test]
fn nested_drag_preserves_outer_duplicate_ambiguity_history_in_fixed_list() {
    let mut ui = Ui::new(240., 200.);
    let offset = ui.signal(0.);
    let keys = ui.signal(vec![1000usize, 1000, 2000]);
    let keys_read = keys.clone();
    let keys_inner = keys.clone();
    let keys_drop = keys.clone();
    let ends: Rc<RefCell<Vec<(usize, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let ends_in = ends.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let nested_input = ui.input.clone();
    let nested_scene = ui.scene.clone();
    let other_target = Rc::new(Cell::new(None));
    let other_target_in = other_target.clone();
    let inner_ran = Rc::new(Cell::new(false));
    let inner_ran_in = inner_ran.clone();

    let list = virtual_list(
        offset.clone(),
        20.,
        0,
        || 3,
        move |i| keys_read.with(|ks| ks[i]),
        move |index, key, _| {
            if key == 1000 {
                let seq = mounted_in.borrow().len();
                mounted_in.borrow_mut().push(index);
                let log = ends_in.clone();
                button()
                    .id(format!("dup-{seq}"))
                    .size(200., 20.)
                    .on_drag(move || seq as u32)
                    .on_drag_end(move |_: &u32, accepted| {
                        log.borrow_mut().push((seq, accepted));
                    })
                    .child(text(format!("dup-{seq}")))
            } else if key == 2000 {
                let inner_keys = keys_inner.clone();
                let ran = inner_ran_in.clone();
                button()
                    .id("other-2")
                    .size(200., 20.)
                    .on_drag_when(move || {
                        ran.set(true);
                        // Clear the duplicate at row 1 and let the list
                        // reconcile while this inner drag is active, then
                        // decline the inner drag.
                        inner_keys.set(vec![1000, 3000, 2000]);
                        Option::<u32>::None
                    })
                    .child(text("other"))
            } else {
                div().id(format!("plain-{key}")).size(200., 20.)
            }
        },
    )
    .size(200., 80.);

    let drop_zone = div()
        .id("drop-zone")
        .size(200., 60.)
        .on_drop(move |_: &u32, _| {
            let other = other_target_in.get().expect("row 2 mounted");
            nested_input.dispatch_to(
                &nested_scene,
                other,
                InputEvent::PointerDown {
                    x: 20.,
                    y: 50.,
                    button: PointerButton::Primary,
                },
            );
            nested_input.dispatch_to(
                &nested_scene,
                other,
                InputEvent::PointerMove { x: 40., y: 50. },
            );
            // Replace row 0 with a new key and put 1000 on a replacement item
            // at row 1 before the outer drag delivers End.
            keys_drop.set(vec![4000, 1000, 2000]);
        });

    let view = ui.mount(
        zgx::compose::column()
            .size(200., 160.)
            .child(list)
            .child(drop_zone),
    );
    ui.prepare_frame();
    let row0_node = view.find("dup-0").expect("dup-0 mounted");
    other_target.set(view.find("other-2"));

    // Start dragging row 0 (y = 0..20) and trigger a list pass so outer drag
    // records ambiguity for key 1000 while row 1 is still mounted.
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    offset.set(1.);
    ui.prepare_frame();
    assert!(ui.input.is_dragging());

    // Drop onto drop-zone (y = 80..140).
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 100. });
    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 100.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();

    assert!(inner_ran.get(), "nested drag on row 2 must run");
    assert!(!ui.input.is_dragging());
    assert!(
        view.find("dup-0").is_none(),
        "original outer drag source must retire instead of reusing its node for replacement row 1"
    );
    assert!(!ui.scene.borrow().contains(row0_node));
    let replacement = view
        .find("dup-2")
        .expect("replacement row 1 must mount as a fresh node");
    assert_ne!(replacement, row0_node);
    assert_eq!(mounted.borrow()[2].with_untracked(|i| *i), 1);
    assert_eq!(
        *ends.borrow(),
        vec![(0, true)],
        "outer End event must deliver only to the retired original source, not the replacement row"
    );
    view.unmount();
}

/// Deleting the dragged item from a pair of equal-key rows contracts the
/// ambiguous key's mounted occurrences; reconciliation must retire the
/// ambiguous drag source rather than reusing its node for the shifted survivor.
#[test]
fn deleting_dragged_duplicate_retires_ambiguous_source_instead_of_reusing_it() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(0.);
    let count = ui.signal(2usize);
    let count_read = count.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let ends = Rc::new(RefCell::new(Vec::new()));
    let ends_in = ends.clone();

    let view = ui.mount(
        virtual_list(
            offset,
            20.,
            0,
            move || count_read.get(),
            |_| 1000usize,
            move |index, _, _| {
                let seq = mounted_in.borrow().len();
                mounted_in.borrow_mut().push(index);
                let log = ends_in.clone();
                button()
                    .id(format!("dup-{seq}"))
                    .size(200., 20.)
                    .on_drag(move || seq as u32)
                    .on_drag_end(move |payload: &u32, _| {
                        log.borrow_mut().push((seq, *payload));
                    })
                    .child(text(format!("dup-{seq}")))
            },
        )
        .size(200., 100.),
    );
    ui.prepare_frame();
    let row0 = view.find("dup-0").expect("row 0 mounted");
    assert!(view.find("dup-1").is_some());

    // Start dragging item A at index 0.
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());

    // Delete item A so item B shifts from index 1 to index 0.
    count.set(1);
    ui.prepare_frame();
    assert!(
        view.find("dup-0").is_none(),
        "ambiguous dragged source must retire on contracting deletion"
    );
    assert!(!ui.scene.borrow().contains(row0));
    let survivor = view
        .find("dup-2")
        .expect("surviving item at index 0 must mount fresh instead of inheriting A's drag node");
    assert_ne!(survivor, row0);
    assert_eq!(mounted.borrow()[2].with_untracked(|i| *i), 0);

    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert_eq!(
        *ends.borrow(),
        vec![(0, 0)],
        "End must deliver only to retired source A, never to the surviving row"
    );
    view.unmount();
}

/// Deleting the dragged first row when an offscreen duplicate fills the
/// vacated visible slot keeps the visible key slots `[K@0, K@1]` unchanged;
/// reconciliation must still retire the contracted ambiguous drag source
/// instead of taking the unchanged-slot shortcut and leaving it attached to
/// the shifted survivor.
#[test]
fn deleting_dragged_duplicate_with_offscreen_refill_retires_ambiguous_source() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(0.);
    let count = ui.signal(3usize);
    let count_read = count.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let drops = Rc::new(Cell::new(0usize));
    let drops_in = drops.clone();
    let ends = Rc::new(RefCell::new(Vec::new()));
    let ends_in = ends.clone();

    // Viewport is 40px tall with 20px rows and zero overscan (visible range
    // 0..2), so row 2 sits just below the viewport.
    let view = ui.mount(
        virtual_list(
            offset,
            20.,
            0,
            move || count_read.get(),
            |_| 1000usize,
            move |index, _, cx| {
                let seq = mounted_in.borrow().len();
                mounted_in.borrow_mut().push(index);
                if seq == 0 {
                    cx.retain(DropCount(drops_in.clone()));
                }
                let log = ends_in.clone();
                button()
                    .id(format!("dup-{seq}"))
                    .size(200., 20.)
                    .on_drag(move || seq as u32)
                    .on_drag_end(move |payload: &u32, _| {
                        log.borrow_mut().push((seq, *payload));
                    })
                    .child(text(format!("dup-{seq}")))
            },
        )
        .size(200., 40.),
    );
    ui.prepare_frame();
    let row0 = view.find("dup-0").expect("row 0 mounted");
    let row1 = view.find("dup-1").expect("row 1 mounted");
    assert_eq!(mounted.borrow().len(), 2, "row 2 starts offscreen");

    // Start dragging item 0 (y = 0..20).
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();
    assert!(ui.input.is_dragging());

    // Delete item 0: length contracts 3 -> 2 while visible range stays 0..2
    // with keys `[1000@0, 1000@1]`.
    count.set(2);
    ui.prepare_frame();
    assert!(
        view.find("dup-0").is_none(),
        "contracted ambiguous drag source must retire even when visible key slots stay [K@0, K@1]"
    );
    assert!(!ui.scene.borrow().contains(row0));
    assert_eq!(drops.get(), 1);
    assert_eq!(
        mounted.borrow()[0].with_untracked(|i| *i),
        0,
        "retired drag source index must not be rewritten"
    );
    let fresh_zero = view
        .find("dup-2")
        .expect("vacated visible slot 0 must mount fresh instead of reusing dragged row 0");
    assert_ne!(fresh_zero, row0);
    assert_eq!(mounted.borrow()[2].with_untracked(|i| *i), 0);
    assert_eq!(
        view.find("dup-1"),
        Some(row1),
        "non-dragged row at slot 1 reconciles independently"
    );

    ui.dispatch(InputEvent::PointerUp {
        x: 40.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.prepare_frame();
    assert!(!ui.input.is_dragging());
    assert_eq!(
        *ends.borrow(),
        vec![(0, 0)],
        "End must deliver only to the retired source, never to the freshly mounted survivor"
    );
    view.unmount();
}

/// When two live drag sessions share a duplicate key (for example an outer
/// starting drag suspended inside its payload callback and an inner active
/// drag on another row of the same key), contracting the list must reconcile
/// the key using every live source so the outer starting source is also
/// retired and cannot later resume from a surviving duplicate's node.
#[test]
fn nested_same_key_drag_contraction_retires_outer_starting_source() {
    let mut ui = Ui::new(240., 160.);
    let offset = ui.signal(0.);
    // [A(1000), C(1000), sep(2000), B(1000), D(1000)]
    let keys = ui.signal(vec![1000usize, 1000, 2000, 1000, 1000]);
    let count_keys = keys.clone();
    let read_keys = keys.clone();
    let mutate_keys = keys.clone();
    let mounted = Rc::new(RefCell::new(Vec::new()));
    let mounted_in = mounted.clone();
    let nested_input = ui.input.clone();
    let nested_scene = ui.scene.clone();
    let a_target = Rc::new(Cell::new(None));
    let a_target_in = a_target.clone();
    let nested_ran = Rc::new(Cell::new(false));
    let nested_ran_in = nested_ran.clone();

    let view = ui.mount(
        virtual_list(
            offset,
            20.,
            0,
            move || count_keys.with(Vec::len),
            move |i| read_keys.with(|ks| ks[i]),
            move |index, key, _| {
                if key == 1000 {
                    let seq = mounted_in.borrow().len();
                    mounted_in.borrow_mut().push(index);
                    if seq == 0 {
                        let input = nested_input.clone();
                        let scene = nested_scene.clone();
                        let a_node_cell = a_target_in.clone();
                        let keys_sig = mutate_keys.clone();
                        let ran = nested_ran_in.clone();
                        button()
                            .id(format!("dup-{seq}"))
                            .size(200., 20.)
                            .on_drag(move || {
                                ran.set(true);
                                let a_node = a_node_cell.get().expect("A mounted");
                                // Release A's pointer capture so the nested pointer gesture hits B
                                // through normal `dispatch` + `on_drag` while A stays in
                                // `drag_starting`.
                                input.dispatch(&scene, InputEvent::PointerCancel);
                                // Start nested drag on B (row 3, y = 60..80) while A is starting.
                                input.dispatch(
                                    &scene,
                                    InputEvent::PointerDown {
                                        x: 20.,
                                        y: 70.,
                                        button: PointerButton::Primary,
                                    },
                                );
                                input.dispatch(&scene, InputEvent::PointerMove { x: 40., y: 70. });
                                assert!(input.is_dragging(), "nested drag on B must become active");
                                // Remove A and D: [C(1000), sep(2000), B(1000)] (indices 0 and 2).
                                // This runs the list effect while both B (active) and A (starting)
                                // are live on key 1000.
                                keys_sig.set(vec![1000, 2000, 1000]);
                                assert!(
                                    !scene.borrow().contains(a_node),
                                    "outer starting source A must retire alongside active B"
                                );
                                // End B before returning A's drag payload.
                                input.dispatch(
                                    &scene,
                                    InputEvent::PointerUp {
                                        x: 40.,
                                        y: 70.,
                                        button: PointerButton::Primary,
                                    },
                                );
                                assert!(!input.is_dragging());
                                99u32
                            })
                            .child(text(format!("dup-{seq}")))
                    } else {
                        button()
                            .id(format!("dup-{seq}"))
                            .size(200., 20.)
                            .on_drag(move || seq as u32)
                            .child(text(format!("dup-{seq}")))
                    }
                } else {
                    div().id("sep").size(200., 20.)
                }
            },
        )
        .size(200., 120.),
    );
    ui.prepare_frame();
    let node_a = view.find("dup-0").expect("A mounted at index 0");
    assert!(view.find("dup-2").is_some(), "B mounted at index 3");
    a_target.set(Some(node_a));

    // Begin dragging A (y = 0..20): its payload callback starts nested drag B,
    // contracts [A, C, sep, B, D] -> [C, sep, B], ends B, and returns payload.
    ui.dispatch(InputEvent::PointerDown {
        x: 20.,
        y: 10.,
        button: PointerButton::Primary,
    });
    ui.dispatch(InputEvent::PointerMove { x: 40., y: 10. });
    ui.prepare_frame();

    assert!(nested_ran.get(), "A's on_drag callback must run");
    assert!(
        !ui.input.is_dragging(),
        "A's pending drag must not start from C's surviving row after A was retired"
    );
    assert!(view.find("dup-0").is_none());
    assert!(!ui.scene.borrow().contains(node_a));
    let fresh_c = view
        .find("dup-4")
        .expect("C at index 0 must mount fresh instead of inheriting A's node");
    assert_ne!(fresh_c, node_a);
    assert_eq!(mounted.borrow()[4].with_untracked(|i| *i), 0);
    view.unmount();
}
