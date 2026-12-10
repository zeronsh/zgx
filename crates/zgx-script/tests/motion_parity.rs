//! Motion against Chrome's: `anime.animate` and `ui.tween` sampled every
//! 50 ms of 60 Hz frames, beside the same animations' computed styles in
//! Chrome (scripts/parity/motion.html prints `motion_parity.json`).
mod common;

use common::Harness;
use serde_json::Value;
use zgx::scene::{Color, NodeKind};

const EASES: [&str; 9] = [
    "ease",
    "ease-in",
    "ease-out",
    "ease-in-out",
    "linear",
    "cubic-bezier(0.34, 1.56, 0.64, 1)",
    "steps(4)",
    "steps(4, jump-start)",
    "linear(0, 0.25, 1)",
];

fn chrome() -> Value {
    serde_json::from_str(include_str!("motion_parity.json")).unwrap()
}

/// Mounts `code`, clicks its `go` button and gives the 21 samples `read`
/// takes, the first on the frame after the click (which renders the start)
/// and one every three frames (50 ms) after.
fn samples(code: &str, mut read: impl FnMut(&mut Harness) -> Vec<f64>) -> Vec<Vec<f64>> {
    let mut h = Harness::inline(code);
    assert_eq!(h.error(), None);
    h.frames(2);
    h.click("go");
    h.frame();
    (0..=20)
        .map(|step| {
            if step > 0 {
                h.frames(3);
            }
            read(&mut h)
        })
        .collect()
}

fn fill(h: &mut Harness, id: &str) -> [f64; 4] {
    let node = h.find(id).unwrap();
    let Color(r, g, b, a) = match h.ui.scene.borrow().kind(node) {
        NodeKind::Panel { quad, .. } | NodeKind::Quad(quad) => quad.fill,
        NodeKind::Rect(c) => *c,
        // Not drawn: transparent.
        _ => Color(0, 0, 0, 0),
    };
    [r, g, b, a].map(f64::from)
}

/// A Chrome sample as numbers: colours spread into their four channels.
fn flat(row: &Value) -> Vec<f64> {
    let mut out = Vec::new();
    for v in row.as_array().unwrap() {
        match v {
            Value::Array(c) => out.extend(c.iter().map(|c| c.as_f64().unwrap())),
            v => out.push(v.as_f64().unwrap()),
        }
    }
    out
}

/// Each sample within `tolerance` (one per number) of Chrome's.
fn agree(what: &str, ours: &[Vec<f64>], chrome: &Value, names: &[&str], tolerance: &[f64]) {
    for (step, (ours, theirs)) in ours.iter().zip(chrome.as_array().unwrap()).enumerate() {
        let theirs = flat(theirs);
        assert_eq!(ours.len(), theirs.len());
        for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
            assert!(
                (a - b).abs() <= tolerance[i],
                "{what}: {} at {} ms is {a}, Chrome's {b}",
                names[i],
                step * 50
            );
        }
    }
}

const NAMES: [&str; 13] = [
    "opacity", "x", "scale", "rotate", "bg r", "bg g", "bg b", "bg a", "width", "wash r", "wash g",
    "wash b", "wash a",
];
/// Opacity, x, scale and rotate as f32 carries them; colours to the byte
/// (a channel half way between two rounds either way); width to Chrome's
/// layout unit of 1/64 px.
const TOLERANCE: [f64; 13] = [
    1e-4,
    2e-3,
    1e-4,
    1e-3,
    1.,
    1.,
    1.,
    1.,
    1. / 64. + 1e-3,
    1.,
    1.,
    1.,
    1.,
];

fn read_all(h: &mut Harness) -> Vec<f64> {
    let b = h.find("b").unwrap();
    let (x, local) = {
        let scene = h.ui.scene.borrow();
        (scene.transform(b).x, scene.local_transform(b))
    };
    let mut row = vec![
        h.opacity("b") as f64,
        x as f64,
        local.scale.0 as f64,
        local.rotate.to_degrees() as f64,
    ];
    row.extend(fill(h, "b"));
    row.push(h.bounds("b").width as f64);
    row.extend(fill(h, "c"));
    row
}

#[test]
fn animate_eases_opacity_transforms_colors_and_size_as_chrome() {
    let chrome = chrome();
    for ease in EASES {
        let ours = samples(
            &format!(
                r##"local go = function()
  anime.animate("#b", {{ opacity = {{ 0.2, 1 }}, x = {{ 0, 200 }}, scale = {{ 0.5, 1.5 }}, rotate = {{ 0, 90 }},
    backgroundColor = {{ "#ff0000", "#0000ff" }}, width = {{ 100, 200 }}, duration = 1000, ease = "{ease}" }})
  anime.animate("#c", {{ backgroundColor = {{ "rgba(255, 0, 0, 0)", "#0000ff" }}, duration = 1000, ease = "{ease}" }})
end
return ui.column {{
  ui.button {{ id = "go", w = 10, h = 10, on_click = go }},
  ui.div {{ w = 400, h = 100, ui.div {{ id = "b", w = 100, h = 50, bg = "#ff0000" }} }},
  ui.div {{ id = "c", w = 100, h = 50, bg = "#ff000000" }},
}}"##
            ),
            read_all,
        );
        agree(
            &format!("animate {ease}"),
            &ours,
            &chrome["eases"][ease],
            &NAMES,
            &TOLERANCE,
        );
    }
}

#[test]
fn tween_eases_opacity_transforms_colors_and_size_as_chrome() {
    let chrome = chrome();
    for ease in EASES {
        let ours = samples(
            &format!(
                r##"local s = ui.state("s", 0)
local function t(from, to) return ui.tween(s, {{ from = from, to = to, duration = 1000, ease = "{ease}" }}) end
return ui.column {{
  ui.button {{ id = "go", w = 10, h = 10, on_click = function() s:set(1) end }},
  ui.div {{ w = 400, h = 100, ui.div {{ id = "b", h = 50, opacity = t(0.2, 1), x = t(0, 200), scale = t(0.5, 1.5),
    rotate = t(0, 90), bg = t("#ff0000", "#0000ff"), w = t(100, 200) }} }},
  ui.div {{ id = "c", w = 100, h = 50, bg = t("#ff000000", "#0000ff") }},
}}"##
            ),
            read_all,
        );
        agree(
            &format!("tween {ease}"),
            &ours,
            &chrome["eases"][ease],
            &NAMES,
            &TOLERANCE,
        );
    }
}

/// Keyframes at 0%, 30% and 100%. A keyframe's `ease` in anime eases the
/// segment into it (CSS's eases the segment from it); `ease` for the whole
/// animation eases every segment, as an `@keyframes` rule's timing function
/// does; `playbackEase` eases the whole iteration, as a Web Animation's own
/// easing does.
#[test]
fn keyframes_ease_as_chrome() {
    let chrome = chrome();
    let keys = |a: &str, b: &str| {
        format!(
            r#"["0%"] = {{ opacity = 0.2, x = 0 }}, ["30%"] = {{ opacity = 1, x = 200{a} }}, ["100%"] = {{ opacity = 0.5, x = 50{b} }}"#
        )
    };
    let scenes = [
        (
            "per keyframe",
            keys(r#", ease = "ease-in""#, r#", ease = "ease-out""#),
            r#"ease = "linear""#,
        ),
        ("each segment ease", keys("", ""), r#"ease = "ease""#),
        (
            "whole ease",
            keys("", ""),
            r#"ease = "linear", playbackEase = "ease""#,
        ),
    ];
    for (name, keys, ease) in scenes {
        let ours = samples(
            &format!(
                r##"local go = function()
  anime.animate("#b", {{ keyframes = {{ {keys} }}, duration = 1000, {ease} }})
end
return ui.column {{
  ui.button {{ id = "go", w = 10, h = 10, on_click = go }},
  ui.div {{ w = 400, h = 100, ui.div {{ id = "b", w = 100, h = 50, bg = "#ff0000" }} }},
}}"##
            ),
            |h| vec![h.opacity("b") as f64, h.x("b") as f64],
        );
        agree(
            name,
            &ours,
            &chrome["keyframes"][name],
            &["opacity", "x"],
            &[1e-4, 2e-3],
        );
    }
}

impl Harness {
    fn x(&mut self, id: &str) -> f32 {
        let node = self.find(id).unwrap();
        self.ui.scene.borrow().transform(node).x
    }
}
