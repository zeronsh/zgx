//! The editing area's options on an input in a native tree, as the bindings
//! write them: read back from the editor they made (a password field's
//! mask and copy, its input mode, read-only followed, the drop caret).
//!
//! Its own binary: it needs the `native` feature, which the area binaries
//! are built without.
use zgx::reactive::Signal;
use zgx::scene::NodeId;
use zgx::text_edit::InputMode;
use zgx::widgets::{EditorHandle, Ui};
use zgx_script::native::areas::editing::{self, extra as eextra};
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
        let area = props.iter().any(|p| p.prop >= 0xF100);
        self.nodes.push(RawNode {
            kind,
            flags: if area { flag::AREA } else { 0 },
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
fn prop(prop: u16, tag: u8, word: u32, a: u64) -> RawProp {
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
fn on(p: u16, yes: bool) -> RawProp {
    prop(p, tag::BOOL, u32::from(yes), 0)
}
/// A state's handle, as the bindings lend one.
fn state<T: 'static>(s: &Signal<T>) -> u64 {
    s.clone().into_raw() as usize as u64
}

/// The editors mounted, in the scene's order.
fn editors(ui: &Ui) -> Vec<EditorHandle> {
    let ids: Vec<NodeId> = {
        let scene = ui.scene.borrow();
        let mut out = Vec::new();
        let mut stack = vec![scene.root()];
        while let Some(at) = stack.pop() {
            out.push(at);
            stack.extend(scene.children(at).iter().rev().copied());
        }
        out
    };
    ids.into_iter().filter_map(|id| ui.editor(id)).collect()
}

#[test]
fn an_inputs_options_reach_its_editor() {
    editing::enable();
    let mut ui = Ui::new(400., 300.);
    let rt = ui.runtime.clone();
    let (password, plain) = (rt.signal("hunter2".to_owned()), rt.signal(String::new()));
    let locked = rt.signal(true);
    let mut t = Flat::default();
    let secure = t.add(
        kind::INPUT,
        vec![
            prop(extra::INPUT_VALUE, tag::STATE_STR, 0, state(&password)),
            on(eextra::SECURE, true),
            prop(eextra::INPUT_MODE, 0, 5, 0),
            on(eextra::DROP_CARET, false),
        ],
        &[],
    );
    let other = t.add(
        kind::INPUT,
        vec![
            prop(extra::INPUT_VALUE, tag::STATE_STR, 0, state(&plain)),
            prop(eextra::READ_ONLY, tag::STATE_BOOL, 0, state(&locked)),
        ],
        &[],
    );
    t.add(kind::COLUMN, vec![], &[secure, other]);
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&t.raw()) });
    ui.prepare_frame();
    let found = editors(&ui);
    assert_eq!(found.len(), 2);
    let (secure, other) = (&found[0], &found[1]);
    assert!(secure.is_secure() && !other.is_secure());
    assert_eq!(secure.input_mode(), InputMode::Email);
    assert_eq!(other.input_mode(), InputMode::Text);
    assert!(!secure.shows_drop_caret() && other.shows_drop_caret());
    // A password's text never leaves it.
    secure.select_all();
    assert_eq!(secure.copy(), "");
    // Read-only as its state says.
    assert!(other.is_read_only() && !secure.is_read_only());
    locked.set(false);
    ui.prepare_frame();
    assert!(!other.is_read_only());
}
