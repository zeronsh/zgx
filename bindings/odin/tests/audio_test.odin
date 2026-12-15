// Sound, on an offline engine rendered by the test: a sound on its frame,
// a voice that says when it has ended, buses and effects following
// states, an app's effect in the mix, and a control's sound as it's
// activated.
package zgx_test

import "core:os"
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

@(private = "file")
side_heard: f32 = -1

@(test)
voices_send_filter_and_start_partway_and_buses_hear_in_two_ears :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	testing.expect(t, ui.audio_offline())
	defer ui.audio_end()
	testing.expect_value(t, ui.audio_rate(), 48_000)

	// Silent for half a second, then 0.5: started half a second in, loud
	// from the first frame.
	step := make([]f32, 48_000, context.temp_allocator)
	for &s in step[24_000:] {s = 0.5}
	stepped := ui.sound_from_samples(step)
	defer ui.release_sound(stepped)
	frames, channels, rate, known := ui.sound_format(stepped)
	testing.expect(t, known && frames == 48_000 && channels == 1 && rate == 48_000)
	v := ui.play_sound(stepped, {offset = 0.5})
	testing.expect(t, abs(loudest(render(480)) - 0.5) < 0.01)
	ui.voice_stop(v, 0)
	ui.release_voice(v)
	render(960)

	// The highest note there is (+, -, +, ...), through its own low-pass:
	// quiet from the start, and loud again once the filter opens.
	high := make([]f32, 48_000, context.temp_allocator)
	for &s, i in high {s = i % 2 == 0 ? 0.5 : -0.5}
	shrill := ui.sound_from_samples(high)
	defer ui.release_sound(shrill)
	v = ui.play_sound(shrill, {loop = true, cutoff = 100})
	render(480)
	testing.expect(t, loudest(render(480)) < 0.05)
	ui.voice_cutoff(v, f32(20_000))
	render(4800)
	testing.expect(t, loudest(render(480)) > 0.4)
	ui.voice_cutoff(v, f32(100))
	render(4800)
	testing.expect(t, loudest(render(480)) < 0.05)
	ui.voice_stop(v, 0)
	ui.release_voice(v)
	render(960)

	// A 6 kHz note sent to a bus of its own, its own bus silent, from the
	// right: the head's shadow leaves the left ear the quieter.
	world := ui.bus("world")
	defer ui.release_bus(world)
	ui.bus_mute(world, true)
	space := ui.add_bus("space")
	defer ui.release_bus(space)
	ears := ui.bus_add_binaural(space, azimuth = f32(90))
	testing.expect(t, ears != nil)
	defer ui.release_audio_effect(ears)
	flat := make([]f32, 48_000, context.temp_allocator)
	for &s, i in flat {s = i % 8 < 4 ? 0.25 : -0.25}
	tone := ui.sound_from_samples(flat)
	defer ui.release_sound(tone)
	sent := ui.play_sound(tone, {loop = true, sends = {{space, 1}, {}}})
	defer ui.release_voice(sent)
	render(9600)
	out := render(4800)
	left, right: f32
	for i := 0; i < len(out); i += 2 {
		left, right = max(left, abs(out[i])), max(right, abs(out[i + 1]))
	}
	testing.expectf(t, right > 0.05 && right > left * 1.5, "left %v right %v", left, right)
	// Brought to 0, the send is taken away: nothing heard.
	ui.voice_send(sent, space, 0)
	render(9600)
	testing.expect(t, loudest(render(480)) < 1e-3)
	ui.voice_send(sent, space, 1, 0.01)
	render(9600)
	testing.expect(t, loudest(render(480)) > 0.05)

	// A set of the app's own: two directions, a tap each.
	set, why := ui.hrtf_set(48_000, {{0, 0, -1}, {1, 0, 0}}, {1, 0.5}, {1, 1})
	testing.expect(t, set != nil, why)
	own := ui.bus_add_binaural(space, set = set)
	testing.expect(t, own != nil)
	ui.release_hrtf_set(set)
	ui.audio_effect_remove(own)
	ui.release_audio_effect(own)
	_, bad := ui.hrtf_set(48_000, {{0, 0, -1}}, {1, 2}, {1})
	testing.expect(t, len(bad) > 0)

	// An effect given world's level: none there, muted.
	heard := ui.bus_add_custom_effect(
		space,
		{
			process = proc "c" (_, _: rawptr, block: [^]f32, n: uint, ctx: rawptr) {
				level, ok := ui.effect_side_chain(ctx)
				side_heard = ok ? level : -2
			},
			side = world,
		},
	)
	testing.expect(t, heard != nil)
	render(960)
	testing.expect(t, side_heard >= 0 && side_heard < 1e-3)
	ui.audio_effect_remove(heard)
	ui.release_audio_effect(heard)

	times := ui.audio_block_times()
	blocks: u32
	for n in times {blocks += n}
	testing.expect(t, len(times) > 0 && blocks > 0)

	// The user's interface-sound setting, passed on.
	testing.expect(t, ui.set_ui_sounds(false))
	testing.expect(t, !ui.ui_sounds_enabled())
	testing.expect(t, ui.set_ui_sounds(true))
	testing.expect(t, ui.ui_sounds_enabled())
}

@(test)
a_wav_file_is_read_as_it_was_written :: proc(t: ^testing.T) {
	path := "zgx-odin-test-read.wav"
	defer os.remove(path)
	written := []f32{0, 0.5, -0.5, 0.25}
	_, ok := ui.wav_write(path, written, channels = 2, rate = 44_100, encoding = .Float32)
	testing.expect(t, ok)
	bytes, err := os.read_entire_file(path, context.temp_allocator)
	testing.expect(t, err == nil)
	samples, channels, rate, why := ui.wav_read(bytes, context.temp_allocator)
	testing.expect(t, why == "", why)
	testing.expect(t, channels == 2 && rate == 44_100)
	testing.expect(t, len(samples) == 4 && samples[1] == 0.5 && samples[3] == 0.25)
	_, _, _, why = ui.wav_read({1, 2, 3}, context.temp_allocator)
	testing.expect(t, len(why) > 0)
}

@(test)
a_voices_gain_eases_along_a_tween :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	testing.expect(t, ui.audio_offline())
	defer ui.audio_end()
	ui.mount(h, ui.text({"x"}))
	samples := make([]f32, 48_000, context.temp_allocator)
	for &s in samples {s = 0.5}
	tone := ui.sound_from_samples(samples)
	defer ui.release_sound(tone)
	volume := ui.state(f64(1))
	v := ui.play_sound(tone, {loop = true, gain = ui.tween(volume, 200, "linear")})
	defer ui.release_voice(v)
	render(960)
	testing.expect(t, abs(loudest(render(480)) - 0.5) < 0.01)
	// Half way down, then all the way.
	ui.set(volume, 0)
	ui.wait(h, 100)
	render(960)
	half := loudest(render(480))
	testing.expectf(t, half > 0.1 && half < 0.4, "half way, got %v", half)
	ui.wait(h, 200)
	render(960)
	testing.expect(t, loudest(render(480)) < 1e-3)
	// A spring on a bus's gain, from a voice's own.
	world := ui.bus("world")
	defer ui.release_bus(world)
	level := ui.state(f64(1))
	ui.bus_gain(world, ui.spring(level))
	ui.voice_gain(v, f32(1))
	render(960)
	testing.expect(t, abs(loudest(render(480)) - 0.5) < 0.01)
	ui.set(level, 0)
	ui.wait(h, 1000)
	render(960)
	testing.expect(t, loudest(render(480)) < 1e-3)
}
