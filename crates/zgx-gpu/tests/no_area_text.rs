//! A text box of no area paints nothing: the renderer cuts a text to its
//! box (outside a layer, and where no shadow reaches past it), and a box of
//! no width or no height cuts all of it. The scene's damage counts on it:
//! `Scene::text_ink` measures no ink for such a box (a new row's texts,
//! measured but not yet placed, were each broken at a width of 0 for it).
use zgx::scene::*;
use zgx_gpu::GpuRenderer;

fn frame(text: &str, (width, height): (f32, f32)) -> Vec<u8> {
    let mut gpu = GpuRenderer::new(200, 120).unwrap();
    let mut scene = Scene::new(200., 120.);
    gpu.install_text(&mut scene);
    let boxed = scene.append(
        scene.root(),
        NodeKind::Text {
            text: text.into(),
            color: Color(0, 0, 0, 255),
            font_size: 24.,
        },
        Style {
            width: Some(width),
            height: Some(height),
            ..Style::default()
        },
    );
    scene.flush();
    let bounds = scene.bounds(boxed);
    assert_eq!((bounds.width, bounds.height), (width, height));
    gpu.render(&scene, &[Rect::new(0., 0., 200., 120.)])
        .unwrap();
    gpu.readback().unwrap()
}

#[test]
fn a_text_box_of_no_area_paints_nothing() {
    let text = "WWW WWW";
    assert!(frame(text, (120., 40.)) != frame("", (120., 40.)), "drawn");
    for size in [(0., 0.), (0., 40.), (120., 0.)] {
        assert!(frame(text, size) == frame("", size), "at {size:?}");
    }
}
