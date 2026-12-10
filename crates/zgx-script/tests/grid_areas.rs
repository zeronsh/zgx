//! Grid areas, named lines and dense flow as scripts write them.
mod common;

use common::Harness;
use zgx::scene::Rect;
use zgx_script::{ScriptHost, testing::TestApp};

fn rect(h: &mut Harness, id: &str) -> Rect {
    h.frames(1);
    let node = h.find(id).unwrap();
    h.ui.scene.borrow().bounds(node)
}

#[test]
fn areas_and_lines_place_items() {
    let mut h = Harness::inline(
        r##"return ui.div { grid = true, w = 300, h = 200,
            cols = "[left] 100 [right] 1fr", rows = "20 1fr",
            areas = { "head head", "side main" },
            ui.div { id = "main", area = "main" },
            ui.div { id = "head", area = "head" },
            ui.div { id = "side", grid_column = "left / right", grid_row = 2 },
        }"##,
    );
    assert_eq!(rect(&mut h, "head"), Rect::new(0., 0., 300., 20.));
    assert_eq!(rect(&mut h, "main"), Rect::new(100., 20., 200., 180.));
    assert_eq!(rect(&mut h, "side"), Rect::new(0., 20., 100., 180.));
    assert_eq!(h.error(), None);
}

#[test]
fn dense_flow_fills_a_hole() {
    let mut h = Harness::inline(
        r##"return ui.div { grid = true, w = 300, cols = 3, flow = "dense",
            ui.div { h = 10, col_span = 2 },
            ui.div { h = 10, col_span = 2 },
            ui.div { id = "c", h = 10 },
        }"##,
    );
    let c = rect(&mut h, "c");
    assert_eq!((c.x, c.y), (200., 0.));
}

#[test]
fn what_css_rejects_stops_the_script_saying_why() {
    for (code, says) in [
        (
            r#"return ui.div { grid = true, areas = { "a b", "b a" } }"#,
            "isn't a rectangle",
        ),
        (
            r#"return ui.div { grid_column = "span 1 / span 2" }"#,
            "both ends can't span",
        ),
        (r#"return ui.div { flow = "sideways" }"#, "a grid's flow"),
    ] {
        let error = TestApp::try_new(|runtime| ScriptHost::inline(runtime, "app", code))
            .err()
            .expect("an error");
        assert!(error.contains(says), "{error}");
    }
}

#[test]
fn justify_items_and_self_place_items_along_their_areas() {
    let mut h = Harness::inline(
        r##"return ui.div { grid = true, w = 300, cols = 3, justify_items = "center",
            ui.div { id = "a", w = 40, h = 10 },
            ui.div { id = "b", w = 40, h = 10, justify_self = "end" },
            ui.div { id = "c", h = 10, justify_self = "stretch" },
        }"##,
    );
    assert_eq!(rect(&mut h, "a"), Rect::new(30., 0., 40., 10.));
    assert_eq!(rect(&mut h, "b"), Rect::new(160., 0., 40., 10.));
    assert_eq!(rect(&mut h, "c"), Rect::new(200., 0., 100., 10.));
    assert_eq!(h.error(), None);
}

#[test]
fn place_shorthands_align_both_ways_at_once() {
    let mut h = Harness::inline(
        r##"return ui.column { w = 400, h = 400, items = "start",
            ui.div { grid = true, w = 200, h = 100, cols = "100 100", rows = "100",
                place_items = "center",
                ui.div { id = "a", w = 10, h = 10 },
                ui.div { id = "b", w = 10, h = 10, place_self = "start end" },
            },
            ui.div { grid = true, w = 200, h = 100, cols = "100 100", rows = "100",
                place_items = "end start",
                ui.div { id = "c", w = 10, h = 10 },
            },
            ui.div { grid = true, w = 200, h = 200, cols = "40 40", rows = "40 40",
                place_content = "center",
                ui.div { id = "d" },
            },
        }"##,
    );
    // Centred in its cell both ways; the second at the cell's top right.
    assert_eq!(rect(&mut h, "a"), Rect::new(45., 45., 10., 10.));
    assert_eq!(rect(&mut h, "b"), Rect::new(190., 0., 10., 10.));
    // At the bottom (across lines), at the start along one.
    assert_eq!(rect(&mut h, "c"), Rect::new(0., 190., 10., 10.));
    // The 80 by 80 of tracks in the middle of 200 by 200.
    assert_eq!(rect(&mut h, "d"), Rect::new(60., 260., 40., 40.));
    assert_eq!(h.error(), None);
}
