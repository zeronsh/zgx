// Sound, on an offline engine rendered by the test: a sound on its frame,
// a voice that says when it has ended, buses and effects following
// states, an app's effect in the mix, and a control's sound as it's
// activated.
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(private = "file")
loudest :: proc(out: []f32) -> (m: f32) {
	for s in out {m = max(m, abs(s))}
	return
}
@(private = "file")
render :: proc(frames: int) -> []f32 {
	out := make([]f32, 2 * frames, context.temp_allocator)
	ui.audio_render(out)
	return out
}

@(test)
a_sound_plays_on_its_frame_and_ends :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	testing.expect(t, ui.audio_offline())
	defer ui.audio_end()
	samples: [480]f32
	for &s in samples {s = 0.5}
	tone := ui.sound_from_samples(samples[:])
	defer ui.release_sound(tone)
	testing.expect(t, ui.sound_ready(tone))
	testing.expect(t, abs(ui.sound_duration(tone) - 0.01) < 1e-9)
	_, failed := ui.sound_error(tone)
	testing.expect(t, !failed)

	v := ui.play_sound(tone, {at = ui.audio_now() + 0.01, gain = f32(0.5)})
	defer ui.release_voice(v)
	testing.expect(t, ui.voice_playing(v))
	out := render(960)
	testing.expect_value(t, loudest(out[:960]), 0)
	testing.expect(t, abs(loudest(out[960:]) - 0.25) < 0.01)
	render(4800)
	testing.expect(t, !ui.voice_playing(v))
	testing.expect_value(t, ui.audio_stats().frames, 5760)
	testing.expect(t, ui.ui_sounds_enabled())
}

@(test)
buses_and_effects_follow_states :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	testing.expect(t, ui.audio_offline())
	defer ui.audio_end()
	testing.expect(t, ui.bus("nope") == nil)
	world := ui.bus("world")
	defer ui.release_bus(world)
	testing.expect_value(t, ui.bus_name(world), "world")
	samples := make([]f32, 48_000, context.temp_allocator)
	for &s in samples {s = 0.5}
	tone := ui.sound_from_samples(samples)
	defer ui.release_sound(tone)
	v := ui.play_sound(tone, {loop = true})
	defer ui.release_voice(v)
	testing.expect(t, abs(loudest(render(960)) - 0.5) < 0.01)

	volume := ui.state(f64(1))
	ui.bus_gain(world, volume)
	ui.set(volume, 0)
	render(2400)
	testing.expect(t, loudest(render(480)) < 1e-4)
	ui.set(volume, 1)
	render(2400)
	testing.expect(t, abs(loudest(render(480)) - 0.5) < 0.01)

	muted := ui.state(true)
	ui.bus_mute(world, muted)
	render(960)
	testing.expect(t, loudest(render(480)) < 1e-4)
	ui.bus_mute(world, false)
	render(960)
	testing.expect(t, loudest(render(480)) > 0.4)

	low := ui.bus_add_effect(world, ui.low_pass(cutoff = f32(800), slope = 24))
	testing.expect(t, low != nil)
	testing.expect(t, ui.audio_effect_set(low, "cutoff", f32(20_000)))
	testing.expect(t, !ui.audio_effect_set(low, "nope", f32(1)))
	ui.audio_effect_remove(low)
	ui.release_audio_effect(low)

	// The app's effect: the block scaled by its parameter, followed.
	scale := ui.bus_add_custom_effect(
		world,
		{
			parameters = {{name = "by", default = 1, min = 0, max = 1}},
			process = proc "c" (_, _: rawptr, block: [^]f32, n: uint, ctx: rawptr) {
				by := ui.effect_value(ctx, 0)
				for i in 0 ..< n {block[i] *= by}
			},
		},
	)
	testing.expect(t, scale != nil)
	by := ui.state(f64(0.5))
	testing.expect(t, ui.audio_effect_set(scale, "by", by))
	render(960)
	testing.expect(t, abs(loudest(render(480)) - 0.25) < 0.01)
	ui.audio_effect_remove(scale)
	ui.release_audio_effect(scale)

	ui.voice_stop(ui.voice_at(v, ui.audio_now() + 0.02), 0)
	testing.expect(t, loudest(render(480)) > 0.4)
	render(960)
	testing.expect(t, !ui.voice_playing(v))
}

@(private = "file")
saved: int
@(private = "file")
chosen_tone: ui.Sound

@(test)
a_controls_sound_plays_as_it_is_activated :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	testing.expect(t, ui.audio_offline())
	defer ui.audio_end()
	samples: [4800]f32
	for &s in samples {s = 0.5}
	tone := ui.sound_from_samples(samples[:])
	defer ui.release_sound(tone)
	chosen_tone = tone
	saved = 0
	ui.mount(
		h,
		ui.column(
			{
				ui.button({"Save", ui.sound(ui.sound_with(tone, gain = 0.5)), ui.on_click(proc() {saved += 1})}),
				ui.button({"Maybe", ui.choose_sound(proc() -> Maybe(ui.Sound_With) {return ui.sound_with(chosen_tone)})}),
			},
		),
	)
	testing.expect(t, ui.click(h, "Save"))
	testing.expect_value(t, saved, 1)
	testing.expect(t, abs(loudest(render(960)) - 0.25) < 0.01)
	render(4800)
	testing.expect(t, ui.click(h, "Maybe"))
	testing.expect(t, abs(loudest(render(960)) - 0.5) < 0.01)
}
