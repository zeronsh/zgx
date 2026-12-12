//! A layout that never settles (a size read back into itself) is an error
//! a test sees, its last layout kept, as a window shows it: not a panic.
mod common;
use common::Harness;

#[test]
fn a_layout_that_never_settles_is_an_error_not_a_panic() {
    let mut h = Harness::inline(
        r#"
local r = ui.ref()
return ui.column {
    ui.div { ref = r, h = 20, w = function() return (r.width or 100) + 1 end },
    ui.text { id = "after", "still here" },
}
"#,
    );
    h.frames(3);
    let error = h.error().unwrap_or_default();
    assert!(error.contains("did not settle"), "{error:?}");
    // The app goes on: what it shows answers.
    assert_eq!(h.text("after"), "still here");
}

#[test]
fn unsettled_layout_reports_degraded_issue_without_firing_on_error() {
    use std::{cell::RefCell, rc::Rc};
    use zgx::issues::IssueKind;
    use zgx_script::ScriptHost;

    let mut ui = zgx::widgets::Ui::new(400., 300.);
    ui.contain_layout_feedback();
    let host = ScriptHost::inline(
        &ui.runtime,
        "layout_oscillation",
        r#"
local r = ui.ref()
return ui.column {
    ui.div { ref = r, h = 20, w = function() return (r.width or 100) + 1 end },
}
"#,
    );
    let errors = Rc::new(RefCell::new(Vec::<String>::new()));
    let issues = Rc::new(RefCell::new(Vec::<(IssueKind, String)>::new()));
    let (e, i) = (errors.clone(), issues.clone());
    host.on_error(move |msg| e.borrow_mut().push(msg.to_string()));
    host.on_issue(move |kind, msg| i.borrow_mut().push((kind, msg.to_string())));
    host.reload().unwrap();
    let _handle = ui.mount(host.view());
    ui.try_prepare_frame().unwrap();

    assert!(
        errors.borrow().is_empty(),
        "unsettled layout is Degraded, not a script error: {:?}",
        errors.borrow()
    );
    let issues = issues.borrow();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].0, IssueKind::Degraded);
    assert!(issues[0].1.contains("did not settle"), "{issues:?}");
}
