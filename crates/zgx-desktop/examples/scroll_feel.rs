//! A list that fills its window, for `scripts/linux_scroll_feel.py`: 400 rows
//! 40 points tall, and its scroll offset printed as it changes (`SCROLL`,
//! the host clock's seconds and the offset in points), so a gesture's motion
//! over time can be laid beside GTK 4's (`scripts/gtk4_scroll_ref.py`).
use zgx::compose::prelude::*;
use zgx_desktop::{Application, WindowOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new()
        .window(WindowOptions {
            title: "scroll-feel".into(),
            width: 600.,
            height: 500.,
            ..Default::default()
        })
        .run(move |cx| {
            let offset = cx.ui.signal(0.0_f32);
            let shown = offset.clone();
            let rows = (0..400).map(|i| {
                row()
                    .w_full()
                    .h(40.)
                    .shrink_0()
                    .px(12.)
                    .items_center()
                    .bg(if i % 2 == 0 {
                        rgb(0x262a33)
                    } else {
                        rgb(0x2e333d)
                    })
                    .text_color(rgb(0xe6e6e6))
                    .child(text(format!("Row {i}")))
            });
            cx.render(component(move |context| {
                let shown = shown.clone();
                context.retain(context.runtime().effect(move || {
                    let ns = zgx_gpu::present_log::now_ns();
                    println!("SCROLL {:.6} {:.3}", ns as f64 / 1e9, shown.get());
                }));
                scroll(offset.clone())
                    .w_full()
                    .h_full()
                    .bg(rgb(0x1e1e1e))
                    .child(column().w_full().children(rows.clone()))
            }));
        })
}
