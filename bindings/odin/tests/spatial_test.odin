// Sound in space: falloff, cone, air and Doppler as numbers, and an
// emitter's update moving its voice's gain and pan as it passes.
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(private = "file")
close :: proc(a, b: f32, e: f32 = 1e-3) -> bool {return abs(a - b) <= e}

@(private = "file")
half: f32 = 0.5

@(test)
spatial_numbers_fall_off_turn_and_shift :: proc(t: ^testing.T) {
	inverse := ui.Falloff{kind = .Inverse, reference = 1, max = 100}
	testing.expect(t, close(ui.falloff_gain(inverse, 0.5), 1))
	testing.expect(t, close(ui.falloff_gain(inverse, 2), 0.5))
	testing.expect(t, close(ui.falloff_gain(inverse, 1000), ui.falloff_gain(inverse, 100)))
	linear := ui.Falloff{kind = .Linear, reference = 0, max = 10}
	testing.expect(t, ui.falloff_gain(linear, 10) < 1e-3)
	// The app's own curve, called with the distance.
	halves := ui.Falloff {
		curve = proc(d: f32, data: rawptr) -> f32 {return (^f32)(data)^ / max(d, 1)},
		data  = &half,
	}
	testing.expect(t, close(ui.falloff_gain(halves, 2), 0.25))

	cone := ui.Cone{inner = 90, outer = 180, outer_gain = 0.2}
	testing.expect(t, close(ui.cone_gain(cone, {0, 0, -1}, {0, 0, -1}), 1))
	testing.expect(t, close(ui.cone_gain(cone, {0, 0, -1}, {0, 0, 1}), 0.2))
	testing.expect(t, ui.air_cutoff(0) == 20_000 && ui.air_cutoff(500) < 20_000)
	// Coming closer, higher; going away, lower.
	testing.expect(t, ui.doppler({10, 0, 0}, {-20, 0, 0}, {}, {}) > 1)
	testing.expect(t, ui.doppler({10, 0, 0}, {20, 0, 0}, {}, {}) < 1)
	testing.expect(t, ui.doppler({10, 0, 0}, {20, 0, 0}, {}, {}, factor = 0) == 1)
	lr := ui.equal_power(0)
	testing.expect(t, close(lr[0], 0.7071) && close(lr[1], 0.7071))
	speakers := [?]f32{-30, 30, 0, -110, 110}
	gains: [5]f32
	ui.vbap(speakers[:], 30, gains[:])
	testing.expect(t, close(gains[1], 1) && close(gains[0], 0))
	testing.expect(t, close(ui.listener_pan({}, {5, 0, 0}), 1))
	testing.expect(t, close(ui.listener_pan({forward = [3]f32{0, 0, 1}}, {5, 0, 0}), -1))
	testing.expect_value(t, ui.SPEED_OF_SOUND, 343.3)

	// Placed without a voice: what it would send.
	e := ui.Emitter{falloff = inverse, gain = 0.5}
	p := ui.emitter_place(e, {4, 0, 0})
	testing.expect(t, close(p.gain, 0.125) && close(p.pan, 1) && close(p.pitch, 1))
	testing.expect(t, close(p.cutoff, ui.air_cutoff(4)))
}

@(test)
an_emitters_update_moves_its_voice :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	testing.expect(t, ui.audio_offline())
	defer ui.audio_end()
	samples := make([]f32, 48_000, context.temp_allocator)
	for &s in samples {s = 0.5}
	tone := ui.sound_from_samples(samples)
	defer ui.release_sound(tone)
	v := ui.play_sound(tone, {loop = true, law = .Equal_Power})
	defer ui.release_voice(v)
	out := make([]f32, 2 * 960, context.temp_allocator)
	ui.audio_render(out)

	// Far off to the right: quiet, and right.
	e := ui.Emitter{falloff = {kind = .Inverse, reference = 1, max = 100}}
	p, ok := ui.emitter_update(v, e, {8, 0, 0}, {}, {}, 0)
	testing.expect(t, ok && close(p.gain, 0.125) && close(p.pan, 1))
	ui.audio_render(out)
	ui.audio_render(out)
	left, right: f32
	for i in 0 ..< 960 {left, right = max(left, abs(out[2 * i])), max(right, abs(out[2 * i + 1]))}
	testing.expect(t, left < 0.01, "left")
	testing.expect(t, right > 0.03 && right < 0.1, "right")

	// A voice that has ended takes nothing.
	ui.voice_stop(v, 0)
	ui.audio_render(out)
	_, ok = ui.emitter_update(v, e, {0, 0, -1}, {}, {}, 0)
	testing.expect(t, !ok)
}
