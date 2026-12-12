//! A TestApp runs zgx's own timers as a window's event loop does: a
//! `zgx::timer::sleep` wakes in `settle`, on the app's thread, and no
//! scheduler thread is made for it. Its own process: another test's sleep,
//! outside a TestApp, would have made that thread already.
use std::{cell::Cell, rc::Rc, time::Duration};
use zgx_script::testing::TestApp;

/// zgx's timer scheduler threads in this process (Linux names them).
#[cfg(target_os = "linux")]
fn scheduler_threads() -> usize {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .filter(|task| {
            std::fs::read_to_string(task.as_ref().unwrap().path().join("comm"))
                .is_ok_and(|name| name.trim() == "zgx-timers")
        })
        .count()
}

#[test]
fn a_core_sleep_wakes_in_settle_on_the_apps_thread() {
    let app = TestApp::inline(r#"return ui.text { "timers" }"#);
    let woke = Rc::new(Cell::new(None));
    {
        let woke = woke.clone();
        app.executor.borrow_mut().spawn(async move {
            zgx::timer::sleep(Duration::from_millis(5)).await;
            woke.set(Some(std::thread::current().id()));
        });
    }
    app.settle();
    assert_eq!(woke.get(), None, "the sleep has not run out");
    std::thread::sleep(Duration::from_millis(20));
    // Due, but nothing fires it until the app settles, as a window's loop
    // fires it when it next wakes.
    assert_eq!(woke.get(), None);
    app.settle();
    assert_eq!(woke.get(), Some(std::thread::current().id()));
    #[cfg(target_os = "linux")]
    assert_eq!(scheduler_threads(), 0, "a scheduler thread was made");
}
