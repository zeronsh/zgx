//! `Styled::filter_blur`, `mask` and `mask_offset` reach the scene, and
//! animating them composites a cached layer without layout or repaint.
use std::sync::Arc;
use zgx::{compose::prelude::*, scene::Color, widgets::Ui};

#[test]
fn reactive_content_blur_and_mask_offset_composite_alone() {
    let mut ui = Ui::new(200., 160.);
    let image = Arc::new(zgx::image::ImageData::new(2, 1, vec![255; 8]).unwrap());
    let tick = ui.signal(0_u8);
    let read = tick.clone();
    let view = ui.mount(
        div()
            .w(80.)
            .h(20.)
            .bg(Color(255, 0, 0, 255))
            .blur(5.)
            .mask(image.clone(), (40., 20.))
            .reactive_style(move || {
                let t = f32::from(read.get());
                Styles::new()
                    .opacity(t / 4.)
                    .filter_blur(2. - t / 2.)
                    .mask_offset(t * 10., 0.)
            }),
    );
    ui.prepare_frame();
    let node = view.node();
    {
        let scene = ui.scene.borrow();
        let effects = scene.effects(node);
        // The backdrop blur stays what `.blur` set; the content blur is apart.
        assert_eq!((effects.blur_radius, effects.filter_blur), (5., 2.));
        let mask = scene.mask(node).unwrap();
        assert_eq!((mask.offset, mask.size), ((0., 0.), (40., 20.)));
        assert!(Arc::ptr_eq(&mask.image, &image));
        assert!(scene.is_layer(node));
    }
    ui.scene.borrow_mut().flush();
    for t in 1..=4 {
        let revision = ui.scene.borrow().layer_revision(node);
        tick.set(t);
        ui.prepare_frame();
        let frame = ui.scene.borrow_mut().flush();
        assert_eq!((frame.layout_nodes, frame.paint_nodes), (0, 0), "{frame:?}");
        assert!(!frame.damage.is_empty());
        let scene = ui.scene.borrow();
        assert_eq!(scene.layer_revision(node), revision);
        assert_eq!(scene.effects(node).filter_blur, 2. - f32::from(t) / 2.);
        assert_eq!(scene.mask(node).unwrap().offset, (f32::from(t) * 10., 0.));
    }
    // Blur back at 0, the mask alone keeps it a layer.
    assert!(ui.scene.borrow().is_layer(node));
}

/// A clip path's shape lies on its box as laid out, as Chrome clips,
/// though the box paints snapped to device pixels: at 1.25, a box at 10
/// points (12.5 pixels) paints from 13, and its circle's centre stays 0.4
/// points back from the middle of that. Its texels stay on the device's.
#[test]
fn a_clip_paths_shape_stays_on_the_box_as_laid_out() {
    use zgx::decoration::CssClipPath;
    let centre = |left: f32| {
        let mut ui = Ui::new(200., 160.);
        ui.scene.borrow_mut().set_pixel_scale(1.25);
        let view = ui.mount(
            div().child(
                div()
                    .absolute()
                    .left(left)
                    .top(left)
                    .w(40.)
                    .h(40.)
                    .bg(Color(255, 0, 0, 255))
                    .css_clip_path(CssClipPath::parse("circle(16px at 50% 50%)").unwrap()),
            ),
        );
        ui.prepare_frame();
        ui.scene.borrow_mut().flush();
        let scene = ui.scene.borrow();
        let node = scene.children(view.node())[0];
        let mask = scene.mask(node).unwrap().clone();
        let (w, h) = (mask.image.width() as usize, mask.image.height() as usize);
        assert_eq!(
            (mask.offset.0 * 1.25).fract().abs() + (mask.offset.1 * 1.25).fract().abs(),
            0.,
            "{:?}",
            mask.offset
        );
        let (mut sum, mut x, mut y) = (0., 0., 0.);
        for (i, p) in mask.image.pixels().chunks(4).enumerate() {
            let a = f32::from(p[3]);
            (sum, x, y) = (sum + a, x + a * (i % w) as f32, y + a * (i / w) as f32);
        }
        assert!(sum > 0. && h > 0);
        let texel = |at: f32| (at / sum + 0.5) / 1.25;
        (mask.offset.0 + texel(x), mask.offset.1 + texel(y))
    };
    let near = |(x, y): (f32, f32), at: f32| (x - at).abs() < 0.02 && (y - at).abs() < 0.02;
    // On the pixels, its middle.
    let on = centre(12.);
    assert!(near(on, 20.), "{on:?}");
    // Between them, as laid out: snapped forward 0.4, the shape 0.4 back.
    let between = centre(10.);
    assert!(near(between, 19.6), "{between:?}");
}
