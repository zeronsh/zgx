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

/// A folder of files, as an app and its plugins are on disk.
fn files(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = common::temp_dir(name);
    for (file, code) in files {
        write(&dir.join(file), code, 0);
    }
    dir
}
/// `code` written to `path`, dated `later` seconds on so a watcher sees it.
fn write(path: &std::path::Path, code: &str, later: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, code).unwrap();
    let at = std::time::SystemTime::now() + std::time::Duration::from_secs(later);
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

#[test]
fn two_scripts_of_one_file_name_in_two_folders_go_in_one_order_whichever_loads_first() {
    let dir = files(
        "contribution-order-same-name",
        &[
            ("app.luau", APP),
            ("a/init.luau", ALPHA),
            ("b/init.luau", ZETA),
        ],
    );
    for order in [["a", "b"], ["b", "a"]] {
        let mut h = Harness::new(|runtime| {
            let host = ScriptHost::new(runtime, dir.join("app.luau"));
            host.set_scripts(
                order
                    .iter()
                    .map(|folder| Script::file("init.luau", dir.join(folder).join("init.luau")))
                    .collect(),
            );
            host
        });
        // By path from the app's folder: b/init.luau is the later.
        assert!(h.find("zeta").is_some(), "{order:?}: {:?}", h.texts());
        assert!(h.find("alpha").is_none(), "{order:?}");
        if cfg!(debug_assertions) {
            let told: Vec<String> = h
                .host
                .contributions()
                .into_iter()
                .filter_map(|r| r.error)
                .collect();
            assert_eq!(told.len(), 1, "{order:?}: {told:?}");
            assert!(told[0].contains("b/init.luau"), "{told:?}");
        }
    }
}

#[test]
fn a_script_of_the_roots_file_name_keeps_its_additions_as_the_root_reloads() {
    let dir = files(
        "contribution-order-root-name",
        &[
            (
                "app.luau",
                r##"local label = require("./label")
ui.contribute { target = "#open", after = ui.text { label } }
return ui.row {
    ui.button { id = "save", w = 60, h = 24, "Save" },
    ui.button { id = "open", w = 60, h = 24, "Open" },
}
"##,
            ),
            ("label.luau", "return \"Root one\"\n"),
            (
                "plugin/app.luau",
                r##"ui.contribute { target = "#save", after = ui.text { "From plugin" } }"##,
            ),
        ],
    );
    let h = Harness::new(|runtime| {
        let host = ScriptHost::new(runtime, dir.join("app.luau"));
        host.set_scripts(vec![Script::file("app.luau", dir.join("plugin/app.luau"))]);
        host
    });
    drop(h.host.watch(std::time::Duration::from_secs(3600)));
    h.host.reload_partially(true);
    let mut h = h;
    assert!(
        h.texts().iter().any(|t| t == "From plugin"),
        "{:?}",
        h.texts()
    );
    assert!(h.texts().iter().any(|t| t == "Root one"), "{:?}", h.texts());
    for (n, label) in ["Root two", "Root three"].into_iter().enumerate() {
        write(
            &dir.join("label.luau"),
            &format!("return \"{label}\"\n"),
            5 + n as u64,
        );
        assert!(h.host.reload_if_changed());
        h.frame();
        let texts = h.texts();
        assert_eq!(
            texts.iter().filter(|t| *t == "From plugin").count(),
            1,
            "{texts:?}"
        );
        assert!(texts.iter().any(|t| t == label), "{texts:?}");
        assert!(!texts.iter().any(|t| t == "Root one"), "{texts:?}");
    }
}

#[test]
fn a_script_given_twice_loads_once_and_the_load_says_so() {
    let mut h = with(&[("same.luau", ALPHA), ("same.luau", ZETA)]);
    assert!(h.find("alpha").is_some(), "{:?}", h.texts());
    assert!(h.find("zeta").is_none());
    let error = h.error().expect("the second left out, said so");
    assert!(error.contains("`same.luau` too"), "{error}");
}
