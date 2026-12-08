//! The composed example in Rust alone (`examples/support/composed_rust.rs`):
//! a view of three empty points shows what its Rust owners add, each
//! reaching the points and the other's parts; taken back, the points are
//! empty again.
#[path = "../examples/support/composed_rust.rs"]
mod composed_rust;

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
    let counter = composed_rust::counter(&composition, count.clone());
    let guard = composed_rust::guard(&composition, counting.clone());
    let _handle = ui.mount(composed_rust::shell());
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

    composition.retract(guard).unwrap();
    ui.prepare_frame();
    assert_eq!(texts(&ui), ["Composed", "More", "Clicked 1 times"]);
    click(&mut ui, "More");
    assert_eq!(count.get(), 2);
    composition.retract(counter).unwrap();
    ui.prepare_frame();
    assert_eq!(texts(&ui), Vec::<String>::new());
}
