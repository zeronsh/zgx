//! Native code's owners (`ScriptHost::composition`) add at the app's
//! elements and take back while it shows: each change builds where it
//! applies alone, the state beside it and in what is added kept; changes
//! made while the interface builds apply after it; what an owner takes
//! back drops.
mod common;
use std::cell::Cell;
use std::rc::Rc;

use common::Harness;
use zgx::compose::prelude::*;
use zgx_script::{ComposeError, Script, ScriptHost, StyleValue, Value, composition::Place};

const APP: &str = r##"
local Counter = ui.component(function()
    local n = ui.use_state(0)
    return ui.button { id = "counter", w = 60, h = 24, on_click = function() n:set(n:peek() + 1) end,
        ui.text { id = "count", function() return tostring(n:get()) end } }
end)
return ui.row {
    Counter {},
    ui.button { id = "save", w = 60, h = 24, "Save" },
    ui.button { id = "open", w = 60, h = 24, "Open" },
    ui.text { id = "title", "Title" },
}
"##;

fn app() -> Harness {
    let h = Harness::inline(APP);
    h.frames(2);
    h
}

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

fn position(texts: &[String], text: &str) -> usize {
    texts
        .iter()
        .position(|t| t == text)
        .unwrap_or_else(|| panic!("{text} in {texts:?}"))
}

fn labelled(label: &'static str) -> impl Fn() -> View + 'static {
    move || text(label).id(label)
}

#[test]
fn a_native_owner_adds_and_takes_back_while_the_app_shows() {
    let mut h = app();
    let composition = h.host.composition();
    let owner = composition.owner("plugin");
    owner
        .contribute("#save", Place::After, labelled("Native"))
        .unwrap();
    h.frames(2);
    let texts = h.texts();
    assert!(
        position(&texts, "Save") < position(&texts, "Native"),
        "{texts:?}"
    );
    assert!(
        position(&texts, "Native") < position(&texts, "Open"),
        "{texts:?}"
    );
    owner.retract();
    h.frames(2);
    assert!(h.find("Native").is_none(), "{:?}", h.texts());
    assert_eq!(h.error(), None);
}

/// An owner is a handle: dropped, what it added (contributions and
/// filters) goes, as `retract` takes it; moved, it is still one owner,
/// taken back once, as its last holder drops it.
#[test]
fn dropping_an_owner_takes_back_what_it_added_once_wherever_it_moved() {
    let mut h = app();
    let composition = h.host.composition();
    let owner = composition.owner("plugin");
    owner
        .contribute("#save", Place::After, labelled("Native"))
        .unwrap();
    owner
        .filter("#title", "text", |_| Value::Str("Filtered".into()))
        .unwrap();
    let other = composition.owner("other");
    other
        .contribute("#open", Place::After, labelled("Other"))
        .unwrap();
    h.frames(2);
    assert!(h.find("Native").is_some(), "{:?}", h.texts());
    assert_eq!(h.text("title"), "Filtered");

    // Moved into what keeps it: still there.
    struct Plugin {
        _owner: zgx_script::Owner,
    }
    let moved = Box::new(Plugin { _owner: owner });
    let kept = vec![moved];
    h.frames(2);
    assert!(h.find("Native").is_some(), "{:?}", h.texts());
    assert_eq!(h.text("title"), "Filtered");

    // Dropped with its holder: all of it goes, once; another owner's
    // stays, and adding still works for it.
    drop(kept);
    h.frames(2);
    assert!(h.find("Native").is_none(), "{:?}", h.texts());
    assert_eq!(h.text("title"), "Title");
    assert!(h.find("Other").is_some(), "{:?}", h.texts());
    other
        .contribute("#save", Place::Before, labelled("Later"))
        .unwrap();
    h.frames(2);
    assert!(h.find("Later").is_some(), "{:?}", h.texts());
    drop(other);
    h.frames(2);
    assert!(h.find("Other").is_none() && h.find("Later").is_none());
    assert_eq!(h.error(), None);
}

/// An owner outliving its runtime takes nothing back as it drops, and
/// adds nothing: no panic, no error.
#[test]
fn an_owner_dropped_after_its_runtime_is_quiet() {
    let owner = {
        let h = app();
        let composition = h.host.composition();
        let owner = composition.owner("late");
        owner
            .contribute("#save", Place::After, labelled("Native"))
            .unwrap();
        owner
    };
    assert_eq!(
        owner.contribute("#save", Place::Before, labelled("Later")),
        Ok(())
    );
    drop(owner);
}

#[test]
fn a_bad_target_or_prop_is_an_error_and_changes_nothing() {
    let mut h = app();
    let composition = h.host.composition();
    let owner = composition.owner("plugin");
    for target in ["", "@3", "#list row 2", "#save[2]"] {
        let result = owner.contribute(target, Place::After, labelled("X"));
        assert!(
            matches!(result, Err(ComposeError::BadTarget(_))),
            "{target:?}: {result:?}"
        );
    }
    assert_eq!(
        owner.filter("#title", "colour", |v| v),
        Err(ComposeError::BadProp("colour".into()))
    );
    h.frames(2);
    assert!(h.find("X").is_none());
    assert_eq!(h.text("title"), "Title");
}

/// The typed filters each take one kind of prop, as C's and Odin's do,
/// and refuse another; an owner's priority is 0 unless `priority` says.
#[test]
fn typed_filters_take_their_kind_of_prop_in_priority_order() {
    let mut h = app();
    let composition = h.host.composition();
    let owner = composition.owner("plugin");
    owner
        .filter_text("#title", "text", |text| text.to_uppercase())
        .unwrap();
    owner
        .filter_handler("#counter", "on_click", || false)
        .unwrap();
    // 60 doubled first (priority 0), then 10 more (priority 1), whichever
    // was added first.
    owner
        .priority(1)
        .filter_style("#save", "w", |w| match w {
            StyleValue::Number(w) => StyleValue::Number(w + 10.),
            other => other,
        })
        .unwrap();
    owner.filter_number("#save", "w", |w| w * 2.).unwrap();
    owner
        .filter_bool("#open", "disabled", |disabled| !disabled)
        .unwrap();
    for (prop, refused) in [
        (
            "hidden",
            owner.filter_text("#title", "hidden", |t| t.into()),
        ),
        ("text", owner.filter_bool("#title", "text", |b| b)),
        ("text", owner.filter_number("#title", "text", |n| n)),
        ("w", owner.filter_handler("#save", "w", || true)),
        ("on_click", owner.filter_style("#save", "on_click", |v| v)),
    ] {
        assert_eq!(refused, Err(ComposeError::BadProp(prop.into())));
    }
    h.frames(2);
    assert_eq!(h.text("title"), "TITLE");
    h.click("counter");
    h.frames(2);
    assert_eq!(h.text("count"), "0", "its click filtered out");
    let save = h.find("save").unwrap();
    assert_eq!(h.ui.scene.borrow().bounds(save).width, 130.);
    owner.retract();
    h.frames(2);
    assert_eq!(h.text("title"), "Title");
    let save = h.find("save").unwrap();
    assert_eq!(h.ui.scene.borrow().bounds(save).width, 60.);
}

/// The first owner to add builds the interface again (it was built with
/// nothing to add); later changes build where they apply alone.
fn counted_to_two(h: &mut Harness) {
    h.click("counter");
    h.click("counter");
    h.frames(1);
    assert_eq!(h.text("count"), "2");
}

#[test]
fn a_sibling_components_state_survives_another_owner_adding_and_taking_back_beside_it() {
    let mut h = app();
    let composition = h.host.composition();
    let first = composition.owner("first");
    first
        .contribute("#open", Place::After, labelled("First"))
        .unwrap();
    h.frames(2);
    counted_to_two(&mut h);
    // Beside the counter's neighbour, and beside the counter itself.
    let second = composition.owner("second");
    second
        .contribute("#save", Place::Before, labelled("Before save"))
        .unwrap();
    second
        .contribute("#counter", Place::After, labelled("After counter"))
        .unwrap();
    h.frames(2);
    let texts = h.texts();
    assert!(
        position(&texts, "2") < position(&texts, "After counter"),
        "{texts:?}"
    );
    assert!(position(&texts, "After counter") < position(&texts, "Before save"));
    assert_eq!(h.text("count"), "2", "the counter kept its state");
    second.retract();
    h.frames(2);
    assert!(
        !h.texts().iter().any(|t| t == "After counter"),
        "{:?}",
        h.texts()
    );
    assert_eq!(h.text("count"), "2", "and as the owner took back");
    assert_eq!(h.error(), None);
}

#[test]
fn a_contributions_own_state_survives_an_unrelated_registration_elsewhere() {
    // A script's: its component's state.
    const COUNTS: &str = r##"
local Mine = ui.component(function()
    local n = ui.use_state(0)
    return ui.button { id = "mine", w = 60, h = 24, on_click = function() n:set(n:peek() + 1) end,
        ui.text { id = "mine-count", function() return tostring(n:get()) end } }
end)
ui.contribute { target = "#save", after = Mine {} }
"##;
    let mut h = with(&[("mine.luau", COUNTS)]);
    h.click("mine");
    h.frames(1);
    assert_eq!(h.text("mine-count"), "1");
    // A native one's: built once.
    let builds = Rc::new(Cell::new(0));
    let composition = h.host.composition();
    let owner = composition.owner("native");
    let counted = builds.clone();
    owner
        .contribute("#title", Place::Before, move || {
            counted.set(counted.get() + 1);
            text("Built").id("built")
        })
        .unwrap();
    h.frames(2);
    assert_eq!(builds.get(), 1);
    let other = composition.owner("other");
    other
        .contribute("#open", Place::After, labelled("Elsewhere"))
        .unwrap();
    h.frames(2);
    assert!(h.find("Elsewhere").is_some());
    assert_eq!(
        h.text("mine-count"),
        "1",
        "the script's contribution kept its state"
    );
    assert_eq!(builds.get(), 1, "the native one wasn't built again");
    other.retract();
    h.frames(2);
    assert_eq!(h.text("mine-count"), "1");
    assert_eq!(builds.get(), 1);
}

#[test]
fn a_change_made_while_the_interface_builds_applies_after_it() {
    let mut h = app();
    let composition = h.host.composition();
    let owner = composition.owner("outer");
    let (inner, made) = (composition.clone(), Rc::new(Cell::new(false)));
    let once = made.clone();
    // The inner owner, kept past the build that made it.
    let kept: Rc<std::cell::RefCell<Vec<zgx_script::Owner>>> = Rc::default();
    let keep = kept.clone();
    owner
        .contribute("#save", Place::After, move || {
            // Reading the registry as this builds, and changing it.
            if !once.replace(true) {
                let owner = inner.owner("inner");
                owner
                    .contribute("#open", Place::After, labelled("Inner"))
                    .unwrap();
                keep.borrow_mut().push(owner);
            }
            text("Outer").id("Outer")
        })
        .unwrap();
    h.frames(3);
    assert!(made.get());
    let texts = h.texts();
    assert!(
        position(&texts, "Outer") < position(&texts, "Inner"),
        "{texts:?}"
    );
    assert_eq!(h.error(), None);
}

#[test]
fn a_change_a_script_makes_through_native_code_as_it_builds_applies_after_it() {
    let mut h = Harness::new(|runtime| {
        let host = ScriptHost::inline(
            runtime,
            "app",
            r##"
local Plugs = ui.component(function()
    ui.call_sync("plug", "now")
    return ui.text { id = "plugs", "Plugs" }
end)
return ui.row {
    ui.button { id = "save", w = 60, h = 24, "Save" },
    Plugs {},
}
"##,
        );
        let composition = host.composition();
        let kept: std::cell::RefCell<Vec<zgx_script::Owner>> = Default::default();
        host.function("plug", move |_| {
            let owner = composition.owner("plug");
            let _ = owner.contribute("#save", Place::Before, labelled("Plugged"));
            kept.borrow_mut().push(owner);
            Value::Nil
        });
        host
    });
    h.frames(3);
    assert_eq!(h.error(), None);
    let texts = h.texts();
    assert!(
        position(&texts, "Plugged") < position(&texts, "Save"),
        "{texts:?}"
    );
}

#[test]
fn a_native_filter_follows_what_it_reads() {
    let mut h = app();
    let suffix = h.ui.runtime.signal(String::from("!"));
    let composition = h.host.composition();
    let owner = composition.owner("filters");
    let read = suffix.clone();
    owner
        .filter("#title", "text", move |value| match value {
            Value::Str(text) => Value::Str(format!("{text}{}", read.get()).into()),
            other => other,
        })
        .unwrap();
    h.frames(2);
    assert_eq!(h.text("title"), "Title!");
    suffix.set("?".into());
    h.frames(2);
    assert_eq!(h.text("title"), "Title?");
}

#[test]
fn a_script_filter_follows_the_state_it_reads() {
    let mut h = Harness::new(|runtime| {
        let host = ScriptHost::inline(runtime, "app", APP);
        host.shared("loud", false);
        host.set_scripts(vec![Script::code(
            "loud.luau",
            r##"local loud = ui.shared("loud", false)
ui.filter { target = "#title", text = function(t) return loud:get() and t:upper() or t end }"##,
        )]);
        host
    });
    h.frames(2);
    assert_eq!(h.text("title"), "Title");
    h.host.shared("loud", false).set(Value::Bool(true));
    h.frames(2);
    assert_eq!(h.text("title"), "TITLE");
}

#[test]
fn native_owners_go_by_priority_then_name() {
    let mut h = app();
    let composition = h.host.composition();
    let (late, early, named) = (
        composition.owner("a-late"),
        composition.owner("z-early"),
        composition.owner("b"),
    );
    late.priority(1)
        .contribute("#save", Place::After, labelled("Late"))
        .unwrap();
    named
        .contribute("#save", Place::After, labelled("Named"))
        .unwrap();
    early
        .priority(-1)
        .contribute("#save", Place::After, labelled("Early"))
        .unwrap();
    h.frames(2);
    let texts = h.texts();
    let at = |t| position(&texts, t);
    assert!(at("Save") < at("Early") && at("Early") < at("Named") && at("Named") < at("Late"));
}

#[test]
fn a_scripts_priority_puts_it_before_another_whatever_their_names() {
    let mut h = with(&[
        (
            "alpha.luau",
            r##"ui.contribute { target = "#save", after = ui.text { "From alpha" }, priority = 1 }
ui.filter { target = "#title", priority = 1, text = function(t) return t .. " alpha" end }"##,
        ),
        (
            "zeta.luau",
            r##"ui.contribute { target = "#save", after = ui.text { "From zeta" }, priority = -1 }
ui.filter { target = "#title", priority = -1, text = function(t) return t .. " zeta" end }"##,
        ),
    ]);
    assert_eq!(h.error(), None);
    let texts = h.texts();
    assert!(
        position(&texts, "From zeta") < position(&texts, "From alpha"),
        "{texts:?}"
    );
    assert_eq!(h.text("title"), "Title zeta alpha");
}

#[test]
fn a_priority_that_is_no_whole_number_is_an_error() {
    let h = with(&[(
        "bad.luau",
        r##"ui.contribute { target = "#save", after = ui.text { "X" }, priority = 1.5 }"##,
    )]);
    let error = h.error().unwrap_or_default();
    assert!(error.contains("`priority` is a whole number"), "{error}");
}

/// `order` on `ui.filter` is the children's order alone; where the filter
/// goes among others' is `priority`, so one filter has both.
#[test]
fn a_filters_priority_and_its_childrens_order_are_two_keys() {
    const TOOLBAR: &str = r##"
return ui.row {
    id = "toolbar",
    ui.text { id = "a", "A" },
    ui.text { id = "b", "B" },
    ui.text { "C" },
}"##;
    // The later order filter's word holds: by name that would be zeta's
    // (C B A); by priority it is alpha's (A first, the rest as written).
    let mut h = Harness::new(|runtime| {
        let host = ScriptHost::inline(runtime, "app", TOOLBAR);
        host.set_scripts(vec![
            Script::code(
                "alpha.luau",
                r##"ui.filter { target = "#toolbar", priority = 1, order = function(ids) return { "a" } end }"##,
            ),
            Script::code(
                "zeta.luau",
                r##"ui.filter { target = "#toolbar", priority = -1, order = function(ids) return { 3, "b" } end }"##,
            ),
        ]);
        host
    });
    assert_eq!(h.error(), None);
    let letters: Vec<String> = h.texts().into_iter().filter(|t| t.len() == 1).collect();
    assert_eq!(letters, ["A", "B", "C"]);
}

#[test]
fn a_native_owner_and_a_script_of_one_name_both_apply_and_retracting_one_leaves_the_other() {
    let mut h = with(&[(
        "plug.luau",
        r##"ui.contribute { target = "#save", after = ui.text { "From script" } }"##,
    )]);
    let composition = h.host.composition();
    let owner = composition.owner("plug.luau");
    owner
        .contribute("#save", Place::After, labelled("From native"))
        .unwrap();
    h.frames(2);
    let texts = h.texts();
    assert!(
        position(&texts, "From script") < position(&texts, "From native"),
        "a script's owner before a native one's: {texts:?}"
    );
    owner.retract();
    h.frames(2);
    assert!(!h.texts().iter().any(|t| t == "From native"));
    assert!(h.texts().iter().any(|t| t == "From script"));
}

#[test]
fn what_an_owner_takes_back_drops_and_cycles_return_to_where_they_began() {
    let mut h = app();
    let composition = h.host.composition();
    let token = Rc::new(());
    let cycle = |h: &mut Harness| {
        let owner = composition.owner("cycling");
        let held = token.clone();
        owner
            .contribute("#save", Place::After, move || {
                let _ = &held;
                text("Cycling").id("Cycling")
            })
            .unwrap();
        let held = token.clone();
        owner
            .filter("#title", "text", move |value| {
                let _ = &held;
                value
            })
            .unwrap();
        h.frames(2);
        assert!(h.find("Cycling").is_some());
        assert!(Rc::strong_count(&token) > 1);
        owner.retract();
        h.frames(2);
        assert!(h.find("Cycling").is_none());
        // The filter's text was a function of the app's script's: its
        // collector lets it go.
        h.host.collect_garbage();
        assert_eq!(Rc::strong_count(&token), 1, "what it added dropped");
    };
    cycle(&mut h);
    let effects = h.ui.runtime.effect_count();
    for _ in 0..20 {
        cycle(&mut h);
    }
    assert_eq!(h.ui.runtime.effect_count(), effects, "nothing left running");
}
