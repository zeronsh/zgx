//! A failed `key` leaves the rows it already knew on their keys, so their
//! nodes and states stay.
mod common;
use common::Harness;
use zgx_script::Slice;
use zgx_script::Value;

fn long_rows(n: usize) -> Value {
    let rows: Vec<Value> = (0..n)
        .map(|i| Value::record([("id", Value::from(format!("row-{i}").as_str()))]))
        .collect();
    Value::List(Slice::from(rows))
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
    row = function(item, index)
        return ui.text {
            id = item.label,
            h = 20,
            function() return `{item.label}@{index:get()}` end,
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
    shared.set(Value::List(Slice::from(vec![
        item(Some("same"), "first"),
        item(Some("same"), "second"),
        item(Some("other"), "third"),
    ])));
    h.frames(3);
    assert_eq!(h.text("first"), "first@1");
    assert_eq!(h.text("second"), "second@2");
    assert_eq!(h.text("third"), "third@3");

    // Items without keys (`nil` -> index fallback) shifted down by an inserted
    // keyless item must not collide on a stale cached `ListKey::Index(0)`.
    let keyless = item(None, "moved");
    shared.set(Value::List(Slice::from(vec![keyless.clone()])));
    h.frames(3);
    shared.set(Value::List(Slice::from(vec![
        item(None, "prepended"),
        keyless,
    ])));
    h.frames(3);
    assert_eq!(h.text("prepended"), "prepended@1");
    assert_eq!(h.text("moved"), "moved@2");
}
