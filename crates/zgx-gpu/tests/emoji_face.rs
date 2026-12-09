//! On macOS, emoji draw in Apple Color Emoji, as Chrome draws them, where
//! they sit: a smiley's ink reaches below the baseline as far as in Chrome
//! (3 device pixels at 16 px and 6 at 32 px, at 2x; the parity harness's
//! `text_emoji_sizes`), and a heart after Geist as far as Chrome's (the
//! parity harness's `text_emoji`). Core Text's interface face
//! (`.AppleColorEmojiUI`), its substitute for system-ui's emoji and for
//! Geist's ❤️, drew them 1/8 em higher, their ink ending above the
//! baseline.
use zgx::compose::prelude::*;
use zgx::scene::Color;
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

const SCALE: f32 = 2.;
const GEIST: &[u8] = include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");

/// "A", `emoji` and "B" at `size` (in Geist if `geist`, else the system
/// font), black on white at 2x: where the A's ink ends (on the baseline)
/// and the emoji's coloured ink ends, in device rows.
fn bottoms(emoji: &str, size: f32, geist: bool) -> (u32, u32) {
    let (w, h) = (6. * size, 3. * size);
    let (dw, dh) = ((w * SCALE) as u32, (h * SCALE) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(SCALE);
    if geist {
        zgx_gpu::text::FontData::new(GEIST)
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut());
    }
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(SCALE);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let mut line = text(format!("A{emoji}B"))
        .absolute()
        .left(size / 2.)
        .top(size / 2.)
        .text_size(size)
        .text_color(Color(0, 0, 0, 255));
    if geist {
        line = line.font_family("Geist");
    }
    let _handle = ui.mount(div().w(w).h(h).bg(Color(255, 255, 255, 255)).child(line));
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
    for (name, emoji, size, geist, below) in [
        ("smiley", "😀", 16., false, 3),
        ("smiley", "😀", 32., false, 6),
        ("heart after Geist", "❤️", 32., true, 6),
    ] {
        let (baseline, ink) = bottoms(emoji, size, geist);
        assert!(
            ink.abs_diff(baseline + below) <= 1,
            "at {size} px the {name}'s ink ends {} device rows below the baseline, Chrome's {below}",
            i64::from(ink) - i64::from(baseline)
        );
    }
}
