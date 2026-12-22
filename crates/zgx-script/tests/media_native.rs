//! The media area's options in a native tree, as the bindings write them:
//! an SVG's tint followed from a state (a whole-number state's
//! `0xRRGGBBAA`, below 0 none), read back from the scene.
//!
//! Its own binary: it needs the `native` feature, which the area binaries
//! are built without.
use zgx::reactive::Signal;
use zgx::scene::{Color, NodeKind};
use zgx::widgets::Ui;
use zgx_script::native::areas::media::{extra as media, kind as media_kind};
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
fn prop(prop: u16, tag: u8, a: u64, b: u64) -> RawProp {
    RawProp {
        prop,
        tag,
        slot: 0,
        word: 0,
        a,
        b,
        c: 0,
    }
}
/// A state's handle, as the bindings lend one.
fn state<T: 'static>(s: &Signal<T>) -> u64 {
    s.clone().into_raw() as usize as u64
}

/// The tint of the scene's one SVG.
fn tint(ui: &mut Ui) -> Option<Color> {
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let mut todo = vec![scene.root()];
    while let Some(at) = todo.pop() {
        if let NodeKind::Svg(svg) = scene.kind(at) {
            return svg.tint();
        }
        todo.extend_from_slice(scene.children(at));
    }
    panic!("no svg")
}

#[test]
fn an_svgs_tint_follows_its_state() {
    let mut ui = Ui::new(400., 300.);
    let shade = ui.runtime.signal(0xff00_00ff_i64);
    let code = r#"<svg viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
    let mut t = Flat::default();
    let svg = t.add(
        media_kind::SVG,
        vec![
            prop(
                media::CODE,
                tag::STR,
                code.as_ptr() as u64,
                code.len() as u64,
            ),
            prop(media::TINT, tag::STATE_INT, state(&shade), 0),
        ],
        &[],
    );
    t.add(kind::COLUMN, vec![], &[svg]);
    // SAFETY: a whole tree, live through the call.
    ui.mount(unsafe { zgx_script::native::build(&t.raw()) });
    assert_eq!(tint(&mut ui), Some(Color(255, 0, 0, 255)));
    shade.set(0x0000_ffff);
    assert_eq!(tint(&mut ui), Some(Color(0, 0, 255, 255)));
    // Below 0: none.
    shade.set(-1);
    assert_eq!(tint(&mut ui), None);
}
