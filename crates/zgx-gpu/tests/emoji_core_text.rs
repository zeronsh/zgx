//! On macOS an emoji is drawn by Core Text, as Chrome's Skia draws it: from
//! the face with no optical size, within bounds rounded out a pixel, at the
//! pen's subpixel offset. swash drew Apple Color Emoji's strike scaled to
//! whole pixels, a pixel off Chrome's at most sizes (a 16 px 😀 at 1x a pixel
//! high and a pixel left, at 1.25x a pixel larger).
use zgx::{compose::prelude::*, scene::Color, widgets::Ui};
use zgx_gpu::GpuRenderer;

const GEIST: &[u8] = include_bytes!("../../zgx-desktop/examples/support/fonts/GeistVariable.ttf");

/// The parity scene `text_emoji_sizes`: "A😀B" in Geist, each at its size,
/// line height and place.
const SCENE: [(f32, f32, f32, f32); 6] = [
    (12., 17., 10., 48.),
    (16., 22., 52., 64.),
    (20., 28., 108., 80.),
    (24., 34., 178., 96.),
    (32., 45., 262., 128.),
    (48., 67., 374., 192.),
];

/// Each emoji's coloured ink in the scene at `scale`, left, top, right and
/// bottom in device pixels, looked for in `near`'s boxes (grown by 4).
fn ink(scale: f32, near: &[(u32, u32, u32, u32); 6]) -> Vec<(u32, u32, u32, u32)> {
    let (w, h) = (580., 90.);
    let (dw, dh) = ((w * scale) as u32, (h * scale) as u32);
    let mut gpu = GpuRenderer::new(dw, dh).expect("a GPU adapter");
    gpu.set_scale_factor(scale);
    zgx_gpu::text::FontData::new(GEIST)
        .unwrap()
        .install(&mut gpu.text_system().borrow_mut());
    let mut ui = Ui::new(w, h);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let mut page = div().w(w).h(h).bg(Color(255, 255, 255, 255));
    for (size, line, left, width) in SCENE {
        page = page.child(
            text("A😀B")
                .absolute()
                .left(left)
                .top(8.)
                .w(width)
                .font_family("Geist")
                .text_size(size)
                .line_height(line)
                .text_color(Color(24, 24, 27, 255)),
        );
    }
    ui.mount(page);
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    // Coloured: the letters are grey, an emoji's ink is not.
    let coloured = |x: u32, y: u32| {
        let p = &pixels[((y * dw + x) * 4) as usize..][..3];
        p.iter().max().unwrap() - p.iter().min().unwrap() > 40
    };
    (near.iter())
        .map(|&(left, top, right, bottom)| {
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
            for y in top.saturating_sub(4)..(bottom + 4).min(dh) {
                for x in left.saturating_sub(4)..(right + 4).min(dw) {
                    if coloured(x, y) {
                        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                    }
                }
            }
            (x0, y0, x1, y1)
        })
        .collect()
}

#[test]
fn an_emoji_is_drawn_where_chrome_draws_it() {
    // Chrome 158's, from the scene's capture at each scale.
    let chrome = [
        (
            1.,
            [
                (18, 8, 33, 23),
                (64, 9, 82, 28),
                (122, 11, 142, 31),
                (195, 13, 217, 35),
                (285, 15, 315, 45),
                (408, 18, 452, 62),
            ],
        ),
        (
            1.25,
            [
                (24, 12, 41, 30),
                (79, 12, 99, 32),
                (153, 15, 176, 38),
                (244, 16, 272, 44),
                (356, 19, 392, 56),
                (510, 21, 566, 77),
            ],
        ),
        (
            2.,
            [
                (37, 21, 59, 43),
                (127, 22, 157, 52),
                (245, 25, 281, 62),
                (390, 27, 434, 71),
                (570, 30, 628, 89),
                (816, 37, 904, 125),
            ],
        ),
    ];
    for (scale, boxes) in chrome {
        assert_eq!(ink(scale, &boxes), boxes, "at {scale}x");
    }
}
