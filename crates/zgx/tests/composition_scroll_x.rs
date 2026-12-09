use zgx::{compose::prelude::*, input::InputEvent, semantics::ScrollAxis, widgets::Ui};
fn wheel(ui: &mut Ui, x: f32, y: f32, delta_x: f32, delta_y: f32) {
    ui.dispatch(InputEvent::Scroll {
        x,
        y,
        delta_x,
        delta_y,
    });
}
#[test]
fn horizontal_scroll_follows_intrinsic_extent_padding_and_resize() {
    let mut ui = Ui::new(600., 400.);
    let offset = ui.signal(0.);
    let width = ui.signal(220.);
    let read_width = width.clone();
    let expanded = ui.signal(false);
    let read_expanded = expanded.clone();
    let view = ui.mount(
        scroll_x(offset.clone())
            .h(100.)
            .p(10.)
            .reactive_style(move || Styles::new().w(read_width.get()))
            .child(div().w(150.).h(40.))
            .child(switch(
                move || read_expanded.get(),
                |expanded, _| div().w(if expanded { 350. } else { 150. }).h(40.),
            )),
    );
    ui.prepare_frame();
    offset.set(f32::INFINITY);
    assert_eq!(offset.get(), 100.);
    expanded.set(true);
    ui.prepare_frame();
    offset.set(10000.);
    assert_eq!(offset.get(), 300.);
    width.set(320.);
    ui.prepare_frame();
    assert_eq!(offset.get(), 200.);
    expanded.set(false);
    ui.prepare_frame();
    assert_eq!(offset.get(), 0.);
    assert_eq!(
        ui.semantics.borrow().get(view.node()).unwrap().scroll_axis,
        Some(ScrollAxis::Horizontal)
    );
}
fn bounds(ui: &Ui, view: &zgx::compose::ViewHandle, id: &str) -> zgx::scene::Rect {
    ui.scene.borrow().bounds(view.find(id).unwrap())
}
#[test]
fn what_grows_fills_a_scroll_view_its_content_does_not() {
    // Across: 120 less 30, 25.5 and two gaps of 4 leaves 56.5 to grow into.
    let mut ui = Ui::new(600., 400.);
    let view = ui.mount(
        scroll_x(ui.signal(0.))
            .w(120.)
            .h(20.)
            .gap(4.)
            .child(div().w(30.).shrink_0())
            .child(div().id("grows").grow().flex_basis(0.).shrink_0())
            .child(div().id("last").w(25.5).shrink_0()),
    );
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "grows").width, 56.5);
    assert_eq!(bounds(&ui, &view, "last").x, 94.5);
    // Down: a footer's auto margin sends it to the bottom, and what grows
    // takes what is left; once the content is longer, it scrolls instead.
    let mut ui = Ui::new(600., 400.);
    let tall = ui.signal(30.);
    let read = tall.clone();
    let offset = ui.signal(0.);
    let view = ui.mount(
        scroll(offset.clone())
            .w(100.)
            .h(120.)
            .child(div().id("grows").grow().min_h(10.))
            .child(
                div()
                    .shrink_0()
                    .reactive_style(move || Styles::new().h(read.get())),
            )
            .child(div().id("footer").h(20.).mt_auto().shrink_0()),
    );
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "grows").height, 70.);
    assert_eq!(bounds(&ui, &view, "footer").y, 100.);
    tall.set(150.);
    ui.prepare_frame();
    offset.set(f32::INFINITY);
    assert_eq!(bounds(&ui, &view, "grows").height, 10.);
    assert_eq!(offset.get(), 60.);
}
#[test]
fn what_grows_in_a_stretched_scroll_view_follows_it_as_it_narrows() {
    let mut ui = Ui::new(600., 400.);
    let width = ui.signal(300.);
    let read = width.clone();
    let view = ui.mount(
        div()
            .items_stretch()
            .reactive_style(move || Styles::new().w(read.get()))
            .child(
                scroll_x(ui.signal(0.))
                    .h(20.)
                    .child(div().w(40.).shrink_0())
                    .child(div().id("grows").grow().shrink_0()),
            ),
    );
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "grows").width, 260.);
    width.set(150.);
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "grows").width, 110.);
}
#[test]
fn mixed_axis_wheels_route_to_the_matching_viewport() {
    let mut ui = Ui::new(600., 400.);
    let x = ui.signal(0.);
    let y = ui.signal(0.);
    ui.mount(
        scroll(y.clone())
            .w(300.)
            .h(180.)
            .child(
                scroll_x(x.clone())
                    .w(250.)
                    .h(100.)
                    .child(div().w(500.).h(80.)),
            )
            .child(div().h(400.)),
    );
    ui.prepare_frame();
    wheel(&mut ui, 20., 20., 60., 0.);
    assert_eq!((x.get(), y.get()), (60., 0.));
    wheel(&mut ui, 20., 20., 0., 50.);
    assert_eq!((x.get(), y.get()), (60., 50.));
    wheel(&mut ui, 20., 20., f32::NAN, 0.);
    assert_eq!((x.get(), y.get()), (60., 50.));
}
#[test]
fn mixed_axis_batched_focus_reveals_without_rebuilding_or_layout() {
    let mut ui = Ui::new(600., 400.);
    let x = ui.signal(0.);
    let y = ui.signal(0.);
    let view = ui.mount(
        scroll(y.clone())
            .w(300.)
            .h(140.)
            .p(10.)
            .child(div().h(200.))
            .child(
                scroll_x(x.clone())
                    .w(260.)
                    .h(100.)
                    .p(10.)
                    .child(div().w(300.).h(80.))
                    .child(button().w(60.).h(80.).id("target")),
            ),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let target = view.find("target").unwrap();
    ui.runtime.batch(|| {
        ui.input.focus(&ui.scene, Some(target));
    });
    // Revealed to each view's padding box edge, which their padding
    // scrolls past, as CSS reveals into a scroll container.
    assert_eq!((x.get(), y.get()), (110., 160.));
    let bounds = ui.scene.borrow().bounds(target);
    assert_eq!((bounds.x, bounds.y), (210., 60.));
    assert_eq!(ui.scene.borrow_mut().flush().layout_nodes, 0);
    x.set(0.);
    ui.prepare_frame();
    assert_eq!(x.get(), 0.);
    assert_eq!(view.find("target"), Some(target));
}
#[test]
fn horizontal_disabled_cleanup_and_oversized_focus() {
    let mut ui = Ui::new(600., 300.);
    let offset = ui.signal(0.);
    let disabled = ui.signal(true);
    let read = disabled.clone();
    let view = ui.mount(
        scroll_x(offset.clone())
            .w(100.)
            .h(100.)
            .disabled_when(move || read.get())
            .child(div().w(150.))
            .child(button().w(200.).h(80.).id("large"))
            .child(div().w(200.)),
    );
    ui.prepare_frame();
    wheel(&mut ui, 20., 20., 50., 0.);
    assert_eq!(offset.get(), 0.);
    let large = view.find("large").unwrap();
    assert!(!ui.input.focus(&ui.scene, Some(large)));
    disabled.set(false);
    ui.input.focus(&ui.scene, Some(large));
    assert_eq!(offset.get(), 150.);
    offset.set(200.);
    ui.input.focus(&ui.scene, None);
    ui.input.focus(&ui.scene, Some(large));
    assert_eq!(offset.get(), 200.);
    view.unmount();
    assert!(!ui.input.has_listeners(view.node()));
    offset.set(900.);
    ui.prepare_frame();
    assert_eq!(offset.get(), 900.);
}
