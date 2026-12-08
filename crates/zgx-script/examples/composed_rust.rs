//! An app built from contributions alone, in Rust: its view is three
//! empty points, and two Rust owners fill them, add to each other's
//! parts, wrap and filter them (`examples/support/composed_rust.rs`). The
//! same app in Luau is `examples/composed`. See docs/plugins.md.
//! Run: cargo run --release -p zgx-script --example composed_rust
#[path = "support/composed_rust.rs"]
mod composed_rust;

use zgx_desktop::{Application, WindowOptions};
use zgx_script::Composition;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new()
        .window(WindowOptions {
            title: "zgx · composed in Rust".into(),
            width: 480.,
            height: 320.,
            ..Default::default()
        })
        .run(move |cx| {
            let composition = Composition::of(&cx.ui.runtime);
            composed_rust::counter(&composition, cx.ui.runtime.signal(0));
            composed_rust::guard(&composition, cx.ui.runtime.signal(true));
            cx.render(composed_rust::shell());
        })
}
