//! The tree view: the keyboard (moving, opening, closing, typeahead,
//! activating), what assistive technology hears, children loaded as an
//! item opens, thousands of rows, right to left, and the pointer.
use std::{cell::RefCell, rc::Rc};
use zgx::{
    compose::{ViewHandle, prelude::*},
    input::{InputEvent, Key, Modifiers, PointerButton},
    reactive::Signal,
    scene::{Direction, NodeId},
    semantics::Role,
    widgets::Ui,
};
use zgx_components::*;

struct Fixture {
    ui: Ui,
    view: ViewHandle,
    open: Signal<Vec<String>>,
    selected: Signal<Option<String>>,
    activated: Rc<RefCell<Vec<String>>>,
    /// The lazily loaded children of `b`, once loaded.
    loaded: Signal<Option<Vec<TreeItem>>>,
}

fn fixture(big: usize) -> Fixture {
    let mut ui = Ui::new(400., 400.);
    let open = ui.signal(Vec::<String>::new());
    let selected = ui.signal(None::<String>);
    let activated = Rc::new(RefCell::new(Vec::new()));
    let loaded = ui.signal(None::<Vec<TreeItem>>);
    let (log, lazy) = (activated.clone(), loaded.clone());
    let children = move |parent: Option<&str>| match parent {
        None => TreeChildren::Ready(vec![
            TreeItem::parent("a", "Alpha"),
            TreeItem::parent("b", "Beta"),
            TreeItem::leaf("c", "Charlie"),
        ]),
        Some("a") => TreeChildren::Ready(vec![
            TreeItem::leaf("a1", "Apple"),
            TreeItem::parent("a2", "Avocado"),
        ]),
        Some("a2") => TreeChildren::Ready(
            (0..big)
                .map(|i| TreeItem::leaf(format!("x{i}"), format!("Item {i}")))
                .collect(),
        ),
        Some("b") => match lazy.get() {
            Some(items) => TreeChildren::Ready(items),
            None => TreeChildren::Loading,
        },
        Some(_) => TreeChildren::Ready(Vec::new()),
    };
    let view = ui.mount(column().id("root").w(300.).h(400.).child(tree(
        "Files",
        children,
        open.clone(),
        selected.clone(),
        move |id| log.borrow_mut().push(id.to_owned()),
    )));
    ui.prepare_frame();
    ui.prepare_frame();
    Fixture {
        ui,
        view,
        open,
        selected,
        activated,
        loaded,
    }
}
fn key(ui: &mut Ui, key: Key) {
    ui.dispatch(InputEvent::KeyDown {
        key,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    ui.prepare_frame();
}
fn with_role(ui: &Ui, role: Role) -> Vec<NodeId> {
    let scene = ui.scene.borrow();
    let semantics = ui.semantics.borrow();
    let mut out = Vec::new();
    let mut pending = vec![scene.root()];
    while let Some(n) = pending.pop() {
        if semantics.get(n).is_some_and(|s| s.role == role) {
            out.push(n);
        }
        pending.extend(scene.children(n).iter().rev().copied());
    }
    out
}
fn labels(ui: &Ui) -> Vec<String> {
    with_role(ui, Role::TreeItem)
        .iter()
        .map(|n| ui.semantics.borrow().get(*n).unwrap().label.to_string())
        .collect()
}
fn focus_tree(f: &mut Fixture) -> NodeId {
    let tree = with_role(&f.ui, Role::Tree)[0];
    f.ui.input.focus(&f.ui.scene, Some(tree));
    f.ui.prepare_frame();
    tree
}

#[test]
fn the_keyboard_moves_opens_closes_and_activates() {
    let mut f = fixture(3);
    assert_eq!(labels(&f.ui), ["Alpha", "Beta", "Charlie"]);
    let tree = focus_tree(&mut f);
    assert_eq!(
        f.selected.get().as_deref(),
        Some("a"),
        "focused: the first is current"
    );
    key(&mut f.ui, Key::ArrowRight);
    assert_eq!(f.open.get(), ["a"], "Right opens it");
    assert_eq!(
        labels(&f.ui),
        ["Alpha", "Apple", "Avocado", "Beta", "Charlie"]
    );
    key(&mut f.ui, Key::ArrowRight);
    assert_eq!(f.selected.get().as_deref(), Some("a1"), "then enters it");
    key(&mut f.ui, Key::ArrowLeft);
    assert_eq!(
        f.selected.get().as_deref(),
        Some("a"),
        "Left goes to the parent"
    );
    key(&mut f.ui, Key::ArrowLeft);
    assert!(f.open.get().is_empty(), "then closes it");
    key(&mut f.ui, Key::End);
    assert_eq!(f.selected.get().as_deref(), Some("c"));
    key(&mut f.ui, Key::Home);
    key(&mut f.ui, Key::Character("c".into()));
    assert_eq!(f.selected.get().as_deref(), Some("c"), "typeahead");
    key(&mut f.ui, Key::Enter);
    assert_eq!(*f.activated.borrow(), ["c"]);
    // Focus stays on the tree; the current row is its active descendant.
    assert_eq!(f.ui.input.focused(), Some(tree));
    let charlie = with_role(&f.ui, Role::TreeItem)[2];
    let semantics = f.ui.semantics.borrow();
    assert_eq!(
        semantics.get(tree).unwrap().active_descendant,
        Some(charlie)
    );
    let node = semantics.get(charlie).unwrap();
    assert_eq!(
        (
            node.level,
            node.position_in_set,
            node.size_of_set,
            node.selected
        ),
        (Some(1), Some(3), Some(3), Some(true))
    );
}

#[test]
fn children_load_as_an_item_opens_and_thousands_stay_virtual() {
    let mut f = fixture(2000);
    focus_tree(&mut f);
    key(&mut f.ui, Key::ArrowDown);
    key(&mut f.ui, Key::ArrowRight);
    assert_eq!(f.open.get(), ["b"]);
    assert!(labels(&f.ui).contains(&"Loading…".to_owned()));
    f.loaded.set(Some(vec![TreeItem::leaf("b1", "Banana")]));
    f.ui.prepare_frame();
    assert_eq!(labels(&f.ui), ["Alpha", "Beta", "Banana", "Charlie"]);
    let banana = with_role(&f.ui, Role::TreeItem)[2];
    assert_eq!(f.ui.semantics.borrow().get(banana).unwrap().level, Some(2));
    // Two thousand under Avocado: only what shows is built.
    f.open.set(vec!["a".into(), "a2".into()]);
    f.ui.prepare_frame();
    f.ui.prepare_frame();
    let built = with_role(&f.ui, Role::TreeItem).len();
    assert!(built < 40, "{built} rows built");
    key(&mut f.ui, Key::End);
    f.ui.prepare_frame();
    assert_eq!(f.selected.get().as_deref(), Some("c"));
    assert!(
        labels(&f.ui).contains(&"Charlie".to_owned()),
        "scrolled to it"
    );
}

#[test]
fn right_to_left_left_opens() {
    let mut f = fixture(3);
    let root = f.view.find("root").unwrap();
    f.ui.scene
        .borrow_mut()
        .set_direction(root, Some(Direction::Rtl));
    f.ui.prepare_frame();
    focus_tree(&mut f);
    key(&mut f.ui, Key::ArrowRight);
    assert!(f.open.get().is_empty(), "Right goes back, right to left");
    key(&mut f.ui, Key::ArrowLeft);
    assert_eq!(f.open.get(), ["a"]);
}

#[test]
fn assistive_technology_opens_and_closes_a_branch_without_choosing_it() {
    let mut f = fixture(3);
    let ask = |f: &mut Fixture, row: NodeId, open: bool| {
        let asked = InputEvent::Action(zgx::actions::Action::new(zgx::actions::SetExpanded(open)));
        let taken =
            f.ui.input
                .dispatch_to(&f.ui.scene, row, asked)
                .default_prevented;
        f.ui.prepare_frame();
        taken
    };
    let alpha = with_role(&f.ui, Role::TreeItem)[0];
    assert!(ask(&mut f, alpha, true));
    assert_eq!(f.open.get(), ["a"]);
    assert_eq!(
        labels(&f.ui),
        ["Alpha", "Apple", "Avocado", "Beta", "Charlie"]
    );
    assert_eq!(f.selected.get(), None, "opening chooses nothing");
    let alpha = with_role(&f.ui, Role::TreeItem)[0];
    assert!(ask(&mut f, alpha, false));
    assert!(f.open.get().is_empty());
    // A leaf has nothing to open: the ask is left to the host.
    let charlie = *with_role(&f.ui, Role::TreeItem).last().unwrap();
    assert!(!ask(&mut f, charlie, true));
    assert!(f.activated.borrow().is_empty());
}

#[test]
fn the_chevron_opens_a_click_chooses_and_a_double_click_activates() {
    let mut f = fixture(3);
    let rows = with_role(&f.ui, Role::TreeItem);
    let b = f.ui.scene.borrow().bounds(rows[0]);
    let button = PointerButton::Primary;
    // The chevron, at the row's start.
    let (x, y) = (b.x + 6., b.y + b.height / 2.);
    f.ui.dispatch(InputEvent::PointerDown { x, y, button });
    f.ui.dispatch(InputEvent::PointerUp { x, y, button });
    f.ui.prepare_frame();
    assert_eq!(f.open.get(), ["a"]);
    assert_eq!(f.selected.get(), None, "the chevron chooses nothing");
    let charlie = *with_role(&f.ui, Role::TreeItem).last().unwrap();
    let c = f.ui.scene.borrow().bounds(charlie);
    let (x, y) = (c.x + 60., c.y + c.height / 2.);
    f.ui.dispatch_with_modifiers(
        InputEvent::PointerDown { x, y, button },
        Modifiers::default(),
    );
    f.ui.dispatch_with_modifiers(InputEvent::PointerUp { x, y, button }, Modifiers::default());
    assert_eq!(f.selected.get().as_deref(), Some("c"));
    f.ui.dispatch_with_modifiers(
        InputEvent::PointerDown { x, y, button },
        Modifiers::default(),
    );
    f.ui.dispatch_with_modifiers(InputEvent::PointerUp { x, y, button }, Modifiers::default());
    assert_eq!(*f.activated.borrow(), ["c"]);
}

#[test]
fn an_open_branch_moves_between_parents_that_follow_the_same_signal() {
    let mut ui = Ui::new(400., 400.);
    let location = ui.signal("b");
    let source = location.clone();
    let selected = ui.signal(Some("child".to_owned()));
    let open = ui.signal(vec!["a".into(), "b".into(), "child".into()]);
    let _view = ui.mount(tree(
        "Files",
        move |parent| {
            TreeChildren::Ready(match parent {
                None => vec![TreeItem::parent("a", "A"), TreeItem::parent("b", "B")],
                Some("child") => vec![TreeItem::leaf("leaf", "Leaf")],
                Some(id) if id == source.get() => vec![TreeItem::parent("child", "Child")],
                _ => vec![],
            })
        },
        open,
        selected.clone(),
        |_| {},
    ));
    let tree = with_role(&ui, Role::Tree)[0];
    ui.input.focus(&ui.scene, Some(tree));
    for (parent, expected) in [
        ("a", ["A", "Child", "Leaf", "B"]),
        ("b", ["A", "B", "Child", "Leaf"]),
    ] {
        location.set(parent);
        ui.prepare_frame();
        assert_eq!(labels(&ui), expected);
        selected.set(Some("child".into()));
        key(&mut ui, Key::ArrowRight);
        assert_eq!(selected.get().as_deref(), Some("leaf"));
    }
}

#[test]
fn toggling_a_branch_only_reads_the_children_being_opened() {
    let mut ui = Ui::new(300., 300.);
    let reads = Rc::new(RefCell::new(Vec::new()));
    let seen = reads.clone();
    let open = ui.signal(vec!["a".to_string()]);
    let _view = ui.mount(tree(
        "Files",
        move |parent| {
            seen.borrow_mut().push(parent.map(str::to_owned));
            TreeChildren::Ready(match parent {
                None => vec![TreeItem::parent("a", "A"), TreeItem::parent("b", "B")],
                Some(id) => vec![TreeItem::leaf(format!("{id}1"), "File")],
            })
        },
        open.clone(),
        ui.signal(None),
        |_| {},
    ));
    ui.prepare_frame();
    reads.borrow_mut().clear();
    open.set(vec!["a".into(), "b".into()]);
    ui.prepare_frame();
    assert_eq!(&*reads.borrow(), &[Some("b".to_owned())]);
    reads.borrow_mut().clear();
    open.set(vec!["a".into()]);
    ui.prepare_frame();
    assert!(reads.borrow().is_empty());
}

#[test]
fn plus_minus_and_star_open_and_close_off_macos() {
    let mut f = fixture(3);
    focus_tree(&mut f);
    // As GTK's, WPF's and Win32's trees; AppKit's outline takes neither,
    // and they search there as any letter does.
    key(&mut f.ui, Key::Character("+".into()));
    let off_macos = !cfg!(target_os = "macos");
    assert_eq!(f.open.get().len(), usize::from(off_macos), "+ opens");
    key(&mut f.ui, Key::Character("-".into()));
    assert!(f.open.get().is_empty(), "- closes");
    // * opens all under it on Windows (WPF's ExpandSubtree, Win32's), it
    // alone on Linux (GTK's expander).
    key(&mut f.ui, Key::Character("*".into()));
    let want: &[&str] = if cfg!(windows) {
        &["a", "a2"]
    } else if off_macos {
        &["a"]
    } else {
        &[]
    };
    assert_eq!(f.open.get(), want);
    assert_eq!(f.selected.get().as_deref(), Some("a"));
}

#[test]
fn page_keys_go_to_the_last_row_showing_then_a_page_on_off_macos() {
    let mut f = fixture(40);
    f.open.set(vec!["a".into(), "a2".into()]);
    f.ui.prepare_frame();
    focus_tree(&mut f);
    assert_eq!(f.selected.get().as_deref(), Some("a"));
    // 400 high: 15 rows of 26 show whole. Rows: Alpha, Apple, Avocado,
    // then x0, x1, …
    key(&mut f.ui, Key::PageDown);
    if cfg!(target_os = "macos") {
        // AppKit's outline only scrolls.
        assert_eq!(f.selected.get().as_deref(), Some("a"));
        return;
    }
    assert_eq!(
        f.selected.get().as_deref(),
        Some("x11"),
        "the last whole row"
    );
    key(&mut f.ui, Key::PageDown);
    assert_eq!(f.selected.get().as_deref(), Some("x25"), "then a page on");
    key(&mut f.ui, Key::PageUp);
    assert_eq!(
        f.selected.get().as_deref(),
        Some("x11"),
        "the first whole row"
    );
    key(&mut f.ui, Key::PageUp);
    assert_eq!(f.selected.get().as_deref(), Some("a"));
}

#[test]
fn one_letter_again_goes_through_the_items_it_starts() {
    let mut f = fixture(3);
    f.open.set(vec!["a".into()]);
    f.ui.prepare_frame();
    focus_tree(&mut f);
    let mut seen = Vec::new();
    for _ in 0..4 {
        key(&mut f.ui, Key::Character("a".into()));
        seen.push(f.selected.get().unwrap());
    }
    assert_eq!(seen, ["a1", "a2", "a", "a1"]);
    // Two letters still search for both: "a" goes on to Avocado, "ap"
    // back to Apple.
    std::thread::sleep(std::time::Duration::from_millis(800));
    key(&mut f.ui, Key::Character("a".into()));
    assert_eq!(f.selected.get().as_deref(), Some("a2"));
    key(&mut f.ui, Key::Character("p".into()));
    assert_eq!(f.selected.get().as_deref(), Some("a1"));
}
