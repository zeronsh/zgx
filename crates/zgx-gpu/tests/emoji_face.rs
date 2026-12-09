//! On macOS, emoji draw in Apple Color Emoji, as Chrome draws them, where
//! they sit: a smiley's ink reaches below the baseline as far as in Chrome
//! (3 device pixels at 16 px and 6 at 32 px, at 2x; the parity harness's
//! `text_emoji_sizes`). Core Text's interface face for system-ui
//! (`.AppleColorEmojiUI`) drew it 1/8 em higher, its ink ending above the
//! baseline.
use zgx::compose::prelude::*;
use zgx::scene::Color;
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const SCALE: f32 = 2.;

/// "A😀B" at `size`, black on white at 2x: where the A's ink ends (on the
/// baseline) and the smiley's coloured ink ends, in device rows.
fn bottoms(size: f32) -> (u32, u32) {
    let (w, h) = (6. * size, 3. * size);
    let (dw, dh) = ((w * SCALE) as u32, (h * SCALE) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(SCALE);
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(SCALE);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let _handle = ui.mount(
        div().w(w).h(h).bg(Color(255, 255, 255, 255)).child(
            text("A😀B")
                .absolute()
                .left(size / 2.)
                .top(size / 2.)
                .text_size(size)
                .text_color(Color(0, 0, 0, 255)),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let (mut ink, mut emoji) = (0, 0);
    for y in 0..dh {
        for x in 0..dw {
            let p = &pixels[((y * dw + x) * 4) as usize..][..3];
            let (max, min) = (p.iter().max().unwrap(), p.iter().min().unwrap());
            if max - min > 40 {
                emoji = y + 1;
            } else if *max < 128 && x < (size * SCALE) as u32 {
                ink = y + 1;
            }
        }
    }
    (ink, emoji)
}

#[test]
fn emoji_sit_where_chrome_draws_them() {
    for (size, below) in [(16., 3), (32., 6)] {
        let (baseline, emoji) = bottoms(size);
        assert!(
            emoji.abs_diff(baseline + below) <= 1,
            "at {size} px the smiley's ink ends {} device rows below the baseline, Chrome's {below}",
            i64::from(emoji) - i64::from(baseline)
        );
    }
}
