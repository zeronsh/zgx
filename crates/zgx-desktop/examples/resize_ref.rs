//! A window to resize against a native one with the same content
//! (`scripts/live_resize_probe.py`, and its GTK 4 twin
//! `scripts/gtk4_resize_ref.py`): a 220-pixel sidebar of 16 labels and
//! wrapping text, edged in red 8 pixels wide at the right and bottom, so a
//! capture tells where the frame drawn for a size ends against the window's.
use zgx::compose::prelude::*;
use zgx_desktop::{Application, WindowOptions};

const WORDS: [&str; 13] = [
    "window", "resize", "frame", "edge", "content", "follows", "the", "pointer", "as", "native",
    "text", "wraps", "again",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new()
        .window(WindowOptions {
            title: "resize-ref".into(),
            width: 800.,
            height: 500.,
            ..Default::default()
        })
        .run(move |cx| {
            let sidebar = column()
                .w(220.)
                .h_full()
                .bg(rgb(0xe8e8ed))
                .p(16.)
                .gap(8.)
                .children((1..=16).map(|n| {
                    text(format!("Item {n}"))
                        .text_size(13.)
                        .text_color(rgb(0x3c3c43))
                }));
            let paragraphs = (0..14).map(|n| {
                let words: Vec<&str> = (0..60).map(|w| WORDS[(n * 7 + w * 3) % 13]).collect();
                text(format!("{}.", words.join(" ")))
                    .text_size(14.)
                    .text_color(rgb(0xffffff))
                    .w_full()
                    .text_wrap(true)
            });
            let body = column()
                .grow()
                .min_w(0.)
                .h_full()
                .bg(rgb(0x1e1e1e))
                .p(16.)
                .gap(14.)
                .overflow_hidden()
                .children(paragraphs);
            cx.render(
                column()
                    .w_full()
                    .h_full()
                    .child(
                        row()
                            .w_full()
                            .grow()
                            .min_h(0.)
                            .child(sidebar)
                            .child(body)
                            .child(div().w(8.).h_full().shrink_0().bg(rgb(0xff0000))),
                    )
                    .child(div().w_full().h(8.).shrink_0().bg(rgb(0xff0000))),
            );
        })
}
