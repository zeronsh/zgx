//! A failed `key` leaves the rows it already knew on their keys, so their
//! nodes and states stay.
mod common;
use common::Harness;
use std::rc::Rc;
use zgx_script::Value;

fn long_rows(n: usize) -> Value {
    let rows: Vec<Value> = (0..n)
        .map(|i| Value::record([("id", Value::from(format!("row-{i}").as_str()))]))
        .collect();
    Value::List(Rc::from(rows))
}

const FAILS: &str = r#"
local rows = ui.shared("rows", {})
local broken = ui.state("broken", false)
ui.command { id = "break", run = function() broken:set(true) end }
ui.command { id = "mend", run = function() broken:set(false) end }
return ui.list {
    id = "list", w = 400, h = 300, height = 20, count = function() return #rows:get() end,
    measured = true,
    key = function(i)
        if broken:get() then
            error("no key today")
        end
        return rows:at(i).id
    end,
    row = function(key)
        local marked = ui.use_state(false)
        return ui.button {
            id = key, h = 20, on_click = function() marked:set(true) end,
            function() return if marked:get() then "marked" else "plain" end,
        }
    end,
}
"#;

#[test]
fn a_failed_key_keeps_the_keys_rows_had_so_they_keep_their_state() {
    let mut h = Harness::inline(FAILS);
    h.frames(2);
    h.host.shared("rows", Value::Nil).set(long_rows(3));
    h.frames(3);
    h.click("row-2");
    h.frames(2);
    assert_eq!(h.text("row-2"), "marked");
    assert!(h.host.run_command("break"));
    h.frames(3);
    assert!(h.error().is_some(), "the failure is still reported");
    assert_eq!(
        h.text("row-2"),
        "marked",
        "the row wasn't made again by index"
    );
    assert!(h.host.run_command("mend"));
    h.frames(3);
    assert_eq!(h.text("row-2"), "marked", "nor when its key came back");
}

const DUPLICATES: &str = r#"
local rows = ui.shared("rows", {})
return ui.list {
    id = "list", w = 400, h = 300, height = 20,
    data = rows,
    measured = true,
    key = function(item) return item.id end,
    row = function(_item, index, live)
        local marked = ui.use_state(false)
        return ui.button {
            id = `slot-{index:get()}`,
            h = 20,
            on_click = function() marked:set(true) end,
            function()
                local tag = if marked:get() then "marked" else "plain"
                return `{live:get().label}@{index:get()}:{tag}`
            end,
        }
    end,
}
"#;

#[test]
fn duplicate_and_missing_item_keys_do_not_panic_in_measured_list() {
    let mut h = Harness::inline(DUPLICATES);
    h.frames(2);
    let item = |id: Option<&str>, label: &str| {
        let mut fields = vec![("label", Value::from(label))];
        if let Some(id) = id {
            fields.push(("id", Value::from(id)));
        }
        Value::record(fields)
    };
    let shared = h.host.shared("rows", Value::Nil);
    // Initial render with duplicate keys.
    shared.set(Value::List(std::rc::Rc::from(vec![
        item(Some("same"), "first"),
        item(Some("same"), "second"),
        item(Some("other"), "third"),
    ])));
    h.frames(3);
    assert_eq!(h.text("slot-1"), "first@1:plain");
    assert_eq!(h.text("slot-2"), "second@2:plain");
    assert_eq!(h.text("slot-3"), "third@3:plain");

    // Items without keys (`nil` -> index fallback) shifted down by a prepended
    // keyless item must take their current index key rather than reusing a
    // stale cached `ListKey::Index(i)` that steals or drops slot-local state.
    let first_keyless = item(None, "first-keyless");
    let second_keyless = item(None, "second-keyless");
    shared.set(Value::List(std::rc::Rc::from(vec![
        first_keyless.clone(),
        second_keyless.clone(),
    ])));
    h.frames(3);
    h.click("slot-2");
    h.frames(2);
    assert_eq!(h.text("slot-1"), "first-keyless@1:plain");
    assert_eq!(h.text("slot-2"), "second-keyless@2:marked");

    shared.set(Value::List(std::rc::Rc::from(vec![
        item(None, "prepended"),
        first_keyless,
        second_keyless,
    ])));
    h.frames(3);
    assert_eq!(h.text("slot-1"), "prepended@1:plain");
    assert_eq!(
        h.text("slot-2"),
        "first-keyless@2:marked",
        "keyless item moved to slot 2 must inherit slot 2's index key"
    );
    assert_eq!(
        h.text("slot-3"),
        "second-keyless@3:plain",
        "keyless item moved to slot 3 must take slot 3's fresh index key"
    );
}
