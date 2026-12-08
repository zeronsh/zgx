//! The composed example's host: an app of three empty regions, its two
//! parts (scripts of their own) and a Rust owner adding to the status
//! region and filtering a part's text. The example and its test
//! (`tests/composed_example.rs`) set the app up here.
use std::path::Path;
use zgx::compose::prelude::*;
use zgx_script::{Owner, Placement, Script, ScriptHost, Value};

/// The app in `examples/composed`, with its parts.
pub fn host(runtime: &zgx::reactive::Runtime) -> ScriptHost {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/composed");
    let host = ScriptHost::new(runtime, app.join("app.luau"));
    let parts = app.join("parts");
    host.set_scripts(vec![
        // The title and the counter.
        Script::file("counter", parts.join("counter.luau")),
        // A card around the main region, a switch, and filters on the
        // counter's parts.
        Script::file("chrome", parts.join("chrome.luau")),
    ]);
    host
}

/// The host's own owner: a status line from Rust, following the shared
/// count, and the count's text passed through a Rust filter.
pub fn rust_owner(host: &ScriptHost) -> Owner {
    let composition = host.composition();
    let owner = composition.owner("rust");
    let count = host.shared("count", Value::Num(0.)).signal();
    composition
        .contribute(owner, "#status", Placement::Append, 0, move || {
            let count = count.clone();
            text_signal(move || match count.get() {
                Value::Num(n) if n > 0. => format!("Rust saw {n} clicks"),
                _ => "Rust is watching".to_string(),
            })
            .id("rust-status")
        })
        .expect("#status is a selector");
    composition
        .filter(owner, "#count", "text", 0, |text| match text {
            Value::Str(text) => Value::Str(format!("{text}.").into()),
            other => other,
        })
        .expect("text is filtered");
    owner
}
