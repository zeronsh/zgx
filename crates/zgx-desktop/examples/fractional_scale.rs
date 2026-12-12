//! Lines and text at whole logical pixels, for `fractional_scale_smoke.py`:
//! at a fractional scale each line's edges fall on device pixels only if the
//! window draws at that scale itself, not at a whole one the compositor
//! scales down. `--smoke-test` prints the window's logical and physical size
//! and its display's scale each time one changes (`FRACTIONAL ...`), and
//! closes after `ZGX_PROBE_SECONDS` (60 by default). `--themed-text` shows
//! only a line of text at the theme's size (`font.size.md`, which the
//! system's text size scales), for `large_text_smoke.py`.
use std::time::Duration;
use zgx::{compose::prelude::*, text_layout::FontFamily};
use zgx_desktop::{Application, WindowOptions};

/// The lines' tops (horizontal) and lefts (vertical), in logical pixels: a
/// step of 7 puts them at every quarter of a pixel at 1.25 and every half
/// at 1.5.
const STEPS: [f32; 4] = [20., 27., 34., 41.];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args().any(|arg| arg == "--smoke-test");
    let themed = std::env::args().any(|arg| arg == "--themed-text");
    Application::new()
        .window(WindowOptions {
            title: "zgx fractional probe".into(),
            width: 480.,
            height: 320.,
            ..Default::default()
        })
        .run(move |cx| {
            let viewport = cx.viewport.clone();
            let bounds = cx.window_info.bounds.clone();
            let displays = cx.window_info.displays.clone();
            let current = cx.window_info.current_display.clone();
            cx.render(component(move |context| {
                if smoke {
                    let (viewport, bounds) = (viewport.clone(), bounds.clone());
                    let (displays, current) = (displays.clone(), current.clone());
                    context.retain(context.runtime().effect(move || {
                        let (w, h) = viewport.get();
                        let size = bounds.get().size;
                        let scale = current
                            .get()
                            .and_then(|at| displays.get().get(at).map(|d| d.scale_factor));
                        let scale = scale.map_or("?".into(), |s| s.to_string());
                        println!(
                            "FRACTIONAL logical={w}x{h} physical={}x{} scale={scale}",
                            size.0, size.1
                        );
                    }));
                }
                if themed { themed_text() } else { page() }
            }));
            if smoke {
                let seconds = std::env::var("ZGX_PROBE_SECONDS")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(60);
                let window = cx.window.clone();
                cx.tasks.spawn(async move {
                    zgx::timer::sleep(Duration::from_secs(seconds)).await;
                    window.close();
                });
            }
        })
}

/// A line of text at the theme's size, black on white.
fn themed_text() -> View {
    div().w_full().h_full().bg(rgb(0xffffff)).child(
        text("Large Text Hamburgefonstiv 0123")
            .absolute()
            .left(20.)
            .top(20.)
            .text_color(rgb(0x000000)),
    )
}

/// The lines, a block and a line of text on white.
fn page() -> View {
    let black = rgb(0x000000);
    let mut page = div().w_full().h_full().bg(rgb(0xffffff));
    for (i, at) in STEPS.into_iter().enumerate() {
        // One logical pixel thick, then two.
        let thick = if i < 2 { 1. } else { 2. };
        page = page
            .child(
                div()
                    .absolute()
                    .left(20.)
                    .top(at)
                    .w(200.)
                    .h(thick)
                    .bg(black),
            )
            .child(
                div()
                    .absolute()
                    .left(220. + at)
                    .top(20.)
                    .w(thick)
                    .h(40.)
                    .bg(black),
            );
    }
    page = page
        .child(div().absolute().left(20.).top(70.).w(100.).h(40.).bg(black))
        .child(
            text("Crisp text 0123 Hamburgefonstiv")
                .absolute()
                .left(20.)
                .top(130.)
                .text_size(16.)
                .font_family(FontFamily::SansSerif)
                .text_color(black),
        );
    page
}
