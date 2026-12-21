use zgx::{
    compose::prelude::*,
    input::{InputEvent, PointerButton},
    widgets::Ui,
};
#[test]
fn cursor_cascade_changes_without_layout_or_paint_and_disabled_regions_keep_explicit_style() {
    let mut ui = Ui::new(150., 100.);
    let busy = ui.signal(false);
    let view = ui.mount(
        row()
            .cursor(Cursor::Move)
            .child(
                div()
                    .id("child")
                    .size(50., 50.)
                    .disabled(true)
                    .reactive_style({
                        let busy = busy.clone();
                        move || {
                            Styles::new().cursor(if busy.get() {
                                Cursor::NotAllowed
                            } else {
                                Cursor::Grab
                            })
                        }
                    }),
            )
            .child(div().size(50., 50.)),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let node = view.find("child").unwrap();
    assert_eq!(ui.scene.borrow().cursor_for(node), Some(Cursor::Grab));
    assert_eq!(ui.scene.borrow().cursor_at(20., 20.), Some(Cursor::Grab));
    assert_eq!(ui.scene.borrow().cursor_at(70., 20.), Some(Cursor::Move));
    busy.set(true);
    ui.prepare_frame();
    let report = ui.scene.borrow_mut().flush();
    assert_eq!(report.layout_nodes, 0);
    assert!(report.damage.is_empty());
    assert_eq!(
        ui.scene.borrow().cursor_at(20., 20.),
        Some(Cursor::NotAllowed)
    );
    view.unmount();
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow().cursor_at(20., 20.), None);
}

/// The cursor comes from what a press would reach: past a layer the pointer
/// passes through and a region around one, unless the layer says its own.
#[test]
fn the_cursor_is_what_is_under_what_the_pointer_passes_through() {
    let layer = || {
        div()
            .absolute()
            .left(0.)
            .top(0.)
            .size(100., 100.)
            .pointer_events(false)
            .child(div().size(100., 100.))
    };
    let under = || div().size(100., 100.).cursor(Cursor::Grab);
    let at = |view: View| {
        let mut ui = Ui::new(100., 100.);
        let _mounted = ui.mount(view);
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
        let scene = ui.scene.borrow();
        ui.input.cursor_at(&scene, 50., 50.)
    };
    let stack = || div().relative().size(100., 100.).child(under());
    assert_eq!(at(stack().child(layer())), Some(Cursor::Grab));
    assert_eq!(
        at(stack().child(switch(|| true, move |_, _| layer()).contents())),
        Some(Cursor::Grab),
        "a region has no box to be under"
    );
    assert_eq!(
        at(stack().child(layer().cursor(Cursor::Move))),
        Some(Cursor::Move),
        "the layer says its own"
    );
    assert_eq!(
        at(stack().child(div().absolute().left(0.).top(0.).size(100., 100.))),
        None,
        "a box that lets nothing through hides it"
    );
}

/// The cursor the window shows with the pointer at `x, y`: the press's, or
/// what is under it.
fn cursor(ui: &Ui, x: f32, y: f32) -> Option<Cursor> {
    let scene = ui.scene.borrow();
    ui.input
        .press_cursor(&scene)
        .unwrap_or_else(|| ui.input.cursor_at(&scene, x, y))
}

#[test]
fn a_press_keeps_the_hover_cursor_dragged_off_let_go_and_through_re_renders() {
    let mut ui = Ui::new(300., 200.);
    let tint = ui.signal(false);
    let view = ui.mount(
        column()
            .size(300., 200.)
            .child(
                button()
                    .id("button")
                    .size(100., 40.)
                    .cursor(Cursor::Grab)
                    .active(|s| s.bg(rgb(0xaabbcc)))
                    .reactive_style({
                        let tint = tint.clone();
                        move || Styles::new().opacity(if tint.get() { 0.5 } else { 1. })
                    })
                    .on_click(|| {}),
            )
            // A full-window layer the pointer passes through, as popovers sit in.
            .child(
                div()
                    .absolute()
                    .left(0.)
                    .top(0.)
                    .size(300., 200.)
                    .pointer_events(false),
            ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let (inside, outside) = ((50., 20.), (200., 150.));
    let primary = PointerButton::Primary;
    let step = |ui: &mut Ui, event: InputEvent, (x, y): (f32, f32)| {
        ui.dispatch(event);
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
        cursor(ui, x, y)
    };
    let (x, y) = inside;
    let hover = step(&mut ui, InputEvent::PointerMove { x, y }, inside);
    assert_eq!(hover, Some(Cursor::Grab), "hovered through the layer");
    let down = InputEvent::PointerDown {
        x,
        y,
        button: primary,
    };
    assert_eq!(step(&mut ui, down, inside), hover, "pressed");
    let (ox, oy) = outside;
    let out = InputEvent::PointerMove { x: ox, y: oy };
    assert_eq!(step(&mut ui, out, outside), hover, "dragged off it");
    tint.set(true);
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    assert_eq!(cursor(&ui, ox, oy), hover, "re-styled while held");
    let back = InputEvent::PointerMove { x, y };
    assert_eq!(step(&mut ui, back, inside), hover, "back on it");
    let up = InputEvent::PointerUp {
        x,
        y,
        button: primary,
    };
    assert_eq!(step(&mut ui, up, inside), hover, "let go");
    tint.set(false);
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    assert_eq!(cursor(&ui, x, y), hover, "re-styled");

    // Let go off it: the cursor is what is under the pointer again.
    let down = InputEvent::PointerDown {
        x,
        y,
        button: primary,
    };
    step(&mut ui, down, inside);
    step(&mut ui, InputEvent::PointerMove { x: ox, y: oy }, outside);
    let up = InputEvent::PointerUp {
        x: ox,
        y: oy,
        button: primary,
    };
    assert_eq!(step(&mut ui, up, outside), None);
    view.unmount();
}

#[test]
fn a_press_shows_the_cursor_of_what_hovering_resolved_not_the_capturing_ancestor() {
    // A row states the hand; the label filling it states the arrow. Hovering
    // shows the label's arrow, so pressing the row must too.
    let mut ui = Ui::new(200., 100.);
    let view = ui.mount(
        column().size(200., 100.).child(
            button()
                .id("row")
                .size(100., 40.)
                .cursor(Cursor::Pointer)
                .on_click(|| {})
                .child(div().size(100., 40.).cursor(Cursor::Default)),
        ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let (x, y) = (50., 20.);
    ui.dispatch(InputEvent::PointerMove { x, y });
    let hover = cursor(&ui, x, y);
    assert_eq!(hover, Some(Cursor::Default));
    ui.dispatch(InputEvent::PointerDown {
        x,
        y,
        button: PointerButton::Primary,
    });
    assert_eq!(ui.input.captured(), view.find("row"), "the row captures");
    assert_eq!(cursor(&ui, x, y), hover, "pressed");
    assert_eq!(cursor(&ui, 190., 90.), hover, "dragged off it");
    view.unmount();
}
