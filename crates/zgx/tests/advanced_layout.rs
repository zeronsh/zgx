use zgx::{
    compose::prelude::*,
    layout::{ContentAlign, Length},
    scene::{Align, Rect},
    widgets::Ui,
};
fn near(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.02, "{actual} != {expected}");
}
fn bounds(ui: &Ui, view: &zgx::compose::ViewHandle, id: &str) -> Rect {
    ui.scene.borrow().bounds(view.find(id).unwrap())
}
#[test]
fn grid_spans_and_resize_retain_children() {
    let mut ui = Ui::new(600., 600.);
    let view = ui.mount(
        div()
            .grid()
            .size(500., 500.)
            .grid_cols(5)
            .grid_rows(5)
            .gap(4.)
            .child(
                div()
                    .id("header")
                    .w_full()
                    .h_full()
                    .row_start(1)
                    .col_span_full(),
            )
            .child(
                div()
                    .id("left")
                    .w_full()
                    .h_full()
                    .row_start(2)
                    .col_start(1)
                    .row_span(3),
            )
            .child(
                div()
                    .id("main")
                    .w_full()
                    .h_full()
                    .row_start(2)
                    .col_start(2)
                    .col_span(3)
                    .row_span(3),
            )
            .child(
                div()
                    .id("right")
                    .w_full()
                    .h_full()
                    .row_start(2)
                    .col_start(5)
                    .row_span(3),
            )
            .child(
                div()
                    .id("footer")
                    .w_full()
                    .h_full()
                    .row_start(5)
                    .col_span_full(),
            ),
    );
    ui.prepare_frame();
    let main = view.find("main").unwrap();
    let m = bounds(&ui, &view, "main");
    near(m.x, 100.8);
    near(m.y, 100.8);
    near(m.width, 298.4);
    near(m.height, 298.4);
    near(bounds(&ui, &view, "header").width, 500.);
    let mut style = ui.scene.borrow().style(view.node());
    style.width = Some(600.);
    ui.scene.borrow_mut().set_style(view.node(), style);
    ui.prepare_frame();
    assert_eq!(view.find("main"), Some(main));
    near(bounds(&ui, &view, "main").width, 358.4);
}
#[test]
fn wrapping_rows_have_independent_axis_gaps() {
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        row()
            .w(220.)
            .flex_wrap()
            .gap_x(10.)
            .gap_y(5.)
            .children((0..3).map(|i| div().id(i.to_string()).size(100., 20.))),
    );
    ui.prepare_frame();
    let first = bounds(&ui, &view, "0");
    let third = bounds(&ui, &view, "2");
    near(first.x, 0.);
    near(third.x, 0.);
    near(third.y, 25.);
    near(ui.scene.borrow().bounds(view.node()).height, 45.);
}
#[test]
fn reverse_basis_grow_and_self_alignment() {
    let mut ui = Ui::new(400., 200.);
    let view = ui.mount(
        row()
            .size(300., 80.)
            .flex_row_reverse()
            .gap(10.)
            .child(
                div()
                    .id("one")
                    .flex_basis(60.)
                    .grow()
                    .h(20.)
                    .align_self(Align::End),
            )
            .child(div().id("two").flex_basis(100.).grow().h(20.)),
    );
    ui.prepare_frame();
    let one = bounds(&ui, &view, "one");
    let two = bounds(&ui, &view, "two");
    near(one.width, 125.);
    near(two.width, 165.);
    near(one.x, 175.);
    near(two.x, 0.);
    near(one.y, 60.);
}
#[test]
fn absolute_insets_aspect_and_auto_margins() {
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        column()
            .size(300., 200.)
            .child(div().id("center").w(50.).h(20.).mx_auto())
            .child(div().id("ratio").w(120.).aspect_ratio(2.))
            .child(
                div()
                    .id("absolute")
                    .absolute()
                    .size(50., 40.)
                    .right(10.)
                    .bottom(20.),
            ),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "center").x, 125.);
    near(bounds(&ui, &view, "ratio").height, 60.);
    let absolute = bounds(&ui, &view, "absolute");
    near(absolute.x, 240.);
    near(absolute.y, 140.);
}
#[test]
fn percentage_bounds_and_padding_resolve_against_parent() {
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        column()
            .w(300.)
            .child(
                column()
                    .id("padded")
                    .w(100.)
                    .p_percent(10.)
                    .child(div().size(10., 20.)),
            )
            .child(div().id("minimum").w(10.).h(10.).min_w_percent(50.)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "minimum").width, 150.);
    near(bounds(&ui, &view, "padded").height, 80.);
}
#[test]
fn wrapped_line_distribution_and_percent_basis() {
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        row()
            .size(200., 100.)
            .flex_wrap()
            .align_content(ContentAlign::SpaceBetween)
            .children((0..3).map(|i| {
                div()
                    .id(i.to_string())
                    .flex_basis(Length::Percent(0.5))
                    .h(20.)
            })),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "2").y, 80.);
    near(bounds(&ui, &view, "0").width, 100.);
}
#[test]
fn hidden_layout_and_invisible_paint_preserve_owned_identity() {
    let mut ui = Ui::new(300., 200.);
    let hidden = ui.runtime.signal(false);
    let invisible = hidden.clone();
    let view = ui.mount(
        column()
            .gap(5.)
            .child(button().id("one").size(100., 20.).reactive_style(move || {
                if invisible.get() {
                    Styles::new().hidden()
                } else {
                    Styles::new().layout_options(zgx::layout::LayoutOptions {
                        display: Some(zgx::layout::Display::Flex),
                        ..Default::default()
                    })
                }
            }))
            .child(div().id("two").size(100., 20.)),
    );
    ui.prepare_frame();
    let node = view.find("one").unwrap();
    ui.input.focus(&ui.scene, Some(node));
    hidden.set(true);
    ui.prepare_frame();
    assert_eq!(view.find("one"), Some(node));
    assert!(ui.input.focused().is_none());
    assert!(ui.scene.borrow().visible_bounds(node).is_none());
    near(bounds(&ui, &view, "two").y, 0.);
    hidden.set(false);
    ui.prepare_frame();
    near(bounds(&ui, &view, "two").y, 25.);
    let mut style = ui.scene.borrow().style(node);
    style.layout_options = Some(std::sync::Arc::new(zgx::layout::LayoutOptions {
        visible: Some(false),
        ..Default::default()
    }));
    ui.scene.borrow_mut().set_style(node, style);
    ui.prepare_frame();
    near(bounds(&ui, &view, "two").y, 25.);
    assert!(ui.scene.borrow().visible_bounds(node).is_none());
}

#[test]
fn percentage_padding_consumers_use_containing_width() {
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        column().w(300.).child(
            div()
                .id("padded")
                .w(100.)
                .p_percent(10.)
                .child(div().size(10., 20.)),
        ),
    );
    ui.prepare_frame();
    let scene = ui.scene.borrow();
    let id = view.find("padded").unwrap();
    near(scene.padding(id).left, 30.);
    near(scene.padding(id).top, 30.);
    near(scene.bounds(id).height, 80.);
}

#[test]
fn fluent_pixel_overrides_clear_percentage_and_reverse_options() {
    let mut ui = Ui::new(500., 300.);
    let view = ui.mount(
        row()
            .w(300.)
            .flex_row_reverse()
            .flex_row()
            .gap_x(100.)
            .gap(10.)
            .child(
                div()
                    .id("first")
                    .w(60.)
                    .min_w_percent(80.)
                    .min_w(20.)
                    .p_percent(10.)
                    .p(5.)
                    .h(30.),
            )
            .child(div().id("second").size(50., 30.)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "first").x, 0.);
    near(bounds(&ui, &view, "first").width, 60.);
    near(bounds(&ui, &view, "second").x, 70.);
    near(
        ui.scene.borrow().padding(view.find("first").unwrap()).left,
        5.,
    );
}

#[test]
fn evenly_spaced_ordinary_and_wrapped_rows_agree() {
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        column().children([
            row()
                .id("ordinary")
                .w(300.)
                .justify_evenly()
                .children((0..2).map(|i| div().id(format!("a{i}")).size(60., 20.))),
            row()
                .id("advanced")
                .w(300.)
                .flex_wrap()
                .justify_evenly()
                .children((0..2).map(|i| div().id(format!("b{i}")).size(60., 20.))),
        ]),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "a0").x, 60.);
    near(bounds(&ui, &view, "a1").x, 180.);
    near(bounds(&ui, &view, "b0").x, 60.);
    near(bounds(&ui, &view, "b1").x, 180.);
    ui.scene.borrow_mut().flush();
    ui.prepare_frame();
    assert_eq!(ui.scene.borrow_mut().flush().layout_nodes, 0);
}

#[test]
fn scroll_content_keeps_grid_layout_across_viewport_resize() {
    let mut ui = Ui::new(400., 300.);
    let offset = ui.signal(0.);
    let view = ui.mount(
        scroll(offset)
            .size(220., 70.)
            .grid()
            .grid_cols(2)
            .gap_x(20.)
            .gap_y(10.)
            .children((0..6).map(|i| div().id(format!("cell{i}")).w_full().h(30.))),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "cell0").width, 100.);
    near(bounds(&ui, &view, "cell1").x, 120.);
    near(bounds(&ui, &view, "cell4").y, 80.);
    let mut style = ui.scene.borrow().style(view.node());
    style.width = Some(320.);
    ui.scene.borrow_mut().set_style(view.node(), style);
    ui.prepare_frame();
    near(bounds(&ui, &view, "cell0").width, 150.);
    near(bounds(&ui, &view, "cell1").x, 170.);
}

#[test]
fn axis_overflow_clips_paint_hits_and_visibility_consistently() {
    let mut ui = Ui::new(300., 200.);
    let view = ui.mount(
        div().size(100., 100.).overflow_x_hidden().child(
            div()
                .id("wide")
                .size(200., 150.)
                .shrink_0()
                .bg(zgx::scene::Color(255, 0, 0, 255)),
        ),
    );
    ui.prepare_frame();
    let id = view.find("wide").unwrap();
    let scene = ui.scene.borrow();
    assert_eq!(
        scene.visible_bounds(id),
        Some(Rect::new(0., 0., 100., 150.))
    );
    assert!(scene.hit_test_all(50., 120.).contains(&id));
    assert!(!scene.hit_test_all(120., 50.).contains(&id));
    let paint = scene.paint_items().find(|p| p.id == id).unwrap();
    assert_eq!(paint.clip, Some(Rect::new(0., 0., 100., 200.)));
}

#[test]
fn intrinsic_overlay_preserves_stacked_child_size_with_advanced_properties() {
    let mut scene = zgx::scene::Scene::new(400., 300.);
    let parent = scene.append(
        scene.root(),
        zgx::scene::NodeKind::Container(zgx::scene::Layout::Overlay),
        Default::default(),
    );
    let child = scene.append(
        parent,
        zgx::scene::NodeKind::Container(zgx::scene::Layout::Column),
        zgx::scene::Style {
            width: Some(120.),
            height: Some(40.),
            layout_options: Some(std::sync::Arc::new(zgx::layout::LayoutOptions {
                align_self: Some(Align::Center),
                ..Default::default()
            })),
            ..Default::default()
        },
    );
    scene.flush();
    near(scene.bounds(parent).width, 120.);
    near(scene.bounds(parent).height, 40.);
    near(scene.bounds(child).width, 120.);
}

#[test]
fn baseline_alignment_uses_retained_taffy_baselines() {
    let mut ui = Ui::new(300., 200.);
    let view = ui.mount(
        row()
            .w(200.)
            .items_baseline()
            .child(div().id("short").size(50., 20.))
            .child(div().id("tall").size(50., 40.)),
    );
    ui.prepare_frame();
    near(bounds(&ui, &view, "short").y, 20.);
    near(bounds(&ui, &view, "tall").y, 0.);
}

#[test]
fn nested_percentage_padding_uses_parent_content_box_during_intrinsic_measurement() {
    let mut ui = Ui::new(500., 300.);
    let view = ui.mount(
        column().w(300.).p(20.).child(
            div()
                .id("padded")
                .w(100.)
                .p_percent(10.)
                .child(div().size(10., 20.)),
        ),
    );
    ui.prepare_frame();
    let id = view.find("padded").unwrap();
    near(ui.scene.borrow().padding(id).top, 26.);
    near(bounds(&ui, &view, "padded").height, 72.);
}

#[test]
fn unchanged_extended_options_share_storage_across_dimension_updates() {
    let mut ui = Ui::new(500., 300.);
    let width = ui.signal(200.);
    let read = width.clone();
    let view = ui.mount(
        row()
            .flex_wrap()
            .gap_x(8.)
            .reactive_style(move || zgx::style::Styles::new().w(read.get()))
            .child(div().size(50., 20.)),
    );
    ui.prepare_frame();
    let before = ui.scene.borrow().style(view.node()).layout_options.unwrap();
    width.set(300.);
    ui.prepare_frame();
    let after = ui.scene.borrow().style(view.node()).layout_options.unwrap();
    assert!(std::sync::Arc::ptr_eq(&before, &after));
    near(ui.scene.borrow().bounds(view.node()).width, 300.);
}
/// A flex-basis probe measures the panel at zero width after its real layout,
/// leaving the header holding the probe's result. Arranging the panel's real
/// layout must place the header with the result that layout used.
#[test]
fn percent_children_keep_their_layout_after_a_flex_basis_probe() {
    let mut ui = Ui::new(1280., 780.);
    let body = switch(
        || 1,
        |_, cx| {
            let offset = cx.state(0_f32);
            scroll(offset).w_full().h_full()
        },
    )
    .w_full()
    .grow()
    .min_h(0.);
    let panel = column()
        .grow()
        .flex_basis(0.)
        .min_w(0.)
        .h_full()
        .child(div().id("header").w_full().h(40.))
        .child(body);
    let view = ui.mount(
        row().w_full().h_full().child(
            column()
                .grow()
                .min_w(0.)
                .h_full()
                .child(row().w_full().grow().min_h(0.).child(panel)),
        ),
    );
    ui.try_prepare_frame().unwrap();
    near(bounds(&ui, &view, "header").width, 1280.);
}

/// Any span or start the options accept lays out: one past what grid lines
/// can number (a span of 32768, or a start of 32767 spanning two) panicked
/// in taffy's line arithmetic. Lines go as far as Firefox's (±10,000).
#[test]
fn an_accepted_grid_span_does_not_panic_in_layout() {
    use std::sync::Arc;
    use zgx::{
        layout::{Display, LayoutOptions},
        scene::{Color, Layout, NodeKind, Scene, Style},
    };
    let placements = [
        (None, Some(32768)),
        (Some(32767), Some(2)),
        (Some(i16::MIN), Some(u16::MAX)),
        (Some(i16::MAX), None),
    ];
    for (column_start, column_span) in placements {
        let mut scene = Scene::new(320., 240.);
        let grid = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Row),
            Style {
                width: Some(200.),
                height: Some(100.),
                layout_options: Some(Arc::new(LayoutOptions {
                    display: Some(Display::Grid),
                    columns: Some(2),
                    rows: Some(1),
                    ..Default::default()
                })),
                ..Default::default()
            },
        );
        let cell = scene.append(
            grid,
            NodeKind::Rect(Color(1, 2, 3, 255)),
            Style {
                width: Some(10.),
                height: Some(10.),
                layout_options: Some(Arc::new(LayoutOptions {
                    column_start,
                    column_span,
                    ..Default::default()
                })),
                ..Default::default()
            },
        );
        scene.flush();
        let bounds = scene.bounds(cell);
        assert!(
            bounds.x.is_finite() && bounds.width == 10.,
            "{column_start:?} {column_span:?}: {bounds:?}"
        );
    }
}
/// A set basis is an item's size along its parent's axis before growing
/// or shrinking, over its width (or height in a column), as CSS's
/// `flex-basis` is; its size across stays its own.
#[test]
fn a_set_basis_wins_over_the_size_along_the_axis() {
    let mut ui = Ui::new(500., 400.);
    let view = ui.mount(
        column()
            .w(400.)
            .items_start()
            .child(
                row()
                    .items_start()
                    .child(
                        div()
                            .id("row")
                            .w(200.)
                            .h(30.)
                            .flex_basis(80.)
                            .child(div().w(50.).h(10.)),
                    )
                    .child(div().id("next").w(20.).h(10.)),
            )
            .child(
                column().h(300.).child(
                    div()
                        .id("column")
                        .w(60.)
                        .h(200.)
                        .flex_basis(40.)
                        .child(div().w(10.).h(5.)),
                ),
            ),
    );
    ui.prepare_frame();
    let row = bounds(&ui, &view, "row");
    near(row.width, 80.);
    near(row.height, 30.);
    near(bounds(&ui, &view, "next").x, 80.);
    let column = bounds(&ui, &view, "column");
    near(column.height, 40.);
    near(column.width, 60.);
}

#[test]
fn a_flex_basis_holds_its_padding_and_border_and_shrinking_weighs_content() {
    // A line with a basis set is taffy's. CSS floors a flex base size at
    // the padding and border (box-sizing: border-box) and weighs a shrink
    // factor by the content's part. Chrome's numbers.
    let mut ui = Ui::new(400., 600.);
    let zero = || div().flex_basis(Length::Px(0.)).flex_grow(1.);
    let view = ui.mount(
        column()
            .items_start()
            .child(
                row()
                    .w(300.)
                    .child(zero().id("b1").border(10.))
                    .child(zero().id("b2").h(10.)),
            )
            .child(
                row()
                    .w(300.)
                    .child(zero().id("p1").pl(50.).h(10.))
                    .child(zero().id("p2").h(10.)),
            )
            .child(
                row()
                    .w(100.)
                    .child(div().id("s1").flex_basis(Length::Px(100.)).p(40.))
                    .child(div().id("s2").flex_basis(Length::Px(100.)).h(10.)),
            ),
    );
    ui.prepare_frame();
    for (id, chrome) in [
        ("b1", 160.),
        ("b2", 140.),
        ("p1", 175.),
        ("p2", 125.),
        ("s1", 83.33),
        ("s2", 16.67),
    ] {
        let width = bounds(&ui, &view, id).width;
        assert!(
            (width - chrome).abs() < 0.01,
            "{id}: {width} != Chrome's {chrome}"
        );
    }
    // A grid item set smaller than its padding gives its row its padding.
    let mut ui = Ui::new(400., 300.);
    let view = ui.mount(
        div()
            .grid()
            .id("g")
            .w(300.)
            .grid_template_columns("100 1fr".parse().unwrap())
            .items_start()
            .child(div().id("a").w(2.).h(2.).p(10.))
            .child(div().id("b").h(10.)),
    );
    ui.prepare_frame();
    let a = bounds(&ui, &view, "a");
    assert_eq!((a.width, a.height), (20., 20.));
    assert_eq!(bounds(&ui, &view, "g").height, 20.);
}

#[test]
fn an_absolute_box_without_insets_lies_where_it_would_alone() {
    // CSS's static position: as the sole item of its parent, placed by the
    // parent's `justify` and its own or the parent's alignment across.
    let mut ui = Ui::new(400., 400.);
    let size = ui.signal(10_f32);
    let grown = size.clone();
    let view = ui.mount(
        column()
            .w(400.)
            .items_start()
            .child(
                row()
                    .w(200.)
                    .h(100.)
                    .justify_center()
                    .items_center()
                    .child(div().id("centred").absolute().size(10., 10.))
                    .child(div().size(10., 10.)),
            )
            .child(
                column().w(200.).h(100.).justify_end().child(
                    div()
                        .id("end")
                        .absolute()
                        .size(10., 10.)
                        .align_self(Align::End),
                ),
            )
            .child(
                overlay()
                    .w(200.)
                    .h(100.)
                    .items_center()
                    .justify_end()
                    .child(div().id("overlaid").absolute().size(10., 10.)),
            )
            .child(
                row().w(200.).h(100.).items_center().child(
                    column().id("growing").absolute().w(10.).child(
                        div()
                            .w(10.)
                            .reactive_style(move || zgx::style::Styles::new().h(grown.get())),
                    ),
                ),
            ),
    );
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "centred"), Rect::new(95., 45., 10., 10.));
    assert_eq!(bounds(&ui, &view, "end"), Rect::new(190., 190., 10., 10.));
    assert_eq!(
        bounds(&ui, &view, "overlaid"),
        Rect::new(95., 290., 10., 10.)
    );
    assert_eq!(bounds(&ui, &view, "growing").y, 345.);
    // What it holds grows it, and so moves it: placed again, still centred.
    size.set(50.);
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "growing").y, 325.);
}

#[test]
fn an_absolute_box_moves_to_its_static_place_as_alignments_come() {
    // The line's alignment, and the box's own, given after the box came.
    let mut ui = Ui::new(400., 400.);
    let centred = ui.signal(false);
    let ends = ui.signal(false);
    let (line, own) = (centred.clone(), ends.clone());
    let view =
        ui.mount(
            column()
                .w(400.)
                .items_start()
                .child(
                    row()
                        .w(200.)
                        .h(100.)
                        .reactive_style(move || match line.get() {
                            true => zgx::style::Styles::new().justify_center().items_center(),
                            false => zgx::style::Styles::new(),
                        })
                        .child(div().id("line").absolute().size(10., 10.)),
                )
                .child(column().w(200.).h(100.).child(
                    div().id("own").absolute().size(10., 10.).reactive_style(
                        move || match own.get() {
                            true => zgx::style::Styles::new().align_self(Align::End),
                            false => zgx::style::Styles::new(),
                        },
                    ),
                )),
        );
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "line"), Rect::new(0., 0., 10., 10.));
    assert_eq!(bounds(&ui, &view, "own"), Rect::new(0., 100., 10., 10.));
    centred.set(true);
    ends.set(true);
    ui.prepare_frame();
    assert_eq!(bounds(&ui, &view, "line"), Rect::new(95., 45., 10., 10.));
    assert_eq!(bounds(&ui, &view, "own"), Rect::new(190., 100., 10., 10.));
}

/// Flexible lengths resolve as CSS's (css-flexbox 9.7), as Chrome lays these
/// rows out: from each item's base before its own limits, an item that
/// meets one frozen there and the room shared again, and flex factors that
/// sum to less than one sharing out only that much of it.
#[test]
fn flexible_lengths_resolve_as_css_does() {
    let mut ui = Ui::new(400., 900.);
    let line = |w: f32, kids: Vec<View>| row().w(w).h(40.).children(kids);
    let grows = |id: &'static str, g: f32| div().id(id).flex_grow(g);
    let view = ui.mount(
        column()
            .items_start()
            // Factors summing to 0.5 share out half the free 260.
            .child(line(
                300.,
                vec![grows("f1", 0.2).w(20.), grows("f2", 0.3).w(20.)],
            ))
            // Grown to 150 each, the first is raised to its 200 and frozen.
            .child(line(
                300.,
                vec![grows("m1", 1.).min_w(200.), grows("m2", 1.)],
            ))
            .child(line(
                300.,
                vec![
                    grows("n1", 1.).min_w(120.),
                    grows("n2", 1.).min_w(130.),
                    grows("n3", 2.),
                ],
            ))
            .child(line(
                300.,
                vec![
                    grows("x1", 1.).max_w(40.),
                    grows("x2", 1.).min_w(200.),
                    grows("x3", 1.),
                ],
            ))
            // A base of 50 under a 100 minimum still grows from 50.
            .child(line(
                300.,
                vec![grows("w1", 1.).w(50.).min_w(100.), grows("w2", 1.).w(50.)],
            ))
            .child(line(
                300.,
                vec![grows("w3", 1.).w(150.).max_w(100.), grows("w4", 1.).w(50.)],
            ))
            // Shrink factors summing to 0.5 take half the overflow.
            .child(line(
                200.,
                vec![
                    div().id("s1").w(150.).flex_shrink(0.25),
                    div().id("s2").w(150.).flex_shrink(0.25),
                ],
            ))
            // A 300 base held to 150 shrinks from 300, by its basis.
            .child(line(
                200.,
                vec![div().id("s3").w(300.).max_w(150.), div().id("s4").w(150.)],
            ))
            .child(
                column()
                    .w(100.)
                    .h(300.)
                    .child(grows("c1", 1.).min_h(200.))
                    .child(grows("c2", 1.)),
            ),
    );
    ui.prepare_frame();
    let width = |id: &str| bounds(&ui, &view, id).width;
    for (id, chrome) in [
        ("f1", 72.),
        ("f2", 98.),
        ("m1", 200.),
        ("m2", 100.),
        ("n1", 120.),
        ("n2", 130.),
        ("n3", 50.),
        ("x1", 40.),
        ("x2", 200.),
        ("x3", 60.),
        ("w1", 150.),
        ("w2", 150.),
        ("w3", 100.),
        ("w4", 200.),
        ("s1", 125.),
        ("s2", 125.),
        ("s3", 133.33),
        ("s4", 66.67),
    ] {
        assert!(
            (width(id) - chrome).abs() < 0.01,
            "{id}: {} != Chrome's {chrome}",
            width(id)
        );
    }
    near(bounds(&ui, &view, "c1").height, 200.);
    near(bounds(&ui, &view, "c2").height, 100.);
}

#[test]
fn flexible_lengths_resolve_as_css_does_as_limits_and_factors_come() {
    // `flexible_lengths_resolve_as_css_does`'s factors under one and base
    // under its own minimum, given after the line was laid out.
    let mut ui = Ui::new(400., 300.);
    let given = ui.signal(false);
    let styled = |id: &'static str, then: fn() -> zgx::style::Styles| {
        let given = given.clone();
        div()
            .id(id)
            .w(20.)
            .flex_grow(1.)
            .reactive_style(move || match given.get() {
                true => then(),
                false => zgx::style::Styles::new(),
            })
    };
    let view = ui.mount(
        column()
            .items_start()
            .child(
                row()
                    .w(300.)
                    .h(40.)
                    .child(styled("f1", || zgx::style::Styles::new().flex_grow(0.2)))
                    .child(styled("f2", || zgx::style::Styles::new().flex_grow(0.3))),
            )
            .child(
                row()
                    .w(300.)
                    .h(40.)
                    .child(styled("w1", || {
                        zgx::style::Styles::new().w(50.).min_w(100.)
                    }))
                    .child(styled("w2", || zgx::style::Styles::new().w(50.))),
            ),
    );
    ui.prepare_frame();
    let width = |id: &str| bounds(&ui, &view, id).width;
    for id in ["f1", "f2", "w1", "w2"] {
        near(width(id), 150.);
    }
    given.set(true);
    ui.prepare_frame();
    for (id, chrome) in [("f1", 72.), ("f2", 98.), ("w1", 150.), ("w2", 150.)] {
        assert!(
            (width(id) - chrome).abs() < 0.01,
            "{id}: {} != Chrome's {chrome}",
            width(id)
        );
    }
}

#[test]
fn a_shrinking_child_is_weighed_by_its_content_not_its_padding_or_border() {
    // CSS scales a shrink factor by the inner flex base size: padding and
    // border take no part. Chrome's numbers.
    let mut ui = Ui::new(400., 600.);
    let other = |id: &'static str| div().id(id).w(100.).h(10.);
    let view = ui.mount(
        column()
            .items_start()
            .child(
                row()
                    .w(100.)
                    .child(div().id("p").w(100.).p(40.))
                    .child(other("p2")),
            )
            .child(
                row()
                    .w(100.)
                    .child(div().id("b").w(100.).border(10.))
                    .child(other("b2")),
            )
            .child(
                column()
                    .w(50.)
                    .h(100.)
                    .child(div().id("c").h(100.).pt(30.).pb(30.))
                    .child(div().id("c2").h(100.)),
            ),
    );
    ui.prepare_frame();
    for (id, chrome) in [("p", 83.33), ("p2", 16.67), ("b", 55.56), ("b2", 44.44)] {
        let width = bounds(&ui, &view, id).width;
        assert!(
            (width - chrome).abs() < 0.01,
            "{id}: {width} != Chrome's {chrome}"
        );
    }
    near(bounds(&ui, &view, "c").height, 71.43);
    near(bounds(&ui, &view, "c2").height, 28.57);
}

#[test]
fn padding_and_a_border_given_later_leave_a_shrinking_childs_weight_to_its_content() {
    // `a_shrinking_child_is_weighed_by_its_content_not_its_padding_or_border`,
    // with the padding and the border given after the line came (each
    // 20 across, short of holding the child at its floor).
    let mut ui = Ui::new(400., 600.);
    let given = ui.signal(false);
    let (pad, edge) = (given.clone(), given.clone());
    let other = |id: &'static str| div().id(id).w(100.).h(10.);
    let view = ui.mount(
        column()
            .items_start()
            .child(
                row()
                    .w(100.)
                    .child(
                        div()
                            .id("p")
                            .w(100.)
                            .reactive_style(move || match pad.get() {
                                true => zgx::style::Styles::new().p(10.),
                                false => zgx::style::Styles::new(),
                            }),
                    )
                    .child(other("p2")),
            )
            .child(
                row()
                    .w(100.)
                    .child(div().id("b").w(100.).reactive_style(move || {
                        match edge.get() {
                            true => zgx::style::Styles::new()
                                .border(10.)
                                .border_color(zgx::style::rgb(0xff0000)),
                            false => zgx::style::Styles::new(),
                        }
                    }))
                    .child(other("b2")),
            ),
    );
    ui.prepare_frame();
    for id in ["p", "p2", "b", "b2"] {
        near(bounds(&ui, &view, id).width, 50.);
    }
    given.set(true);
    ui.prepare_frame();
    for (id, chrome) in [("p", 55.56), ("p2", 44.44), ("b", 55.56), ("b2", 44.44)] {
        let width = bounds(&ui, &view, id).width;
        assert!(
            (width - chrome).abs() < 0.01,
            "{id}: {width} != Chrome's {chrome}"
        );
    }
}
