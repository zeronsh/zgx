// Videos: a composition built here drawn on a film's clock, its sequences
// showing in their time; a script's composition listed, stilled and filmed;
// frames encoded; sounds written, read, mixed and analysed; captions; and
// the time maths.
package zgx_test

import "core:fmt"
import "core:math"
import "core:os"
import "core:slice"
import "core:strings"
import "core:sync"
import "core:testing"
import ui "lib:zgx"

@(private = "file")
scratch :: proc(name: string) -> string {
	dir, _ := os.temp_directory(context.temp_allocator)
	return fmt.tprintf("%s/zgx-odin-video-%d-%s", strings.trim_right(dir, "/"), sync.current_thread_id(), name)
}
@(private = "file")
pixel :: proc(pixels: []u8, width, x, y: int) -> [4]u8 {
	at := (y * width + x) * 4
	return {pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]}
}

@(test)
video_time_maths_ease_map_and_spring :: proc(t: ^testing.T) {
	testing.expect_value(t, ui.video_ease(.In_Quad, 0.5), 0.25)
	testing.expect_value(t, ui.video_interpolate(5, []f64{0, 10}, []f64{0, 100}), 50)
	testing.expect_value(t, ui.video_interpolate(20, []f64{0, 10}, []f64{0, 100}), 100)
	testing.expect_value(t, ui.video_interpolate(20, []f64{0, 10}, []f64{0, 100}, clamp = false), 200)
	testing.expect_value(t, ui.video_interpolate(5, []f64{0, 10}, []f64{0, 100}, ui.Video_Ease.In_Quad), 25)
	// The app's own easing, a piece at a time.
	testing.expect_value(t, ui.video_interpolate(15, []f64{0, 10, 20}, []f64{0, 10, 30}, proc(x: f64) -> f64 {return x * x}), 15)
	testing.expect_value(t, ui.video_spring(0, 30, {}), 0)
	settled := ui.video_spring(300, 30, {from = 2, to = 4})
	testing.expect(t, abs(settled - 4) < 1e-3)
	// Held at its end: never past it.
	most: f64
	for f in 0 ..< 60 {most = max(most, ui.video_spring(f64(f), 30, {damping = 4, no_overshoot = true}))}
	testing.expect(t, most <= 1)

	f, ok := ui.video_format_named("prores")
	testing.expect(t, ok && f == .ProRes && ui.video_format_has_alpha(f) && ui.video_format_is_encoded(f))
	f, ok = ui.video_format_of_path("out.gif")
	testing.expect(t, ok && f == .GIF && !ui.video_format_is_encoded(f))
	_, ok = ui.video_format_named("bmp")
	testing.expect(t, !ok)

	cues := ui.parse_captions("WEBVTT\n\n00:01.000 --> 00:02.500\n<i>Every</i> frame\nof time\n\n00:03.000 --> 00:04.000\nAgain\n")
	defer ui.delete_cues(cues)
	testing.expect_value(t, len(cues), 2)
	if len(cues) == 2 {
		testing.expect_value(t, cues[0].start, 1)
		testing.expect_value(t, cues[0].end, 2.5)
		testing.expect_value(t, cues[0].text, "Every frame\nof time")
		testing.expect_value(t, cues[1].text, "Again")
	}
}

@(test)
video_sounds_are_written_read_mixed_and_measured :: proc(t: ^testing.T) {
	// A second of a full-scale 1 kHz sine, stereo.
	samples := make([]f32, 2 * ui.VIDEO_SAMPLE_RATE, context.temp_allocator)
	for i in 0 ..< ui.VIDEO_SAMPLE_RATE {
		v := f32(math.sin(2 * math.PI * 1000 * f64(i) / ui.VIDEO_SAMPLE_RATE))
		samples[2 * i], samples[2 * i + 1] = v, v
	}
	path := scratch("tone.wav")
	defer os.remove(path)
	testing.expect_value(t, ui.write_wav(path, samples), "")
	tone, err := ui.decode_video_sound(path)
	testing.expect_value(t, err, "")
	defer ui.release_video_sound(tone)
	testing.expect_value(t, len(ui.video_sound_samples(tone)), len(samples))
	testing.expect(t, ui.video_level(tone, 0.5) > 0.95)
	// The 1 kHz band is the loudest.
	bars: [8]f32
	ui.video_bars(tone, 0.5, bars[:], {low = 100, high = 10_000})
	loudest := 0
	for b, i in bars {if b > bars[loudest] {loudest = i}}
	testing.expect_value(t, loudest, 4)
	peaks: [4]f32
	ui.video_waveform(tone, 0.25, 0.01, peaks[:])
	for p in peaks {testing.expect(t, abs(p) > 0.9)}
	_, err = ui.decode_video_sound(scratch("none.wav"))
	testing.expect(t, err != "")

	// Mixed into a 2-second video at 10 fps from its frame 10: silence first.
	clips := []ui.Video_Audio_Clip{{src = path, from = 10, volume = 0.5}}
	mix := ui.mix_video_audio(clips, 10, 20)
	defer ui.release_video_sound(mix)
	mixed := ui.video_sound_samples(mix)
	testing.expect_value(t, len(mixed), 2 * 2 * ui.VIDEO_SAMPLE_RATE)
	testing.expect(t, ui.video_level(mix, 0.5) < 0.01)
	testing.expect(t, ui.video_level(mix, 1.5) > 0.5)
}

// A 40×20 composition at 10 fps: black, and a sequence from frame 2 on
// (its own clock starting there) whose green box shows from its frame 1.
@(private = "file")
Boxed :: ui.Video_Composition{width = 40, height = 20, fps = 10, duration = 6}
@(private = "file")
boxed :: proc(clock: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	return ui.column({ui.grow(1), ui.video_sequence(clock, 2, nil, proc(local: ^ui.Video_Clock, _: rawptr) -> ui.Node {
		late := ui.computed(proc(c: ^ui.Video_Clock) -> bool {return ui.clock_frame(c) >= 1}, local)
		return ui.show(late, proc() -> ui.Node {return ui.div({ui.w(40), ui.h(20), ui.bg(ui.rgb(0x00ff00))})})
	})})
}

@(test)
a_view_on_a_film_shows_its_sequence_in_its_time :: proc(t: ^testing.T) {
	film, err := ui.video_film(Boxed, {}, boxed)
	testing.expect_value(t, err, "")
	if film == nil {return}
	defer ui.release_film(film)
	total, at, ticks := ui.film_frames(film)
	testing.expect_value(t, total, 6)
	testing.expect_value(t, at, 0)
	testing.expect_value(t, ticks.output_fps, 10)
	w, h := ui.stage_pixel_size(&film.stage)
	testing.expect(t, w == 40 && h == 20)
	pixels := make([]u8, w * h * 4, context.temp_allocator)
	testing.expect_value(t, ui.film_draw(film, 1, pixels), "")
	testing.expect_value(t, pixel(pixels, w, 20, 10), [4]u8{0, 0, 0, 255})
	// The sequence's frame 0: shown, its box not yet.
	testing.expect_value(t, ui.film_draw(film, 2, pixels), "")
	testing.expect_value(t, pixel(pixels, w, 20, 10), [4]u8{0, 0, 0, 255})
	testing.expect_value(t, ui.film_draw(film, 5, pixels), "")
	testing.expect_value(t, pixel(pixels, w, 20, 10), [4]u8{0, 255, 0, 255})
	_, at, _ = ui.film_frames(film)
	testing.expect_value(t, at, 5)
	testing.expect(t, !ui.film_skips_frames(film))
}

@(test)
a_film_draw_then_tells_once_drawn :: proc(t: ^testing.T) {
	// On the desktop, before it returns; its sequence built while it draws.
	again, aerr := ui.video_film(Boxed, {}, boxed)
	testing.expect_value(t, aerr, "")
	if again == nil {return}
	defer ui.release_film(again)
	w, h := ui.stage_pixel_size(&again.stage)
	pixels := make([]u8, w * h * 4, context.temp_allocator)
	draw_said = {}
	ui.film_draw_then(again, 5, pixels, proc(err: string) {draw_said.err = strings.clone(err); draw_said.heard += 1})
	testing.expect_value(t, draw_said.heard, 1)
	testing.expect_value(t, draw_said.err, "")
	delete(draw_said.err)
	testing.expect_value(t, pixel(pixels, w, 20, 10), [4]u8{0, 255, 0, 255})
}

@(test)
a_view_renders_to_numbered_pngs :: proc(t: ^testing.T) {
	dir := scratch("frames")
	defer {
		for i in 0 ..< 6 {os.remove(fmt.tprintf("%s/%05d.png", dir, i))}
		os.remove(dir)
	}
	report, err := ui.render_view(Boxed, {output = dir, format = .PNG}, boxed, nil, proc(done, total: int) -> bool {
		return done < 4
	})
	// Stopped after its fourth frame.
	testing.expect(t, err != "" || report.frames <= 4, err)
	report, err = ui.render_view(Boxed, {output = dir, format = .PNG}, boxed)
	testing.expect_value(t, err, "")
	testing.expect_value(t, report.frames, 6)
	testing.expect(t, report.width == 40 && report.height == 20)
	testing.expect(t, os.exists(fmt.tprintf("%s/%05d.png", dir, 5)))
}

@(private = "file")
still_said: struct {
	still:   ui.Video_Still,
	err:     string,
	written: bool,
}
@(private = "file")
view_then_said: struct {
	report: ui.Video_Render_Report,
	err:    string,
	heard:  int,
}

@(test)
a_view_render_then_tells_its_report :: proc(t: ^testing.T) {
	dir := scratch("then")
	defer {
		for i in 0 ..< 6 {os.remove(fmt.tprintf("%s/%05d.png", dir, i))}
		os.remove(dir)
	}
	view_then_said = {}
	// On the desktop, told before it returns; its sequence built in its
	// stage as `render_view` builds it.
	ui.render_view_then(Boxed, {output = dir, format = .PNG}, boxed, proc(r: ui.Video_Render_Report, err: string) {
		view_then_said.report, view_then_said.err = r, err
		view_then_said.heard += 1
	})
	testing.expect_value(t, view_then_said.heard, 1)
	testing.expect_value(t, view_then_said.err, "")
	testing.expect_value(t, view_then_said.report.frames, 6)
	testing.expect(t, os.exists(fmt.tprintf("%s/%05d.png", dir, 5)))
	// Why it failed, told the same way.
	ui.render_view_then(Boxed, {output = fmt.tprintf("%s/a.prores-nope", dir)}, boxed, proc(r: ui.Video_Render_Report, err: string) {
		view_then_said.err = strings.clone(err)
		view_then_said.heard += 1
	})
	testing.expect_value(t, view_then_said.heard, 2)
	testing.expect(t, view_then_said.err != "")
	delete(view_then_said.err)
}

@(test)
a_stage_draws_its_view :: proc(t: ^testing.T) {
	s, err := ui.video_stage({width = 8, height = 4, fps = 30, scale = 2, background = 0x000000ff}, proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
		return ui.div({ui.w(4), ui.h(4), ui.bg(ui.rgb(0xff0000))})
	})
	testing.expect_value(t, err, "")
	if s == nil {return}
	defer ui.release_stage(s)
	w, h := ui.stage_pixel_size(s)
	testing.expect(t, w == 16 && h == 8)
	pixels := make([]u8, w * h * 4, context.temp_allocator)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	testing.expect_value(t, pixel(pixels, w, 2, 2), [4]u8{255, 0, 0, 255})
	testing.expect_value(t, pixel(pixels, w, 12, 2), [4]u8{0, 0, 0, 255})
	testing.expect_value(t, ui.stage_step(s), "")
	testing.expect_value(t, ui.stage_step_to(s, 30), "")
	testing.expect_value(t, ui.stage_frame(s), 30)
	testing.expect(t, abs(ui.stage_time_of(s, 30) - 1) < 1e-9)
	testing.expect(t, ui.stage_draw(s, pixels[:8]) != "")
	// Told rather than returned: on the desktop, before each call returns.
	draw_said = {}
	ui.video_gpu_then(proc(err: string) {draw_said.err = strings.clone(err); draw_said.heard += 1})
	testing.expect_value(t, draw_said.heard, 1)
	testing.expect_value(t, draw_said.err, "")
	delete(draw_said.err)
	slice.fill(pixels, 0)
	ui.stage_draw_then(s, pixels, proc(err: string) {draw_said.err = strings.clone(err); draw_said.heard += 1})
	testing.expect_value(t, draw_said.heard, 2)
	testing.expect_value(t, draw_said.err, "")
	delete(draw_said.err)
	testing.expect_value(t, pixel(pixels, w, 2, 2), [4]u8{255, 0, 0, 255})
	ui.stage_draw_then(s, pixels[:8], proc(err: string) {draw_said.err = strings.clone(err); draw_said.heard += 1})
	testing.expect_value(t, draw_said.heard, 3)
	testing.expect(t, draw_said.err != "")
	delete(draw_said.err)
}
@(private = "file")
draw_said: struct {
	err:   string,
	heard: int,
}

@(private = "file")
SCRIPT :: `local video = require("@video")
return video.compositions {
	video.composition {
		id = "Dot",
		w = 40,
		h = 20,
		fps = 10,
		duration = 5,
		props = { color = "#ff0000" },
		render = function(props)
			return ui.column {
				w_full = true,
				h_full = true,
				bg = props.color,
				video.sequence { from = 2, name = "late", ui.div { w = 4, h = 4 } },
			}
		end,
	},
	video.composition { id = "Other", w = 10, h = 10, fps = 30, duration = 30, render = function() return ui.div {} end },
}
`

Watched :: struct {
	changed: int,
	ids:     [dynamic]string,
}

@(test)
a_script_is_followed_and_its_entry_found :: proc(t: ^testing.T) {
	// The thread's tasks, which a watch follows on: a mounted interface's.
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"watching"}))
	dir := scratch("watched")
	_ = os.make_directory(dir)
	script := fmt.tprintf("%s/video.luau", dir)
	defer {
		os.remove(script)
		os.remove(dir)
	}
	_ = os.write_entire_file(script, transmute([]u8)string(SCRIPT))
	entry, err := ui.video_entry_of(dir)
	testing.expect_value(t, err, "")
	testing.expect_value(t, entry, script)
	entry, err = ui.video_entry_of(script)
	testing.expect_value(t, entry, script)
	_, err = ui.video_entry_of(scratch("nowhere"))
	testing.expect(t, err != "")

	// Followed: its compositions listed as it loads, the first time before
	// the watch returns.
	seen := Watched {
		ids = make([dynamic]string, context.temp_allocator),
	}
	w, werr := ui.video_script_watch(dir, proc(data: rawptr) {(^Watched)(data).changed += 1}, nil, &seen)
	testing.expect_value(t, werr, "")
	testing.expect(t, seen.changed >= 1)
	n := ui.script_watch_compositions(w, proc(c: ui.Video_Composition_Info, data: rawptr) {
		append(&(^Watched)(data).ids, strings.clone(c.id, context.temp_allocator))
	}, &seen)
	testing.expect_value(t, n, 2)
	testing.expect(t, len(seen.ids) == 2 && seen.ids[0] == "Dot" && seen.ids[1] == "Other")
	// Released: its following ends at the tasks' next turn.
	ui.release_script_watch(w)
	ui.wait(h, 0)
	_, werr = ui.video_script_watch(scratch("nowhere"), proc(_: rawptr) {})
	testing.expect(t, werr != "")
}

@(test)
frames_are_straightened_and_sequences_told_from_files :: proc(t: ^testing.T) {
	px := []u8{100, 50, 0, 128, 10, 20, 30, 255, 9, 9, 9, 0}
	ui.straighten_pixels(px)
	testing.expect_value(t, [12]u8{px[0], px[1], px[2], px[3], px[4], px[5], px[6], px[7], px[8], px[9], px[10], px[11]}, [12]u8{199, 100, 0, 128, 10, 20, 30, 255, 9, 9, 9, 0})
	testing.expect(t, ui.video_is_sequence("out/%04d.png"))
	testing.expect(t, ui.video_is_sequence("frames"))
	testing.expect(t, ui.video_is_sequence("frames/"))
	testing.expect(t, ui.video_is_sequence("dir.v2/frames"))
	testing.expect(t, ui.video_is_sequence(".hidden"))
	testing.expect(t, !ui.video_is_sequence("out.mp4"))
	testing.expect(t, !ui.video_is_sequence("dir.v2/out.mp4"))
	// Parts that aren't there: not joined (with ffmpeg or without), and why.
	testing.expect(t, ui.concat_encoded({scratch("missing-part.mp4")}, scratch("joined.mp4"), .H264) != "")
	testing.expect(t, !os.exists(scratch("joined.mp4")))
}

@(test)
a_scripts_compositions_are_listed_stilled_and_filmed :: proc(t: ^testing.T) {
	dir := scratch("script")
	_ = os.make_directory(dir)
	script := fmt.tprintf("%s/video.luau", dir)
	defer {
		os.remove(script)
		os.remove(dir)
	}
	_ = os.write_entire_file(script, transmute([]u8)string(SCRIPT))

	Seen :: struct {
		ids:   [dynamic]string,
		fps:   f64,
		props: string,
	}
	seen := Seen{ids = make([dynamic]string, context.temp_allocator)}
	err := ui.video_compositions(dir, proc(c: ui.Video_Composition_Info, data: rawptr) {
		seen := (^Seen)(data)
		append(&seen.ids, strings.clone(c.id, context.temp_allocator))
		if c.id == "Dot" {
			seen.fps = c.fps
			seen.props = strings.clone(c.props, context.temp_allocator)
		}
	}, &seen, "Dot", `{"color": "#0000ff"}`)
	testing.expect_value(t, err, "")
	testing.expect_value(t, len(seen.ids), 2)
	testing.expect_value(t, seen.fps, 10)
	testing.expect(t, strings.contains(seen.props, "#0000ff"), seen.props)
	testing.expect(t, ui.video_compositions(scratch("nowhere"), proc(_: ui.Video_Composition_Info, _: rawptr) {}) != "")

	still, serr := ui.render_still({script = dir, composition = "Dot", props = `{"color": "#0000ff"}`}, 0)
	testing.expect_value(t, serr, "")
	if still != nil {
		pixels, w, h := ui.still_pixels(still)
		testing.expect(t, w == 40 && h == 20)
		testing.expect_value(t, pixel(pixels, w, 30, 10), [4]u8{0, 0, 255, 255})
		png := scratch("still.png")
		testing.expect_value(t, ui.write_still_png(still, png), "")
		testing.expect(t, os.exists(png))
		os.remove(png)
		ui.release_still(still)
	}
	// Told rather than returned: on the desktop, before each call returns.
	still_said = {}
	ui.render_still_then({script = dir, composition = "Dot", props = `{"color": "#0000ff"}`}, 0, proc(s: ui.Video_Still, err: string) {
		still_said.still, still_said.err = s, strings.clone(err)
	}, 20)
	testing.expect_value(t, still_said.err, "")
	delete(still_said.err)
	if still_said.still != nil {
		pixels, w, h := ui.still_pixels(still_said.still)
		// No wider than 20 pixels: half its size.
		testing.expect(t, w == 20 && h == 10)
		testing.expect_value(t, pixel(pixels, w, 15, 5), [4]u8{0, 0, 255, 255})
		png := scratch("still-then.png")
		ui.write_still_png_then(still_said.still, png, proc(err: string) {still_said.err = strings.clone(err); still_said.written = true})
		testing.expect(t, still_said.written)
		testing.expect_value(t, still_said.err, "")
		delete(still_said.err)
		testing.expect(t, os.exists(png))
		os.remove(png)
		ui.release_still(still_said.still)
	}
	ui.render_still_then({script = dir, composition = "Dot"}, 1000, proc(s: ui.Video_Still, err: string) {
		still_said.still, still_said.err = s, strings.clone(err)
	})
	testing.expect(t, still_said.still == nil && still_said.err != "")
	delete(still_said.err)

	film, ferr := ui.script_film({script = dir})
	testing.expect_value(t, ferr, "")
	if film == nil {return}
	defer ui.release_film(film)
	named := ""
	testing.expect(t, ui.film_composition(film, proc(c: ui.Video_Composition_Info, data: rawptr) {
		(^string)(data)^ = strings.clone(c.id, context.temp_allocator)
	}, &named))
	testing.expect_value(t, named, "Dot")
	testing.expect_value(t, ui.film_step_to(film, 3), "")
	tracks := ui.film_tracks(film)
	defer ui.delete_tracks(tracks)
	testing.expect_value(t, len(tracks), 1)
	if len(tracks) == 1 {
		testing.expect_value(t, tracks[0].name, "late")
		testing.expect_value(t, tracks[0].from, 2)
		_, timed := tracks[0].duration.?
		testing.expect(t, !timed)
	}
	clips := ui.film_audio(film)
	defer ui.delete_audio_clips(clips)
	testing.expect_value(t, len(clips), 0)
}

@(test)
frames_encode_to_pngs :: proc(t: ^testing.T) {
	dir := scratch("encoded")
	defer {
		for i in 0 ..< 2 {os.remove(fmt.tprintf("%s/%05d.png", dir, i))}
		os.remove(dir)
	}
	sink, err := ui.start_encode({format = .PNG, output = dir, width = 2, height = 2, fps = 10})
	testing.expect_value(t, err, "")
	if sink == nil {return}
	frame := [16]u8{}
	for &b, i in frame {b = 255 if i % 4 == 3 || i % 4 == 0 else 0}
	testing.expect_value(t, ui.encode_frame(sink, frame[:]), "")
	testing.expect_value(t, ui.encode_frame(sink, frame[:]), "")
	testing.expect_value(t, ui.finish_encode(sink), "")
	testing.expect(t, os.exists(fmt.tprintf("%s/%05d.png", dir, 1)))
	_, err = ui.start_encode({output = "out.bmp", width = 2, height = 2, fps = 10})
	testing.expect(t, err != "")

	// Told rather than returned: on the desktop, before each call returns.
	os.remove(fmt.tprintf("%s/%05d.png", dir, 1))
	encode_said = {}
	ui.start_encode_then({format = .PNG, output = dir, width = 2, height = 2, fps = 10}, proc(s: ui.Video_Sink, err: string) {
		encode_said.sink, encode_said.err = s, strings.clone(err)
		encode_said.heard += 1
	})
	testing.expect_value(t, encode_said.heard, 1)
	testing.expect_value(t, encode_said.err, "")
	delete(encode_said.err)
	if encode_said.sink == nil {return}
	heard :: proc(err: string) {encode_said.err = strings.clone(err); encode_said.heard += 1}
	ui.encode_frame_then(encode_said.sink, frame[:], heard)
	testing.expect_value(t, encode_said.heard, 2)
	delete(encode_said.err)
	ui.encode_frame_then(encode_said.sink, frame[:], heard)
	delete(encode_said.err)
	ui.finish_encode_then(encode_said.sink, heard)
	testing.expect_value(t, encode_said.heard, 4)
	testing.expect_value(t, encode_said.err, "")
	delete(encode_said.err)
	testing.expect(t, os.exists(fmt.tprintf("%s/%05d.png", dir, 1)))
	ui.concat_encoded_then({scratch("missing-part.mp4")}, scratch("joined.mp4"), .H264, heard)
	testing.expect_value(t, encode_said.heard, 5)
	testing.expect(t, encode_said.err != "")
	delete(encode_said.err)
}
@(private = "file")
encode_said: struct {
	sink:  ui.Video_Sink,
	err:   string,
	heard: int,
}

// Called back in a video call, Odin runs in that call's context: not the
// last `headless`'s or `run`'s on its thread (an earlier test's, its
// allocators gone).
@(test)
a_video_call_builds_in_its_callers_context :: proc(t: ^testing.T) {
	marker := 7
	context.user_ptr = &marker
	seen: rawptr
	s, err := ui.video_stage({width = 8, height = 8, fps = 30, scale = 1}, proc(_: ^ui.Video_Clock, data: rawptr) -> ui.Node {
		(^rawptr)(data)^ = context.user_ptr
		return ui.div({ui.w(8), ui.h(8)})
	}, &seen)
	testing.expect_value(t, err, "")
	if s == nil {return}
	ui.stage_settle(s)
	ui.release_stage(s)
	testing.expect(t, seen == &marker, "built in the caller's context")
}
