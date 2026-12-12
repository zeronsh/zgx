//! On macOS a character a text's face lacks is drawn in Core Text's face
//! for the text's size on the device, as Chrome, laying out in device
//! pixels, asks Core Text for it: Chinese in a 16 px system-font line comes
//! from PingFang's Display cut at 2x (32 device pixels), narrower than the
//! Text cut it takes at 1x. Windows at different scales sharing one font
//! system each keep their own, and a window moved to another display lays
//! its text out again, whatever its line height.
use cosmic_text::{Attrs, Buffer, FontSystem, Metrics, Shaping};
use zgx::{compose::ViewHandle, compose::prelude::*, widgets::Ui};
use zgx_gpu::GpuRenderer;

const CJK: &str = "中文排版测试";

/// A face's cut, its PostScript name before the instance's (a variable
/// face's `-Default` in the database is Core Text's `-Regular`).
fn cut(name: &str) -> &str {
    name.rsplit_once('-').map_or(name, |(cut, _)| cut)
}

/// The cut `中` is drawn in at 16 px, the platform asked at `platform`
/// pixels (0: the text's own size).
fn face_of(fonts: &mut FontSystem, platform: u16) -> String {
    let attrs = Attrs::new().optical(16).platform_size(platform);
    let mut buffer = Buffer::new(fonts, Metrics::new(16., 24.));
    buffer.set_text("中", &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let run = buffer.layout_runs().next().expect("a line");
    let id = run.glyphs.first().expect("a glyph").font_id;
    let face = fonts.db().face(id).expect("a face");
    cut(&face.post_script_name).to_string()
}

/// Core Text's cut for `中` from the system font at `size` pixels.
fn core_text_face(size: f32) -> String {
    let (face, _) = zgx_gpu::core_text_advance('中', 400, size).expect("a face");
    cut(&face).to_string()
}

#[test]
fn the_platform_is_asked_for_a_face_at_the_device_size() {
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    let fonts = gpu.text_system();
    let mut fonts = fonts.borrow_mut();
    assert_eq!(face_of(&mut fonts, 0), core_text_face(16.));
    assert_eq!(face_of(&mut fonts, 32), core_text_face(32.));
}

/// The CJK line in the system font at 16 px, 24 px lines (not normal: the
/// scale reaches text whatever its line height), in a window at `scale`
/// sharing `gpu`'s font system and text cache.
fn mounted(gpu: &GpuRenderer, scale: f32) -> (Ui, ViewHandle) {
    let mut ui = Ui::new(400., 100.);
    ui.scene.borrow_mut().set_pixel_scale(scale);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let view = ui.mount(
        row()
            .items_start()
            .child(text(CJK).id("cjk").text_size(16.).line_height(24.)),
    );
    ui.prepare_frame();
    (ui, view)
}

fn width(ui: &Ui, view: &ViewHandle) -> f32 {
    ui.scene.borrow().bounds(view.find("cjk").unwrap()).width
}

#[test]
fn windows_at_two_scales_keep_their_own_faces_and_a_moved_one_lays_out_again() {
    // Only where Core Text gives the device size its own face (macOS 26:
    // `.PingFangUITextSC` at 16 px, `.PingFangUIDisplaySC` at 32).
    if core_text_face(16.) == core_text_face(32.) {
        return;
    }
    let gpu = GpuRenderer::new(16, 16).expect("a GPU adapter");
    let (one, one_view) = mounted(&gpu, 1.);
    let (two, two_view) = mounted(&gpu, 2.);
    let (at_one, at_two) = (width(&one, &one_view), width(&two, &two_view));
    assert!(
        at_two < at_one - 1.,
        "the Display cut is narrower: {at_two} at 2x, {at_one} at 1x"
    );
    // Each window's text as it was, the other's shaped since.
    let (fresh, fresh_view) = mounted(&gpu, 1.);
    assert_eq!(width(&fresh, &fresh_view), at_one);

    // The 1x window moved to a 2x display, and back.
    one.scene.borrow_mut().set_pixel_scale(2.);
    one.prepare_frame();
    assert_eq!(width(&one, &one_view), at_two, "moved to 2x");
    one.scene.borrow_mut().set_pixel_scale(1.);
    one.prepare_frame();
    assert_eq!(width(&one, &one_view), at_one, "back at 1x");
    fresh.prepare_frame();
    assert_eq!(width(&fresh, &fresh_view), at_one);
}
