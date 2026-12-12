//! Video tests, as one binary (see AGENTS.md): a test file goes beside the
//! others (`tests/name.rs`) and is listed here, or, when it needs a process of
//! its own (global allocator, RSS / child rusage check), gets a `[[test]]` of
//! its own in Cargo.toml.
#![allow(clippy::duplicate_mod)]
#[path = "../api.rs"]
mod api;
#[path = "../audio.rs"]
mod audio;
#[path = "../clip.rs"]
mod clip;
#[path = "../heard.rs"]
mod heard;
#[path = "../mux.rs"]
mod mux;
#[cfg(target_os = "macos")]
#[path = "../native.rs"]
mod native;
#[path = "../player.rs"]
mod player;
#[path = "../preview.rs"]
mod preview;
#[path = "../studio.rs"]
mod studio;
#[path = "../time.rs"]
mod time;

/// A test file nothing lists builds into nothing and its tests never run,
/// silently.
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = std::fs::read_to_string(dir.join("video/main.rs")).unwrap();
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
        "test files that never run: {missing:?}. List each in tests/video/main.rs or Cargo.toml"
    );
}
