//! Scripts passing the root script's element's props through functions of
//! their own (`ui.filter { target, text = fn, … }`): its text, name, whether
//! it is hidden or disabled, its tooltip, a `ui.each`'s or `ui.list`'s items,
//! the order of its children, any style, its classes and its handlers (a
//! function given the element's). Any script filters any element; a filter
//! follows what it reads, and one that fails shows the value as it was.
mod common;
use common::Harness;
use std::path::PathBuf;
use zgx_script::{Script, ScriptHost};

fn script_file(name: &str, code: &str) -> PathBuf {
    // A directory of each call's own: tests run in parallel in one process,
    // and two writing one name's file would load each other's code.
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = common::temp_dir(&format!("filters-{n}-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let entry = dir.join("init.luau");
    std::fs::write(&entry, code).unwrap();
    entry
}
fn with(app: &'static str, name: &str, code: &str) -> Harness {
    let entry = script_file(name, code);
    let name = name.to_string();
    Harness::new(move |runtime| {
        let host = ScriptHost::inline(runtime, "app", app);
        host.set_scripts(vec![Script::file(name, entry)]);
        host
    })
}

const APP: &str = r##"
local count = ui.state("count", 0)
local fruit = ui.state("fruit", { "apple", "banana", "cherry" })
return ui.column {
    ui.text { id = "title", "Count: {count}" },
    ui.button {
        id = "add",
        w = 60,
        h = 24,
        on_click = function() count:update(function(n) return n + 1 end) end,
        "Add",
    },
    ui.text { id = "note", "A note" },
    ui.each(fruit, function(name) return ui.text { name } end, { id = "fruit" }),
}
"##;

#[test]
fn any_script_filters_any_element() {
    let mut h = with(
        APP,
        "shout",
        r##"ui.filter { target = "#title", text = function(t) return t:upper() end }"##,
    );
    assert_eq!(h.error(), None);
    assert!(h.texts().contains(&"COUNT: 0".to_string()));
}

#[test]
fn a_filtered_text_follows_the_app_state_it_shows() {
    let mut h = with(
        APP,
        "bang",
        r##"ui.filter { target = "#title", text = function(t) return t .. "!" end }"##,
    );
    assert!(
        h.texts().contains(&"Count: 0!".to_string()),
        "{:?}",
        h.texts()
    );
    h.click("add");
    assert!(
        h.texts().contains(&"Count: 1!".to_string()),
        "{:?}",
        h.texts()
    );
}

#[test]
fn a_buttons_text_is_its_label_child() {
    let mut h = with(
        APP,
        "plus",
        r##"ui.filter { target = "#add", text = function(t) return t .. " one" end }"##,
    );
    assert!(
        h.texts().contains(&"Add one".to_string()),
        "{:?}",
        h.texts()
    );
    h.click("add");
    assert!(
        h.texts().contains(&"Count: 1".to_string()),
        "its handler stays the app's"
    );
}

#[test]
fn a_disabled_filter_stops_the_handler() {
    let mut h = with(
        APP,
        "lock",
        r##"ui.filter { target = "#add", disabled = function(was) return true end }"##,
    );
    h.click("add");
    assert!(
        h.texts().contains(&"Count: 0".to_string()),
        "{:?}",
        h.texts()
    );
}

#[test]
fn a_hidden_filter_hides_the_element() {
    let mut h = with(
        APP,
        "quiet",
        r##"ui.filter { target = "#note", hidden = function(was) return not was end }"##,
    );
    assert_eq!(h.error(), None);
    let note = h.find("note").expect("still there, hidden");
    let shown = h.ui.scene.borrow().bounds(note).height;
    assert_eq!(shown, 0., "hidden takes no room");
}

#[test]
fn an_items_filter_changes_what_a_list_shows() {
    let mut h = with(
        APP,
        "nobanana",
        r##"
ui.filter {
    target = "#fruit",
    items = function(items)
        local kept = {}
        for _, name in items do
            if name ~= "banana" then table.insert(kept, name) end
        end
        return kept
    end,
}
"##,
    );
    assert_eq!(h.error(), None);
    let texts = h.texts();
    assert!(
        texts.contains(&"apple".to_string()) && texts.contains(&"cherry".to_string()),
        "{texts:?}"
    );
    assert!(!texts.contains(&"banana".to_string()), "{texts:?}");
}

#[test]
fn filtered_items_follow_the_list() {
    const GROWS: &str = r##"
local fruit = ui.state("fruit", { "apple" })
return ui.column {
    ui.each(fruit, function(name) return ui.text { name } end, { id = "fruit" }),
    ui.button { id = "more", w = 60, h = 24, on_click = function() fruit:push("plum") end, "More" },
}
"##;
    let mut h = with(
        GROWS,
        "loud",
        r##"
ui.filter {
    target = "#fruit",
    items = function(items)
        local out = {}
        for i, name in items do out[i] = string.upper(name) end
        return out
    end,
}
"##,
    );
    assert!(h.texts().contains(&"APPLE".to_string()), "{:?}", h.texts());
    h.click("more");
    assert!(h.texts().contains(&"PLUM".to_string()), "{:?}", h.texts());
}

#[test]
fn a_failing_filter_shows_the_value_as_it_was() {
    let mut h = with(
        APP,
        "broken",
        r##"ui.filter { target = "#note", text = function(t) error("no") end }"##,
    );
    assert!(h.texts().contains(&"A note".to_string()), "{:?}", h.texts());
    let error = h.error().unwrap_or_default();
    assert!(error.contains("no"), "{error}");
}

#[test]
fn only_props_are_filtered() {
    for (name, code, says) in [
        (
            "greedy",
            r##"ui.filter { target = "#add", colour = "red" }"##,
            "`colour` is not filtered",
        ),
        (
            "unheard",
            r##"ui.filter { target = "#add", on_nothing = function() end }"##,
            "`on_nothing` is not filtered",
        ),
        (
            "valued",
            r##"ui.filter { target = "#add", on_click = 1 }"##,
            "`on_click` takes a function",
        ),
        (
            "styled",
            r##"ui.filter { target = "#add", style = { colour = 1 } }"##,
            "`style.colour` is no style",
        ),
    ] {
        let h = with(APP, name, code);
        let error = h.error().unwrap_or_default();
        assert!(error.contains(says), "{name}: {error}");
    }
}

#[test]
fn a_style_is_passed_through_a_function_or_set() {
    let mut h = with(
        APP,
        "wide",
        r##"ui.filter { target = "#add", w = function(w) return w * 2 end, style = { h = 40 } }"##,
    );
    assert_eq!(h.error(), None);
    let add = h.find("add").unwrap();
    let bounds = h.ui.scene.borrow().bounds(add);
    assert_eq!((bounds.width, bounds.height), (120., 40.));
}

#[test]
fn a_style_filter_follows_the_state_it_reads() {
    const WIDENS: &str = r##"
local wide = ui.shared("wide", false)
return ui.column {
    ui.button { id = "add", w = 60, h = 24, "Add" },
    ui.button { id = "widen", w = 60, h = 24, on_click = function() wide:set(true) end, "Widen" },
}
"##;
    let mut h = with(
        WIDENS,
        "wider",
        r##"local wide = ui.shared("wide", false)
ui.filter { target = "#add", w = function(w) return wide:get() and 200 or w end }"##,
    );
    let width = |h: &mut Harness| {
        let add = h.find("add").unwrap();
        h.ui.scene.borrow().bounds(add).width
    };
    assert_eq!(width(&mut h), 60.);
    h.click("widen");
    h.frames(1);
    assert_eq!(width(&mut h), 200.);
}

#[test]
fn a_class_filter_changes_what_selectors_find() {
    let mut h = with(
        APP,
        "classy",
        r##"ui.filter { target = "#add", class = function(c) return c .. " primary" end }"##,
    );
    assert_eq!(h.error(), None);
    assert_eq!(h.find(".primary"), h.find("add"));
}

#[test]
fn a_handler_filter_is_given_the_elements_handler() {
    let mut h = with(
        APP,
        "twice",
        r##"ui.filter { target = "#add", on_click = function(original) original() original() end }"##,
    );
    h.click("add");
    assert!(
        h.texts().contains(&"Count: 2".to_string()),
        "{:?}",
        h.texts()
    );
    let mut h = with(
        APP,
        "never",
        r##"ui.filter { target = "#add", on_click = function(original) end }"##,
    );
    h.click("add");
    assert!(
        h.texts().contains(&"Count: 0".to_string()),
        "{:?}",
        h.texts()
    );
}

#[test]
fn handler_filters_stack_the_last_by_priority_outermost() {
    let mut h = with(
        APP,
        "stacked",
        r##"local calls = ui.state("calls", "")
ui.filter { target = "#add", priority = 1, on_click = function(original)
    calls:set(calls:peek() .. "outer ") original() end }
ui.filter { target = "#add", on_click = function(original)
    calls:set(calls:peek() .. "inner ") original() original() end }
ui.contribute { target = "#note", after = ui.text { id = "calls", "{calls}" } }"##,
    );
    assert_eq!(h.error(), None);
    h.click("add");
    let texts = h.texts();
    assert!(texts.contains(&"Count: 2".to_string()), "{texts:?}");
    assert!(texts.contains(&"outer inner ".to_string()), "{texts:?}");
}

#[test]
fn a_lists_data_is_filtered() {
    const LIST: &str = r##"
local mail = ui.state("mail", { { text = "hello" }, { text = "spam" }, { text = "bye" } })
return ui.column {
    ui.list {
        id = "inbox",
        w = 300,
        h = 120,
        height = 20,
        data = mail,
        row = function(m, index) return ui.text { m.text, literal = true } end,
    },
}
"##;
    let mut h = with(
        LIST,
        "nospam",
        r##"
ui.filter {
    target = "#inbox",
    items = function(items)
        local kept = {}
        for _, m in items do
            if m.text ~= "spam" then table.insert(kept, m) end
        end
        return kept
    end,
}
"##,
    );
    h.frames(1);
    let texts = h.texts();
    assert!(
        texts.contains(&"hello".to_string()) && texts.contains(&"bye".to_string()),
        "{texts:?}"
    );
    assert!(!texts.contains(&"spam".to_string()), "{texts:?}");
}

const TOOLBAR: &str = r##"
local flip = ui.shared("flip", false)
return ui.column {
    ui.row {
        id = "toolbar",
        ui.text { id = "a", "A" },
        ui.text { id = "b", "B" },
        ui.text { "C" },
    },
    ui.button { id = "flip", w = 60, h = 24, on_click = ui.toggle(flip), "Flip" },
}
"##;

fn order(h: &mut Harness) -> Vec<String> {
    h.texts().into_iter().filter(|t| t.len() == 1).collect()
}

#[test]
fn an_order_filter_moves_children() {
    let mut h = with(
        TOOLBAR,
        "first",
        r##"ui.filter { target = "#toolbar", order = function(ids) return { 3, "b" } end }"##,
    );
    assert_eq!(h.error(), None);
    assert_eq!(
        order(&mut h),
        ["C", "B", "A"],
        "the listed first, the rest after"
    );
}

/// An order filter holds its node in a box of its own, what a script's filter
/// has always laid out as: the node's `grow` stays inside it, unlike a node
/// with no such filter.
#[test]
fn an_order_filter_keeps_its_node_in_a_box() {
    const GROWS: &str = r##"
return ui.column { w_full = true, h_full = true,
    ui.column { id = "toolbar", grow = 1,
        ui.div { id = "a", w = 40, h = 10 },
        ui.div { id = "b", w = 40, h = 10 },
    },
    ui.div { id = "below", w = 40, h = 10 },
}"##;
    let bounds = |h: &mut Harness, id: &str| {
        let node = h.find(id).unwrap();
        h.ui.scene.borrow().bounds(node)
    };
    let mut h = with(
        GROWS,
        "same",
        r##"ui.filter { target = "#toolbar", order = function(ids) return ids end }"##,
    );
    assert_eq!(h.error(), None);
    h.frames(2);
    assert_eq!(bounds(&mut h, "toolbar").height, 20.);
    assert_eq!(bounds(&mut h, "below").y, 20.);
    let mut plain = Harness::inline(GROWS);
    plain.frames(2);
    assert!(bounds(&mut plain, "toolbar").height > 20.);
}

#[test]
fn an_order_follows_what_the_filter_reads() {
    const FLIPS: &str = r##"
local flip = ui.shared("flip", false)
ui.filter {
    target = "#toolbar",
    order = function(ids)
        if flip:get() then return { "b", "a" } end
        return ids
    end,
}
"##;
    let entry = script_file("flipper", FLIPS);
    let mut h = Harness::new(move |runtime| {
        let host = ScriptHost::inline(runtime, "app", TOOLBAR);
        host.shared("flip", false);
        host.set_scripts(vec![Script::file("flipper", entry)]);
        host
    });
    assert_eq!(h.error(), None);
    assert_eq!(order(&mut h), ["A", "B", "C"]);
    h.click("flip");
    assert_eq!(order(&mut h), ["B", "A", "C"]);
    h.click("flip");
    assert_eq!(order(&mut h), ["A", "B", "C"]);
}
