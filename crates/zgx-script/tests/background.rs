//! `ui.background(path, arg)`: a module run off the interface's thread, in
//! a VM of its own, its result settling a promise back on it; plain data
//! in and out, copied.
mod common;
use common::Harness;
use zgx_script::ScriptHost;

/// A script beside its module, `work.luau`, in a directory of its own.
fn app(name: &str, work: &str, script: &str) -> Harness {
    let dir = common::temp_dir(&format!("background-{name}"));
    std::fs::write(dir.join("work.luau"), work).unwrap();
    std::fs::write(dir.join("app.luau"), script).unwrap();
    Harness::new(|runtime| ScriptHost::new(runtime, dir.join("app.luau")))
}

#[test]
fn a_module_runs_off_the_interface_thread_and_its_result_comes_back() {
    let mut h = app(
        "sum",
        r#"
-- Its own VM: no `ui`, a copy of what it was given.
return function(job)
    local sum = 0
    for _, n in job.numbers do
        sum += n
    end
    return { sum = sum, label = job.label, had_ui = ui ~= nil }
end"#,
        r#"
local said = ui.state("said", "")
local _ = ui.task(function()
    local out = ui.background("work.luau", { numbers = { 1, 2, 3, 4 }, label = "four" }):await()
    said:set(`{out.label} {out.sum} {out.had_ui}`)
end)
return ui.text { id = "said", function() return said:get() end }"#,
    );
    h.wait_until(|h| !h.text("said").is_empty() || h.host.error().get().is_some());
    assert_eq!(h.host.error().get(), None);
    assert_eq!(h.text("said"), "four 10 false");
}

#[test]
fn its_error_a_module_not_returning_a_function_or_one_outside_rejects_it() {
    for (name, work, path, said) in [
        (
            "raises",
            "return function() error(\"no good\") end",
            "work.luau",
            "no good",
        ),
        (
            "value",
            "return 3",
            "work.luau",
            "returns a function, not number",
        ),
        (
            "outside",
            "return function() end",
            "../work.luau",
            "inside the script's directory",
        ),
        ("missing", "return function() end", "gone.luau", "gone.luau"),
    ] {
        let script = format!(
            "local _ = ui.task(function() ui.background({path:?}):await() end)\nreturn ui.text {{ \"x\" }}"
        );
        let mut h = app(name, work, &script);
        h.wait_until(|h| h.host.error().get().is_some());
        let error = h.host.error().get().unwrap_or_default();
        assert!(error.contains(said), "{name}: {error}");
    }
}
