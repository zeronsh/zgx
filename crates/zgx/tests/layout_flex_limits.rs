//! Flex distribution under a child's own minimum and maximum, as CSS's
//! (flexbox 9.7): a child grows from its flex base size, not from a
//! minimum that holds it larger, and one its maximum stops gives the rest
//! back to the others.
use zgx::{compose::prelude::*, scene::Rect, widgets::Ui};

fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.02, "{actual} != {expected}");
}
fn bounds(ui: &Ui, view: &zgx::compose::ViewHandle, id: &str) -> Rect {
    ui.scene.borrow().bounds(view.find(id).unwrap())
}

#[test]
fn a_child_grows_from_its_base_not_its_minimum() {
    let mut ui = Ui::new(400., 400.);
    let view = ui.mount(
        column()
            .child(
                row()
                    .size(280., 16.)
                    .child(div().id("capped").grow().max_w(50.5))
                    .child(div().id("free").grow())
                    .child(div().id("floored").flex_grow(3.).min_w(120.)),
            )
            .child(
                column()
                    .size(16., 280.)
                    .child(div().id("capped_v").grow().max_h(50.5))
                    .child(div().id("free_v").grow())
                    .child(div().id("floored_v").flex_grow(3.).min_h(120.)),
            ),
    );
    ui.prepare_frame();
    // Chrome: 280 shared 1:1:3 from nothing is 56, 56 and 168; the first
    // stops at 50.5, and the 229.5 left is 57.375 and 172.125.
    near(bounds(&ui, &view, "capped").width, 50.5);
    near(bounds(&ui, &view, "free").width, 57.375);
    near(bounds(&ui, &view, "floored").width, 172.125);
    near(bounds(&ui, &view, "floored").x, 107.875);
    near(bounds(&ui, &view, "capped_v").height, 50.5);
    near(bounds(&ui, &view, "free_v").height, 57.375);
    near(bounds(&ui, &view, "floored_v").height, 172.125);
}

#[test]
fn a_minimum_larger_than_its_share_still_holds() {
    let mut ui = Ui::new(400., 400.);
    let view = ui.mount(
        row()
            .size(200., 16.)
            .child(div().id("a").grow())
            .child(div().id("b").grow().min_w(150.)),
    );
    ui.prepare_frame();
    // 100 each from nothing; the second's minimum holds it at 150.
    near(bounds(&ui, &view, "a").width, 50.);
    near(bounds(&ui, &view, "b").width, 150.);
}
