use std::cell::RefCell;
use std::rc::Rc;
use std::task::{Context as TaskContext, Poll, Waker};
use zgx::compose::{TaskRunner, TaskToken};
use zgx::frame::{Frame, FrameClock};
use zgx::{compose::prelude::*, scene::NodeKind, semantics::Role, widgets::Ui};

#[test]
fn progress_values_composite_without_layout_and_follow_allocated_size() {
    let mut ui = Ui::new(500., 200.);
    let value = ui.signal(0.25);
    let width = ui.signal(200.);
    let read_width = width.clone();
    let mounted = ui.mount(
        progress("Download", value.clone())
            .h(24.)
            .p(4.)
            .text_color(rgb(0x11aaee))
            .reactive_style(move || Styles::new().w(read_width.get())),
    );
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    let root = mounted.node();
    let viewport = ui.scene.borrow().children(root)[0];
    let fill = ui.scene.borrow().children(viewport)[0];
    assert_eq!(ui.scene.borrow().bounds(viewport).width, 192.);
    assert_eq!(ui.scene.borrow().bounds(viewport).height, 16.);
    assert_eq!(ui.scene.borrow().transform(fill).x, -144.);
    assert!(matches!(ui.scene.borrow().kind(fill), NodeKind::Rect(c) if *c == rgb(0x11aaee)));
    value.set(0.75);
    ui.prepare_frame();
    let frame = ui.scene.borrow_mut().flush();
    assert_eq!(frame.layout_nodes, 0, "value updates must not relayout");
    assert!(!frame.damage.is_empty());
    assert_eq!(ui.scene.borrow().transform(fill).x, -48.);
    value.set(0.75);
    ui.prepare_frame();
    assert!(ui.scene.borrow_mut().flush().is_idle());
    width.set(400.);
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow().bounds(viewport).width, 392.);
    assert_eq!(ui.scene.borrow().transform(fill).x, -98.);
    assert_eq!(
        ui.semantics.borrow().get(root).unwrap().numeric_value,
        Some(0.75)
    );
    assert_eq!(
        ui.semantics.borrow().get(root).unwrap().role,
        Role::Progress
    );
    assert!(!ui.input.focus(&ui.scene, Some(root)));
    mounted.unmount();
    value.set(0.5);
    width.set(120.);
    ui.prepare_frame();
    assert!(!ui.scene.borrow().contains(fill));
    assert!(ui.semantics.borrow().get(root).is_none());
}

#[test]
fn progress_normalizes_external_values_and_retains_disabled_semantics() {
    let mut ui = Ui::new(500., 200.);
    let value = ui.signal(f32::NAN);
    let mounted = ui.mount(progress("Download", value.clone()).disabled(true));
    // (NaN is indeterminate, below.)
    for (input, expected) in [(f32::INFINITY, 1.), (f32::NEG_INFINITY, 0.), (1.5, 1.)] {
        value.set(input);
        assert_eq!(value.get(), expected);
        assert_eq!(
            ui.semantics
                .borrow()
                .get(mounted.node())
                .unwrap()
                .numeric_value,
            Some(expected as f64)
        );
    }
    assert!(ui.semantics.borrow().get(mounted.node()).unwrap().disabled);
    let bad = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ui.mount(progress("Invalid", value).child(text("extra")));
    }));
    assert!(bad.is_err());
    assert_eq!(ui.scene.borrow().children(ui.root()), &[mounted.node()]);
}

#[test]
fn an_indeterminate_bar_sweeps_a_stretch_and_tells_no_value() {
    let mut ui = Ui::new(500., 200.);
    let value = ui.signal(f32::NAN);
    let mounted = ui.mount(progress("Syncing", value.clone()).w(200.).h(8.).p(0.));
    ui.prepare_frame();
    let root = mounted.node();
    let viewport = ui.scene.borrow().children(root)[0];
    let fill = ui.scene.borrow().children(viewport)[0];
    let stretch = ui.scene.borrow().bounds(fill).width;
    assert!(
        (stretch - 60.).abs() < 0.01,
        "a third of the track: {stretch}"
    );
    assert!(
        ui.scene.borrow().transform(fill).x < 0.,
        "starting off the track"
    );
    assert!(value.get().is_nan(), "left indeterminate");
    assert_eq!(ui.semantics.borrow().get(root).unwrap().numeric_value, None);
    // A value makes it determinate again.
    value.set(0.5);
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow().bounds(fill).width, 200.);
    assert_eq!(ui.scene.borrow().transform(fill).x, -100.);
    assert_eq!(
        ui.semantics.borrow().get(root).unwrap().numeric_value,
        Some(0.5)
    );
}

type Tasks =
    Rc<RefCell<Vec<Rc<RefCell<std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>>>>>>;
/// The view `make` makes mounted with a task runner and a frame clock, as a
/// window's are.
fn with_frames(make: impl FnOnce(&Ui) -> View) -> (Ui, FrameClock, Tasks) {
    let tasks: Tasks = Rc::default();
    let spawned = tasks.clone();
    let runner = TaskRunner::new(move |future| {
        let cell = Rc::new(RefCell::new(future));
        spawned.borrow_mut().push(cell.clone());
        TaskToken::new(cell, |_| true)
    });
    let clock = FrameClock::new();
    let mut ui = Ui::new(400., 300.);
    let view = make(&ui);
    ui.mount(provide(runner, provide(clock.clone(), view)));
    (ui, clock, tasks)
}
/// Laid out, visibility told, and the tasks that are left polled.
fn settle(ui: &mut Ui, tasks: &Tasks) {
    ui.prepare_frame();
    let _ = ui.scene.borrow_mut().flush();
    ui.prepare_frame();
    poll(tasks);
}
fn poll(tasks: &Tasks) {
    let mut context = TaskContext::from_waker(Waker::noop());
    let mut list = tasks.borrow_mut();
    list.retain(|task| Rc::strong_count(task) > 1);
    list.retain(|task| match task.borrow_mut().as_mut().poll(&mut context) {
        Poll::Ready(()) => false,
        Poll::Pending => true,
    });
}
fn frame(clock: &FrameClock, tasks: &Tasks, index: u64) {
    clock.deliver(Frame {
        index,
        time: std::time::Instant::now(),
        interval: std::time::Duration::from_millis(16),
    });
    poll(tasks);
}
fn sweeping_bar(ui: &Ui, left: f32) -> View {
    progress("Syncing", ui.signal(f32::NAN))
        .absolute()
        .left(left)
        .top(10.)
        .w(200.)
        .h(8.)
        .p(0.)
}
/// The fill of the bar under the root.
fn fill_x(ui: &Ui) -> f32 {
    let scene = ui.scene.borrow();
    let bar = scene.children(scene.root())[0];
    let viewport = scene.children(bar)[0];
    scene.transform(scene.children(viewport)[0]).x
}

#[test]
fn an_indeterminate_bar_sweeps_at_frames_only_while_it_shows() {
    let (mut ui, clock, tasks) = with_frames(|ui| sweeping_bar(ui, 10.));
    settle(&mut ui, &tasks);
    assert!(
        clock.wants_frame(),
        "shown, it sweeps at the window's frames"
    );
    let at = fill_x(&ui);
    std::thread::sleep(std::time::Duration::from_millis(20));
    frame(&clock, &tasks, 1);
    ui.prepare_frame();
    assert!(
        fill_x(&ui) > at,
        "it moved across: {} after {at}",
        fill_x(&ui)
    );
    assert!(clock.wants_frame(), "and goes on");
    // Its window hidden, minimized or covered: no frame asked for, no task.
    ui.set_presented(false);
    settle(&mut ui, &tasks);
    assert!(!clock.wants_frame(), "its window hidden, nothing wakes");
    assert!(tasks.borrow().is_empty(), "and nothing waits on a timer");
    ui.set_presented(true);
    settle(&mut ui, &tasks);
    assert!(clock.wants_frame(), "shown again, it sweeps again");
}

#[test]
fn an_indeterminate_bar_off_screen_or_determinate_asks_for_nothing() {
    let (mut ui, clock, tasks) = with_frames(|ui| sweeping_bar(ui, 4000.));
    settle(&mut ui, &tasks);
    assert!(!clock.wants_frame(), "scrolled away, it asks for no frame");
    assert!(tasks.borrow().is_empty(), "and keeps no timer");
    let value = Rc::new(RefCell::new(None));
    let made = value.clone();
    let (mut ui, clock, tasks) = with_frames(|ui| {
        let value = ui.signal(0.5_f32);
        *made.borrow_mut() = Some(value.clone());
        progress("Copying", value).w(200.).h(8.)
    });
    let value = value.borrow_mut().take().unwrap();
    settle(&mut ui, &tasks);
    assert!(!clock.wants_frame() && tasks.borrow().is_empty());
    assert_eq!(
        ui.observer_counts()[3],
        0,
        "knowing its value, it observes nothing"
    );
    value.set(f32::NAN);
    settle(&mut ui, &tasks);
    assert!(clock.wants_frame(), "turned indeterminate, it sweeps");
    value.set(1.);
    settle(&mut ui, &tasks);
    assert!(!clock.wants_frame(), "known again, it stops");
}
