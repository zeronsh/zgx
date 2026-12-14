//! A slider's parts lie on the device pixels Chrome's range input puts
//! them on at a fractional scale: each edge of each part where it is
//! placed, rounded to its nearest pixel, as Blink snaps a box laid out
//! between pixels. They were translated from a box snapped first, and the
//! GPU took the pixels whose centres they covered: at 1.25x the thumb lay a
//! pixel right of Chrome's and a pixel narrower, and the rail a pixel high.
use zgx::{compose::prelude::*, widgets::Ui};
use zgx_gpu::GpuRenderer;

const SCALE: f32 = 1.25;
const W: f32 = 200.;
const H: f32 = 56.;

/// The runs of `line` (pixels along a row or a column) equal to `colour`,
/// as (first, last).
fn runs(line: &[[u8; 3]], colour: [u8; 3]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, &p) in line.iter().enumerate() {
        if p != colour {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.1 + 1 == i => run.1 = i,
            _ => runs.push((i, i)),
        }
    }
    runs
}

/// The parity scene's slider (`controls_range`): at (10, 10), 129 wide, its
/// padding 8 by 6, so its content is 113 by 24 from (18, 16), 22.5 and 20
/// device pixels. Its thumb, 10 by 20, travels 103: at 30 of 100 it is
/// 48.9 to 58.9 across, 61.125 to 73.625 pixels, which Chrome fills from 61
/// to 73; down, 18 to 38, 22.5 to 47.5, from 23 to 47. The rail, 4 high
/// from 26, is 32.5 to 37.5: 33 to 37, from 23 (28.75: 29) to 126 (157.5:
/// 157). At 70 the thumb is 90.1 to 100.1, 112.625 to 125.125: 113 to 124.
#[test]
fn a_sliders_parts_lie_on_chromes_pixels_at_a_fractional_scale() {
    let (width, height) = ((W * SCALE) as u32, (H * SCALE) as u32);
    let mut gpu = GpuRenderer::new(width, height).unwrap();
    gpu.set_scale_factor(SCALE);
    let mut ui = Ui::new(W, H);
    ui.scene.borrow_mut().set_pixel_scale(SCALE);
    let value = ui.signal(30.);
    ui.mount(
        div().w(W).h(H).bg(rgb(0xffffff)).child(
            slider("Volume", value.clone(), 0.0..=100.)
                .absolute()
                .left(10.)
                .top(10.)
                .w(129.),
        ),
    );
    let frame = |gpu: &mut GpuRenderer, ui: &mut Ui| {
        ui.prepare_frame();
        let report = ui.scene.borrow_mut().flush();
        gpu.render(&ui.scene.borrow(), &report.damage).unwrap();
        (report.layout_nodes, gpu.readback().unwrap())
    };
    let pixel = |pixels: &[u8], x: usize, y: usize| {
        let at = (y * width as usize + x) * 4;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    };
    let row = |pixels: &[u8], y: usize| -> Vec<[u8; 3]> {
        (0..width as usize).map(|x| pixel(pixels, x, y)).collect()
    };
    let column = |pixels: &[u8], x: usize| -> Vec<[u8; 3]> {
        (0..height as usize).map(|y| pixel(pixels, x, y)).collect()
    };
    let (_, pixels) = frame(&mut gpu, &mut ui);
    // Inside each part, whatever the theme's colours.
    let thumb = pixel(&pixels, 67, 35);
    let fill = pixel(&pixels, 40, 35);
    let rail = pixel(&pixels, 100, 35);
    assert!(thumb != fill && fill != rail && rail != thumb);
    assert_eq!(
        runs(&row(&pixels, 35), thumb),
        [(61, 73)],
        "the thumb across"
    );
    assert_eq!(
        runs(&column(&pixels, 67), thumb),
        [(23, 47)],
        "the thumb down"
    );
    assert_eq!(
        runs(&column(&pixels, 40), fill),
        [(33, 37)],
        "the fill down"
    );
    assert_eq!(
        runs(&column(&pixels, 100), rail),
        [(33, 37)],
        "the rail down"
    );
    assert_eq!(runs(&row(&pixels, 35), fill), [(29, 60)], "the fill across");
    assert_eq!(
        runs(&row(&pixels, 35), rail),
        [(74, 157)],
        "the rail across"
    );

    // Moved, it lays nothing out, and lands as Chrome's would there, as a
    // fresh frame draws it.
    value.set(70.);
    let (laid_out, moved) = frame(&mut gpu, &mut ui);
    assert_eq!(laid_out, 0);
    assert_eq!(
        runs(&row(&moved, 35), thumb),
        [(113, 124)],
        "the thumb at 70"
    );
    assert_eq!(runs(&column(&moved, 118), thumb), [(23, 47)]);
    let mut fresh = GpuRenderer::new(width, height).unwrap();
    fresh.set_scale_factor(SCALE);
    fresh
        .render(&ui.scene.borrow(), &[zgx::scene::Rect::new(0., 0., W, H)])
        .unwrap();
    assert!(
        moved == fresh.readback().unwrap(),
        "a moved slider draws as a fresh frame"
    );

    // On a 2x screen since: its thumb from 180.2 to 200.2, 180 to 199.
    ui.scene.borrow_mut().set_pixel_scale(2.);
    let (width, height) = ((W * 2.) as u32, (H * 2.) as u32);
    let mut double = GpuRenderer::new(width, height).unwrap();
    double.set_scale_factor(2.);
    ui.prepare_frame();
    ui.scene.borrow_mut().flush();
    double
        .render(&ui.scene.borrow(), &[zgx::scene::Rect::new(0., 0., W, H)])
        .unwrap();
    let pixels = double.readback().unwrap();
    let row: Vec<[u8; 3]> = (0..width as usize)
        .map(|x| {
            let at = (70 * width as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
        .collect();
    assert_eq!(runs(&row, thumb), [(180, 199)], "the thumb at 2x");
}
