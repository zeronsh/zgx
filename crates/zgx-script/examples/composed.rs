//! An app built from contributions alone: its own script is three empty
//! regions, and two scripts beside it and a Rust owner fill them, add to
//! each other's parts, wrap and filter them (`examples/composed`,
//! `examples/support/composed_host.rs`). See docs/plugins.md.
//! Run: cargo run --release -p zgx-script --example composed
//! Edit the app or a part and save to reload it.
#[path = "support/composed_host.rs"]
mod composed_host;

use std::time::Duration;
use zgx_desktop::{Application, WindowOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new()
        .window(WindowOptions {
            title: "zgx · composed".into(),
            width: 480.,
            height: 360.,
            min_size: Some((320., 240.)),
            ..Default::default()
        })
        .run(move |cx| {
            let host = composed_host::host(&cx.ui.runtime);
            let _ = host.reload();
            composed_host::rust_owner(&host);
            cx.tasks.spawn(host.watch(Duration::from_millis(250)));
            cx.render(host.view());
        })
}
