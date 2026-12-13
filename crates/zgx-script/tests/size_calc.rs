//! Size math as scripts write it: `w = "calc(100% - 24px)"`.
mod common;

use common::Harness;
use zgx_script::{ScriptHost, testing::TestApp};

fn width(h: &mut Harness, id: &str) -> f32 {
    h.frames(2);
    let node = h.find(id).unwrap();
    h.ui.scene.borrow().bounds(node).width
}

#[test]
fn w_takes_size_math_and_follows_a_state() {
    let mut h = Harness::inline(
        r##"local gutter = ui.state("gutter", 24)
        ui.command { id = "wider", run = function() gutter:set(48) end }
        return ui.column { w = 300, h = 200,
            ui.div { id = "a", h = 10, w = "calc(100% - 24px)" },
            ui.div { id = "b", h = 10, w = function()
                return "calc(100% - " .. gutter:get() .. "px)"
            end },
            ui.div { id = "c", h = 10, w = 1000, max_w = "min(50%, 400px)" },
            ui.div { id = "d", h = 10, w = 10, min_w = "clamp(10px, 20%, 40px)" },
        }"##,
    );
    assert_eq!(width(&mut h, "a"), 276.);
    assert_eq!(width(&mut h, "b"), 276.);
    assert_eq!(width(&mut h, "c"), 150.);
    assert_eq!(width(&mut h, "d"), 40.);
    assert!(h.host.run_command("wider"));
    assert_eq!(width(&mut h, "b"), 252.);
    assert_eq!(h.error(), None);
}

#[test]
fn a_state_holds_size_math_and_plain_lengths_alike() {
    let mut h = Harness::inline(
        r##"local size = ui.state("size", "calc(100% - 24px)")
        ui.command { id = "points", run = function() size:set(40) end }
        ui.command { id = "again", run = function() size:set("min(50%, 100px)") end }
        return ui.column { w = 300, h = 200, ui.div { id = "a", h = 10, w = size } }"##,
    );
    assert_eq!(width(&mut h, "a"), 276.);
    assert!(h.host.run_command("points"));
    assert_eq!(width(&mut h, "a"), 40.);
    assert!(h.host.run_command("again"));
    assert_eq!(width(&mut h, "a"), 100.);
    assert_eq!(h.error(), None);
}

#[test]
fn what_is_not_a_length_says_why() {
    for (code, says) in [
        (
            r#"return ui.div { w = "calc(10px * 20px)" }"#,
            "one must be a plain number",
        ),
        (r#"return ui.div { p = "calc(100% - 4px)" }"#, "size w, h"),
    ] {
        let error = TestApp::try_new(|runtime| ScriptHost::inline(runtime, "app", code))
            .err()
            .expect("an error");
        assert!(error.contains(says), "{error}");
    }
}

/// `box_sizing = "content-box"`: `w` and `h` measure the content, padding
/// outside them.
#[test]
fn a_content_box_puts_its_padding_outside_its_width() {
    let mut h = Harness::inline(
        r##"local wide = ui.state("wide", 100)
        ui.command { id = "wider", run = function() wide:set(150) end }
        return ui.column { w = 300,
            ui.div { id = "content", box_sizing = "content-box", w = wide, h = 10, p = 10 },
            ui.div { id = "border", box_sizing = "border-box", w = 100, h = 10, p = 10 },
        }"##,
    );
    assert_eq!(width(&mut h, "content"), 120.);
    assert_eq!(width(&mut h, "border"), 100.);
    // Styled again, its padding is added once.
    assert!(h.host.run_command("wider"));
    assert_eq!(width(&mut h, "content"), 170.);
    assert_eq!(h.error(), None);
}

/// `basis = "max-content"`, `"min-content"` and `"fit-content"` start a flex
/// item from that size of its content, as Chrome's `flex-basis` keywords:
/// a wrapping row of 30, 40 and 50 wide chips is 120 at most, 50 at least.
#[test]
fn a_sized_basis_starts_from_that_size_of_its_content() {
    let mut h = Harness::inline(
        r##"local function chips(id, basis)
            return ui.row { id = id, w = 100, flex_wrap = true, shrink = 0, basis = basis,
                ui.div { w = 30, h = 10, shrink = 0 },
                ui.div { w = 40, h = 10, shrink = 0 },
                ui.div { w = 50, h = 10, shrink = 0 },
            }
        end
        return ui.column { items = "start",
            ui.row { w = 300, chips("max", "max-content") },
            ui.row { w = 300, chips("min", "min-content") },
            ui.row { w = 80, chips("fit", "fit-content") },
        }"##,
    );
    assert_eq!(width(&mut h, "max"), 120.);
    assert_eq!(width(&mut h, "min"), 50.);
    assert_eq!(width(&mut h, "fit"), 80.);
    assert_eq!(h.error(), None);
}

/// `basis = "content"` starts a flex item from its content's size, not its
/// `w` (CSS `flex-basis: content`), and a state can switch it back.
#[test]
fn a_content_basis_passes_over_the_width() {
    let mut h = Harness::inline(
        r##"local basis = ui.state("basis", "content")
        ui.command { id = "auto", run = function() basis:set("auto") end }
        return ui.row { w = 400,
            ui.div { id = "a", w = 200, basis = "content", ui.div { w = 50, h = 10 } },
            ui.div { id = "b", w = 200, basis = basis, ui.div { w = 50, h = 10 } },
        }"##,
    );
    assert_eq!(width(&mut h, "a"), 50.);
    assert_eq!(width(&mut h, "b"), 50.);
    assert!(h.host.run_command("auto"));
    assert_eq!(width(&mut h, "b"), 200.);
    assert_eq!(h.error(), None);
}
