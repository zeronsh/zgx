//! A frame's curves (`f:map`, `f:spring`) and arithmetic on them, worked out
//! in Rust as the frame changes rather than by a script function each frame:
//! to the bit what `video.interpolate` and `video.spring` give at every frame.
mod common;
use common::*;
use serde_json::json;

const CURVES: &str = r##"
local video = require("@video")
local runs = ui.shared("test.runs", 0)
local bad = ui.shared("test.bad", 0)
local told = ui.shared("test.told", "")
local names = {}
for name in video.eases do
	table.insert(names, name)
end
table.sort(names)
local function wrong(text)
	bad:set(bad:peek() + 1)
	if told:peek() == "" then
		told:set(text)
	end
end
return video.compositions { video.composition {
	id = "C", w = 20, h = 20, fps = 30, duration = 200,
	render = function()
		local f = video.frame()
		local cases = {}
		local function case(name, native, luau)
			if type(native) ~= "userdata" then
				wrong(`{name}: worked out by a function`)
			end
			table.insert(cases, { name, native, luau })
		end
		local input, output = { 10, 40, 70, 71 }, { -30, 120, 5, 6.5 }
		for _, name in names do
			case(name, f:map(input, output, { ease = name }), function()
				return video.interpolate(f:get(), input, output, { ease = name })
			end)
		end
		local back = video.eases.outBack
		case("an easing function", f:map({ 0, 90 }, { 0, 1 }, { ease = back }), function()
			return video.interpolate(f:get(), { 0, 90 }, { 0, 1 }, { ease = back })
		end)
		case("extended", f:map({ 20, 50 }, { 0, 7 }, { clamp = false }), function()
			return video.interpolate(f:get(), { 20, 50 }, { 0, 7 }, { clamp = false })
		end)
		case("extended left", f:map({ 20, 50 }, { 0, 7 }, { left = "extend" }), function()
			return video.interpolate(f:get(), { 20, 50 }, { 0, 7 }, { left = "extend" })
		end)
		local springs = {
			{ from = 40, to = 0, delay = 4, stiffness = 160, damping = 14 },
			{ to = 200, stiffness = 100, damping = 20 },
			{ to = 200, stiffness = 100, damping = 45, mass = 2, velocity = 3 },
			{ to = 200, stiffness = 200, damping = 6, overshoot = false },
			{ from = -5, to = 9, duration = 40, delay = 7.5 },
			{},
		}
		for i, opts in springs do
			case(`spring {i}`, f:spring(opts), function()
				local o = table.clone(opts)
				o.frame, o.fps = f:get(), 30
				return video.spring(o)
			end)
		end
		local m, s = f:map({ 0, 100 }, { 0, 1 }), f:spring()
		case("arithmetic", (m * 2 + 10 - s / 3) :: any, function()
			local mv = video.interpolate(f:get(), { 0, 100 }, { 0, 1 })
			local sv = video.spring({ frame = f:get(), fps = 30 })
			return mv * 2 + 10 - sv / 3
		end)
		case("a number first, and negated", (100 - -m) :: any, function()
			return 100 - -video.interpolate(f:get(), { 0, 100 }, { 0, 1 })
		end)
		ui.effect(function()
			for _, c in cases do
				local a, b = c[2](), c[3]()
				if a ~= b then
					wrong(`{c[1]} at frame {f:get()}: {a}, not {b}`)
				end
			end
			runs:set(runs:peek() + 1)
		end)
		return ui.div { w = 20, h = 20, opacity = m, x = s }
	end,
} }
"##;

#[test]
fn frame_curves_in_rust_are_the_scripts_to_the_bit() {
    let dir = temp_dir("curves");
    std::fs::write(dir.join("video.luau"), CURVES).unwrap();
    let mut stage = script_stage(&dir, json!({}));
    for frame in 0..200 {
        stage.step_to(frame).unwrap();
    }
    let read = |key: &str| stage.host().shared(key, 0.).signal().get();
    let runs = read("test.runs").as_f64().unwrap_or(0.);
    assert!(runs >= 200., "compared {runs} times");
    assert_eq!(
        read("test.bad").as_f64(),
        Some(0.),
        "{:?}",
        read("test.told")
    );
}
