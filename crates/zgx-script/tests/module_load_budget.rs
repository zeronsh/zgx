//! A module's first run is a load: on the load's budget, its own, whoever
//! requires it (`require_module`). A handler or a timer requiring a large
//! module the first time is not stopped by its call budget, and a load's
//! modules are not stopped for adding up past one load's budget; a module
//! that runs away is still stopped, within its own.
mod common;
use common::Harness;
use std::{path::PathBuf, time::Duration};
use zgx_script::{Limits, ScriptHost};

/// A directory of files, made fresh for one test: its `main.luau`.
fn app(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = common::temp_dir(&format!("module-budget-{name}"));
    for (path, code) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, code).unwrap();
    }
    dir.join("main.luau")
}

/// A module whose top level spends `ms` of CPU, as a large module's does.
fn busy(ms: u32) -> String {
    format!(
        "local start = os.clock() while os.clock() - start < {} do end return {{ ready = true }}",
        ms as f64 / 1000.
    )
}

/// A load's budget well over a call's; a debug build's load of a small
/// script takes some 30 ms.
const LIMITS: Limits = Limits {
    load: Duration::from_millis(300),
    call: Duration::from_millis(20),
    memory: 1 << 30,
    plugin_memory: 32 << 20,
};

const MAIN: &str = r#"
local status = ui.state("status", "")
return ui.column {
    ui.button { id = "open", w = 80, h = 20, on_click = function()
        local m = require("./heavy")
        status:set(if m.ready then "ready" else "?")
    end },
    ui.text { "{status}", id = "status" },
}
"#;

#[test]
fn a_handler_requiring_a_large_module_is_not_stopped_by_its_call_budget() {
    // 60 ms of top level, three times the handler's budget.
    let main = app("handler", &[("main.luau", MAIN), ("heavy.luau", &busy(60))]);
    let mut h = Harness::new(move |runtime| ScriptHost::new(runtime, &main).limits(LIMITS));
    h.click("open");
    assert_eq!(h.host.error().get(), None);
    assert_eq!(h.text("status"), "ready");
    // Required again, it is the module already run: nothing to pay.
    h.click("open");
    assert_eq!(h.host.error().get(), None);
}

#[test]
fn a_module_that_runs_away_is_stopped_within_its_own_budget() {
    let main = app(
        "runaway",
        &[("main.luau", MAIN), ("heavy.luau", "while true do end")],
    );
    let mut h = Harness::new(move |runtime| ScriptHost::new(runtime, &main).limits(LIMITS));
    h.click("open");
    let error = h.host.error().get().expect("the runaway module is stopped");
    assert!(error.contains("time budget"), "{error}");
    let stop = zgx_script::last_budget_stop().expect("a call stopped for its time");
    // Its load's 300 ms, never much past it (the bound `runaway_scripts_hit_their_time_budget` holds).
    assert!(
        stop.cpu < Duration::from_millis(600),
        "stopped after {:?} of CPU; {stop:?}",
        stop.cpu
    );
}

#[test]
fn the_handlers_own_time_still_counts_against_its_call_budget() {
    // The module is off its clock; the handler spinning after it is not.
    let main = app(
        "after",
        &[
            (
                "main.luau",
                r#"
return ui.column {
    ui.button { id = "open", w = 80, h = 20, on_click = function()
        require("./heavy")
        while true do end
    end },
}
"#,
            ),
            ("heavy.luau", &busy(5)),
        ],
    );
    let mut h = Harness::new(move |runtime| ScriptHost::new(runtime, &main).limits(LIMITS));
    h.click("open");
    let error = h.host.error().get().expect("the handler is stopped");
    assert!(error.contains("time budget"), "{error}");
    let stop = zgx_script::last_budget_stop().expect("a call stopped for its time");
    assert!(
        stop.cpu < Duration::from_millis(200),
        "the handler's 20 ms, not a load's 300: stopped after {:?}; {stop:?}",
        stop.cpu
    );
}

#[test]
fn a_loads_modules_may_add_up_past_one_loads_budget() {
    // Four modules of 120 ms each: 480 ms in all, each within its 300.
    let heavy = busy(120);
    let main = app(
        "load",
        &[
            (
                "main.luau",
                r#"
for _, name in { "./a", "./b", "./c", "./d" } do
    assert(require(name).ready)
end
return ui.text { id = "loaded", "loaded" }
"#,
            ),
            ("a.luau", &heavy),
            ("b.luau", &heavy),
            ("c.luau", &heavy),
            ("d.luau", &heavy),
        ],
    );
    let mut h = Harness::new(move |runtime| ScriptHost::new(runtime, &main).limits(LIMITS));
    assert_eq!(h.host.error().get(), None);
    assert_eq!(h.text("loaded"), "loaded");
}
