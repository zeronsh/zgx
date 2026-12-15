use zgx::{compose::prelude::*, widgets::Ui};
/// A scroll view's padding scrolls with its content and the view clips at
/// its padding box, as a CSS scroll container does (the parity harness's
/// `geo_scroll`): scrolled 10 down, its first row shows from the view's top.
/// The view clipped inside its padding, 6 down, where nothing scrolled.
#[test]
fn a_scroll_views_padding_scrolls_and_it_clips_at_its_padding_box() {
    let mut ui = Ui::new(400., 300.);
    let offset = ui.signal(0.);
    let rows = (0..8).map(|k| {
        let row = div().h(22.5).shrink_0();
        if k == 0 { row.id("first") } else { row }
    });
    let view = ui.mount(
        row().items_start().child(
            scroll(offset.clone())
                .id("pane")
                .w(90.)
                .h(120.)
                .p(6.)
                .gap(4.)
                .children(rows),
        ),
    );
    ui.prepare_frame();
    let (pane, first) = (view.find("pane").unwrap(), view.find("first").unwrap());
    {
        let scene = ui.scene.borrow();
        assert_eq!(scene.bounds(first).y, 6.);
        assert_eq!(scene.bounds(first).width, 78.);
        assert_eq!(scene.visible_bounds(first).unwrap().y, 6.);
    }
    offset.set(10.);
    ui.prepare_frame();
    {
        let scene = ui.scene.borrow();
        assert_eq!(scene.bounds(first).y, -4.);
        let shown = scene.visible_bounds(first).unwrap();
        assert_eq!((shown.y, shown.height), (0., 18.5));
    }
    // It scrolls as far as before: its rows, gaps and padding (220) less its
    // height, the last row ending its padding above the bottom.
    offset.set(1000.);
    ui.prepare_frame();
    assert_eq!(offset.get(), 100.);
    let scene = ui.scene.borrow();
    assert_eq!(scene.bounds(pane).height, 120.);
    assert_eq!(scene.bounds(first).y, -94.);
}
