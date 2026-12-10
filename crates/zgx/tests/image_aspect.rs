//! An image given an `aspect_ratio`, its width decided by flex: as CSS's
//! `<img style="aspect-ratio: …">`, the ratio sets its height from that width,
//! whatever its own pixels' shape.
use std::sync::Arc;
use zgx::{compose::prelude::*, image::ImageData, layout::Length, scene::Rect, widgets::Ui};

/// A 1200x1600 picture's pixels.
fn portrait() -> Arc<ImageData> {
    Arc::new(ImageData::new(1200, 1600, vec![255; 1200 * 1600 * 4]).unwrap())
}

fn rects(view: View) -> Vec<Rect> {
    let mut ui = Ui::new(800., 600.);
    let handle = ui.mount(view);
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    ["a", "b"]
        .iter()
        .map(|id| scene.bounds(handle.find(id).unwrap()))
        .collect()
}

fn flexed(item: View) -> View {
    item.grow()
        .flex_basis(Length::Px(0.))
        .min_w(0.)
        .aspect_ratio(1.)
}
fn photo(id: &str) -> View {
    flexed(image(id, portrait()).id(id))
}
fn panel(id: &str) -> View {
    flexed(div().id(id))
}

#[test]
fn flexed_images_with_an_aspect_ratio_are_its_shape_not_their_pixels() {
    // CSS: two `flex: 1 1 0; min-width: 0; aspect-ratio: 1` images of a
    // 1200x1600 photo in a 400 px row are 200x200 squares (198 with a gap),
    // aligned or stretched.
    for (row, side) in [
        (row().w(400.).items_start(), 200.),
        (row().w(400.), 200.),
        (row().w(400.).gap(4.).items_start(), 198.),
    ] {
        let rects = rects(row.child(photo("a")).child(photo("b")));
        for rect in &rects {
            assert_eq!((rect.width, rect.height), (side, side), "{rects:?}");
        }
        assert_eq!(rects[1].x, 400. - side);
    }
    // In a column, as a chat row's pictures are.
    let rects = rects(
        column().w(400.).child(
            row()
                .w_full()
                .gap(4.)
                .items_start()
                .child(photo("a"))
                .child(photo("b")),
        ),
    );
    assert_eq!((rects[0].width, rects[0].height), (198., 198.), "{rects:?}");
}

#[test]
fn flexed_boxes_with_an_aspect_ratio_are_its_shape() {
    // An empty box as an image: CSS gives it the ratio's height, not none.
    let rects = rects(
        row()
            .w(400.)
            .items_start()
            .child(panel("a"))
            .child(panel("b")),
    );
    for rect in &rects {
        assert_eq!((rect.width, rect.height), (200., 200.), "{rects:?}");
    }
}

#[test]
fn a_box_grown_by_flex_takes_its_other_side_through_its_aspect_ratio() {
    // Grown along a row or a column, a box's other side comes through its
    // ratio. Chrome's numbers: 240x80 (its row 80 high), and 80x160 down a
    // 200-high column.
    let mut ui = Ui::new(800., 600.);
    let handle = ui.mount(
        column()
            .w(400.)
            .items_start()
            .child(
                row()
                    .id("r")
                    .w(300.)
                    .items_start()
                    .child(div().id("a").grow().aspect_ratio(3.))
                    .child(div().w(60.).h(10.)),
            )
            .child(
                column()
                    .h(200.)
                    .items_start()
                    .child(div().id("d").grow().aspect_ratio(0.5))
                    .child(div().w(10.).h(40.)),
            ),
    );
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let size = |id: &str| {
        let rect = scene.bounds(handle.find(id).unwrap());
        (rect.width, rect.height)
    };
    assert_eq!(size("a"), (240., 80.));
    assert_eq!(size("r").1, 80.);
    assert_eq!(size("d"), (80., 160.));
}

#[test]
fn a_flex_items_limits_hold_its_own_axes_through_its_aspect_ratio() {
    // A flex item's min and max sizes hold the axis they name; none passes
    // through its ratio to the other as a limit. Chrome's numbers, each item
    // alone in a row 200 high (or a column 400 high), at its start unless
    // stretched:
    // - `flex-grow: 1; aspect-ratio: 3; max-height: 50px` in 240: 240x50 (a
    //   maximum width of 150 through the ratio would cap its flexing);
    // - the same with `min-height: 100px`: 300x100, its automatic minimum
    //   its content's (300 wide through the ratio); 240x100 with
    //   `min-width: 0`, or clipped (`overflow: hidden`, no automatic minimum);
    // - `aspect-ratio: 3; min-height: 50px; max-width: 120px` in 100:
    //   120x50, the automatic minimum held to its maximum;
    // - `height: 30px; max-height: 20px; aspect-ratio: 3`: 60x20, its width
    //   from its height as its maximum holds it;
    // - stretched with `flex: none; max-width: 60px`: 60x200, its height not
    //   held to 20;
    // - grown down a column with `max-width: 50px; aspect-ratio: 0.5`: 50x400.
    #[derive(Clone, Copy)]
    enum Line {
        Row(f32),
        Stretched,
        Column,
    }
    let cases = [
        (
            div().grow().aspect_ratio(3.).max_h(50.),
            Line::Row(240.),
            (240., 50.),
        ),
        (
            div().grow().aspect_ratio(3.).min_h(100.),
            Line::Row(240.),
            (300., 100.),
        ),
        (
            div().grow().min_w(0.).aspect_ratio(3.).min_h(100.),
            Line::Row(240.),
            (240., 100.),
        ),
        (
            div().grow().overflow_hidden().aspect_ratio(3.).min_h(100.),
            Line::Row(240.),
            (240., 100.),
        ),
        (
            div().aspect_ratio(3.).min_h(50.).max_w(120.),
            Line::Row(100.),
            (120., 50.),
        ),
        (
            div().h(30.).max_h(20.).aspect_ratio(3.),
            Line::Row(240.),
            (60., 20.),
        ),
        (
            div().shrink_0().aspect_ratio(3.).max_w(60.),
            Line::Stretched,
            (60., 200.),
        ),
        (
            div().grow().aspect_ratio(0.5).max_w(50.),
            Line::Column,
            (50., 400.),
        ),
    ];
    for (index, (item, line, size)) in cases.into_iter().enumerate() {
        let mut ui = Ui::new(800., 600.);
        let line = match line {
            Line::Row(width) => row().w(width).h(200.).items_start(),
            Line::Stretched => row().w(240.).h(200.),
            Line::Column => column().w(240.).h(400.).items_start(),
        };
        let handle = ui.mount(column().items_start().child(line.child(item.id("a"))));
        ui.prepare_frame();
        let rect = ui.scene.borrow().bounds(handle.find("a").unwrap());
        assert_eq!((rect.width, rect.height), size, "case {index}");
    }
}

#[test]
fn an_image_with_an_aspect_ratio_and_one_size_takes_the_other_from_it() {
    // CSS: `width: 300px; aspect-ratio: 2` is 300x150, `height: 100px;
    // aspect-ratio: 2` 200x100, and an aspect ratio alone keeps the
    // picture's own width (1200) and sets the height from it.
    for (item, size) in [
        (
            image("a", portrait()).id("a").w(300.).aspect_ratio(2.),
            (300., 150.),
        ),
        (
            image("a", portrait()).id("a").h(100.).aspect_ratio(2.),
            (200., 100.),
        ),
        (
            image("a", portrait()).id("a").aspect_ratio(2.),
            (1200., 600.),
        ),
    ] {
        let rects = rects(
            row()
                .w(2000.)
                .items_start()
                .child(item)
                .child(div().id("b")),
        );
        assert_eq!((rects[0].width, rects[0].height), size, "{rects:?}");
    }
}

#[test]
fn an_image_without_an_aspect_ratio_keeps_its_pixels_shape() {
    // Not this: an image sized by its width alone scales as it always has.
    let rects = rects(
        row()
            .w(400.)
            .items_start()
            .child(image("a", portrait()).id("a").w(150.))
            .child(div().id("b")),
    );
    assert_eq!(rects[0].width, 150.);
    let before = rects[0].height;
    assert!(before > 150., "{rects:?}");
}
