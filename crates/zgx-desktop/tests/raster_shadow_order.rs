//! The software raster lays a list of shadows as CSS's `box-shadow` does,
//! and as the GPU renderer does: the first on top.
use zgx::{
    compose::prelude::*,
    scene::{BoxShadow, Color, Rect, Transform},
    widgets::Ui,
};
use zgx_desktop::raster::Raster;

#[test]
fn a_shadow_list_lies_first_on_top() {
    let ring = |color, spread| BoxShadow {
        color,
        offset: Transform { x: 0., y: 0. },
        blur_radius: 0.,
        spread,
    };
    let view = div().w(200.).h(200.).child(
        div()
            .absolute()
            .left(50.)
            .top(50.)
            .w(100.)
            .h(100.)
            .bg(Color(255, 255, 255, 255))
            .shadows(vec![
                ring(Color(255, 0, 0, 255), 10.),
                ring(Color(0, 0, 255, 255), 20.),
            ]),
    );
    let mut ui = Ui::new(200., 200.);
    ui.mount(view);
    ui.prepare_frame();
    let damage = ui.scene.borrow_mut().flush().damage;
    let mut raster = Raster::new(200, 200);
    raster.render(&ui.scene.borrow(), &damage);
    raster.render(&ui.scene.borrow(), &[Rect::new(0., 0., 200., 200.)]);
    let at = |x: usize, y: usize| raster.pixels[y * 200 + x] & 0xff_ffff;
    assert_eq!(at(100, 45), 0xff0000, "where both reach: the first");
    assert_eq!(at(100, 35), 0x0000ff, "past the first: the second");
    assert_eq!(at(100, 100), 0xffffff, "the box");
}
