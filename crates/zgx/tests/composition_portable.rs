//! `portable`: a subtree a rebuild takes out and mounts again under its key
//! moves, its state kept; one not mounted again goes at the next frame.
use std::{cell::Cell, rc::Rc};
use zgx::{
    compose::{portable, prelude::*},
    input::InputEvent,
    scene::{NodeId, NodeKind},
    widgets::Ui,
};

struct Dropped(Rc<Cell<usize>>);
impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
fn shown(ui: &Ui, id: NodeId) -> String {
    let scene = ui.scene.borrow();
    let mut stack = vec![id];
    while let Some(at) = stack.pop() {
        if let NodeKind::Text { text, .. } = scene.kind(at) {
            return text.to_string();
        }
        stack.extend(scene.children(at).iter().copied());
    }
    panic!("no text under {id:?}")
}
/// A button counting its clicks in its own state, and what it was built.
fn counter(built: Rc<Cell<usize>>, dropped: Rc<Cell<usize>>) -> View {
    portable(
        "counter",
        component(move |cx| {
            built.set(built.get() + 1);
            cx.retain(Dropped(dropped.clone()));
            let clicks = cx.state(0);
            let shown = clicks.clone();
            button()
                .id("counter")
                .on_click(move || {
                    clicks.set(clicks.get() + 1);
                })
                .child(text_signal(move || shown.get().to_string()))
        }),
    )
}

#[test]
fn a_wrapper_coming_and_going_keeps_the_portable_and_its_state() {
    let mut ui = Ui::new(400., 300.);
    let wrapped = ui.runtime.signal(false);
    let (built, dropped) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let handle = ui.mount(switch(
        {
            let wrapped = wrapped.clone();
            move || wrapped.get()
        },
        {
            let (built, dropped) = (built.clone(), dropped.clone());
            move |wrap, _| {
                let inner = counter(built.clone(), dropped.clone());
                match wrap {
                    true => column().id("wrapper").child(inner),
                    false => inner,
                }
            }
        },
    ));
    ui.prepare_frame();
    let button = handle.find("counter").unwrap();
    ui.input
        .dispatch_to(&ui.scene, button, InputEvent::Activate);
    ui.input
        .dispatch_to(&ui.scene, button, InputEvent::Activate);
    assert_eq!(shown(&ui, button), "2");
    for wrap in [true, false, true] {
        wrapped.set(wrap);
        ui.prepare_frame();
        let now = handle.find("counter").unwrap();
        assert_eq!(now, button, "the same node, moved");
        assert_eq!(shown(&ui, now), "2", "its state kept");
        assert_eq!(
            (built.get(), dropped.get()),
            (1, 0),
            "built once, never dropped"
        );
        let wrapper = handle.find("wrapper");
        assert_eq!(wrapper.is_some(), wrap);
        if let Some(wrapper) = wrapper {
            assert_eq!(ui.scene.borrow().parent(now), Some(wrapper));
        }
    }
    // It still answers, where it is now.
    ui.input
        .dispatch_to(&ui.scene, button, InputEvent::Activate);
    assert_eq!(shown(&ui, button), "3");
}

#[test]
fn a_portable_not_mounted_again_goes_at_the_next_frame() {
    let mut ui = Ui::new(400., 300.);
    let baseline = ui.runtime.effect_count();
    let on = ui.runtime.signal(true);
    let (built, dropped) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let handle = ui.mount(switch(
        {
            let on = on.clone();
            move || on.get()
        },
        {
            let (built, dropped) = (built.clone(), dropped.clone());
            move |on, _| match on {
                true => counter(built.clone(), dropped.clone()),
                false => text("none"),
            }
        },
    ));
    ui.prepare_frame();
    on.set(false);
    // Parked: out of the tree, nothing of it reached, not yet dropped.
    assert!(handle.find("counter").is_none());
    assert_eq!(dropped.get(), 0);
    ui.prepare_frame();
    assert_eq!(dropped.get(), 1, "dropped as the next frame is prepared");
    on.set(true);
    ui.prepare_frame();
    assert_eq!(built.get(), 2, "built anew, its key long gone");
    handle.unmount();
    ui.prepare_frame();
    assert_eq!(dropped.get(), 2);
    assert_eq!(ui.runtime.effect_count(), baseline);
}

#[test]
fn portables_inside_one_not_mounted_again_go_with_it_in_one_frame() {
    let mut ui = Ui::new(400., 300.);
    let on = ui.runtime.signal(false);
    let dropped = Rc::new(Cell::new(0));
    // Three deep, each with an effect and something dropped with it.
    let nested = {
        let dropped = dropped.clone();
        move || {
            let level = |key: &'static str, inner: View| {
                let dropped = dropped.clone();
                portable(
                    key,
                    component(move |cx| {
                        cx.retain(Dropped(dropped.clone()));
                        let n = cx.state(0);
                        cx.retain(cx.runtime().effect(move || {
                            n.get();
                        }));
                        column().child(inner)
                    }),
                )
            };
            level("outer", level("middle", level("inner", text("deep"))))
        }
    };
    let _handle = ui.mount(switch(
        {
            let on = on.clone();
            move || on.get()
        },
        move |on, _| match on {
            true => nested(),
            false => text("none"),
        },
    ));
    ui.prepare_frame();
    let without = ui.runtime.effect_count();
    on.set(true);
    ui.prepare_frame();
    assert!(ui.runtime.effect_count() >= without + 3);
    on.set(false);
    ui.prepare_frame();
    assert_eq!(dropped.get(), 3, "the three, as the next frame is prepared");
    assert_eq!(
        ui.runtime.effect_count(),
        without,
        "their effects with them"
    );
}

#[test]
fn portables_nested_with_nothing_between_move_and_go_as_one() {
    let mut ui = Ui::new(400., 300.);
    let baseline = ui.runtime.effect_count();
    // 0: none, 1: the pair bare, 2: in a wrapper.
    let shape = ui.runtime.signal(1u8);
    let (built, dropped) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let handle = ui.mount(switch(
        {
            let shape = shape.clone();
            move || shape.get()
        },
        {
            let (built, dropped) = (built.clone(), dropped.clone());
            move |shape, _| {
                // One portable's view is another: both keys name one root.
                let pair = || portable("outer", counter(built.clone(), dropped.clone()));
                match shape {
                    0 => text("none"),
                    1 => pair(),
                    _ => column().id("wrapper").child(pair()),
                }
            }
        },
    ));
    ui.prepare_frame();
    let button = handle.find("counter").unwrap();
    ui.input
        .dispatch_to(&ui.scene, button, InputEvent::Activate);
    for next in [2, 1, 2, 1] {
        shape.set(next);
        ui.prepare_frame();
        let now = handle.find("counter").unwrap();
        assert_eq!(now, button, "the same node, moved");
        assert_eq!(shown(&ui, now), "1", "its state kept");
        assert_eq!((built.get(), dropped.get()), (1, 0));
    }
    shape.set(0);
    ui.prepare_frame();
    assert_eq!(dropped.get(), 1, "gone as one, at the next frame");
    shape.set(1);
    ui.prepare_frame();
    assert_eq!(built.get(), 2, "built anew, both keys gone");
    handle.unmount();
    ui.prepare_frame();
    assert_eq!(dropped.get(), 2);
    assert_eq!(ui.runtime.effect_count(), baseline);
}

#[test]
fn a_portable_moved_out_of_a_wrapper_then_removed_in_one_frame_goes() {
    let mut ui = Ui::new(400., 300.);
    // 0: none, 1: bare, 2: in a wrapper.
    let shape = ui.runtime.signal(2u8);
    let (built, dropped) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let handle = ui.mount(switch(
        {
            let shape = shape.clone();
            move || shape.get()
        },
        {
            let (built, dropped) = (built.clone(), dropped.clone());
            move |shape, _| match shape {
                0 => text("none"),
                1 => counter(built.clone(), dropped.clone()),
                _ => column()
                    .id("wrapper")
                    .child(counter(built.clone(), dropped.clone())),
            }
        },
    ));
    ui.prepare_frame();
    // Out of the wrapper (which goes whole), then removed where it is now,
    // before a frame forgets the move.
    shape.set(1);
    assert!(handle.find("wrapper").is_none());
    shape.set(0);
    assert!(handle.find("counter").is_none(), "removed, not left");
    ui.prepare_frame();
    assert_eq!((built.get(), dropped.get()), (1, 1));
}

#[test]
fn a_portable_taken_out_of_a_parked_one_takes_it_down_at_once() {
    let mut ui = Ui::new(400., 300.);
    let baseline = ui.runtime.effect_count();
    // 0: none, 1: the counter in an outer portable, beside a row the
    // outer's own region keys by `flip`, 2: the counter alone.
    let (shape, flip) = (ui.runtime.signal(1u8), ui.runtime.signal(false));
    let (built, dropped) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let outer_dropped = Rc::new(Cell::new(0));
    let handle = ui.mount(switch(
        {
            let shape = shape.clone();
            move || shape.get()
        },
        {
            let (built, dropped) = (built.clone(), dropped.clone());
            let (flip, outer_dropped) = (flip.clone(), outer_dropped.clone());
            move |shape, _| match shape {
                0 => text("none"),
                1 => {
                    let (built, dropped) = (built.clone(), dropped.clone());
                    let (flip, outer_dropped) = (flip.clone(), outer_dropped.clone());
                    portable(
                        "outer",
                        component(move |cx| {
                            cx.retain(Dropped(outer_dropped.clone()));
                            let (built, dropped) = (built.clone(), dropped.clone());
                            let flip = flip.clone();
                            column().child(keyed(
                                move || vec![0u8, 1 + flip.get() as u8],
                                move |key, _| match key {
                                    0 => counter(built.clone(), dropped.clone()),
                                    _ => text(key.to_string()),
                                },
                            ))
                        }),
                    )
                }
                _ => counter(built.clone(), dropped.clone()),
            }
        },
    ));
    ui.prepare_frame();
    let button = handle.find("counter").unwrap();
    ui.input
        .dispatch_to(&ui.scene, button, InputEvent::Activate);
    // The outer parked, then the counter taken out of it, in one frame.
    shape.set(0);
    shape.set(2);
    assert_eq!(
        handle.find("counter"),
        Some(button),
        "moved, its state kept"
    );
    assert_eq!(shown(&ui, button), "1");
    assert_eq!(outer_dropped.get(), 1, "the rest of the outer gone at once");
    // Its region gone with it: nothing of it reacts.
    flip.set(true);
    ui.prepare_frame();
    assert_eq!((built.get(), dropped.get()), (1, 0));
    assert_eq!(handle.find("counter"), Some(button));
    handle.unmount();
    ui.prepare_frame();
    assert_eq!(dropped.get(), 1);
    assert_eq!(ui.runtime.effect_count(), baseline);
}
