//! zgx's Odin bindings built for wasm (`-target:wasi_wasm64p32`) make a
//! plugin: an app's `ui.run` shows its interface where the app loading it
//! puts it, all of zgx and the system its to call. Each is built here with
//! Odin (`ODIN`, else `odin` on `PATH`); without one, these check nothing.
#![cfg(feature = "plugins")]

use std::path::{Path, PathBuf};
use std::process::Command;

use zgx_c::{
    plugins::{zgx_plugin_free, zgx_plugin_load, zgx_plugin_view},
    zgx_headless_click_text, zgx_headless_frame, zgx_headless_has_text, zgx_headless_mount,
    zgx_headless_new, zgx_headless_runtime,
};

/// zgx's Odin tests wasm can't run, and why. Each is one of them.
const NOT_IN_WASM: &[(&str, &str)] = &[
    (
        "a_threads_buffers_outlive_the_allocator_they_first_grew_in",
        "it starts a thread: wasm has none",
    ),
    (
        "a_server_no_request_reached_stops",
        "its server answers on a thread: wasm has none",
    ),
    (
        "a_fetch_answers_with_its_status_headers_and_body",
        "its server answers on a thread: wasm has none",
    ),
    (
        "a_streamed_fetch_is_told_its_text_and_events_as_they_arrive",
        "its server answers on a thread: wasm has none",
    ),
    (
        "a_cancelled_fetch_closes_its_connection_and_says_so",
        "its server answers on a thread: wasm has none",
    ),
    (
        "a_fetch_sends_a_form_and_a_file",
        "its server answers on a thread: wasm has none",
    ),
    (
        "a_wav_file_is_read_as_it_was_written",
        "a relative path: zgx reads it from the app's folder, Odin's `wasi` files from / (its `os` opens them so)",
    ),
    (
        "a_folder_kept_is_found_on_a_later_run",
        "a relative path: zgx reads it from the app's folder, Odin's `wasi` files from / (its `os` opens them so)",
    ),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository")
}

fn odin() -> Option<PathBuf> {
    let odin = std::env::var_os("ODIN").map_or_else(|| PathBuf::from("odin"), PathBuf::from);
    Command::new(&odin)
        .arg("version")
        .output()
        .ok()?
        .status
        .success()
        .then_some(odin)
}

/// `dir` (from the repository's root) built as the plugin `name`, with
/// `args`; none with no Odin.
fn plugin(name: &str, dir: &str, args: &[String]) -> Option<Vec<u8>> {
    let odin = odin()?;
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.wasm"));
    let built = Command::new(odin)
        .current_dir(root())
        .args([
            "build",
            dir,
            "-target:wasi_wasm64p32",
            "-collection:lib=bindings/odin",
        ])
        .args(args)
        .arg(format!("-out:{}", out.display()))
        .status()
        .expect("Odin runs");
    assert!(built.success(), "{dir} builds as a plugin");
    Some(std::fs::read(out).expect("the plugin"))
}

fn shows(h: *mut zgx_c::Headless, text: &str) -> bool {
    // SAFETY: a live headless interface; `text` as given.
    unsafe { zgx_headless_has_text(h, text.as_ptr(), text.len()) }
}

#[test]
fn an_app_built_for_wasm_shows_as_a_plugin_and_its_handlers_change_its_state() {
    let Some(wasm) = plugin("counter", "bindings/odin/examples/counter", &[]) else {
        return;
    };
    let h = zgx_headless_new(480.0, 320.0);
    // SAFETY: a live headless interface, and its runtime.
    unsafe {
        let plugin = zgx_plugin_load(zgx_headless_runtime(h), wasm.as_ptr(), wasm.len());
        assert!(!plugin.is_null(), "it loads");
        let view = zgx_plugin_view(plugin);
        assert!(!view.is_null(), "it makes its view");
        zgx_headless_mount(h, view);
        zgx_headless_frame(h);
        assert!(shows(h, "Welcome to zgx"));
        assert!(shows(h, "Clicked 0 times"));
        for _ in 0..3 {
            assert!(zgx_headless_click_text(h, "Add one".as_ptr(), 7));
        }
        zgx_headless_frame(h);
        assert!(shows(h, "Clicked 3 times"), "its handler set its state");
        assert!(zgx_headless_click_text(h, "Reset".as_ptr(), 5));
        zgx_headless_frame(h);
        assert!(shows(h, "Clicked 0 times"));
    }
}

#[test]
fn every_example_app_built_for_wasm_shows_as_a_plugin() {
    for name in ["composed", "messages", "notes", "tasks"] {
        let Some(wasm) = plugin(name, &format!("bindings/odin/examples/{name}"), &[]) else {
            return;
        };
        let h = zgx_headless_new(480.0, 640.0);
        // SAFETY: a live headless interface, and its runtime.
        unsafe {
            let plugin = zgx_plugin_load(zgx_headless_runtime(h), wasm.as_ptr(), wasm.len());
            assert!(!plugin.is_null(), "{name} loads");
            let view = zgx_plugin_view(plugin);
            assert!(!view.is_null(), "{name} makes its view");
            zgx_headless_mount(h, view);
            zgx_headless_frame(h);
        }
    }
}

/// zgx's Odin tests (`bindings/odin/tests`, as they are) built as one
/// plugin, Odin's runner its `main`: every one passes through the edge as
/// natively, but those `NOT_IN_WASM` says.
#[test]
fn zgxs_odin_tests_pass_as_a_plugin() {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(root().join("bindings/odin/tests")).expect("the tests") {
        let text = std::fs::read_to_string(entry.expect("a test file").path()).unwrap_or_default();
        let mut rest = text.as_str();
        while let Some(at) = rest.find("@(test)") {
            rest = &rest[at + "@(test)".len()..];
            let name: String = rest
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            names.push(name);
        }
    }
    for (name, _) in NOT_IN_WASM {
        assert!(
            names.iter().any(|n| n == name),
            "{name} is one of zgx's Odin tests"
        );
    }
    names.retain(|n| !NOT_IN_WASM.iter().any(|(skip, _)| skip == n));
    let args = [
        "-build-mode:test".to_string(),
        "-define:ODIN_TEST_FANCY=false".to_string(),
        format!("-define:ODIN_TEST_NAMES={}", names.join(",")),
    ];
    let Some(wasm) = plugin("odin-tests", "bindings/odin/tests", &args) else {
        return;
    };
    // They read and write beside them, run from the root as natively.
    std::env::set_current_dir(root()).expect("the root");
    // No interface of this test's: each of the plugin's tests makes its own.
    // SAFETY: no runtime is a plugin's own to make, and `wasm` its bytes.
    let plugin = unsafe { zgx_plugin_load(std::ptr::null(), wasm.as_ptr(), wasm.len()) };
    assert!(
        !plugin.is_null(),
        "its tests ran to the end and passed ({} of them)",
        names.len()
    );
    // SAFETY: loaded, and nothing of it to be called.
    unsafe { zgx_plugin_free(plugin) };
}
