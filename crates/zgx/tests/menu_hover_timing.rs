//! Menus as each platform's own: how long the pointer rests on an item
//! before its submenu opens or another closes, and what Escape in a submenu
//! closes. Timed on a virtual clock, so a busy machine's late wake can't
//! pass for a wait. macOS's as AppKit's were measured
//! (`scripts/macos_menu_survey.py`, docs/validation.md).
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

/// A menu of a submenu (taller than the items below its own), a plain item
/// and another submenu, under a button.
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
                    .child(menu_item("First action").id("first-action"))
                    .children((2..=5).map(|n| menu_item(format!("First action {n}")))),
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
        self.hover_at(id, 0.5);
    }
    /// The pointer moved over `id`, `across` of the way from its left to
    /// its right, halfway down.
    fn hover_at(&mut self, id: &str, across: f32) {
        let node = self.view.find(id).unwrap_or_else(|| panic!("{id}"));
        let b = self.ui.scene.borrow().bounds(node);
        self.ui.dispatch(InputEvent::PointerMove {
            x: b.x + b.width * across,
            y: b.y + b.height / 2.,
        });
        self.wait(Duration::ZERO);
    }
    fn expanded(&self, id: &str) -> Option<bool> {
        let node = self.view.find(id)?;
        self.ui
            .semantics
            .borrow()
            .get(node)
            .and_then(|s| s.expanded)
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
const MAC: bool = cfg!(target_os = "macos");

/// Windows' menus open a submenu once the pointer has rested on its item
/// for the menu show delay (400 ms), and close an open one as long after
/// the pointer moves to another item (WPF's `MenuShowDelay`). GTK's open
/// one at once and close it 80 ms after (`OPEN_TIMEOUT`). AppKit's open
/// one 200 ms after and close it at once, the pointer moving straight on.
#[test]
fn a_submenu_opens_and_closes_as_long_after_the_pointer_as_the_platforms() {
    let mut m = menus();
    m.open();
    m.hover("first");
    let opens = if WINDOWS {
        400
    } else if MAC {
        200
    } else {
        0
    };
    if opens > 0 {
        assert!(!m.first.get(), "not yet");
        m.wait((opens - 1) * MS);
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
/// where the platform waits before closing it (Windows, Linux); on macOS
/// only a pointer heading for the submenu (below, `aiming_…`), not one
/// going straight down first.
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
    } else {
        assert!(!m.first.get(), "AppKit's closes it at once");
    }
    if !LINUX {
        assert_eq!(second, Some(false), "the second not open yet");
    }
    m.wait(401 * MS);
    assert!(!m.first.get());
    assert_eq!(m.expanded("second"), Some(true));
}

/// AppKit's menus keep an open submenu while the pointer heads for it
/// across another item: that item takes over only once the pointer has
/// been on it 200 ms, whether it stopped or crawled. Win32's and GTK's
/// wait whichever way it moves.
#[test]
fn aiming_at_an_open_submenu_across_an_item_keeps_it_as_long_as_the_platforms() {
    let mut m = menus();
    m.open();
    m.hover("first");
    m.wait(401 * MS);
    assert!(m.first.get());
    // From the item's middle to the plain item's far end: towards the
    // submenu, which reaches below the plain item.
    m.hover_at("first", 0.6);
    m.hover_at("plain", 0.95);
    let kept = if WINDOWS {
        400
    } else if MAC {
        200
    } else {
        80
    };
    m.wait((kept - 1) * MS);
    assert!(m.first.get(), "kept {}ms", kept - 1);
    m.wait(2 * MS);
    assert!(!m.first.get(), "the plain item took over");
    // Reaching the submenu in time keeps it.
    m.hover("first");
    m.wait(401 * MS);
    m.hover_at("first", 0.6);
    m.hover_at("plain", 0.95);
    m.wait(40 * MS);
    m.hover("first-action");
    m.wait(Duration::from_secs(1));
    assert!(m.first.get(), "reached");
}

/// AppKit's menus open the submenu of an item the keyboard moves onto
/// after the pointer's wait, focus staying on the item; Win32's, WPF's and
/// GTK's open one only on Right (or Enter).
#[test]
fn the_keyboard_onto_a_submenus_item_opens_it_where_the_platform_does() {
    let mut m = menus();
    m.open();
    m.key(Key::ArrowDown);
    m.key(Key::ArrowUp);
    assert_eq!(m.ui.input.focused(), m.view.find("first"));
    m.wait(199 * MS);
    assert!(!m.first.get());
    m.wait(2 * MS);
    assert_eq!(m.first.get(), MAC);
    assert_eq!(m.ui.input.focused(), m.view.find("first"), "focus stays");
    // And the keyboard moving on closes it at once.
    m.key(Key::ArrowDown);
    assert!(!m.first.get());
}

/// Escape in a submenu: on Linux and macOS every menu of the chain closes
/// and focus goes back to what opened the first, as GTK's popover menus
/// cascade and AppKit's close (measured); on Windows the submenu alone,
/// focus on its item, as Win32's and WPF's.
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
    if !WINDOWS {
        assert!(!m.open.get(), "the chain closed");
        assert_eq!(m.ui.input.focused(), m.view.find("anchor"));
    } else {
        assert!(m.open.get(), "its menu open");
        assert_eq!(m.ui.input.focused(), m.view.find("first"));
    }
}
