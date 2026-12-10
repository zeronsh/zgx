//! On Linux above 1x a system face's text has a pixel of its ascent lent
//! to its descent, its baseline a device pixel higher, as Chrome draws it
//! (`zgx_text::Baselines`). That goes by the window's scale: a text a layer
//! magnifies twice at 1x (laid out at 1x, then scaled, as Chrome's) draws
//! where the same face installed by the app does.
use zgx::{
    compose::prelude::*,
    scene::{Color, LocalTransform},
    text_layout::FontFamily,
    widgets::Ui,
};
use zgx_gpu::{GpuRenderer, text::FontData};

const GEIST: &[u8] = include_bytes!("fonts/GeistVariable-subset.ttf");
const SIZE: (f32, f32) = (120., 60.);

/// The top row of the ink of "Quartz" in 12 px Geist (its descent, 0.295
/// em, rounds down at 2x: 7.08 device pixels), the face loaded as the
/// system's (from a file) or installed, in a window at `scale`, the text
/// magnified by `magnified` about its top left.
fn ink_top(system: bool, scale: f32, magnified: f32) -> usize {
    let (w, h) = ((SIZE.0 * scale) as u32, (SIZE.1 * scale) as u32);
    let mut gpu = GpuRenderer::new(w, h).unwrap();
    gpu.set_scale_factor(scale);
    // Its font alone, loaded as the system's or given by the app.
    *gpu.text_system().borrow_mut() = cosmic_text::FontSystem::new_with_locale_and_db(
        "en".into(),
        cosmic_text::fontdb::Database::new(),
    );
    let path = std::env::temp_dir().join(format!(
        "zgx-lent-{}-{scale}-{magnified}.ttf",
        std::process::id()
    ));
    match system {
        true => {
            std::fs::write(&path, GEIST).unwrap();
            let fonts = gpu.text_system();
            fonts.borrow_mut().db_mut().load_font_file(&path).unwrap();
        }
        false => FontData::new(GEIST.to_vec())
            .unwrap()
            .install(&mut gpu.text_system().borrow_mut()),
    }
    let mut ui = Ui::new(SIZE.0, SIZE.1);
    gpu.install_text(&mut ui.scene.borrow_mut());
    let view = ui.mount(
        div()
            .w(SIZE.0)
            .h(SIZE.1)
            .bg(Color(255, 255, 255, 255))
            .child(
                text("Quartz")
                    .id("text")
                    .font_family(FontFamily::Named("Geist".into()))
                    .text_size(12.)
                    .text_color(Color(0, 0, 0, 255)),
            ),
    );
    ui.prepare_frame();
    let text = view.find("text").unwrap();
    ui.scene.borrow_mut().set_local_transform(
        text,
        LocalTransform {
            scale: (magnified, magnified),
            origin: (0., 0.),
            ..LocalTransform::IDENTITY
        },
    );
    ui.prepare_frame();
    let report = ui.scene.borrow_mut().flush();
    gpu.render(&ui.scene.borrow(), &report.damage).unwrap();
    let pixels = gpu.readback().unwrap();
    if system {
        std::fs::remove_file(&path).unwrap();
    }
    let row = 4 * w as usize;
    pixels
        .chunks_exact(row)
        .position(|line| {
            line.as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[..3].iter().any(|c| *c < 160))
        })
        .expect("the text's ink")
}

#[test]
fn a_system_faces_descent_is_lent_by_the_windows_scale() {
    // At 2x the system's face is drawn a device pixel higher on Linux.
    let lent = usize::from(cfg!(target_os = "linux"));
    assert_eq!(ink_top(true, 2., 1.) + lent, ink_top(false, 2., 1.));
    // Magnified twice at 1x: drawn as at 2x, its line laid out at 1x.
    assert_eq!(ink_top(true, 1., 2.), ink_top(false, 1., 2.));
}
