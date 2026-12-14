//! Grid tracks of any size (`grid_template_columns`, `grid_template_rows`).
//! The numbers are worked out from CSS Grid's rules, in the comments where
//! they aren't plain.
use zgx::{
    compose::prelude::*, grid_tracks::GridTracks, reactive::Signal, scene::Rect, style::Styles,
    widgets::Ui,
};

fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.02, "{actual} != {expected}");
}
fn bounds(ui: &Ui, view: &zgx::compose::ViewHandle, id: &str) -> Rect {
    ui.scene.borrow().bounds(view.find(id).unwrap())
}
fn tracks(text: &str) -> GridTracks {
    text.parse().unwrap()
}
/// A grid `w` wide of `count` cells named `c0`, `c1`…
fn cells(list: &str, w: f32, count: usize) -> View {
    div()
        .grid()
        .w(w)
        .grid_template_columns(tracks(list))
        .children((0..count).map(|i| div().id(format!("c{i}")).h(20.)))
}

#[test]
fn fixed_shares_and_percentages_take_their_room() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(cells("220 1fr 2fr 10%", 620., 4));
    ui.prepare_frame();
    // 620 less 220 and 62 leaves 338: 1fr is 112.67.
    for (cell, x, w) in [
        ("c0", 0., 220.),
        ("c1", 220., 112.67),
        ("c2", 332.67, 225.33),
        ("c3", 558., 62.),
    ] {
        let b = bounds(&ui, &view, cell);
        near(b.x, x);
        near(b.width, w);
    }
}

#[test]
fn an_auto_track_is_the_size_of_what_it_holds() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(
        div()
            .grid()
            .w(500.)
            .grid_template_columns(tracks("auto 1fr"))
            .child(div().id("label").w(120.).h(20.))
            .child(div().id("field").h(20.)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "field").x, 120.);
    near(bounds(&ui, &view, "field").width, 380.);
}

/// A grid 600 wide of `max-content auto`, holding content 87 and 100 wide.
fn stretchable(grid: View) -> View {
    grid.w(600.)
        .grid_template_columns(tracks("max-content auto"))
        .child(div().id("key").child(div().w(87.).h(20.)))
        .child(div().id("value").child(div().w(100.).h(20.)))
}

#[test]
fn justify_stretch_gives_a_grids_free_width_to_its_auto_track() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(stretchable(div().grid().justify_stretch()));
    ui.prepare_frame();
    near(bounds(&ui, &view, "key").width, 87.);
    let value = bounds(&ui, &view, "value");
    near(value.x, 87.);
    near(value.x + value.width, 600.);
}

/// Unset, a grid's `justify` is CSS's `normal`, which stretches its `auto`
/// tracks over its free width, as Chrome lays these out: the `auto` track
/// ends at the grid's 600, and an implicit column fills a grid with none,
/// or shares it with the next (two 150s in 300).
#[test]
fn by_default_a_grids_auto_tracks_share_its_free_width() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(
        column()
            .items_start()
            .child(stretchable(div().grid()))
            .child(
                div()
                    .grid()
                    .w(300.)
                    .grid_template_rows(tracks("40px 40px"))
                    .child(div().id("alone"))
                    .child(div()),
            )
            .child(
                div()
                    .grid()
                    .w(300.)
                    .grid_template_rows(tracks("20px 20px"))
                    .grid_flow("column".parse().unwrap())
                    .children(["p", "q", "r"].map(|id| div().id(id))),
            ),
    );
    ui.prepare_frame();
    let value = bounds(&ui, &view, "value");
    near(value.x, 87.);
    near(value.x + value.width, 600.);
    near(bounds(&ui, &view, "alone").width, 300.);
    near(bounds(&ui, &view, "p").width, 150.);
    near(bounds(&ui, &view, "r").x, 150.);
    near(bounds(&ui, &view, "r").width, 150.);
}

#[test]
fn justify_start_keeps_a_grids_auto_track_the_size_of_its_content() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(stretchable(div().grid().justify_start()));
    ui.prepare_frame();
    let value = bounds(&ui, &view, "value");
    near(value.x, 87.);
    near(value.x + value.width, 187.);
}

#[test]
fn a_grid_made_from_an_overlay_keeps_its_tracks_at_their_content() {
    // `overlay()` sets `justify_stretch` for its own children's sake.
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(stretchable(overlay().grid()));
    ui.prepare_frame();
    let value = bounds(&ui, &view, "value");
    near(value.x, 87.);
    near(value.x + value.width, 187.);
}

#[test]
fn a_flex_row_treats_justify_stretch_as_start() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(
        row()
            .w(600.)
            .justify_stretch()
            .child(div().id("a").w(87.).h(20.))
            .child(div().id("b").w(100.).h(20.)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "b").x, 87.);
    near(bounds(&ui, &view, "b").width, 100.);
}

#[test]
fn minmax_holds_a_track_between_its_limits() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(cells("minmax(100, 200) 1fr", 500., 2));
    ui.prepare_frame();
    near(bounds(&ui, &view, "c0").width, 200.);
    near(bounds(&ui, &view, "c1").width, 300.);
}

#[test]
fn auto_fill_fits_what_it_can_and_follows_the_width() {
    let mut ui = Ui::new(350., 400.);
    let view = ui.mount(
        div()
            .grid()
            .w_full()
            .grid_template_columns(tracks("repeat(auto-fill, minmax(100, 1fr))"))
            .children((0..5).map(|i| div().id(format!("c{i}")).h(20.))),
    );
    ui.prepare_frame();
    // Three tracks of 116.67 fit 350; the fourth cell wraps.
    near(bounds(&ui, &view, "c1").x, 116.67);
    near(bounds(&ui, &view, "c3").x, 0.);
    near(bounds(&ui, &view, "c3").y, 20.);
    ui.scene.borrow_mut().resize(520., 400.);
    ui.prepare_frame();
    // Five fit now, with room for all of them on one line.
    near(bounds(&ui, &view, "c4").x, 416.);
    near(bounds(&ui, &view, "c4").y, 0.);
}

#[test]
fn auto_fit_collapses_the_tracks_it_leaves_empty() {
    for (list, width) in [
        ("repeat(auto-fit, minmax(100, 1fr))", 300.),
        ("repeat(auto-fill, minmax(100, 1fr))", 100.),
    ] {
        let mut ui = Ui::new(800., 400.);
        let view = ui.mount(cells(list, 600., 2));
        ui.prepare_frame();
        near(bounds(&ui, &view, "c0").width, width);
    }
}

#[test]
fn auto_fit_tracks_that_end_the_grid_take_their_gutter_with_them() {
    // Chrome's numbers: no gap is left past the last track holding a cell.
    let list = "repeat(auto-fit, minmax(100, 1fr))";
    for (w, count, expected) in [
        (330., 2, [(0., 160.), (170., 160.), (0., 0.)]),
        (450., 3, [(0., 143.33), (153.33, 143.33), (306.67, 143.33)]),
    ] {
        let mut ui = Ui::new(800., 400.);
        let view = ui.mount(cells(list, w, count).gap(10.));
        ui.prepare_frame();
        for (i, (x, width)) in expected.into_iter().take(count).enumerate() {
            let b = bounds(&ui, &view, &format!("c{i}"));
            near(b.x, x);
            near(b.width, width);
        }
    }
    // A cell in the third of four: the second collapses between them, the
    // fourth at the end, and one gap is left.
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(
        div()
            .grid()
            .w(450.)
            .gap(10.)
            .grid_template_columns(tracks(list))
            .child(div().id("a").h(20.))
            .child(div().id("b").h(20.).col_start(3)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "a").width, 220.);
    near(bounds(&ui, &view, "b").x, 230.);
    near(bounds(&ui, &view, "b").width, 220.);
}

#[test]
fn rows_take_track_lists_too() {
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(
        div()
            .grid()
            .size(300., 300.)
            .grid_template_rows(tracks("50 1fr 2fr"))
            .children((0..3).map(|i| div().id(format!("c{i}")))),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "c0").height, 50.);
    near(bounds(&ui, &view, "c1").height, 83.33);
    near(bounds(&ui, &view, "c2").y, 133.33);
}

#[test]
fn a_scroll_views_tracks_lay_its_content_out() {
    let mut ui = Ui::new(800., 400.);
    let offset = ui.runtime.signal(0.);
    let view = ui.mount(
        scroll(offset)
            .grid()
            .size(400., 100.)
            .grid_template_columns(tracks("100 1fr"))
            .child(div().id("a").h(300.))
            .child(div().id("b").h(300.)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "b").x, 100.);
    near(bounds(&ui, &view, "b").width, 300.);
}

/// A sidebar dragged: a track list per pointer move. A list lasts as long
/// as the node showing it, however many there have been.
#[test]
fn thousands_of_track_lists_keep_only_what_nodes_show() {
    let mut ui = Ui::new(800., 400.);
    let width: Signal<f32> = ui.runtime.signal(100.);
    let read = width.clone();
    let view = ui.mount(
        div()
            .grid()
            .w(800.)
            .reactive_style(move || {
                Styles::new().grid_template_columns(tracks(&format!("{} 1fr", read.get())))
            })
            .child(div().id("side").h(20.))
            .child(div().id("main").h(20.)),
    );
    ui.prepare_frame();
    for step in 0..5_000 {
        let at = 100. + step as f32 * 0.1;
        width.set(at);
        ui.prepare_frame();
        if step % 997 == 0 {
            near(bounds(&ui, &view, "side").width, at);
        }
        assert_eq!(ui.scene.borrow().grid_template_count(), 1);
    }
    near(bounds(&ui, &view, "main").x, 599.9);
}

#[test]
fn a_nodes_track_lists_go_with_it() {
    let mut ui = Ui::new(800., 400.);
    let shown = ui.runtime.signal(true);
    let read = shown.clone();
    let _view = ui.mount(switch(
        move || read.get(),
        |shown, _| {
            if shown {
                cells("100 1fr", 400., 2)
            } else {
                div()
            }
        },
    ));
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow().grid_template_count(), 1);
    shown.set(false);
    for _ in 0..4 {
        ui.prepare_frame();
        ui.reclaim(std::time::Duration::from_secs(1));
    }
    assert_eq!(ui.scene.borrow().grid_template_count(), 0);
}

/// A style dropping its lists goes back to equal tracks.
#[test]
fn a_style_without_track_lists_clears_them() {
    let mut ui = Ui::new(800., 400.);
    let custom = ui.runtime.signal(true);
    let read = custom.clone();
    let view = ui.mount(
        div()
            .grid()
            .w(400.)
            .grid_cols(2)
            .reactive_style(move || {
                if read.get() {
                    Styles::new().grid_template_columns(tracks("100 1fr"))
                } else {
                    Styles::new()
                }
            })
            .child(div().id("a").h(20.))
            .child(div().id("b").h(20.)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "b").x, 100.);
    custom.set(false);
    ui.prepare_frame();
    near(bounds(&ui, &view, "b").x, 200.);
    assert_eq!(ui.scene.borrow().grid_template_count(), 0);
}

/// A column that settles on a cell's min-content width (an unbreakable token
/// wider than the track's share, or a header's `min_w`) lays the row out at
/// the cell's wrapped height at that width, not the one-word-per-line height
/// the min-content width probe produced.
#[test]
fn a_min_content_grid_track_sizes_its_row_to_the_wrapped_height() {
    let long_prose = "very_long_unbreakable_token_here_zzzzzzzzz \
        one two three four five six seven eight nine ten \
        eleven twelve thirteen fourteen fifteen sixteen";
    let short_words = "One two three four five six seven eight nine ten";
    let mut ui = Ui::new(800., 800.);
    let offset = ui.runtime.signal(0.);
    let view = ui.mount(
        column()
            .w(400.)
            .child(
                scroll_x(offset).w(300.).child(
                    div()
                        .grid()
                        .grid_template_columns(tracks("minmax(min-content, 298)"))
                        .child(
                            div()
                                .id("token-grid")
                                .grid()
                                .justify_stretch()
                                .grid_template_columns(tracks(
                                    "minmax(min-content, 40fr) minmax(min-content, 40fr)",
                                ))
                                .child(
                                    column()
                                        .id("token-cell")
                                        .items_start()
                                        .px(12.)
                                        .py(8.)
                                        .child(text(long_prose).id("token-text").text_wrap(true)),
                                )
                                .child(column().items_start().px(12.).py(8.).child(
                                    text("side_column_wide_token_1234567890").text_wrap(true),
                                ))
                                .child(div().id("token-next").h(20.))
                                .child(div().h(20.)),
                        ),
                ),
            )
            .child(
                div()
                    .id("minw-grid")
                    .grid()
                    .w(240.)
                    .justify_stretch()
                    .grid_template_columns(tracks(
                        "minmax(min-content, 40fr) minmax(min-content, 40fr)",
                    ))
                    .child(
                        column()
                            .id("minw-cell")
                            .min_w(144.)
                            .items_start()
                            .px(12.)
                            .py(8.)
                            .child(text(short_words).id("minw-text").text_wrap(true)),
                    )
                    .child(
                        column()
                            .min_w(144.)
                            .items_start()
                            .px(12.)
                            .py(8.)
                            .child(text("other").text_wrap(true)),
                    )
                    .child(div().id("minw-next").h(20.))
                    .child(div().h(20.)),
            ),
    );
    ui.prepare_frame();

    let token_cell = bounds(&ui, &view, "token-cell");
    let token_text = bounds(&ui, &view, "token-text");
    let token_next = bounds(&ui, &view, "token-next");
    near(token_cell.height, token_text.height + 16.);
    near(token_next.y, token_cell.y + token_cell.height);

    let minw_cell = bounds(&ui, &view, "minw-cell");
    let minw_text = bounds(&ui, &view, "minw-text");
    let minw_next = bounds(&ui, &view, "minw-next");
    near(minw_cell.width, 144.);
    near(minw_cell.height, minw_text.height + 16.);
    near(minw_next.y, minw_cell.y + minw_cell.height);
}

/// A grid item's percentages count from its grid area, its containing
/// block, as in CSS: `padding: 0 10%` in an 80-wide track is 8 a side
/// (Chrome's), not 10% of the 200-wide grid; in the second track too.
#[test]
fn a_grid_items_percentage_padding_counts_from_its_area() {
    let mut ui = Ui::new(800., 400.);
    let padded = |id: &str| {
        div()
            .h(12.)
            .px_percent(10.)
            .child(div().id(id.to_string()).h(12.))
    };
    let view = ui.mount(
        div()
            .grid()
            .w(200.)
            .gap(6.)
            .grid_template_columns(tracks("80 80"))
            .child(padded("first"))
            .child(padded("second"))
            .child(padded("third")),
    );
    ui.prepare_frame();
    for (id, x, y) in [("first", 8., 0.), ("second", 94., 0.), ("third", 8., 18.)] {
        let inside = bounds(&ui, &view, id);
        near(inside.x, x);
        near(inside.y, y);
        near(inside.width, 64.);
    }
}

#[test]
fn a_grid_items_percentage_padding_counts_from_its_area_whatever_its_margins() {
    // CSS: a grid item's containing block is its whole area, its margins in
    // it, so 10% of an 80 track is 8 with a margin as without one.
    let mut ui = Ui::new(800., 400.);
    let view = ui.mount(
        div()
            .grid()
            .w(200.)
            .gap(6.)
            .grid_template_columns(tracks("80 80"))
            .child(
                div()
                    .id("item")
                    .h(12.)
                    .ml(10.)
                    .px_percent(10.)
                    .child(div().id("margined").h(12.)),
            )
            .child(div().h(12.).px_percent(10.).child(div().id("plain").h(12.))),
    );
    ui.prepare_frame();
    let item = bounds(&ui, &view, "item");
    near(item.x, 10.);
    near(item.width, 70.);
    for (id, x) in [("margined", 18.), ("plain", 94.)] {
        let inside = bounds(&ui, &view, id);
        near(inside.x, x);
        near(inside.width, if id == "plain" { 64. } else { 54. });
    }
}
