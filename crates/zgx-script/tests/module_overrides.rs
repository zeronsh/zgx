//! A script replacing one of the root script's modules (`ui.override`):
//! only the modules the root requires as `@app/…`, the replacement running
//! in place of it and reaching the original as `@app-original/…`.
mod common;
use common::Harness;
use std::path::{Path, PathBuf};
use zgx_script::{Script, ScriptHost};

/// A directory of files, made fresh for one test.
fn files(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = common::temp_dir(&format!("overrides-{name}"));
    for (path, code) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, code).unwrap();
    }
    dir
}

const CARD: &str = r#"return function(title) return ui.text { id = "card", title } end"#;

/// The app: a card from `@app/card`, and the same module by a relative path.
fn app(name: &str) -> PathBuf {
    files(
        &format!("{name}-app"),
        &[
            (
                "main.luau",
                r#"
local card = require("@app/card")
local private = require("./card")
return ui.column { card("Inbox"), ui.row { id = "private", private("Sent") } }
"#,
            ),
            ("card.luau", CARD),
        ],
    )
    .join("main.luau")
}

/// A script replacing `@app/card` with one that wraps the original.
fn script(name: &str, script_code: &str) -> PathBuf {
    files(
        &format!("{name}-script"),
        &[
            ("init.luau", script_code),
            (
                "card.luau",
                r#"
local original = require("@app-original/card")
return function(title)
    return ui.row { id = "wrapped", original(title), ui.text { id = "badge", "New" } }
end
"#,
            ),
        ],
    )
    .join("init.luau")
}

fn host(app: &Path, entry: PathBuf) -> Harness {
    let app = app.to_path_buf();
    Harness::new(move |runtime| {
        let host = ScriptHost::new(runtime, &app);
        host.set_scripts(vec![Script::file("badges", entry)]);
        host
    })
}

const OVERRIDE: &str = r#"ui.override { module = "@app/card", with = "./card" }"#;

#[test]
fn a_script_replaces_a_root_module() {
    let mut h = host(&app("replaces"), script("replaces", OVERRIDE));
    h.ui.prepare_frame();
    assert_eq!(h.error(), None);
    // The replacement wraps the original, required as `@app-original/card`.
    assert!(h.find("wrapped").is_some());
    assert_eq!(h.text("badge"), "New");
    assert_eq!(h.text("card"), "Inbox");
}

/// A relative require is the root script's own: no script replaces it.
#[test]
fn a_relative_require_stays_the_roots() {
    let mut h = host(&app("relative"), script("relative", OVERRIDE));
    h.ui.prepare_frame();
    let private = h.find("private").unwrap();
    let scene = h.ui.scene.borrow();
    let mut texts = Vec::new();
    let mut pending = vec![private];
    while let Some(id) = pending.pop() {
        pending.extend(scene.children(id).iter().copied());
        if let zgx::scene::NodeKind::Text { text, .. } = scene.kind(id) {
            texts.push(text.to_string());
        }
    }
    assert_eq!(texts, ["Sent"], "the original card alone, unwrapped");
}

/// `@app-original/…` is the root script's module whoever requires it, the
/// root script included; `@app/…` is every script's.
#[test]
fn every_script_requires_the_roots_modules_and_their_originals() {
    let app = files(
        "original-app",
        &[
            (
                "main.luau",
                r#"return require("@app-original/card")("Inbox")"#,
            ),
            ("card.luau", CARD),
        ],
    )
    .join("main.luau");
    let mut h = Harness::new(move |runtime| ScriptHost::new(runtime, &app));
    assert_eq!(h.text("card"), "Inbox");
    // A script beside the root requires its modules.
    let mut h = host_with(
        "script-requires",
        r##"local card = require("@app/card")
ui.contribute { target = "#private", after = card("Beside") }"##,
    );
    h.ui.prepare_frame();
    assert_eq!(h.error(), None);
    assert!(h.texts().contains(&"Beside".to_string()), "{:?}", h.texts());
}

fn host_with(name: &str, script_code: &str) -> Harness {
    host(&app(name), script(name, script_code))
}

/// `app` and `app-original` are zgx's aliases: a `.luaurc` defining one is
/// told to rename it, with the file named.
#[test]
fn a_luaurc_cannot_take_the_apps_alias() {
    let app = files(
        "reserved-app",
        &[
            ("main.luau", r#"return ui.text { "Hi" }"#),
            (".luaurc", r#"{ "aliases": { "app": "./lib" } }"#),
        ],
    )
    .join("main.luau");
    let runtime = zgx::reactive::Runtime::new();
    let error = ScriptHost::new(&runtime, &app).reload().unwrap_err();
    assert!(
        error.contains(".luaurc") && error.contains("`app` is zgx's own alias"),
        "{error}"
    );
}

/// A replacement is one of the script's own files; `module` is one of the
/// root script's `@app/…` modules.
#[test]
fn an_override_names_a_root_module_and_a_file_of_the_script() {
    for (code, says) in [
        (
            r#"ui.override { module = "./card", with = "./card" }"#,
            "only the root script's `@app/…` modules",
        ),
        (
            r#"ui.override { module = "@app/card", with = "../../elsewhere" }"#,
            "the replacement is one of the script's own files",
        ),
    ] {
        let h = host_with("names", code);
        h.ui.prepare_frame();
        let error = h.error().unwrap_or_default();
        assert!(error.contains(says), "{code}: {error}");
    }
}

/// An app whose `ds/map` moved into a script (`ds/` keeps a module of its
/// own), and the script: its `app/` laid out as the app's root.
fn moved(name: &str, script_init: &str) -> (PathBuf, PathBuf) {
    let app = files(
        &format!("{name}-app"),
        &[
            (
                "main.luau",
                r#"
local map = require("@app/ds/map")
local own = require("./ds/own")
return ui.column { map(), own() }
"#,
            ),
            (
                "ds/own.luau",
                r#"
local open = ui.state("open", "app")
return function() return ui.text { id = "own", "{open}" } end
"#,
            ),
        ],
    );
    let script = files(
        &format!("{name}-script"),
        &[
            ("init.luau", script_init),
            (
                "app/ds/map.luau",
                r#"
local parts = require("./parts")
local tone = require("@self/../shared/tone")
local open = ui.state("open", "map")
local saved = ui.persist("saved", "kept")
return function()
    return ui.row { ui.text { id = "map", "{open} {saved}" }, parts(), tone() }
end
"#,
            ),
            (
                "app/ds/parts.luau",
                r#"
local own = require("./own")
local count = ui.state("count", 3)
return function() return ui.column { ui.text { id = "parts", "{count}" }, own() } end
"#,
            ),
            // A name the app's own file has: the app's stays its own.
            (
                "app/ds/own.luau",
                r#"
local open = ui.state("open", "script")
return function() return ui.text { id = "script-own", "{open}" } end
"#,
            ),
            (
                "app/shared/tone.luau",
                r#"
local tone = ui.state("tone", "calm")
return function() return ui.text { id = "tone", "{tone}" } end
"#,
            ),
        ],
    );
    (app.join("main.luau"), script)
}

const MOVED: &str = r#"ui.override { module = "@app/ds/map", with = "./app/ds/map" }"#;

/// The moved app's script, its `app/` its `app_root` when `app_root`.
fn moved_script(script: &Path, app_root: bool) -> Script {
    let moved = Script::file("moved", script.join("init.luau"));
    match app_root {
        true => moved.app_root(script.join("app")),
        false => moved,
    }
}

fn moved_host(name: &str, app_root: bool) -> (Harness, PathBuf) {
    let (app, script) = moved(name, MOVED);
    let moved = moved_script(&script, app_root);
    let h = Harness::new(move |runtime| {
        let host = ScriptHost::new(runtime, &app);
        host.set_scripts(vec![moved]);
        host
    });
    h.ui.prepare_frame();
    (h, script.canonicalize().unwrap())
}

fn names(h: &Harness) -> Vec<String> {
    h.host.states().into_iter().map(|(name, _)| name).collect()
}

/// A script's `app_root`: the modules the app runs from it are named by
/// their path in it, as the app's are, and so are their states; their
/// requires still resolve from where their files are.
#[test]
fn modules_from_a_scripts_app_root_are_named_as_the_apps() {
    let (mut h, script) = moved_host("app-root", true);
    assert_eq!(h.error(), None);
    assert_eq!(h.text("map"), "map kept");
    assert_eq!(h.text("parts"), "3");
    assert_eq!(h.text("tone"), "calm");
    // The script's `ds/own` keeps its full path: the app has its own.
    assert_eq!(h.text("own"), "app");
    assert_eq!(h.text("script-own"), "script");
    let own = format!("{}::open", script.join("app/ds/own.luau").display());
    let mut want = vec![
        "ds/map.luau::open".to_owned(),
        "ds/map.luau::saved".to_owned(),
        "ds/own.luau::open".to_owned(),
        "ds/parts.luau::count".to_owned(),
        "shared/tone.luau::tone".to_owned(),
        own,
    ];
    want.sort();
    assert_eq!(names(&h), want);
}

/// Without one, a script's modules are named by their full path, as before.
#[test]
fn without_an_app_root_a_scripts_modules_keep_their_paths() {
    let (h, script) = moved_host("no-app-root", false);
    assert_eq!(h.error(), None);
    let full = |file: &str, key: &str| format!("{}::{key}", script.join(file).display());
    let mut want = vec![
        full("app/ds/map.luau", "open"),
        full("app/ds/map.luau", "saved"),
        full("app/ds/own.luau", "open"),
        full("app/ds/parts.luau", "count"),
        full("app/shared/tone.luau", "tone"),
        "ds/own.luau::open".to_owned(),
    ];
    want.sort();
    assert_eq!(names(&h), want);
}

/// An error in such a module names it by its path in the `app_root`, not
/// by a folder of the machine's.
#[test]
fn an_app_root_modules_error_names_it_as_the_apps() {
    let (app, script) = moved("app-root-error", MOVED);
    std::fs::write(script.join("app/ds/parts.luau"), r#"error("broken")"#).unwrap();
    let runtime = zgx::reactive::Runtime::new();
    let host = ScriptHost::new(&runtime, &app);
    host.set_scripts(vec![moved_script(&script, true)]);
    let error = host.reload().unwrap_err();
    assert!(error.contains("ds/parts.luau:1: broken"), "{error}");
    assert!(!error.contains("app-root-error-script"), "{error}");
}

/// The script's own VM names its files by their path in its folder, as
/// before: an `app_root` is for what the app runs.
#[test]
fn a_scripts_own_requires_keep_their_names() {
    let (app, script) = moved(
        "app-root-own",
        &format!(
            "{MOVED}\nlocal tone = require(\"./app/shared/tone\")\n\
             ui.contribute {{ target = \"#own\", after = tone() }}"
        ),
    );
    let moved = moved_script(&script, true);
    let mut h = Harness::new(move |runtime| {
        let host = ScriptHost::new(runtime, &app);
        host.set_scripts(vec![moved]);
        host
    });
    h.ui.prepare_frame();
    assert_eq!(h.error(), None);
    assert_eq!(h.text("map"), "map kept");
    let names = names(&h);
    assert!(
        names.iter().any(|n| n == "app/shared/tone.luau::tone")
            && names.iter().any(|n| n == "shared/tone.luau::tone"),
        "{names:?}"
    );
}
