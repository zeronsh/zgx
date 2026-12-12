//! An app built from contributions alone, in Rust: its view is three
//! empty regions named by `id`, and two Rust owners fill them, add to each other's
//! parts, wrap and filter them (`examples/support/composed_rust.rs`). The
//! same app in Luau is `examples/composed`. See docs/plugins.md.
//! Run: cargo run --release -p zgx-script --example composed_rust
#[path = "support/composed_rust.rs"]
mod composed_rust;

use zgx::compose::component;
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
            // The owners kept while the app shows: dropped, what they
            // added goes with them.
            cx.render(component(|cx| {
                // The composition first, then the regions: a view named by
                // `id` is a mount point only if it mounts after its
                // runtime's first composition (a debug build says so when
                // the composition comes later).
                let composition = Composition::of(&cx.runtime());
                cx.retain(composed_rust::counter(&composition, cx.runtime().signal(0)));
                cx.retain(composed_rust::guard(
                    &composition,
                    cx.runtime().signal(true),
                ));
                composed_rust::shell()
            }));
        })
}
