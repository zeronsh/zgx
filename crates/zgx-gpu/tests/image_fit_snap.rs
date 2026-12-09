//! An image's object-fit rect lands on whole device pixels as Blink puts
//! it (`ImagePainter::PaintIntoRect`, `ToPixelSnappedRect`): each edge of
//! the rect fitted in the laid-out box rounded on its own, the picture
//! stretched over the rows between. Not the box's edges rounded and the
//! fit's offset added after, a fraction off, and the picture's own size
//! kept, short of a row.
use std::sync::Arc;
use zgx::{compose::prelude::*, image::ImageData, widgets::Ui};
use zgx_gpu::GpuRenderer;

const W: f32 = 320.;
const H: f32 = 120.;

/// A 96 by 64 picture: red on its left half, blue on its right.
fn halves() -> Arc<ImageData> {
    let mut rgba = Vec::new();
    for _ in 0..64 {
        for x in 0..96 {
            rgba.extend_from_slice(if x < 48 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            });
        }
    }
    Arc::new(ImageData::new(96, 64, rgba).unwrap())
}

fn draw(view: View) -> Vec<u8> {
    let mut gpu = GpuRenderer::new(W as u32, H as u32).unwrap();
    gpu.set_scale_factor(1.);
    let mut ui = Ui::new(W, H);
    ui.scene.borrow_mut().set_pixel_scale(1.);
    ui.mount(div().w(W).h(H).bg(rgb(0xffffff)).child(view));
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    gpu.render(&ui.scene.borrow(), &damage).unwrap();
    gpu.readback().unwrap()
}

fn pixel(pixels: &[u8], x: usize, y: usize) -> [u8; 3] {
    let at = (y * W as usize + x) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2]]
}

/// Contained in 80 by 90 at (10, 10), it is 53⅓ tall from 28⅓: Chrome
/// draws it over rows 28 to 81, both whole.
#[test]
fn a_contained_image_covers_the_rows_its_rounded_edges_bound() {
    let pixels = draw(
        image("", halves())
            .absolute()
            .left(10.)
            .top(10.)
            .w(80.)
            .h(90.)
            .object_fit(ObjectFit::Contain),
    );
    let column: Vec<[u8; 3]> = (26..84).map(|y| pixel(&pixels, 20, y)).collect();
    let white = [255, 255, 255];
    let red = [255, 0, 0];
    assert_eq!(column[27 - 26], white, "row 27 is above it: {column:?}");
    for y in 28..82 {
        assert_eq!(column[y - 26], red, "row {y} is the picture's: {column:?}");
    }
    assert_eq!(column[82 - 26], white, "row 82 is below it: {column:?}");
}

/// Covering 90 by 90 at (210.5, 10.5), it is 135 wide from 188 (laid out,
/// unsnapped): its halves meet at 255.5, half way across column 255. Its
/// box's left edge rounded first (211) and the offset added after (188.5,
/// drawn from 189), they would meet a pixel right.
#[test]
fn a_covering_image_is_fitted_in_its_box_as_laid_out_then_snapped() {
    let pixels = draw(
        image("", halves())
            .absolute()
            .left(210.5)
            .top(10.5)
            .w(90.)
            .h(90.)
            .object_fit(ObjectFit::Cover),
    );
    let row: Vec<[u8; 3]> = (252..259).map(|x| pixel(&pixels, x, 50)).collect();
    let [left, middle, right] = [row[254 - 252], row[255 - 252], row[256 - 252]];
    assert!(left[0] > 200 && left[2] < 60, "column 254 is red: {row:?}");
    assert!(
        middle[0].abs_diff(middle[2]) < 60,
        "column 255 is half each: {row:?}"
    );
    assert!(
        right[2] > 200 && right[0] < 60,
        "column 256 is blue: {row:?}"
    );
}
