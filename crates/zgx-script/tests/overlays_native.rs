//! The overlays area's menu items in a native tree, as the bindings write
//! them: a menu's item, drawing its label, closes its menu as it is chosen,
//! as a Rust or script item does, and one that keeps it open leaves it.
//!
//! Its own binary: it needs the `native` feature, which the area binaries
//! are built without.
use zgx::input::{InputEvent, PointerButton};
use zgx::reactive::Signal;
use zgx::scene::{NodeId, NodeKind};
use zgx::semantics::Role;
use zgx::widgets::Ui;
use zgx_script::native::areas::overlays::{extra as oextra, kind as okind};
use zgx_script::native::{RawNode, RawProp, RawTree, extra, flag, kind, tag};

/// A flat tree as the bindings write one: nodes after their children.
#[derive(Default)]
struct Flat {
    nodes: Vec<RawNode>,
    props: Vec<RawProp>,
    kids: Vec<u32>,
}
impl Flat {
    fn add(&mut self, kind: u16, props: Vec<RawProp>, kids: &[u32]) -> u32 {
        self.nodes.push(RawNode {
            kind,
            flags: if kind >= okind::MODAL { flag::AREA } else { 0 },
            props: self.props.len() as u32,
            props_len: props.len() as u32,
            kids: self.kids.len() as u32,
            kids_len: kids.len() as u32,
        });
        self.props.extend(props);
        self.kids.extend_from_slice(kids);
        self.nodes.len() as u32 - 1
    }
    fn raw(&self) -> RawTree {
        RawTree {
            nodes: self.nodes.as_ptr(),
            nodes_len: self.nodes.len(),
            props: self.props.as_ptr(),
            props_len: self.props.len(),
            kids: self.kids.as_ptr(),
            kids_len: self.kids.len(),
        }
    }
}
fn prop(prop: u16, tag: u8, a: u64, word: u32) -> RawProp {
    RawProp {
        prop,
        tag,
        slot: 0,
        word,
        a,
        b: 0,
        c: 0,
    }
}
fn str_prop(p: u16, s: &'static str) -> RawProp {
    RawProp {
        b: s.len() as u64,
        ..prop(p, tag::STR, s.as_ptr() as u64, 0)
    }
}

/// The node drawing `text`, and every menu item's node.
fn nodes(ui: &Ui, text: &str) -> (Option<NodeId>, Vec<NodeId>) {
    let scene = ui.scene.borrow();
    let semantics = ui.semantics.borrow();
    let (mut drawn, mut items) = (None, Vec::new());
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if let NodeKind::Text { text: t, .. } = scene.kind(at)
            && **t == *text
        {
            drawn = Some(at);
        }
        if semantics.get(at).is_some_and(|n| n.role == Role::MenuItem) {
            items.push(at);
        }
        stack.extend(scene.children(at).iter().copied());
    }
    (drawn, items)
}

/// A menu open by `open` with one item, "Alpha", kept open if `keep_open`.
fn menu(ui: &mut Ui, open: &Signal<bool>, keep_open: bool) {
    zgx_script::native::areas::overlays::enable();
    let mut t = Flat::default();
    let anchor = t.add(kind::TEXT, vec![str_prop(extra::TEXT, "Menu")], &[]);
    let mut own = vec![str_prop(extra::LABEL, "Alpha")];
    if keep_open {
        own.push(prop(oextra::KEEP_OPEN, tag::BOOL, 0, 1));
    }
    let item = t.add(okind::MENU_ITEM, own, &[]);
    let raw_open = open.clone().into_raw() as u64;
    let menu = t.add(
        okind::MENU,
        vec![prop(oextra::OPEN, tag::STATE_BOOL, raw_open, 0)],
        &[anchor, item],
    );
    t.add(kind::COLUMN, vec![], &[menu]);
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&t.raw()) });
    ui.prepare_frame();
}

fn click(ui: &mut Ui, at: NodeId) {
    let b = ui.scene.borrow().bounds(at);
    let (x, y) = (b.x + b.width / 2., b.y + b.height / 2.);
    let button = PointerButton::Primary;
    ui.dispatch(InputEvent::PointerDown { x, y, button });
    ui.dispatch(InputEvent::PointerUp { x, y, button });
    ui.prepare_frame();
}

#[test]
fn a_native_menu_item_draws_its_label_and_closes_its_menu_as_it_is_chosen() {
    let mut ui = Ui::new(480., 640.);
    let open = ui.signal(true);
    menu(&mut ui, &open, false);
    let (drawn, items) = nodes(&ui, "Alpha");
    assert_eq!(items.len(), 1, "one menu item, named as one");
    let label = ui.semantics.borrow().get(items[0]).unwrap().label.clone();
    assert_eq!(label, "Alpha");
    assert!(drawn.is_some(), "the item draws its label");
    click(&mut ui, items[0]);
    assert!(!open.get(), "chosen, the item closes its menu");
}

#[test]
fn a_native_menu_item_keeping_it_open_leaves_its_menu_open() {
    let mut ui = Ui::new(480., 640.);
    let open = ui.signal(true);
    menu(&mut ui, &open, true);
    let (_, items) = nodes(&ui, "Alpha");
    click(&mut ui, items[0]);
    assert!(open.get(), "a keep_open item leaves its menu open");
}
