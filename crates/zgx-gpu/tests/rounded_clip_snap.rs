//! A rounded clip laid out between device pixels cuts where its box is
//! painted, on whole pixels (`Scene::set_pixel_scale`), as Blink's overflow
//! clip is its pixel-snapped inner border: not half a pixel short on its
//! right and bottom, where its laid-out box ends.
use zgx::{compose::prelude::*, widgets::Ui};
use zgx_gpu::GpuRenderer;

const W: f32 = 64.;

/// A circle clip 40 across laid out at (10.5, 10.5), filled red by its
/// child: Blink paints and clips it at (11, 11) to (51, 51), so the pixels
/// on its widest row and column, 11 and 50, are inside; laid out, 50
/// would be half out.
#[test]
fn a_rounded_clip_between_pixels_cuts_where_its_box_is_painted() {
    let mut gpu = GpuRenderer::new(W as u32, W as u32).unwrap();
    gpu.set_scale_factor(1.);
    let mut ui = Ui::new(W, W);
    ui.scene.borrow_mut().set_pixel_scale(1.);
    ui.mount(
        div().w(W).h(W).bg(rgb(0xffffff)).child(
            div()
                .absolute()
                .left(10.5)
                .top(10.5)
                .w(40.)
                .h(40.)
                .rounded(20.)
                .overflow_hidden()
                .child(div().w(40.).h(40.).bg(rgb(0xff0000))),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let pixel = |x: usize, y: usize| {
        let at = (y * W as usize + x) * 4;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    };
    let row: Vec<[u8; 3]> = (9..53).map(|x| pixel(x, 31)).collect();
    let column: Vec<[u8; 3]> = (9..53).map(|y| pixel(31, y)).collect();
    for (line, name) in [(&row, "row 31"), (&column, "column 31")] {
        // (Inside within the arc's antialiasing: its coverage there is a
        // hair under whole.)
        let red = |p: [u8; 3]| p[0] == 255 && p[1] < 8 && p[2] < 8;
        let white = [255, 255, 255];
        assert_eq!(line[10 - 9], white, "{name}, pixel 10 is outside: {line:?}");
        assert!(red(line[11 - 9]), "{name}, pixel 11 is inside: {line:?}");
        assert!(red(line[50 - 9]), "{name}, pixel 50 is inside: {line:?}");
        assert_eq!(line[51 - 9], white, "{name}, pixel 51 is outside: {line:?}");
    }
}
