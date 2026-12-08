//! Desktop host tests, as one binary (see AGENTS.md): a test file goes beside
//! the others (`tests/name.rs`) and is listed here, or, when it needs a
//! process of its own (harness = false, global allocator, one event loop),
//! gets a `[[test]]` of its own in Cargo.toml.
#[path = "../accessibility.rs"]
mod accessibility;
#[path = "../accessibility_audit.rs"]
mod accessibility_audit;
#[path = "../affine_images.rs"]
mod affine_images;
#[path = "../canvas.rs"]
mod canvas;
#[path = "../chip_selection.rs"]
mod chip_selection;
#[path = "../damage.rs"]
mod damage;
#[path = "../decorations.rs"]
mod decorations;
#[cfg(windows)]
#[path = "../early_context.rs"]
mod early_context;
#[path = "../logical_accessibility.rs"]
mod logical_accessibility;
#[path = "../menu_accessibility.rs"]
mod menu_accessibility;
#[path = "../monitor_files.rs"]
mod monitor_files;
#[cfg(windows)]
#[path = "../opaque_swap_chain.rs"]
mod opaque_swap_chain;
#[path = "../overlays_accessibility.rs"]
mod overlays_accessibility;
#[path = "../patched_deps.rs"]
mod patched_deps;
#[cfg(windows)]
#[path = "../proxy_wake.rs"]
mod proxy_wake;
#[path = "../raster_scroll_copy.rs"]
mod raster_scroll_copy;
#[path = "../raster_text_parity.rs"]
mod raster_text_parity;
#[path = "../rich_text.rs"]
mod rich_text;
#[path = "../screen_placement.rs"]
mod screen_placement;
#[path = "../submenu_accessibility.rs"]
mod submenu_accessibility;
#[path = "../svg.rs"]
mod svg;

/// A test file nothing lists builds into nothing and its tests never run,
/// silently.
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = std::fs::read_to_string(dir.join("desktop/main.rs")).unwrap();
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
        "test files that never run: {missing:?}. List each in tests/desktop/main.rs or Cargo.toml"
    );
}
