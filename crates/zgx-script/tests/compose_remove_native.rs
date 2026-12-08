//! A native tree's element a native owner removes is made once, so it is
//! hidden rather than not built: kept with its state, and as the removal is
//! taken back it shows again as it was. Hidden, it is what an absent one is:
//! no room in layout, no accessible node, no focus or tab stop, no hits, no
//! paint, and no work a frame beyond its flag. (A script's element is not
//! built, and built fresh as the removal goes: `composition_targets`.)
//! A script owner reaches a native tree's elements as a native owner does
//! (`a_script_owner_adds_at_wraps_and_filters_a_native_trees_elements`).
//!
//! Its own binary: it needs the `native` feature, which the area binaries
//! are built without.
use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use zgx::input::{InputEvent, Key, Modifiers, PointerButton};
use zgx::reactive::Signal;
use zgx::scene::{NodeId, NodeKind, Rect};
use zgx::widgets::Ui;
use zgx_desktop::accessibility::AccessibilityTree;
use zgx_script::native::{RawNode, RawProp, RawTree, extra, flag, kind, prop_names, tag};
use zgx_script::{Composition, Placement};

/// Texts in the removed element past its button and input: what a frame
/// would walk, were its subtree walked.
const FILLER: usize = 60;
/// What a removed element's mount point (the node holding it hidden, the
/// regions beside it) costs a walk beside an absent one, at most: a few
/// nodes, each measured and placed a few times. Far below `FILLER`, and the
/// same for a subtree four times as large.
const FLAG: usize = 20;

/// A flat tree as the bindings write one: nodes after their children.
#[derive(Default)]
struct Flat {
    nodes: Vec<RawNode>,
    props: Vec<RawProp>,
    kids: Vec<u32>,
}
impl Flat {
    fn add(&mut self, kind: u16, props: Vec<RawProp>, kids: &[u32]) -> u32 {
        let named = props
            .iter()
            .any(|p| (extra::ID..=extra::LABEL).contains(&p.prop));
        self.nodes.push(RawNode {
            kind,
            flags: if named { flag::NAMED } else { 0 },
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
fn str_prop(p: u16, s: &'static str) -> RawProp {
    prop(p, tag::STR, s.as_ptr() as u64, s.len() as u64)
}
fn num(name: &str, value: f64) -> RawProp {
    let at = prop_names().position(|n| n == name).unwrap();
    prop(at as u16, tag::NUM, value.to_bits(), 0)
}
unsafe extern "C" fn bump(data: *mut c_void, _: *mut c_void) {
    // SAFETY: a `Cell` of the test's, live as long as its view.
    let count = unsafe { &*data.cast::<Cell<u32>>() };
    count.set(count.get() + 1);
}
fn clicked(count: &Rc<Cell<u32>>) -> RawProp {
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) = bump;
    prop(
        extra::ON_CLICK,
        tag::FN,
        f as usize as u64,
        Rc::as_ptr(count) as u64,
    )
}

/// The clicks each button heard.
#[derive(Default)]
struct Clicks {
    a: Rc<Cell<u32>>,
    inside: Rc<Cell<u32>>,
    b: Rc<Cell<u32>>,
}

/// A column: a text `top` holds, buttons A and B and, between them if
/// `gone`, the element `#gone` (a button, an input holding its own text,
/// and `gone` texts).
fn app(ui: &mut Ui, gone: Option<usize>, top: &Signal<String>, clicks: &Clicks) {
    let mut t = Flat::default();
    // The view holds its own count of the state (`Signal::into_raw`).
    let top = prop(
        extra::TEXT,
        tag::STATE_STR,
        top.clone().into_raw() as u64,
        0,
    );
    let mut kids = vec![t.add(kind::TEXT, vec![top], &[])];
    let size = || [num("w", 120.), num("h", 30.)];
    let a = t.add(kind::TEXT, vec![str_prop(extra::TEXT, "A")], &[]);
    let mut props = vec![str_prop(extra::ID, "a"), clicked(&clicks.a)];
    props.extend(size());
    kids.push(t.add(kind::BUTTON, props, &[a]));
    if let Some(filler) = gone {
        let inside = t.add(kind::TEXT, vec![str_prop(extra::TEXT, "Inside")], &[]);
        let mut props = vec![clicked(&clicks.inside)];
        props.extend(size());
        let inside = t.add(kind::BUTTON, props, &[inside]);
        let mut props = vec![str_prop(extra::LABEL, "Note")];
        props.extend(size());
        let note = t.add(kind::INPUT, props, &[]);
        let filler: Vec<u32> = (0..filler)
            .map(|i| {
                let text: &'static str = Box::leak(format!("Gone {i}").into_boxed_str());
                t.add(kind::TEXT, vec![str_prop(extra::TEXT, text)], &[])
            })
            .collect();
        let filler = t.add(kind::COLUMN, vec![], &filler);
        kids.push(t.add(
            kind::COLUMN,
            vec![str_prop(extra::ID, "gone"), num("w", 120.)],
            &[inside, note, filler],
        ));
    }
    let b = t.add(kind::TEXT, vec![str_prop(extra::TEXT, "B")], &[]);
    let mut props = vec![str_prop(extra::ID, "b"), clicked(&clicks.b)];
    props.extend(size());
    kids.push(t.add(kind::BUTTON, props, &[b]));
    t.add(kind::COLUMN, vec![num("gap", 10.), num("w", 200.)], &kids);
    // SAFETY: a whole tree, live through the call; its states and the
    // clicks' cells live as long as the view.
    ui.mount(unsafe { zgx_script::native::build(&t.raw()) });
    ui.prepare_frame();
}

fn find_text(ui: &Ui, want: &str) -> Option<NodeId> {
    let scene = ui.scene.borrow();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if let NodeKind::Text { text, .. } = scene.kind(at)
            && &**text == want
        {
            return Some(at);
        }
        stack.extend(scene.children(at).iter().copied());
    }
    None
}
/// The texts laid out, with their boxes, in tree order.
fn laid_out(ui: &Ui) -> Vec<(String, Rect)> {
    let scene = ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if let NodeKind::Text { text, .. } = scene.kind(at)
            && scene.layout_visible(at)
        {
            out.push((text.to_string(), scene.bounds(at)));
        }
        stack.extend(scene.children(at).iter().rev().copied());
    }
    out
}
/// The node holding both `a` and `b`, nearest them.
fn holding(ui: &Ui, a: NodeId, b: NodeId) -> NodeId {
    let scene = ui.scene.borrow();
    let mut at = a;
    while !scene.is_within(b, at) {
        at = scene.parent(at).unwrap();
    }
    at
}
/// How many nodes are in `root`'s subtree, itself too.
fn subtree(ui: &Ui, root: NodeId) -> usize {
    let scene = ui.scene.borrow();
    let mut stack = vec![root];
    let mut n = 0;
    while let Some(at) = stack.pop() {
        n += 1;
        stack.extend(scene.children(at).iter().copied());
    }
    n
}
/// What a node says: its first text's, or "input" for an editor.
fn says(ui: &Ui, node: NodeId) -> String {
    if ui.is_editor(node) {
        return "input".into();
    }
    let scene = ui.scene.borrow();
    let mut stack = vec![node];
    while let Some(at) = stack.pop() {
        if let NodeKind::Text { text, .. } = scene.kind(at) {
            return text.to_string();
        }
        stack.extend(scene.children(at).iter().rev().copied());
    }
    String::new()
}
/// The accessible tree, whole, as a reader gets it first: each node's
/// scene node, role and name, in order.
fn accessible(ui: &Ui) -> Vec<(Option<NodeId>, String)> {
    ui.prepare_frame();
    let mut adapter = AccessibilityTree::new();
    let update = adapter.update(
        &ui.scene.borrow(),
        &ui.semantics.borrow(),
        ui.input.focused(),
        "Removed",
        1.,
    );
    let mut nodes: Vec<(Option<NodeId>, String)> = update
        .nodes
        .iter()
        .map(|(id, node)| {
            (
                adapter.scene_node(*id),
                format!("{:?} {:?}", node.role(), node.label()),
            )
        })
        .collect();
    nodes.sort_by(|a, b| a.1.cmp(&b.1));
    nodes
}
fn tab(ui: &mut Ui) -> Option<NodeId> {
    ui.dispatch(InputEvent::KeyDown {
        key: Key::Tab,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    ui.prepare_frame();
    ui.input.focused()
}
fn click(ui: &mut Ui, x: f32, y: f32) {
    for event in [
        InputEvent::PointerDown {
            x,
            y,
            button: PointerButton::Primary,
        },
        InputEvent::PointerUp {
            x,
            y,
            button: PointerButton::Primary,
        },
    ] {
        ui.dispatch(event);
    }
    ui.prepare_frame();
}
fn center(r: Rect) -> (f32, f32) {
    (r.x + r.width / 2., r.y + r.height / 2.)
}

#[test]
fn a_removed_native_element_is_what_an_absent_one_is_and_comes_back_as_it_was() {
    let mut ui = Ui::new(400., 2000.);
    // Before the tree is built: its named elements are mount points.
    let composition = Composition::of(&ui.runtime);
    let top = ui.signal("Top".to_string());
    let clicks = Clicks::default();
    app(&mut ui, Some(FILLER), &top, &clicks);
    // The same app without the element: what an absent one is.
    let mut absent = Ui::new(400., 2000.);
    let absent_top = absent.signal("Top".to_string());
    let absent_clicks = Clicks::default();
    app(&mut absent, None, &absent_top, &absent_clicks);
    // And with a subtree four times as large, removed too: what it costs
    // grows with none of it.
    let mut big = Ui::new(400., 2000.);
    let big_composition = Composition::of(&big.runtime);
    let big_top = big.signal("Top".to_string());
    app(&mut big, Some(4 * FILLER), &big_top, &Clicks::default());

    let inside = find_text(&ui, "Inside").unwrap();
    let gone = holding(&ui, inside, find_text(&ui, "Gone 0").unwrap());
    assert!(subtree(&ui, gone) > FILLER, "a subtree worth walking");
    let editor = {
        let scene = ui.scene.borrow();
        let mut stack = vec![gone];
        let mut found = None;
        while let Some(at) = stack.pop() {
            if ui.is_editor(at) {
                found = Some(at);
            }
            stack.extend(scene.children(at).iter().copied());
        }
        found.unwrap()
    };
    // Shown: it lays out, takes clicks, and holds what was typed in it.
    let (x, y) = center(ui.scene.borrow().bounds(inside));
    click(&mut ui, x, y);
    assert_eq!(clicks.inside.get(), 1);
    ui.input.focus(&ui.scene, Some(editor));
    ui.dispatch(InputEvent::Text("kept".into()));
    ui.prepare_frame();
    assert_eq!(ui.editor(editor).unwrap().value().get(), "kept");
    assert_ne!(laid_out(&ui), laid_out(&absent));

    let owner = composition.owner("remover");
    composition
        .contribute(owner, "#gone", Placement::Remove, 0, || {
            unreachable!("a removal builds nothing")
        })
        .unwrap();
    ui.prepare_frame();
    let big_owner = big_composition.owner("remover");
    big_composition
        .contribute(big_owner, "#gone", Placement::Remove, 0, || {
            unreachable!("a removal builds nothing")
        })
        .unwrap();
    big.prepare_frame();
    assert_eq!(laid_out(&big), laid_out(&absent));
    let within = |ui: &Ui, node: Option<NodeId>| {
        node.is_some_and(|node| ui.scene.borrow().is_within(node, gone))
    };
    // Kept: the same nodes, hidden.
    assert_eq!(find_text(&ui, "Inside"), Some(inside));
    assert!(!ui.scene.borrow().layout_visible(inside));

    // 1. No room in layout: every text where it is without the element.
    assert_eq!(laid_out(&ui), laid_out(&absent));

    // 2. No accessible node: the tree is the absent one's.
    let tree = accessible(&ui);
    assert!(tree.iter().all(|(node, _)| !within(&ui, *node)), "{tree:?}");
    assert!(tree.iter().filter(|(node, _)| node.is_some()).count() >= 2);
    let names = |tree: Vec<(Option<NodeId>, String)>| -> Vec<String> {
        tree.into_iter().map(|(_, name)| name).collect()
    };
    assert_eq!(names(tree), names(accessible(&absent)));

    // 3. No focus or tab stop: its focus went with it, and Tab goes round
    // what the absent one's does.
    assert_eq!(ui.input.focused(), None, "the input's focus went");
    // From no focus, as many presses as stops and one more.
    let stops = |ui: &mut Ui, presses: usize| -> Vec<(String, Option<NodeId>)> {
        ui.input.focus(&ui.scene, None);
        (0..presses)
            .map(|_| {
                let focused = tab(ui).unwrap();
                (says(ui, focused), Some(focused))
            })
            .collect()
    };
    let said = |stops: Vec<(String, Option<NodeId>)>| -> Vec<String> {
        stops.into_iter().map(|(said, _)| said).collect()
    };
    let removed = stops(&mut ui, 3);
    assert!(removed.iter().all(|(_, node)| !within(&ui, *node)));
    assert_eq!(said(removed), ["A", "B", "A"]);
    assert_eq!(said(stops(&mut absent, 3)), ["A", "B", "A"]);

    // 4. No hits: where its button was, a click reaches what is there now
    // (B, moved up into its place), as without it.
    let hit = ui.scene.borrow().hit_test(x, y);
    assert!(!within(&ui, hit));
    assert_eq!(hit.map(|hit| says(&ui, hit)), Some("B".into()));
    click(&mut ui, x, y);
    click(&mut absent, x, y);
    assert_eq!((clicks.inside.get(), clicks.b.get()), (1, 1));
    assert_eq!(absent_clicks.b.get(), 1);

    // 5. No paint: the renderer's walk gives nothing of it.
    {
        let scene = ui.scene.borrow();
        let items = scene.layer_items(None);
        assert!(items.iter().all(|item| !scene.is_within(item.id, gone)));
        let texts = |items: &[zgx::scene::PaintItem<'_>]| -> Vec<(String, Rect)> {
            items
                .iter()
                .filter_map(|item| match item.kind {
                    NodeKind::Text { text, .. } => Some((text.to_string(), item.bounds)),
                    _ => None,
                })
                .collect()
        };
        let absent_scene = absent.scene.borrow();
        assert_eq!(texts(&items), texts(&absent_scene.layer_items(None)));
    }

    // 6. No work a frame beyond its flag. At rest, none.
    for ui in [&ui, &big, &absent] {
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
    }
    ui.prepare_frame();
    assert!(ui.scene.borrow_mut().flush().is_idle());
    // Painting walks none of it: what the absent one's walk does, and the
    // few nodes holding it hidden, whatever its size.
    let walk = |ui: &Ui| {
        let scene = ui.scene.borrow();
        let before = scene.nodes_walked();
        assert!(!scene.layer_items(None).is_empty());
        (scene.nodes_walked() - before) as usize
    };
    let (walked, big_walked, absent_walked) = (walk(&ui), walk(&big), walk(&absent));
    assert!(absent_walked > 0, "a debug build counts");
    assert_eq!(walked, big_walked);
    assert!(
        walked <= absent_walked + FLAG,
        "the paint walk visited {walked} nodes, {absent_walked} without the element"
    );
    // What is above it grows, moving it: laid out, its subtree is not.
    let grown = "Top\nsecond line\nthird line".to_string();
    let frame = |ui: &Ui, top: &Signal<String>| {
        let before = ui.scene.borrow().nodes_walked();
        top.set(grown.clone());
        ui.prepare_frame();
        let report = ui.scene.borrow_mut().flush();
        let walked = ui.scene.borrow().nodes_walked() - before;
        (report.layout_nodes, walked as usize)
    };
    let (removed, big_removed, without) = (
        frame(&ui, &top),
        frame(&big, &big_top),
        frame(&absent, &absent_top),
    );
    assert!(without.0 > 0);
    assert_eq!(removed, big_removed);
    assert!(
        removed.0 <= without.0 + FLAG && removed.1 <= without.1 + FLAG,
        "(laid out again, visited): {removed:?}, {without:?} without the element"
    );
    assert_eq!(laid_out(&ui), laid_out(&absent));

    // Taken back: it shows again as it was, its state kept (a native tree's
    // element is made once). A script's starts again (`composition_targets`).
    composition.retract(owner).unwrap();
    ui.prepare_frame();
    assert_eq!(find_text(&ui, "Inside"), Some(inside));
    assert_eq!(ui.editor(editor).unwrap().value().get(), "kept");
    assert!(ui.scene.borrow().layout_visible(inside));
    assert_ne!(laid_out(&ui), laid_out(&absent));
    let (x, y) = center(ui.scene.borrow().bounds(inside));
    click(&mut ui, x, y);
    assert_eq!(clicks.inside.get(), 2);
    ui.input.focus(&ui.scene, None);
    let stops: Vec<String> = (0..4)
        .map(|_| {
            let focused = tab(&mut ui).unwrap();
            says(&ui, focused)
        })
        .collect();
    assert_eq!(stops, ["A", "Inside", "input", "B"]);
    let tree = accessible(&ui);
    assert!(tree.iter().any(|(node, _)| within(&ui, *node)));
}

/// The editor inside `gone`'s subtree.
fn editor_in(ui: &Ui, gone: NodeId) -> NodeId {
    let scene = ui.scene.borrow();
    let mut stack = vec![gone];
    while let Some(at) = stack.pop() {
        if ui.is_editor(at) {
            return at;
        }
        stack.extend(scene.children(at).iter().copied());
    }
    panic!("no editor")
}
fn texts(ui: &Ui) -> Vec<String> {
    laid_out(ui).into_iter().map(|(text, _)| text).collect()
}

#[test]
fn a_wrapped_native_element_moves_into_its_wraps_and_back_as_it_was() {
    let mut ui = Ui::new(400., 2000.);
    let composition = Composition::of(&ui.runtime);
    let top = ui.signal("Top".to_string());
    let clicks = Clicks::default();
    app(&mut ui, Some(2), &top, &clicks);
    let inside = find_text(&ui, "Inside").unwrap();
    let editor = editor_in(&ui, holding(&ui, inside, find_text(&ui, "Gone 0").unwrap()));
    ui.input.focus(&ui.scene, Some(editor));
    ui.dispatch(InputEvent::Text("kept".into()));
    ui.prepare_frame();

    let card = composition.owner("card");
    composition
        .wrap(card, "#gone", 0, |el| {
            zgx::compose::column()
                .child(zgx::compose::text("Card"))
                .child(el)
        })
        .unwrap();
    ui.prepare_frame();
    let outer = composition.owner("outer");
    composition
        .wrap(outer, "#gone", 1, |el| {
            zgx::compose::column()
                .child(zgx::compose::text("Outer"))
                .child(el)
        })
        .unwrap();
    ui.prepare_frame();
    assert_eq!(
        texts(&ui),
        [
            "Top", "A", "Outer", "Card", "Inside", "kept", "Gone 0", "Gone 1", "B"
        ]
    );
    // Moved, not made again: the same nodes, what was typed kept.
    assert_eq!(find_text(&ui, "Inside"), Some(inside));
    assert_eq!(ui.editor(editor).unwrap().value().get(), "kept");
    let (x, y) = center(ui.scene.borrow().bounds(inside));
    click(&mut ui, x, y);
    assert_eq!(clicks.inside.get(), 1, "it takes clicks where it moved");

    composition.retract(card).unwrap();
    ui.prepare_frame();
    assert_eq!(
        texts(&ui),
        [
            "Top", "A", "Outer", "Inside", "kept", "Gone 0", "Gone 1", "B"
        ]
    );
    composition.retract(outer).unwrap();
    ui.prepare_frame();
    assert_eq!(
        texts(&ui),
        ["Top", "A", "Inside", "kept", "Gone 0", "Gone 1", "B"]
    );
    assert_eq!(find_text(&ui, "Inside"), Some(inside));
    assert_eq!(ui.editor(editor).unwrap().value().get(), "kept");
    // Nothing parked or left behind: the wrappers' nodes went.
    ui.prepare_frame();
    assert_eq!(find_text(&ui, "Card"), None);
    assert_eq!(find_text(&ui, "Outer"), None);
}

/// A script owner reaches a native tree's elements as a native owner does:
/// it adds beside one, wraps one, passes one's text through a function,
/// hides one, sets a style of one and calls its click twice. Its script
/// taken out, all of that goes, and the tree is as it was, made once.
#[test]
fn a_script_owner_adds_at_wraps_and_filters_a_native_trees_elements() {
    let mut ui = Ui::new(400., 2000.);
    let clicks = Clicks::default();
    let mut t = Flat::default();
    let size = || [num("w", 120.), num("h", 30.)];
    let note = t.add(
        kind::TEXT,
        vec![str_prop(extra::ID, "note"), str_prop(extra::TEXT, "Note")],
        &[],
    );
    let hidden = t.add(
        kind::TEXT,
        vec![str_prop(extra::ID, "spare"), str_prop(extra::TEXT, "Spare")],
        &[],
    );
    let a = t.add(kind::TEXT, vec![str_prop(extra::TEXT, "A")], &[]);
    let mut props = vec![str_prop(extra::ID, "a"), clicked(&clicks.a)];
    props.extend(size());
    let a = t.add(kind::BUTTON, props, &[a]);
    let inside = t.add(kind::TEXT, vec![str_prop(extra::TEXT, "Inside")], &[]);
    let mut props = vec![clicked(&clicks.inside)];
    props.extend(size());
    let inside = t.add(kind::BUTTON, props, &[inside]);
    let gone = t.add(kind::COLUMN, vec![str_prop(extra::ID, "gone")], &[inside]);
    let b = t.add(kind::TEXT, vec![str_prop(extra::TEXT, "B")], &[]);
    let mut props = vec![str_prop(extra::ID, "b"), clicked(&clicks.b)];
    props.extend(size());
    let b = t.add(kind::BUTTON, props, &[b]);
    t.add(
        kind::COLUMN,
        vec![num("gap", 10.), num("w", 200.)],
        &[note, hidden, a, gone, b],
    );
    let host = zgx_script::ScriptHost::inline(&ui.runtime, "app", "return ui.text { \"Host\" }");
    host.set_scripts(vec![zgx_script::Script::code(
        "owner.luau",
        r##"ui.contribute { target = "#a", after = ui.text { "After A" } }
ui.contribute { target = "#gone", wrap = function(el) return ui.column { ui.text { "Card" }, el } end }
ui.filter { target = "#note", text = function(s) return s .. "!" end }
ui.filter { target = "#spare", hidden = true }
ui.filter { target = "#b", w = 150, on_click = function(original) original() original() end }"##,
    )]);
    host.reload().unwrap();
    // SAFETY: a whole tree, live through the call; the clicks' cells live
    // as long as the view.
    let tree = unsafe { zgx_script::native::build(&t.raw()) };
    ui.mount(zgx::compose::column().child(host.view()).child(tree));
    for _ in 0..3 {
        ui.prepare_frame();
    }
    assert_eq!(
        texts(&ui),
        ["Host", "Note!", "A", "After A", "Card", "Inside", "B"]
    );
    let inside = find_text(&ui, "Inside").unwrap();
    let button_b = ui
        .scene
        .borrow()
        .parent(find_text(&ui, "B").unwrap())
        .unwrap();
    assert_eq!(ui.scene.borrow().bounds(button_b).width, 150.);
    let (x, y) = center(ui.scene.borrow().bounds(button_b));
    click(&mut ui, x, y);
    assert_eq!(clicks.b.get(), 2, "the script's filter calls it twice");
    let (x, y) = center(ui.scene.borrow().bounds(inside));
    click(&mut ui, x, y);
    assert_eq!(clicks.inside.get(), 1, "the wrapped element takes clicks");

    host.set_scripts(Vec::new());
    host.reload().unwrap();
    for _ in 0..3 {
        ui.prepare_frame();
    }
    assert_eq!(texts(&ui), ["Host", "Note", "Spare", "A", "Inside", "B"]);
    assert_eq!(
        find_text(&ui, "Inside"),
        Some(inside),
        "moved back, not made again"
    );
    let button_b = ui
        .scene
        .borrow()
        .parent(find_text(&ui, "B").unwrap())
        .unwrap();
    assert_eq!(ui.scene.borrow().bounds(button_b).width, 120.);
    let (x, y) = center(ui.scene.borrow().bounds(button_b));
    click(&mut ui, x, y);
    assert_eq!(clicks.b.get(), 3);
    assert_eq!(find_text(&ui, "Card"), None);

    // Loaded again with the tree showing, it reaches it at once.
    host.set_scripts(vec![zgx_script::Script::code(
        "owner.luau",
        r##"ui.contribute { target = "#a", after = ui.text { "After A" } }
ui.filter { target = "#note", text = function(s) return s .. "!" end }"##,
    )]);
    host.reload().unwrap();
    for _ in 0..3 {
        ui.prepare_frame();
    }
    assert_eq!(
        texts(&ui),
        ["Host", "Note!", "Spare", "A", "After A", "Inside", "B"]
    );
}
