//! The composed example in Rust alone (`examples/support/composed_rust.rs`):
//! a view of three empty regions named by `id` shows what its Rust owners
//! add, each reaching the regions and the other's parts; dropped, the
//! regions are empty again.
#[path = "../examples/support/composed_rust.rs"]
mod owners;

use zgx::{input::InputEvent, scene::NodeKind, widgets::Ui};
use zgx_script::Composition;

fn texts(ui: &Ui) -> Vec<String> {
    let scene = ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if let NodeKind::Text { text, .. } = scene.kind(at)
            && scene.bounds(at).width > 0.
        {
            out.push(text.to_string());
        }
        stack.extend(scene.children(at).iter().rev().copied());
    }
    out
}
fn click(ui: &mut Ui, label: &str) {
    let button = {
        let scene = ui.scene.borrow();
        let mut stack = vec![scene.root()];
        let mut found = None;
        while let Some(at) = stack.pop() {
            if matches!(scene.kind(at), NodeKind::Text { text, .. } if &**text == label) {
                found = scene.parent(at);
                break;
            }
            stack.extend(scene.children(at).iter().copied());
        }
        found.expect("a button holding the label")
    };
    ui.input
        .dispatch_to(&ui.scene, button, InputEvent::Activate);
    ui.prepare_frame();
}

#[test]
fn a_rust_app_of_contributions_alone_shows_its_owners_parts() {
    let mut ui = Ui::new(480., 320.);
    let composition = Composition::of(&ui.runtime);
    let (count, counting) = (ui.runtime.signal(0), ui.runtime.signal(true));
    let counter = owners::counter(&composition, count.clone());
    let guard = owners::guard(&composition, counting.clone());
    let _handle = ui.mount(owners::shell());
    ui.prepare_frame();
    assert_eq!(
        texts(&ui),
        ["Composed app", "Card", "More", "Clicked 0 times"]
    );
    click(&mut ui, "More");
    assert_eq!(count.get(), 1);
    counting.set(false);
    click(&mut ui, "More");
    assert_eq!(count.get(), 1, "the guard's filter holds it back");
    assert!(texts(&ui).contains(&"Clicked 1 times".to_string()));

    drop(guard);
    ui.prepare_frame();
    assert_eq!(texts(&ui), ["Composed", "More", "Clicked 1 times"]);
    click(&mut ui, "More");
    assert_eq!(count.get(), 2);
    counter.retract();
    ui.prepare_frame();
    assert_eq!(texts(&ui), Vec::<String>::new());
}

/// A view named before the runtime's first composition isn't a mount
/// point: a debug build says so as the composition comes, once.
#[test]
fn a_composition_after_named_views_mounted_says_so_once() {
    use zgx::compose::prelude::*;
    let mut ui = Ui::new(100., 100.);
    let _handle = ui.mount(div().id("x"));
    ui.prepare_frame();
    assert!(!zgx::compose::told_late(&ui.runtime));
    let composition = Composition::of(&ui.runtime);
    assert_eq!(zgx::compose::told_late(&ui.runtime), cfg!(debug_assertions));
    // Its owners and more of its views say nothing more.
    let _owner = composition.owner("late");
    let _more = ui.mount(div().id("y"));
    ui.prepare_frame();
    assert_eq!(zgx::compose::told_late(&ui.runtime), cfg!(debug_assertions));
}

/// Made first, the composition says nothing as named views mount, and
/// neither does a view naming nothing mounted before it.
#[test]
fn a_composition_before_named_views_says_nothing() {
    use zgx::compose::prelude::*;
    let mut ui = Ui::new(100., 100.);
    let _plain = ui.mount(div().child(text("plain")));
    ui.prepare_frame();
    let composition = Composition::of(&ui.runtime);
    let _owner = composition.owner("first");
    let _handle = ui.mount(div().id("x").class("card"));
    ui.prepare_frame();
    assert!(!zgx::compose::told_late(&ui.runtime));
}

/// What a mount point adds to the scene: one region for what goes before
/// and after it, one for its wraps, a box (what moves into them) holding
/// the element's box (what hides it) and what is in its place, and its
/// first and last child's; then a node for each view owners add, and
/// nothing more as they come and go.
#[test]
fn a_mount_point_adds_seven_nodes_and_one_a_view_added() {
    use zgx::compose::prelude::*;
    use zgx_script::composition::Place;
    let rows =
        || column().children((0..10).map(|i| row().class("row").child(text(format!("Row {i}")))));
    // Before the thread's first composition: plain views.
    let mut plain = Ui::new(400., 300.);
    let _plain = plain.mount(rows());
    plain.prepare_frame();
    let plain = plain.scene.borrow().len();

    let mut ui = Ui::new(400., 300.);
    let composition = Composition::of(&ui.runtime);
    let _handle = ui.mount(rows());
    ui.prepare_frame();
    let points = ui.scene.borrow().len();
    assert_eq!(points, plain + 7 * 10);
    let owner = composition.owner("badges");
    owner
        .contribute(".row", Place::After, || text("new"))
        .expect("a target");
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow().len(), points + 10);
    assert_eq!(texts(&ui).iter().filter(|t| *t == "new").count(), 10);
    owner.retract();
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow().len(), points);
}
