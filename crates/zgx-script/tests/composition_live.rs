//! What owners add applies wherever its target is mounted, as it is added
//! and as it is taken back: at every host on the runtime (one that loaded
//! before the registry existed too), in list rows already built and in
//! branches already shown, without a reload.
mod common;
use std::cell::RefCell;
use std::rc::Rc;

use common::Harness;
use zgx::compose::prelude::*;
use zgx_script::{Composition, Placement, ScriptHost};

const ROWS: &str = r##"
local items = ui.state("items", { "a", "b", "c" })
local open = ui.state("open", false)
ui.command { id = "open", run = function() open:set(true) end }
ui.command { id = "add", run = function() items:push("d") end }
return ui.column {
    ui.each(items, function(item)
        return ui.row {
            class = "session",
            id = "row-" .. item,
            ui.text { id = "label-" .. item, "Row " .. item },
        }
    end),
    ui.show(open, ui.row { id = "panel", ui.text { "Panel" } }),
    ui.text { id = "title", "Title" },
}
"##;

fn rows() -> Harness {
    let h = Harness::inline(ROWS);
    h.frames(2);
    h
}

fn count(h: &mut Harness, text: &str) -> usize {
    h.frames(2);
    h.texts().iter().filter(|t| *t == text).count()
}

fn labelled(label: &'static str) -> impl Fn() -> View + 'static {
    move || zgx::compose::text(label)
}

#[test]
fn an_owner_made_after_the_app_loaded_adds_in_every_mounted_row_and_takes_back() {
    let mut h = rows();
    // The runtime's registry made now: the host loaded without one.
    let composition = Composition::of(&h.ui.runtime);
    let owner = composition.owner("marks");
    composition
        .contribute(owner, ".session", Placement::After, 0, labelled("Mark"))
        .unwrap();
    assert_eq!(count(&mut h, "Mark"), 3, "{:?}", h.texts());
    // A row added later has it too.
    assert!(h.host.run_command("add"));
    assert_eq!(count(&mut h, "Mark"), 4, "{:?}", h.texts());
    composition.retract(owner).unwrap();
    assert_eq!(count(&mut h, "Mark"), 0, "{:?}", h.texts());
    assert_eq!(count(&mut h, "Row d"), 1);
    assert_eq!(h.error(), None);
}

#[test]
fn a_change_reaches_rows_and_branches_built_while_entries_were_there() {
    let mut h = rows();
    let composition = Composition::of(&h.ui.runtime);
    // Something registered first: the interface is built with mount points.
    let first = composition.owner("first");
    composition
        .contribute(first, "#title", Placement::Before, 0, labelled("First"))
        .unwrap();
    assert_eq!(count(&mut h, "First"), 1);
    assert!(h.host.run_command("open"));
    assert_eq!(count(&mut h, "Panel"), 1);
    // Then, into a row already built and a branch already shown.
    let second = composition.owner("second");
    composition
        .contribute(second, "#row-b", Placement::After, 0, labelled("By b"))
        .unwrap();
    composition
        .contribute(second, "#panel", Placement::Before, 0, labelled("By panel"))
        .unwrap();
    composition
        .filter(second, "#label-c", "text", 0, |text| match text {
            zgx_script::Value::Str(text) => zgx_script::Value::Str(format!("{text}!").into()),
            other => other,
        })
        .unwrap();
    assert_eq!(count(&mut h, "By b"), 1, "{:?}", h.texts());
    assert_eq!(count(&mut h, "By panel"), 1, "{:?}", h.texts());
    let texts = h.texts();
    let at = |t: &str| texts.iter().position(|x| x == t).unwrap();
    assert!(
        at("Row b") < at("By b") && at("By b") < at("Row c!"),
        "{texts:?}"
    );
    assert!(at("By panel") < at("Panel"), "{texts:?}");
    composition.retract(second).unwrap();
    assert_eq!(count(&mut h, "By b"), 0);
    assert_eq!(count(&mut h, "By panel"), 0);
    assert_eq!(count(&mut h, "First"), 1);
    assert_eq!(count(&mut h, "Row c"), 1);
}

#[test]
fn every_host_on_the_runtime_shows_a_native_owners_addition() {
    let other: Rc<RefCell<Option<ScriptHost>>> = Rc::default();
    let kept = other.clone();
    let mut h = Harness(zgx_script::testing::TestApp::wrapped(
        move |runtime| {
            let second = ScriptHost::inline(
                runtime,
                "second",
                r##"return ui.column { ui.text { id = "title", "Second" } }"##,
            );
            second.reload().unwrap();
            *kept.borrow_mut() = Some(second);
            ScriptHost::inline(runtime, "app", ROWS)
        },
        {
            let other = other.clone();
            move |view| {
                let second = other.borrow().as_ref().unwrap().view();
                div().child(view).child(second)
            }
        },
    ));
    h.frames(2);
    assert_eq!(count(&mut h, "Second"), 1);
    let composition = Composition::of(&h.ui.runtime);
    let owner = composition.owner("both");
    composition
        .contribute(owner, "#title", Placement::After, 0, labelled("Both"))
        .unwrap();
    assert_eq!(count(&mut h, "Both"), 2, "{:?}", h.texts());
    composition.retract(owner).unwrap();
    assert_eq!(count(&mut h, "Both"), 0);
    drop(other);
}

const LIVE: &str = r##"
local items = ui.state("items", { "a", "b", "c" })
return ui.column {
    ui.each(items, function(item)
        return ui.row { class = "session", ui.text { "Row " .. item } }
    end),
    ui.text { id = "title", "Title" },
}
"##;

const MARKS: &str = r##"
ui.command { id = "mark", run = function()
    ui.contribute { target = ".session", after = ui.text { "Mark" } }
end }
ui.command { id = "shout", run = function()
    ui.filter { target = "#title", text = function(t) return t .. "!" end }
end }
"##;

fn live() -> Harness {
    let h = Harness::new(|runtime| {
        let host = ScriptHost::inline(runtime, "app", LIVE);
        host.set_scripts(vec![zgx_script::Script::code("marks.luau", MARKS)]);
        host
    });
    h.frames(2);
    h
}

#[test]
fn what_a_script_adds_while_its_app_shows_applies_at_once_in_mounted_rows() {
    let mut h = live();
    assert!(h.host.run_command("mark"));
    assert_eq!(count(&mut h, "Mark"), 3, "{:?}", h.texts());
    assert!(h.host.run_command("shout"));
    assert_eq!(count(&mut h, "Title!"), 1, "{:?}", h.texts());
    assert_eq!(h.error(), None);
}

#[test]
fn what_a_script_added_while_its_app_showed_goes_with_the_script() {
    let mut h = live();
    assert!(h.host.run_command("mark"));
    assert!(h.host.run_command("shout"));
    assert_eq!(count(&mut h, "Mark"), 3);
    // The script removed: what it added goes, at once.
    h.host.set_scripts(vec![]);
    h.host.reload().unwrap();
    assert_eq!(count(&mut h, "Mark"), 0, "{:?}", h.texts());
    assert_eq!(count(&mut h, "Title"), 1, "{:?}", h.texts());
    assert_eq!(h.error(), None);
}

#[test]
fn what_a_script_added_while_its_app_showed_goes_with_a_reload() {
    let mut h = live();
    assert!(h.host.run_command("mark"));
    assert_eq!(count(&mut h, "Mark"), 3);
    h.host.reload().unwrap();
    assert_eq!(count(&mut h, "Mark"), 0, "{:?}", h.texts());
    // And it adds again as it did.
    assert!(h.host.run_command("mark"));
    assert_eq!(count(&mut h, "Mark"), 3, "{:?}", h.texts());
}

#[test]
fn the_root_script_adds_while_its_app_shows_too() {
    let mut h = Harness::inline(&format!("{MARKS}\n{LIVE}"));
    h.frames(2);
    assert!(h.host.run_command("mark"));
    assert_eq!(count(&mut h, "Mark"), 3, "{:?}", h.texts());
}
