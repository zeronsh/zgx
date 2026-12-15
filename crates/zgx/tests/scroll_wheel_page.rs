//! The page a wheel's step is worked out from on a GTK desktop
//! (`Ui::wheel_page_at`): the innermost scroll view's size under the
//! pointer, a list's too; `None` over no scroll view.
use zgx::{compose::prelude::*, widgets::Ui};

#[test]
fn a_wheels_page_is_the_scroll_view_under_the_pointer() {
    let mut ui = Ui::new(600., 400.);
    let outer = ui.signal(0_f32);
    let inner = ui.signal(0_f32);
    let list = ui.signal(0_f32);
    let mounted = ui.mount(
        div()
            .flex_row()
            .child(
                scroll(outer.clone()).size(200., 300.).child(
                    div()
                        .child(div().h(40.))
                        .child(scroll(inner.clone()).size(150., 120.).child(div().h(1000.)))
                        .child(div().h(2000.)),
                ),
            )
            .child(
                virtual_list(
                    list.clone(),
                    24.,
                    1,
                    || 100,
                    |index| index,
                    |_, _, _| div().h(24.),
                )
                .size(200., 250.),
            )
            .child(div().size(200., 300.)),
    );
    ui.prepare_frame();
    assert_eq!(
        ui.wheel_page_at(100., 20.),
        Some((200., 300.)),
        "the outer view"
    );
    assert_eq!(
        ui.wheel_page_at(50., 100.),
        Some((150., 120.)),
        "the inner, nested in it"
    );
    assert_eq!(
        ui.wheel_page_at(300., 100.),
        Some((200., 250.)),
        "a virtual list"
    );
    assert_eq!(ui.wheel_page_at(500., 100.), None, "no scroll view");
    mounted.unmount();
    ui.prepare_frame();
    assert_eq!(ui.wheel_page_at(100., 20.), None, "gone with it");
}
