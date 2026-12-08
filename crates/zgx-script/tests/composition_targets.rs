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
use zgx_script::{Composition, Placement, Script, ScriptHost, point};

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
    composition
        .contribute(native, "#title", Placement::After, 0, || {
            point(".native", || text("Native"))
        })
        .unwrap();
    composition
        .contribute(native, ".native", Placement::After, 0, || {
            text("Native again")
        })
        .unwrap();
    let other = composition.owner("other");
    composition
        .contribute(other, ".native", Placement::After, 0, || {
            text("Native other")
        })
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
    composition
        .contribute(x, "#title", Placement::Replace, 0, || {
            point("#x", || text("X"))
        })
        .unwrap();
    composition
        .contribute(y, "#x", Placement::Replace, 0, || point("#y", || text("Y")))
        .unwrap();
    composition
        .contribute(x, "#y", Placement::Replace, 0, || {
            point("#x", || text("X again"))
        })
        .unwrap();
    assert_eq!(shown(&mut h, &["Title", "X", "Y", "X again"]), ["X again"]);
    composition.retract(y).unwrap();
    assert_eq!(shown(&mut h, &["Title", "X", "Y", "X again"]), ["X"]);
    composition.retract(x).unwrap();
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
    composition
        .contribute(native, "#lent", Placement::Before, 0, || {
            text("Native by lent")
        })
        .unwrap();
    assert!(h.host.run_command("lend"));
    assert_eq!(
        shown(&mut h, &["Native by lent", "Lent", "By lent", "Title"]),
        ["Native by lent", "Lent", "By lent", "Title"]
    );
    // One a native owner adds, and takes back: it goes with it.
    let lender = composition.owner("lender");
    composition
        .contribute(lender, "#title", Placement::After, 0, || {
            point("#native-lent", || text("Native lent"))
        })
        .unwrap();
    composition
        .contribute(native, "#native-lent", Placement::After, 0, || {
            text("By native lent")
        })
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Title", "Native lent", "By native lent"]),
        ["Title", "Native lent", "By native lent"]
    );
    composition.retract(lender).unwrap();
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
    composition
        .contribute(first, "#title", Placement::Append, 0, || text(""))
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
    composition
        .contribute(owner, "#bar", Placement::Prepend, 0, || text("First"))
        .unwrap();
    composition
        .contribute(owner, "#bar", Placement::Append, 0, || text("Last"))
        .unwrap();
    assert_eq!(
        shown(&mut h, &["First", "inner=2", "Last", "Save"]),
        ["First", "inner=2", "Last", "Save"]
    );
    // Inside the row: as its children lay out.
    let (first, inner) = (h.bounds("bar"), h.bounds("inner"));
    assert!(first.height > 0. && inner.y >= first.y);
    composition.retract(owner).unwrap();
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
    composition
        .contribute(owner, "#counter", Placement::Remove, 0, move || {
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
    composition.retract(owner).unwrap();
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
    // A script owner's entry at a Rust point a native owner added.
    composition
        .contribute(native, "#title", Placement::After, 0, || {
            point("#rusty", || text("Rusty"))
        })
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Title", "Rusty", "From script"]),
        ["Title", "Rusty", "From script"]
    );
    // A native owner's entry at an element a script owner added.
    let other = composition.owner("other");
    composition
        .contribute(other, "#scripted", Placement::After, 0, || {
            text("Native at script")
        })
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Save", "Scripted", "Native at script"]),
        ["Save", "Scripted", "Native at script"]
    );
    // Taken back, each goes, the other's staying.
    composition.retract(other).unwrap();
    assert_eq!(
        shown(
            &mut h,
            &["Save", "Scripted", "Native at script", "From script"]
        ),
        ["Save", "Scripted", "From script"]
    );
    composition.retract(native).unwrap();
    assert_eq!(count(&mut h, "Rusty"), 0);
    assert_eq!(count(&mut h, "From script"), 0);
}

/// One owner wrapping an element first: mount points' elements are
/// portable from then on (the interface builds again, once).
fn wraps_built(h: &mut Harness, composition: &Composition) {
    let first = composition.owner("first wrap");
    composition
        .contribute(first, "#title", Placement::Wrap, 0, |el: View| el)
        .unwrap();
    h.frames(2);
}

#[test]
fn a_wrap_coming_and_going_keeps_the_element_and_its_state() {
    let mut h = with(&[]);
    let composition = h.host.composition();
    wraps_built(&mut h, &composition);
    h.click("counter");
    h.click("counter");
    assert_eq!(count(&mut h, "counter=2"), 1);
    let card = composition.owner("card");
    composition
        .contribute(card, "#counter", Placement::Wrap, 0, |el: View| {
            column().child(text("Card")).child(el)
        })
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Save", "Card", "counter=2"]),
        ["Save", "Card", "counter=2"]
    );
    // Wraps stack by priority, the lowest innermost.
    let outer = composition.owner("outer");
    composition
        .contribute(outer, "#counter", Placement::Wrap, 1, |el: View| {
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
    composition.retract(card).unwrap();
    assert_eq!(
        shown(&mut h, &["Outer", "Card", "counter=3"]),
        ["Outer", "counter=3"]
    );
    composition.retract(outer).unwrap();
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
    composition
        .contribute(outer, "#counter", Placement::Wrap, 1, |el: View| {
            column().child(text("Outer")).child(el)
        })
        .unwrap();
    assert_eq!(
        shown(&mut h, &["Outer", "Card", "counter=2"]),
        ["Outer", "Card", "counter=2"]
    );
    composition.retract(outer).unwrap();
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
    composition
        .filter(native, "#counter", "on_click", 0, |_| {
            zgx_script::Value::Nil
        })
        .unwrap();
    composition
        .filter(native, "#save", "w", 0, |w| match w {
            zgx_script::Value::Num(w) => zgx_script::Value::Num(w + 40.),
            other => other,
        })
        .unwrap();
    h.frames(1);
    h.click("counter");
    assert_eq!(count(&mut h, "counter=0"), 1, "its click filtered out");
    let save = h.find("save").unwrap();
    assert_eq!(h.ui.scene.borrow().bounds(save).width, 100.);
    composition.retract(native).unwrap();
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
    composition
        .contribute(native, "#title", Placement::After, 0, {
            let clicks = clicks.clone();
            move || {
                let clicks = clicks.clone();
                point("#rusty", move || {
                    button()
                        .id("rusty")
                        .w(60.)
                        .h(24.)
                        .on_click(move || clicks.set(clicks.get() + 1))
                        .child(text("Rusty"))
                })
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
    composition
        .filter(quiet, "#rusty", "on_click", 1, |_| zgx_script::Value::Nil)
        .unwrap();
    h.click("rusty");
    assert_eq!(clicks.get(), 2);
    composition.retract(quiet).unwrap();
    h.click("rusty");
    assert_eq!(clicks.get(), 4);
}
