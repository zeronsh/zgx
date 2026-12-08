//! Browser DOM tests, as one wasm binary (see AGENTS.md): a test file goes
//! beside the others (`tests/name.rs`) and is listed here, or, when it needs a
//! page or feature of its own (CSP, deleted prototype, caught trap, Luau,
//! audio), gets a `[[test]]` of its own in Cargo.toml.
#[cfg(target_arch = "wasm32")]
wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

#[cfg(target_arch = "wasm32")]
#[path = "../atoms.rs"]
mod atoms;
#[cfg(target_arch = "wasm32")]
#[path = "../canvas.rs"]
mod canvas;
#[cfg(target_arch = "wasm32")]
#[path = "../clipboard.rs"]
mod clipboard;
#[cfg(target_arch = "wasm32")]
#[path = "../disabled.rs"]
mod disabled;
#[cfg(target_arch = "wasm32")]
#[path = "../dom.rs"]
mod dom;
#[cfg(target_arch = "wasm32")]
#[path = "../events.rs"]
mod events;
#[cfg(target_arch = "wasm32")]
#[path = "../focus.rs"]
mod focus;
#[cfg(target_arch = "wasm32")]
#[path = "../lists.rs"]
mod lists;
#[cfg(target_arch = "wasm32")]
#[path = "../menus.rs"]
mod menus;
#[cfg(target_arch = "wasm32")]
#[path = "../overlays.rs"]
mod overlays;
#[cfg(target_arch = "wasm32")]
#[path = "../pixel_snap.rs"]
mod pixel_snap;
#[cfg(target_arch = "wasm32")]
#[path = "../rich.rs"]
mod rich;
#[cfg(target_arch = "wasm32")]
#[path = "../tasks.rs"]
mod tasks;

/// A test file nothing lists builds into nothing and its tests never run,
/// silently.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = std::fs::read_to_string(dir.join("dom/main.rs")).unwrap();
    let manifest = std::fs::read_to_string(dir.join("../Cargo.toml")).unwrap();
    let missing: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .filter(|f| !listed.contains(&format!("\"../{f}.rs\"")))
        .filter(|f| !manifest.contains(&format!("name = \"{f}\"")))
        .collect();
    assert!(
        missing.is_empty(),
        "test files that never run: {missing:?}. List each in tests/dom/main.rs or Cargo.toml"
    );
}
