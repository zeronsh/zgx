//! Menus as each platform's own: how long the pointer rests on an item
//! before its submenu opens or another closes, and what Escape in a submenu
//! closes. Timed on a virtual clock, so a busy machine's late wake can't
//! pass for a wait.
use std::{cell::RefCell, rc::Rc, time::Duration};
use zgx::{
    clock::VirtualClock,
    compose::{TaskRunner, ViewHandle, prelude::*},
    input::{InputEvent, Key, Modifiers},
    reactive::Signal,
    task::LocalExecutor,
    widgets::Ui,
};

struct Menus {
    ui: Ui,
    view: ViewHandle,
    open: Signal<bool>,
    first: Signal<bool>,
    executor: Rc<RefCell<LocalExecutor>>,
    clock: VirtualClock,
}

/// A menu of a submenu, a plain item and another submenu, under a button.
fn menus() -> Menus {
    let clock = VirtualClock::new();
    let mut ui = Ui::new(600., 400.);
    let executor = Rc::new(RefCell::new(LocalExecutor::new()));
    let open = ui.signal(false);
    let first = ui.signal(false);
    let second = ui.signal(false);
    let view = ui.mount(provide(
        TaskRunner::from_executor(executor.clone()),
        column().p(20.).child(
            menu(
                "Root",
                open.clone(),
                button().id("anchor").child(text("Root")),
            )
            .child(
                submenu("First", first.clone())
                    .trigger_id("first")
                    .child(menu_item("First action").id("first-action")),
            )
            .child(menu_item("Plain").id("plain"))
            .child(
                submenu("Second", second)
                    .trigger_id("second")
                    .child(menu_item("Second action").id("second-action")),
            ),
        ),
    ));
    ui.prepare_frame();
    ui.prepare_frame();
    Menus {
        ui,
        view,
        open,
        first,
        executor,
        clock,
    }
}

impl Menus {
    /// Move the clock on `by`, running each task and frame as its sleep
    /// falls due.
    fn wait(&mut self, by: Duration) {
        let (ui, executor) = (&mut self.ui, &self.executor);
        let mut settle = || {
            while executor.borrow_mut().tick() > 0 {}
            ui.prepare_frame();
        };
        settle();
        self.clock.advance(self.clock.elapsed() + by, &mut settle);
        settle();
    }
    /// The pointer moved over the middle of `id`.
    fn hover(&mut self, id: &str) {
        let node = self.view.find(id).unwrap_or_else(|| panic!("{id}"));
        let b = self.ui.scene.borrow().bounds(node);
        self.ui.dispatch(InputEvent::PointerMove {
            x: b.x + b.width / 2.,
            y: b.y + b.height / 2.,
        });
        self.wait(Duration::ZERO);
    }
    fn key(&mut self, key: Key) {
        self.ui.dispatch(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::default(),
            repeat: false,
        });
        self.wait(Duration::ZERO);
    }
    /// Opened from the keyboard, focus in it.
    fn open(&mut self) {
        let anchor = self.view.find("anchor");
        self.ui.input.focus(&self.ui.scene, anchor);
        self.key(Key::ArrowDown);
        assert!(self.open.get());
    }
}

const MS: Duration = Duration::from_millis(1);
const WINDOWS: bool = cfg!(windows);
const LINUX: bool = cfg!(all(unix, not(target_os = "macos")));

/// Windows' menus open a submenu once the pointer has rested on its item
/// for the menu show delay (400 ms), and close an open one as long after
/// the pointer moves to another item (WPF's `MenuShowDelay`). GTK's open
/// one at once and close it 80 ms after (`OPEN_TIMEOUT`). macOS: at once.
#[test]
fn a_submenu_opens_and_closes_as_long_after_the_pointer_as_the_platforms() {
    let mut m = menus();
    m.open();
    m.hover("first");
    if WINDOWS {
        assert!(!m.first.get(), "not yet");
        m.wait(399 * MS);
        assert!(!m.first.get(), "not yet");
        m.wait(2 * MS);
    }
    assert!(m.first.get(), "open");
    m.hover("plain");
    let delay = if WINDOWS {
        400
    } else if LINUX {
        80
    } else {
        0
    };
    if delay > 0 {
        m.wait((delay - 1) * MS);
        assert!(m.first.get(), "kept {}ms", delay - 1);
        m.wait(2 * MS);
    }
    assert!(!m.first.get(), "closed");
    assert!(m.open.get(), "its menu open");
}

/// Crossing another item on the way into an open submenu keeps it open
/// where the platform waits before closing it (Windows, Linux).
#[test]
fn crossing_an_item_into_an_open_submenu_keeps_it_where_the_platform_waits() {
    let mut m = menus();
    m.open();
    m.hover("first");
    m.wait(401 * MS);
    assert!(m.first.get());
    m.hover("plain");
    m.wait(40 * MS);
    m.hover("first-action");
    m.wait(Duration::from_secs(1));
    assert_eq!(m.first.get(), WINDOWS || LINUX);
}

/// Moving from one submenu's item to another's switches them after the
/// platform's wait: the first stays open until the second opens.
#[test]
fn moving_to_another_submenus_item_switches_them_after_the_wait() {
    let mut m = menus();
    m.open();
    m.hover("first");
    m.wait(401 * MS);
    m.hover("second");
    let second = m
        .view
        .find("second")
        .and_then(|n| m.ui.semantics.borrow().get(n).and_then(|s| s.expanded));
    if WINDOWS || LINUX {
        assert!(m.first.get(), "the first kept while the pointer rests");
        assert_eq!(second, Some(false), "the second not open yet");
    }
    m.wait(401 * MS);
    let second = m
        .view
        .find("second")
        .and_then(|n| m.ui.semantics.borrow().get(n).and_then(|s| s.expanded));
    assert!(!m.first.get());
    assert_eq!(second, Some(true));
}

/// Escape in a submenu: on Linux every menu of the chain closes and focus
/// goes back to what opened the first, as GTK's popover menus cascade;
/// elsewhere the submenu alone, focus on its item, as Win32's and WPF's.
#[test]
fn escape_in_a_submenu_closes_what_the_platforms_close() {
    let mut m = menus();
    m.open();
    assert_eq!(m.ui.input.focused(), m.view.find("first"));
    m.key(Key::ArrowRight);
    assert!(m.first.get());
    assert_eq!(m.ui.input.focused(), m.view.find("first-action"));
    m.key(Key::Escape);
    assert!(!m.first.get());
    if LINUX {
        assert!(!m.open.get(), "the chain closed");
        assert_eq!(m.ui.input.focused(), m.view.find("anchor"));
    } else {
        assert!(m.open.get(), "its menu open");
        assert_eq!(m.ui.input.focused(), m.view.find("first"));
    }
}
