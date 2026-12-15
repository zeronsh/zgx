//! A menu's mnemonics (`View::access_key`) as Win32's, WPF's and GTK's: a
//! letter typed in the open menu chooses its item, or goes through those
//! sharing it; its place in the label is underlined while the keyboard
//! works the menu or Alt is held; assistive technology is told it. AppKit's
//! menus have none: there typing finds an item as before.
use std::{cell::Cell, rc::Rc};
use zgx::{
    compose::{ViewHandle, prelude::*},
    input::{InputEvent, Key, Modifiers, PointerButton},
    reactive::Signal,
    scene::{NodeId, NodeKind},
    widgets::Ui,
};

const MAC: bool = cfg!(target_os = "macos");

struct Menu {
    ui: Ui,
    view: ViewHandle,
    open: Signal<bool>,
    recent: Signal<bool>,
    saved: Rc<Cell<usize>>,
}

/// Open, Save, Print and Preview (both P), and a Recent submenu.
fn menu_of_mnemonics() -> Menu {
    let mut ui = Ui::new(600., 400.);
    let open = ui.signal(false);
    let recent = ui.signal(false);
    let saved = Rc::new(Cell::new(0));
    let save = saved.clone();
    let view = ui.mount(
        column().p(20.).child(
            menu("File", open.clone(), button().id("anchor").child("File"))
                .child(menu_item("Open").id("open").access_key('o'))
                .child(
                    menu_item("Save")
                        .id("save")
                        .access_key('s')
                        .on_click(move || save.set(save.get() + 1)),
                )
                .child(menu_item("Print").id("print").access_key('p'))
                .child(menu_item("Preview").id("preview").access_key('p'))
                .child(
                    submenu("Recent", recent.clone())
                        .trigger_id("recent")
                        .access_key('r')
                        .child(menu_item("Notes").id("notes")),
                ),
        ),
    );
    ui.prepare_frame();
    ui.prepare_frame();
    Menu {
        ui,
        view,
        open,
        recent,
        saved,
    }
}

impl Menu {
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.ui.dispatch(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.ui.prepare_frame();
    }
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::default());
    }
    fn typed(&mut self, letter: &str) {
        self.key(Key::Character(letter.into()));
    }
    fn focused(&self) -> Option<NodeId> {
        self.ui.input.focused()
    }
    fn find(&self, id: &str) -> Option<NodeId> {
        self.view.find(id)
    }
    /// Opened from the keyboard.
    fn open_by_keyboard(&mut self) {
        let anchor = self.find("anchor");
        self.ui.input.focus(&self.ui.scene, anchor);
        self.key(Key::ArrowDown);
        assert!(self.open.get());
    }
    /// Opened by a click on its button.
    fn open_by_pointer(&mut self) {
        let b = self.ui.scene.borrow().bounds(self.find("anchor").unwrap());
        let (x, y) = (b.x + 5., b.y + 5.);
        let button = PointerButton::Primary;
        self.ui.dispatch(InputEvent::PointerMove { x, y });
        self.ui.dispatch(InputEvent::PointerDown { x, y, button });
        self.ui.dispatch(InputEvent::PointerUp { x, y, button });
        self.ui.prepare_frame();
        assert!(self.open.get());
    }
    /// The text `id` underlines.
    fn underlined(&self, id: &str) -> String {
        let scene = self.ui.scene.borrow();
        let mut pending = vec![self.find(id).unwrap()];
        let mut out = String::new();
        while let Some(node) = pending.pop() {
            if let NodeKind::RichText { text } = scene.kind(node) {
                for run in text.runs() {
                    if run.underline.is_some() || run.font.underline.is_some() {
                        out.push_str(&text.text()[run.range.clone()]);
                    }
                }
            }
            pending.extend(scene.children(node).iter().rev().copied());
        }
        out
    }
}

#[test]
fn a_mnemonic_chooses_its_item_off_macos() {
    let mut m = menu_of_mnemonics();
    m.open_by_keyboard();
    m.typed("s");
    if MAC {
        // AppKit's menus have no mnemonics: typing finds Save, no more.
        assert_eq!(m.focused(), m.find("save"));
        assert_eq!(m.saved.get(), 0);
        assert!(m.open.get());
    } else {
        assert_eq!(m.saved.get(), 1, "chosen");
        assert!(!m.open.get(), "its menu closed");
    }
}

#[test]
fn items_sharing_a_mnemonic_take_turns_and_choose_nothing() {
    let mut m = menu_of_mnemonics();
    m.open_by_keyboard();
    m.typed("p");
    assert_eq!(m.focused(), m.find("print"));
    m.typed("p");
    // On macOS type-ahead goes on to the next item a repeated letter starts.
    assert_eq!(m.focused(), m.find("preview"));
    m.typed("p");
    assert_eq!(m.focused(), m.find("print"), "round again");
    assert!(m.open.get());
}

#[test]
fn a_submenus_mnemonic_opens_it_off_macos() {
    let mut m = menu_of_mnemonics();
    m.open_by_keyboard();
    m.typed("r");
    if MAC {
        // Typing finds it; its submenu opens under the highlight as
        // AppKit's does (here at once, with no task runner to wait), focus
        // staying on it.
        assert_eq!(m.focused(), m.find("recent"));
    } else {
        assert!(m.recent.get(), "opened");
        assert_eq!(m.focused(), m.find("notes"), "focus in it");
    }
}

#[test]
fn alt_and_a_letter_no_item_has_finds_nothing() {
    let mut m = menu_of_mnemonics();
    m.open_by_keyboard();
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };
    m.key_with(Key::Character("n".into()), alt);
    assert_eq!(m.focused(), m.find("open"), "still the first");
    m.key_with(Key::Character("s".into()), alt);
    assert_eq!(
        m.saved.get(),
        usize::from(!MAC),
        "Alt and a mnemonic chooses"
    );
}

/// Underlined while the keyboard works the menu, as Windows shows keyboard
/// cues and GTK a popover menu's mnemonics once the keyboard moves in it;
/// opened by the pointer, not until a key moves in it. Never on macOS.
#[test]
fn a_mnemonic_is_underlined_while_the_keyboard_works_the_menu() {
    let mut m = menu_of_mnemonics();
    m.open_by_pointer();
    assert_eq!(m.underlined("save"), "", "opened by the pointer");
    m.key(Key::ArrowDown);
    assert_eq!(m.underlined("save"), if MAC { "" } else { "S" });
    assert_eq!(m.underlined("preview"), if MAC { "" } else { "P" });
    m.key(Key::Escape);
    assert!(!m.open.get());
    m.open_by_pointer();
    assert_eq!(m.underlined("save"), "", "closed, they went");
    m.key(Key::Escape);
    m.open_by_keyboard();
    assert_eq!(m.underlined("open"), if MAC { "" } else { "O" });
}

/// Alt held shows them too, as Win32's and GTK's do.
#[test]
fn alt_held_underlines_a_mnemonic() {
    let mut m = menu_of_mnemonics();
    m.open_by_pointer();
    assert_eq!(m.underlined("open"), "");
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };
    zgx::input::set_held_modifiers(&m.ui.runtime, alt);
    m.ui.prepare_frame();
    assert_eq!(m.underlined("open"), if MAC { "" } else { "O" });
    zgx::input::set_held_modifiers(&m.ui.runtime, Modifiers::default());
    m.ui.prepare_frame();
    assert_eq!(m.underlined("open"), "");
}

#[test]
fn assistive_technology_is_told_the_mnemonic() {
    let mut m = menu_of_mnemonics();
    m.open_by_keyboard();
    let semantics = m.ui.semantics.borrow();
    for (id, key) in [("open", 'o'), ("preview", 'p'), ("recent", 'r')] {
        let node = semantics.get(m.find(id).unwrap()).unwrap();
        assert_eq!(node.access_key, Some(key), "{id}");
        assert!(!node.label.is_empty(), "{id} keeps its name");
    }
}
