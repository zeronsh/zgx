//! The composed example (examples/composed), run headless: an app whose
//! own script is three empty regions shows only what its owners add (two
//! scripts and the host's Rust owner), each reaching the regions and the
//! others' parts; taken back, the regions are empty again.
mod common;

#[path = "../examples/support/composed_host.rs"]
mod composed_host;

use common::Harness;

fn app() -> (Harness, zgx_script::Owner) {
    let h = Harness::new(composed_host::host);
    h.ui.scene.borrow_mut().resize(480., 360.);
    let owner = composed_host::rust_owner(&h.host);
    h.frames(2);
    assert_eq!(h.error(), None);
    (h, owner)
}

#[test]
fn every_part_shows_where_its_owner_put_it() {
    let (mut h, _) = app();
    let texts = h.texts();
    for part in [
        "Composed app",
        "Double: off",
        "Card",
        "More",
        "Clicked 0 times.",
        "Rust is watching",
    ] {
        assert!(texts.contains(&part.to_string()), "{part}: {texts:?}");
    }
    // The title prepended, the switch appended, the app's toolbar between.
    let x = |h: &mut Harness, id: &str| {
        let node = h.find(id).unwrap();
        h.ui.scene.borrow().bounds(node).x
    };
    assert!(x(&mut h, "title") < x(&mut h, "double"));
    // The main region inside the card another part wrapped it in.
    let (card, more) = (h.find("card").unwrap(), h.find("more").unwrap());
    let scene = h.ui.scene.borrow();
    let mut at = scene.parent(more);
    while at.is_some_and(|at| at != card) {
        at = at.and_then(|at| scene.parent(at));
    }
    assert_eq!(at, Some(card));
}

#[test]
fn parts_filter_each_others_handlers_and_rust_follows_their_state() {
    let (mut h, _) = app();
    h.click("more");
    h.frames(1);
    assert!(h.texts().contains(&"Clicked 1 times.".to_string()));
    assert!(h.texts().contains(&"Rust saw 1 clicks".to_string()));
    h.click("double");
    h.frames(1);
    assert!(h.texts().contains(&"Double: on".to_string()));
    h.click("more");
    h.frames(1);
    assert!(
        h.texts().contains(&"Clicked 3 times.".to_string()),
        "{:?}",
        h.texts()
    );
}

#[test]
fn taken_back_the_regions_are_empty() {
    let (mut h, owner) = app();
    h.host.composition().retract(owner).unwrap();
    h.frames(1);
    assert!(h.find("rust-status").is_none());
    assert!(
        h.texts().contains(&"Clicked 0 times".to_string()),
        "unfiltered"
    );
    h.host.set_scripts(Vec::new());
    h.host.reload().unwrap();
    h.frames(2);
    assert_eq!(h.texts(), Vec::<String>::new());
    for region in ["toolbar", "main", "status"] {
        assert!(h.find(region).is_some(), "{region} stays, empty");
    }
}
