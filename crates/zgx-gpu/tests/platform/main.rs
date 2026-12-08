//! Backends, adapters and platform checks. One test binary for the area (see
//! AGENTS.md): a test file goes in the group for its area, listed here.
#[cfg(all(windows, zgx_wgpu_hal_patched))]
#[path = "../adapter.rs"]
mod adapter;
#[path = "../backends.rs"]
mod backends;
#[path = "../contexts_at_once.rs"]
mod contexts_at_once;
#[cfg(target_os = "macos")]
#[path = "../pass_times.rs"]
mod pass_times;
#[path = "../patched_wgpu_hal.rs"]
mod patched_wgpu_hal;
#[cfg(target_os = "macos")]
#[path = "../planes.rs"]
mod planes;
#[cfg(windows)]
#[path = "../warp_devices.rs"]
mod warp_devices;

/// A test file no area lists builds into nothing and its tests never run,
/// silently.
#[test]
fn every_test_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed: String = ["rendering", "layers", "text", "platform"]
        .into_iter()
        .map(|area| std::fs::read_to_string(dir.join(area).join("main.rs")).unwrap())
        .collect();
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
        "test files that never run: {missing:?}. List each in an area tests/<area>/main.rs or Cargo.toml"
    );
}
