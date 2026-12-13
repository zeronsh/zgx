//! Text as zgx draws it under the system's font settings, for
//! `font_rendering_smoke.py`: one line of DejaVu Sans at 15px, black on
//! white at (20, 20) below a red marker at the window's origin, as the
//! probe's Chrome page has it. It prints how fontconfig and the desktop say
//! the face is drawn (`RENDERING {...}`, JSON) once the settings are read,
//! and closes after `ZGX_PROBE_SECONDS` (30 by default).
use std::time::Duration;
use zgx::compose::prelude::*;
use zgx_desktop::{Application, WindowOptions};

const TEXT: &str = "Hamburgefonstiv iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new()
        .window(WindowOptions {
            title: "zgx font rendering".into(),
            width: 900.,
            height: 400.,
            ..Default::default()
        })
        .run(move |cx| {
            cx.render(
                div()
                    .w_full()
                    .h_full()
                    .bg(rgb(0xffffff))
                    .child(div().absolute().size(8., 16.).bg(rgb(0xff0000)))
                    .child(
                        text(TEXT)
                            .absolute()
                            .ml(20.)
                            .mt(20.)
                            .font_family("DejaVu Sans")
                            .text_size(15.)
                            .line_height(30.)
                            .text_color(rgb(0x000000)),
                    ),
            );
            // Once the window has read the desktop's settings.
            #[cfg(target_os = "linux")]
            cx.tasks.spawn(async move {
                zgx::timer::sleep(Duration::from_millis(200)).await;
                let r = zgx_gpu::fontconfig_rendering::system("DejaVu Sans", 15.);
                println!(
                    "RENDERING {{\"antialias\":{},\"hinting\":\"{:?}\",\"subpixel\":\"{:?}\"}}",
                    r.antialias, r.hinting, r.subpixel
                );
            });
            let seconds = std::env::var("ZGX_PROBE_SECONDS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(30);
            let window = cx.window.clone();
            cx.tasks.spawn(async move {
                zgx::timer::sleep(Duration::from_secs(seconds)).await;
                window.close();
            });
        })
}
