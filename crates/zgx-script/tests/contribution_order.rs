//! What several scripts add at one element goes in one order whichever
//! loads first: by owner (the script's name), then as each added it. Of two
//! owners replacing one element, the later shows, and debug builds tell the
//! other.
mod common;
use common::Harness;
use zgx_script::{Script, ScriptHost};

const APP: &str = r##"
return ui.row {
    ui.button { id = "save", w = 60, h = 24, "Save" },
    ui.button { id = "open", w = 60, h = 24, "Open" },
}
"##;

fn with(scripts: &[(&'static str, &'static str)]) -> Harness {
    let scripts = scripts.to_vec();
    Harness::new(move |runtime| {
        let host = ScriptHost::inline(runtime, "app", APP);
        host.set_scripts(
            scripts
                .iter()
                .map(|(name, code)| Script::code(*name, *code))
                .collect(),
        );
        host
    })
}

const ALPHA: &str =
    r##"ui.contribute { target = "#save", replace = ui.button { id = "alpha", "Alpha" } }"##;
const ZETA: &str =
    r##"ui.contribute { target = "#save", replace = ui.button { id = "zeta", "Zeta" } }"##;

#[test]
fn of_two_owners_replacing_one_element_the_later_by_name_shows_whichever_loads_first() {
    for scripts in [
        [("alpha.luau", ALPHA), ("zeta.luau", ZETA)],
        [("zeta.luau", ZETA), ("alpha.luau", ALPHA)],
    ] {
        let mut h = with(&scripts);
        assert!(h.find("zeta").is_some(), "{scripts:?}: {:?}", h.texts());
        assert!(h.find("alpha").is_none(), "{scripts:?}");
        assert!(h.find("save").is_none(), "{scripts:?}");
    }
}

#[test]
fn the_owner_whose_replacement_is_overridden_is_told_in_debug_builds() {
    let mut h = with(&[("zeta.luau", ZETA), ("alpha.luau", ALPHA)]);
    assert!(h.find("zeta").is_some());
    let reports = h.host.contributions();
    let of = |script: &str| {
        reports
            .iter()
            .find(|r| r.script == script)
            .unwrap_or_else(|| panic!("{script} in {:?}", reports.len()))
    };
    assert_eq!(of("zeta.luau").error, None);
    let told = of("alpha.luau").error.clone();
    if cfg!(debug_assertions) {
        let told = told.expect("alpha.luau told its replacement doesn't show");
        assert!(told.contains("replaces this element too"), "{told}");
        assert!(told.contains("zeta.luau"), "{told}");
    } else {
        assert_eq!(told, None);
    }
}

#[test]
fn one_owner_replacing_an_element_twice_shows_its_last_and_is_told_nothing() {
    let mut h = with(&[(
        "twice.luau",
        r##"ui.contribute { target = "#save", replace = ui.button { id = "first", "First" } }
ui.contribute { target = "#save", replace = ui.button { id = "second", "Second" } }"##,
    )]);
    assert!(h.find("second").is_some());
    assert!(h.find("first").is_none());
    assert!(h.host.contributions().iter().all(|r| r.error.is_none()));
}

#[test]
fn what_two_owners_add_after_one_element_goes_in_owner_order() {
    const A: &str = r##"ui.contribute { target = "#save", after = ui.text { "From alpha" } }"##;
    const Z: &str = r##"ui.contribute { target = "#save", after = ui.text { "From zeta" } }"##;
    for scripts in [
        [("alpha.luau", A), ("zeta.luau", Z)],
        [("zeta.luau", Z), ("alpha.luau", A)],
    ] {
        let mut h = with(&scripts);
        let texts = h.texts();
        let at = |t: &str| {
            texts
                .iter()
                .position(|x| x == t)
                .unwrap_or_else(|| panic!("{t} in {texts:?}"))
        };
        assert!(
            at("Save") < at("From alpha") && at("From alpha") < at("From zeta"),
            "{scripts:?}: {texts:?}"
        );
        assert!(at("From zeta") < at("Open"), "{texts:?}");
    }
}
