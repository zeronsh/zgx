//! A fitted picture (`object_fit`) at fractions of a device pixel is drawn
//! with each of its edges rounded where it lies, as Blink paints an image
//! (`ToPixelSnappedRect`): a picture contained 46.67 high at 36.67 fills
//! rows 37 to 82, as Chrome's does, not 37 to 83 (its size rounded apart
//! from its place in its box).
use std::sync::Arc;
use zgx::compose::prelude::*;
use zgx::image::ImageData;
use zgx::widgets::Ui;
use zgx_gpu::GpuRenderer;

/// The first and last device rows, then columns, a red 3:2 picture fills,
/// fitted `fit` from `position` into a box `(x, y, w, h)`, at `scale`
/// with the host's pixel grid.
fn filled(
    (x, y, w, h): (f32, f32, f32, f32),
    fit: ObjectFit,
    position: (f32, f32),
    scale: f32,
) -> ((u32, u32), (u32, u32)) {
    let (width, height) = (200., 200.);
    let (pw, ph) = ((width * scale) as u32, (height * scale) as u32);
    let mut gpu = GpuRenderer::new(pw, ph).unwrap();
    gpu.set_scale_factor(scale);
    let mut ui = Ui::new(width, height);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    let red = Arc::new(ImageData::new(6, 4, [255, 0, 0, 255].repeat(24)).unwrap());
    let _handle = ui.mount(
        div().w(width).h(height).child(
            image("", red)
                .absolute()
                .left(x)
                .top(y)
                .w(w)
                .h(h)
                .object_fit(fit)
                .object_position(position.0, position.1),
        ),
    );
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let red = |px: u32, py: u32| {
        let at = ((py * pw + px) * 4) as usize;
        pixels[at] > 200 && pixels[at + 1] < 50 && pixels[at + 3] > 200
    };
    let rows: Vec<u32> = (0..ph)
        .filter(|&py| (0..pw).any(|px| red(px, py)))
        .collect();
    let columns: Vec<u32> = (0..pw)
        .filter(|&px| (0..ph).any(|py| red(px, py)))
        .collect();
    (
        (rows[0], *rows.last().unwrap()),
        (columns[0], *columns.last().unwrap()),
    )
}

#[test]
fn a_fitted_picture_fills_the_pixels_between_its_rounded_edges() {
    let middle = (0.5, 0.5);
    // 70 by 100 at 10, 10: contained 70 by 46.67, from 36.67 to 83.33.
    let tall = (10., 10., 70., 100.);
    assert_eq!(
        filled(tall, ObjectFit::Contain, middle, 1.),
        ((37, 82), (10, 79))
    );
    // 73.33 to 166.67 device pixels: rows 73 to 166.
    assert_eq!(
        filled(tall, ObjectFit::Contain, middle, 2.),
        ((73, 166), (20, 159))
    );
    // From a quarter of its room: 10 + 53.33 / 4 = 23.33 to 70, rows 23
    // to 69.
    assert_eq!(
        filled(tall, ObjectFit::Contain, (0.5, 0.25), 1.),
        ((23, 69), (10, 79))
    );
    // 100 by 70 at 10.5, 20.25 holds 100 by 66.67 from 21.92 to 88.58,
    // rows 22 to 88; and columns 10.5 to 110.5 round to 11 to 110.
    assert_eq!(
        filled((10.5, 20.25, 100., 70.), ObjectFit::Contain, middle, 1.),
        ((22, 88), (11, 110))
    );
}
