//! The text area's options in a native tree, as the bindings write them:
//! selection colours followed from states (a whole-number state's
//! `0xRRGGBBAA`, below 0 the theme's), read back from the highlight.
//!
//! Its own binary: it needs the `native` feature, which the area binaries
//! are built without.
use zgx::reactive::Signal;
use zgx::scene::{Color, NodeId, NodeKind};
use zgx::widgets::Ui;
use zgx_script::native::areas::text::extra as text;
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
        let area = props.iter().any(|p| p.prop >= extra::AREA);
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
    fn text(&mut self, s: &'static str) -> u32 {
        let p = RawProp {
            prop: extra::TEXT,
            tag: tag::STR,
            slot: 0,
            word: 0,
            a: s.as_ptr() as usize as u64,
            b: s.len() as u64,
            c: 0,
        };
        self.add(kind::TEXT, vec![p], &[])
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
/// A state's handle, as the bindings lend one.
fn state<T: 'static>(s: &Signal<T>) -> u64 {
    s.clone().into_raw() as usize as u64
}

/// The text nodes mounted, in the scene's order.
fn texts(ui: &Ui) -> Vec<NodeId> {
    let scene = ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if matches!(scene.kind(at), NodeKind::Text { .. }) {
            out.push(at);
        }
        stack.extend(scene.children(at).iter().rev().copied());
    }
    out
}

#[test]
fn selection_colours_follow_their_states() {
    zgx_script::native::areas::enable_all();
    let mut ui = Ui::new(400., 300.);
    let rt = ui.runtime.clone();
    let (wash, ink) = (rt.signal(-1_i64), rt.signal(-1_i64));
    let mut t = Flat::default();
    let given = t.text("Given");
    let given = t.add(
        kind::COLUMN,
        vec![
            prop(text::SELECTABLE, tag::BOOL, 1, 0),
            prop(text::SELECTION_COLOR, tag::STATE_INT, 0, state(&wash)),
            prop(text::SELECTED_TEXT_COLOR, tag::STATE_INT, 0, state(&ink)),
        ],
        &[given],
    );
    let plain = t.text("Plain");
    let plain = t.add(
        kind::COLUMN,
        vec![prop(text::SELECTABLE, tag::BOOL, 1, 0)],
        &[plain],
    );
    t.add(kind::COLUMN, vec![], &[given, plain]);
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&t.raw()) });
    ui.prepare_frame();
    let found = texts(&ui);
    assert_eq!(found.len(), 2);
    let (given, plain) = (found[0], found[1]);
    let highlight = |ui: &mut Ui, at: NodeId| {
        assert!(ui.select_all_text(at));
        ui.prepare_frame();
        let h = ui.scene.borrow().text_highlight(at).unwrap().clone();
        (h.color, h.text_color)
    };
    // Below 0: the theme's, as with none given.
    let theirs = highlight(&mut ui, plain);
    assert_eq!(highlight(&mut ui, given), theirs);
    wash.set(0x0000_ff80);
    ink.set(0xff00_00ff);
    ui.prepare_frame();
    assert_eq!(
        highlight(&mut ui, given),
        (Color(0, 0, 255, 128), Some(Color(255, 0, 0, 255)))
    );
    wash.set(-1);
    ui.prepare_frame();
    assert_eq!(highlight(&mut ui, given).0, theirs.0);
}
