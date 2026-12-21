//! Targets match every owner's elements, the app's and what owners added,
//! by where each was made (its origin): a hook never applies at its own
//! owner's elements, nor inside what it built, so owners targeting each
//! other's additions end. Owners add an element's first and last child,
//! its own children kept, and remove an element, built fresh as the
//! removal is taken back.
mod common;
use std::rc::Rc;

use common::Harness;
use zgx::compose::prelude::*;
use zgx_script::{Composition, Script, ScriptHost, composition::Place};

const APP: &str = r##"
local open = ui.state("open", false)
ui.command { id = "open", run = function() open:set(true) end }
ui.command { id = "close", run = function() open:set(false) end }
local Counter = ui.component(function(props)
    local n = ui.use_state(0)
    return ui.button { id = props.name, w = 60, h = 24, on_click = function() n:set(n:peek() + 1) end,
        ui.text { function() return props.name .. "=" .. tostring(n:get()) end } }
end)
return ui.column {
    ui.row { id = "bar", Counter { name = "inner" } },
    ui.button { id = "save", w = 60, h = 24, "Save" },
    Counter { name = "counter" },
    ui.show(open, ui.row { id = "panel", ui.text { "Panel" } }),
    ui.text { id = "title", "Title" },
}
"##;

fn with(scripts: &[(&'static str, &'static str)]) -> Harness {
    let scripts = scripts.to_vec();
    let h = Harness::new(move |runtime| {
        let host = ScriptHost::inline(runtime, "app", APP);
        host.set_scripts(
            scripts
                .iter()
                .map(|(name, code)| Script::code(*name, *code))
                .collect(),
        );
        host
    });
    h.frames(2);
    h
}

fn count(h: &mut Harness, text: &str) -> usize {
    h.frames(2);
    h.texts().iter().filter(|t| *t == text).count()
}

/// The texts among `want` that show (laid out: a native tree's element
/// an owner replaces is kept, hidden), in tree order.
fn shown(h: &mut Harness, want: &[&str]) -> Vec<String> {
    h.frames(2);
    h.texts();
    let scene = h.ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(n) = stack.pop() {
        if let zgx::scene::NodeKind::Text { text, .. } = scene.kind(n)
            && want.contains(&&**text)
            && scene.bounds(n).width > 0.
        {
            out.push(text.to_string());
        }
        stack.extend(scene.children(n).iter().rev());
    }
    out
}

#[test]
fn an_owner_never_matches_its_own_contributions() {
    let mut h = with(&[
        (
            "mine.luau",
            r##"ui.contribute { target = "#save", after = ui.text { class = "mark", "Mark" } }
ui.contribute { target = ".mark", after = ui.text { "Again" } }"##,
        ),
        (
            "other.luau",
            r##"ui.contribute { target = ".mark", after = ui.text { "From other" } }"##,
        ),
    ]);
    assert_eq!(h.error(), None);
    assert_eq!(count(&mut h, "Again"), 0, "{:?}", h.texts());
    assert_eq!(
        shown(&mut h, &["Save", "Mark", "From other"]),
        ["Save", "Mark", "From other"]
    );
    // A native owner's too: its own point is no target of its own.
    let composition = h.host.composition();
    let native = composition.owner("native");
    native
        .contribute("#title", Place::After, || text("Native").class("native"))
        .unwrap();
    native
        .contribute(".native", Place::After, || text("Native again"))
        .unwrap();
    let other = composition.owner("other");
    other
        .contribute(".native", Place::After, || text("Native other"))
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Title", "Native", "Native again", "Native other"]),
        ["Title", "Native", "Native other"]
    );
}

#[test]
fn two_owners_targeting_each_others_contributions_terminate() {
    // a adds at the app, b at a's, a at b's: neither again inside what it
    // made, so the chain ends.
    let mut h = with(&[
        (
            "a.luau",
            r##"ui.contribute { target = "#save", after = ui.text { class = "a", "A" } }
ui.contribute { target = ".b", after = ui.text { class = "a", "A at B" } }"##,
        ),
        (
            "b.luau",
            r##"ui.contribute { target = ".a", after = ui.text { class = "b", "B" } }"##,
        ),
    ]);
    assert_eq!(h.error(), None);
    assert_eq!(
        shown(&mut h, &["Save", "A", "B", "A at B"]),
        ["Save", "A", "B", "A at B"]
    );
    // And replacing: each replaces the other's, neither its own.
    let composition = h.host.composition();
    let (x, y) = (composition.owner("x"), composition.owner("y"));
    x.contribute("#title", Place::Replace, || text("X").id("x"))
        .unwrap();
    y.contribute("#x", Place::Replace, || text("Y").id("y"))
        .unwrap();
    x.contribute("#y", Place::Replace, || text("X again").id("x"))
        .unwrap();
    assert_eq!(shown(&mut h, &["Title", "X", "Y", "X again"]), ["X again"]);
    y.retract();
    assert_eq!(shown(&mut h, &["Title", "X", "Y", "X again"]), ["X"]);
    x.retract();
    assert_eq!(shown(&mut h, &["Title", "X", "Y", "X again"]), ["Title"]);
}

#[test]
fn a_late_target_applies_as_it_mounts_and_follows_it_as_it_goes() {
    let mut h = with(&[
        (
            "late.luau",
            r##"ui.contribute { target = "#panel", before = ui.text { "By panel" } }
ui.contribute { target = "#lent", after = ui.text { "By lent" } }"##,
        ),
        (
            "lender.luau",
            r##"ui.command { id = "lend", run = function()
    ui.contribute { target = "#title", before = ui.text { id = "lent", "Lent" } }
end }"##,
        ),
    ]);
    assert_eq!(count(&mut h, "By panel"), 0);
    assert!(h.host.run_command("open"));
    assert_eq!(count(&mut h, "By panel"), 1, "{:?}", h.texts());
    assert!(h.host.run_command("close"));
    assert_eq!(count(&mut h, "By panel"), 0);
    // A target another script adds later: what targets it applies as it
    // mounts.
    let composition = h.host.composition();
    let native = composition.owner("native");
    native
        .contribute("#lent", Place::Before, || text("Native by lent"))
        .unwrap();
    assert!(h.host.run_command("lender.luau/lend"));
    assert_eq!(
        shown(&mut h, &["Native by lent", "Lent", "By lent", "Title"]),
        ["Native by lent", "Lent", "By lent", "Title"]
    );
    // One a native owner adds, and takes back: it goes with it.
    let lender = composition.owner("lender");
    lender
        .contribute("#title", Place::After, || {
            text("Native lent").id("native-lent")
        })
        .unwrap();
    native
        .contribute("#native-lent", Place::After, || text("By native lent"))
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Title", "Native lent", "By native lent"]),
        ["Title", "Native lent", "By native lent"]
    );
    lender.retract();
    assert_eq!(
        shown(&mut h, &["Title", "Native lent", "By native lent"]),
        ["Title"]
    );
    assert_eq!(h.error(), None);
}

/// One owner adding inside an element first: mount points have regions
/// for it from then on (the interface builds again, once).
fn inner_built(h: &mut Harness, composition: &Composition) {
    let first = composition.owner("first");
    first
        .contribute("#title", Place::Append, || text(""))
        .unwrap();
    h.frames(2);
}

#[test]
fn what_owners_add_first_and_last_keeps_the_elements_children() {
    let mut h = with(&[]);
    let composition = h.host.composition();
    inner_built(&mut h, &composition);
    h.click("inner");
    h.click("inner");
    assert_eq!(count(&mut h, "inner=2"), 1);
    let owner = composition.owner("inside");
    owner
        .contribute("#bar", Place::Prepend, || text("First"))
        .unwrap();
    owner
        .contribute("#bar", Place::Append, || text("Last"))
        .unwrap();
    assert_eq!(
        shown(&mut h, &["First", "inner=2", "Last", "Save"]),
        ["First", "inner=2", "Last", "Save"]
    );
    // Inside the row: as its children lay out.
    let (first, inner) = (h.bounds("bar"), h.bounds("inner"));
    assert!(first.height > 0. && inner.y >= first.y);
    owner.retract();
    assert_eq!(
        shown(&mut h, &["First", "inner=2", "Last"]),
        ["inner=2"],
        "the children kept their state"
    );
    // A script's too, as it reloads.
    h.host.set_scripts(vec![Script::code(
        "inside.luau",
        r##"ui.contribute { target = "#bar", prepend = ui.text { "Script first" } }
ui.contribute { target = "#bar", append = ui.text { "Script last" } }"##,
    )]);
    h.host.reload().unwrap();
    assert_eq!(
        shown(&mut h, &["Script first", "inner=0", "Script last"]),
        ["Script first", "inner=0", "Script last"]
    );
    let places: Vec<&str> = h
        .host
        .contributions()
        .iter()
        .map(|report| report.place)
        .collect();
    assert!(
        places.contains(&"prepend") && places.contains(&"append"),
        "{places:?}"
    );
}

/// A script's element starts again as the removal goes; a native tree's,
/// made once, is kept hidden and shows again with its state
/// (`compose_remove_native`).
#[test]
fn a_removed_element_isnt_built_and_is_built_fresh_as_the_removal_goes() {
    let mut h = with(&[]);
    h.click("counter");
    h.click("counter");
    assert_eq!(count(&mut h, "counter=2"), 1);
    let composition = h.host.composition();
    let owner = composition.owner("remover");
    let built = Rc::new(std::cell::Cell::new(0));
    let counted = built.clone();
    owner
        .contribute("#counter", Place::Remove, move || {
            counted.set(counted.get() + 1);
            text("Never")
        })
        .unwrap();
    h.frames(2);
    assert!(h.find("counter").is_none(), "{:?}", h.texts());
    assert_eq!(built.get(), 0, "a removal builds nothing");
    let report = h.host.contributions();
    assert_eq!(report.len(), 1);
    assert_eq!((report[0].place, report[0].matches), ("remove", 1));
    owner.retract();
    assert_eq!(count(&mut h, "counter=0"), 1, "{:?}", h.texts());
    // From a script.
    let mut h = with(&[(
        "remove.luau",
        r##"ui.contribute { target = "#save", remove = true }"##,
    )]);
    assert_eq!(h.error(), None);
    assert!(h.find("save").is_none());
    let bad = with(&[(
        "bad.luau",
        r##"ui.contribute { target = "#save", remove = 1 }"##,
    )]);
    let error = bad.error().unwrap_or_default();
    assert!(error.contains("`remove` is true"), "{error}");
    let both = with(&[(
        "both.luau",
        r##"ui.contribute { target = "#save", remove = true, after = ui.text { "X" } }"##,
    )]);
    let error = both.error().unwrap_or_default();
    assert!(error.contains("one of `before`"), "{error}");
}

#[test]
fn of_a_replacement_and_a_removal_the_later_by_order_shows() {
    let mut h = with(&[
        (
            "a.luau",
            r##"ui.contribute { target = "#save", replace = ui.text { "Instead" } }"##,
        ),
        (
            "b.luau",
            r##"ui.contribute { target = "#save", remove = true }"##,
        ),
    ]);
    assert_eq!(count(&mut h, "Instead"), 0);
    assert!(h.find("save").is_none());
    let mut h = with(&[
        (
            "a.luau",
            r##"ui.contribute { target = "#save", remove = true }"##,
        ),
        (
            "b.luau",
            r##"ui.contribute { target = "#save", replace = ui.text { "Instead" } }"##,
        ),
    ]);
    assert_eq!(count(&mut h, "Instead"), 1);
}

#[test]
fn script_and_native_owners_reach_each_others_elements() {
    let mut h = with(&[(
        "crossing.luau",
        r##"ui.contribute { target = "#rusty", after = ui.text { "From script" } }
ui.contribute { target = "#save", after = ui.text { id = "scripted", "Scripted" } }"##,
    )]);
    assert_eq!(h.error(), None);
    let composition = h.host.composition();
    let native = composition.owner("native");
    // A script owner's entry at a Rust view a native owner added.
    native
        .contribute("#title", Place::After, || text("Rusty").id("rusty"))
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Title", "Rusty", "From script"]),
        ["Title", "Rusty", "From script"]
    );
    // A native owner's entry at an element a script owner added.
    let other = composition.owner("other");
    other
        .contribute("#scripted", Place::After, || text("Native at script"))
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Save", "Scripted", "Native at script"]),
        ["Save", "Scripted", "Native at script"]
    );
    // Taken back, each goes, the other's staying.
    other.retract();
    assert_eq!(
        shown(
            &mut h,
            &["Save", "Scripted", "Native at script", "From script"]
        ),
        ["Save", "Scripted", "From script"]
    );
    native.retract();
    assert_eq!(count(&mut h, "Rusty"), 0);
    assert_eq!(count(&mut h, "From script"), 0);
}

/// One owner wrapping an element first: mount points' elements are
/// portable from then on (the interface builds again, once). Kept by the
/// caller: dropped, its wrap goes.
fn wraps_built(h: &mut Harness, composition: &Composition) -> zgx_script::Owner {
    let first = composition.owner("first wrap");
    first
        .contribute("#title", Place::Wrap, |el: View| el)
        .unwrap();
    h.frames(2);
    first
}

#[test]
fn a_wrap_coming_and_going_keeps_the_element_and_its_state() {
    let mut h = with(&[]);
    let composition = h.host.composition();
    let _first = wraps_built(&mut h, &composition);
    h.click("counter");
    h.click("counter");
    assert_eq!(count(&mut h, "counter=2"), 1);
    let card = composition.owner("card");
    card.contribute("#counter", Place::Wrap, |el: View| {
        column().child(text("Card")).child(el)
    })
    .unwrap();
    assert_eq!(
        shown(&mut h, &["Save", "Card", "counter=2"]),
        ["Save", "Card", "counter=2"]
    );
    // Wraps stack by priority, the lowest innermost.
    let outer = composition.owner("outer");
    outer
        .priority(1)
        .contribute("#counter", Place::Wrap, |el: View| {
            column().child(text("Outer")).child(el)
        })
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Outer", "Card", "counter=2"]),
        ["Outer", "Card", "counter=2"]
    );
    // Still the element: clicked, it counts on.
    h.click("counter");
    assert_eq!(count(&mut h, "counter=3"), 1, "{:?}", h.texts());
    card.retract();
    assert_eq!(
        shown(&mut h, &["Outer", "Card", "counter=3"]),
        ["Outer", "counter=3"]
    );
    outer.retract();
    assert_eq!(
        shown(&mut h, &["Outer", "Card", "counter=3"]),
        ["counter=3"],
        "the element kept its state through every wrap"
    );
    let report = h.host.contributions();
    assert!(report.iter().any(|r| r.place == "wrap"), "{report:?}");
    assert_eq!(h.error(), None);
}

#[test]
fn a_script_wraps_an_element_in_what_its_function_makes_of_el() {
    let mut h = with(&[(
        "card.luau",
        r##"ui.contribute { target = "#counter", wrap = function(el)
    return ui.column { ui.text { "Card" }, el }
end }"##,
    )]);
    assert_eq!(h.error(), None);
    h.click("counter");
    h.click("counter");
    assert_eq!(shown(&mut h, &["Card", "counter=2"]), ["Card", "counter=2"]);
    // A native owner's around it, and taken back: the element kept.
    let composition = h.host.composition();
    let outer = composition.owner("outer");
    outer
        .priority(1)
        .contribute("#counter", Place::Wrap, |el: View| {
            column().child(text("Outer")).child(el)
        })
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Outer", "Card", "counter=2"]),
        ["Outer", "Card", "counter=2"]
    );
    outer.retract();
    assert_eq!(
        shown(&mut h, &["Outer", "Card", "counter=2"]),
        ["Card", "counter=2"]
    );
    // What isn't a function is an error; a function returning no node is
    // reported, and the element shows as it is.
    let bad = with(&[(
        "bad.luau",
        r##"ui.contribute { target = "#save", wrap = 1 }"##,
    )]);
    let error = bad.error().unwrap_or_default();
    assert!(error.contains("`wrap` is a function"), "{error}");
    let mut empty = with(&[(
        "empty.luau",
        r##"ui.contribute { target = "#save", wrap = function(el) return 1 end }"##,
    )]);
    assert!(empty.error().is_some());
    assert_eq!(shown(&mut empty, &["Save"]), ["Save"]);
}

/// A wrap whose node holds mount points (every element is one while a
/// target names a class) keeps what lowers them: a row added to a list
/// after the wrap shows inside it.
#[test]
fn a_row_added_after_a_wrap_shows_inside_it() {
    const ROWS: &str = r##"
local items = ui.shared("items", { "a" })
return ui.column {
    ui.each(items, function(item)
        return ui.row { id = "row-" .. item, class = "row", ui.text { id = "t-" .. item, "Row " .. item } }
    end),
}
"##;
    let mut h = Harness::new(|runtime| {
        let host = ScriptHost::inline(runtime, "app", ROWS);
        host.set_scripts(vec![Script::code(
            "card.luau",
            r##"ui.contribute { target = ".row", before = ui.text { "Before" } }
ui.contribute { target = "#t-e", wrap = function(el)
    return ui.column { ui.text { "Card" }, el }
end }"##,
        )]);
        host
    });
    h.frames(2);
    assert_eq!(h.error(), None);
    let rows = |items: &[&str]| {
        let items: Vec<zgx_script::Value> = items.iter().map(|i| (*i).into()).collect();
        zgx_script::Value::List(zgx_script::Slice::from(items.as_slice()))
    };
    h.host.shared("items", rows(&[])).set(rows(&["a", "e"]));
    assert_eq!(
        shown(&mut h, &["Before", "Row a", "Card", "Row e"]),
        ["Before", "Row a", "Before", "Card", "Row e"]
    );
}

#[test]
fn a_native_owner_filters_a_scripts_handler_and_style() {
    let mut h = with(&[]);
    let composition = h.host.composition();
    let native = composition.owner("native");
    // Called with what the element's is (nothing, for a click); nil: not.
    native
        .filter("#counter", "on_click", |_| zgx_script::Value::Nil)
        .unwrap();
    native
        .filter("#save", "w", |w| match w {
            zgx_script::Value::Num(w) => zgx_script::Value::Num(w + 40.),
            other => other,
        })
        .unwrap();
    h.frames(1);
    h.click("counter");
    assert_eq!(count(&mut h, "counter=0"), 1, "its click filtered out");
    let save = h.find("save").unwrap();
    assert_eq!(h.ui.scene.borrow().bounds(save).width, 100.);
    native.retract();
    h.frames(1);
    h.click("counter");
    assert_eq!(count(&mut h, "counter=1"), 1, "its own again");
    let save = h.find("save").unwrap();
    assert_eq!(h.ui.scene.borrow().bounds(save).width, 60.);
}

#[test]
fn script_and_native_owners_filter_a_points_style_and_click() {
    let mut h = with(&[(
        "twice.luau",
        r##"ui.filter { target = "#rusty", on_click = function(original) original() original() end, w = 90 }"##,
    )]);
    let composition = h.host.composition();
    let native = composition.owner("native");
    let clicks = Rc::new(std::cell::Cell::new(0));
    native
        .contribute("#title", Place::After, {
            let clicks = clicks.clone();
            move || {
                let clicks = clicks.clone();
                button()
                    .id("rusty")
                    .w(60.)
                    .h(24.)
                    .on_click(move || clicks.set(clicks.get() + 1))
                    .child(text("Rusty"))
            }
        })
        .unwrap();
    h.frames(2);
    assert_eq!(h.error(), None);
    h.click("rusty");
    assert_eq!(clicks.get(), 2, "the script's filter calls it twice");
    let rusty = h.find("rusty").unwrap();
    assert_eq!(h.ui.scene.borrow().bounds(rusty).width, 90.);
    // A native owner's filter, last by priority, outermost: none called.
    let quiet = composition.owner("quiet");
    quiet
        .priority(1)
        .filter("#rusty", "on_click", |_| zgx_script::Value::Nil)
        .unwrap();
    h.click("rusty");
    assert_eq!(clicks.get(), 2);
    quiet.retract();
    h.click("rusty");
    assert_eq!(clicks.get(), 4);
}

/// The texts a plain `Ui` shows, in order.
fn ui_texts(ui: &zgx::widgets::Ui) -> Vec<String> {
    let scene = ui.scene.borrow();
    let mut out = Vec::new();
    let mut stack = vec![scene.root()];
    while let Some(at) = stack.pop() {
        if let zgx::scene::NodeKind::Text { text, .. } = scene.kind(at)
            && scene.bounds(at).width > 0.
        {
            out.push(text.to_string());
        }
        stack.extend(scene.children(at).iter().rev().copied());
    }
    out
}

/// Rust views are found as a script's elements are, by the same names:
/// `id`, `class`, `hook`, and a role with a label; what an owner added
/// goes as it drops.
#[test]
fn owners_find_rust_views_by_id_class_hook_and_role() {
    let mut ui = zgx::widgets::Ui::new(400., 600.);
    let composition = Composition::of(&ui.runtime);
    let me = composition.owner("finder");
    me.contribute("#side", Place::After, || text("by id"))
        .unwrap();
    me.contribute(".card", Place::Append, || text("by class"))
        .unwrap();
    me.contribute("hook:tools.add", Place::Prepend, || text("by hook"))
        .unwrap();
    me.contribute(r#"role:button "Save""#, Place::Before, || text("by role"))
        .unwrap();
    me.filter(".note", "text", |_| {
        zgx_script::Value::Str("Filtered".into())
    })
    .unwrap();
    let _mounted = ui.mount(
        column()
            .child(div().id("side").child(text("Side")))
            .child(div().class("big card").child(text("Card").class("note")))
            .child(row().hook("tools.add").child(text("Add")))
            .child(button().label("Save").child(text("Save")))
            .child(button().label("Open").child(text("Open"))),
    );
    ui.prepare_frame();
    assert_eq!(
        ui_texts(&ui),
        [
            "Side", "by id", "Filtered", "by class", "by hook", "Add", "by role", "Save", "Open"
        ]
    );
    drop(me);
    ui.prepare_frame();
    assert_eq!(ui_texts(&ui), ["Side", "Card", "Add", "Save", "Open"]);
}

/// A view naming none is no mount point: it mounts the nodes it did
/// before a composition existed.
#[test]
fn a_rust_view_naming_none_mounts_as_it_did() {
    let view = || {
        column()
            .child(div().w(10.).h(10.))
            .child(row().child(text("Plain")))
    };
    let mut plain = zgx::widgets::Ui::new(200., 200.);
    let _a = plain.mount(view());
    let mut composed = zgx::widgets::Ui::new(200., 200.);
    let me = Composition::of(&composed.runtime).owner("any");
    me.contribute("#nowhere", Place::After, || text("X"))
        .unwrap();
    let _b = composed.mount(view());
    assert_eq!(composed.scene.borrow().len(), plain.scene.borrow().len());
}

/// `ui.portable` moves a script's subtree to the next mount of its key,
/// its state kept, as Rust's `portable` and Odin's do: a panel moving
/// between a row and a column counts on.
#[test]
fn a_portable_moves_between_branches_with_its_state() {
    const APP: &str = r##"
local wide = ui.state("wide", true)
ui.command { id = "narrow", run = function() wide:set(false) end }
ui.command { id = "wide", run = function() wide:set(true) end }
local Panel = ui.component(function()
    local n = ui.use_state(0)
    return ui.button { id = "panel", w = 60, h = 24, on_click = function() n:set(n:peek() + 1) end,
        ui.text { function() return "panel=" .. tostring(n:get()) end } }
end)
local panel = ui.portable("panel", Panel {})
return ui.column {
    ui.show(wide, ui.row { panel, ui.text { "Wide" } }, ui.column { ui.text { "Narrow" }, panel }),
}
"##;
    let mut h = Harness::new(|runtime| ScriptHost::inline(runtime, "app", APP));
    h.frames(2);
    h.click("panel");
    h.click("panel");
    assert_eq!(
        shown(&mut h, &["Wide", "Narrow", "panel=2"]),
        ["panel=2", "Wide"]
    );
    assert!(h.host.run_command("narrow"));
    assert_eq!(
        shown(&mut h, &["Wide", "Narrow", "panel=2"]),
        ["Narrow", "panel=2"],
        "moved, its state kept"
    );
    h.click("panel");
    assert!(h.host.run_command("wide"));
    assert_eq!(
        shown(&mut h, &["Wide", "Narrow", "panel=3"]),
        ["panel=3", "Wide"]
    );
    assert_eq!(h.error(), None);
}
