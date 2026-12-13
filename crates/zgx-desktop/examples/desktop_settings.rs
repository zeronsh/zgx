//! The desktop's settings as zgx takes them, for `desktop_settings_smoke.py`:
//! it prints them on one line (`SETTINGS {...}`, JSON) at start and again
//! whenever one changes, so a probe can set a desktop's settings, change
//! them live and read what the window follows. It wears the built-in themes
//! following the system's, and closes after `ZGX_PROBE_SECONDS` (30 by
//! default).
use std::time::Duration;
use zgx::{compose::prelude::*, theme::tok};
use zgx_desktop::{Application, WindowOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new()
        .window(WindowOptions {
            title: "zgx desktop settings".into(),
            width: 480.,
            height: 320.,
            ..Default::default()
        })
        .run(move |cx| {
            cx.ui
                .theme()
                .follow_system(Some((zgx::theme::DARK, zgx::theme::LIGHT)));
            cx.render(div().w_full().h_full().bg(tok::BACKGROUND));
            let ui = cx.ui.downgrade();
            cx.tasks.spawn(async move {
                let mut shown = String::new();
                while let Some(ui) = ui.upgrade() {
                    let theme = ui.theme();
                    let preferences = theme.system_preferences();
                    // The accent reaches the selection (`system_colors`).
                    let selection = theme.color(tok::SELECTION);
                    let blink = ui.caret_blink_settings();
                    let line = format!(
                        "{{\"scheme\":\"{:?}\",\"selection\":[{},{},{},{}],\"reduced_motion\":{},\
                         \"contrast\":{},\"double_click_ms\":{},\"double_click_area\":{},\
                         \"drag_threshold\":{},\"blink_on_ms\":{},\"blink_off_ms\":{},\
                         \"blink_timeout_s\":{},\"text_scale\":{}}}",
                        theme.system_appearance(),
                        selection.0,
                        selection.1,
                        selection.2,
                        selection.3,
                        preferences.reduced_motion,
                        preferences.increased_contrast,
                        ui.input.double_click_time().as_millis(),
                        ui.input
                            .double_click_area()
                            .map_or("null".into(), |(w, h)| format!("[{w},{h}]")),
                        ui.input.drag_threshold(),
                        blink.map_or("null".into(), |b| b.on.as_millis().to_string()),
                        blink.map_or("null".into(), |b| b.off.as_millis().to_string()),
                        blink
                            .and_then(|b| b.timeout)
                            .map_or("null".into(), |t| t.as_secs_f32().to_string()),
                        theme.system_text_scale(),
                    );
                    drop(ui);
                    if line != shown {
                        println!("SETTINGS {line}");
                        shown = line;
                    }
                    zgx::timer::sleep(Duration::from_millis(100)).await;
                }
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
