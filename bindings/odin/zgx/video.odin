package zgx

import "base:runtime"
import "core:strings"

// Videos (zgx-video): an interface played on a virtual clock, a frame at a
// time, as fast as the machine draws and the same way each time, written as
// H.264, HEVC, ProRes 4444, VP9, AV1, numbered PNGs or a GIF (the encoded
// ones by ffmpeg, or macOS itself). A composition is a Luau script's
// (`render_video`, docs/video.md) or a view built here, for each stage
// (`render_view`): its states live in the stage's own runtime, and its time
// is the clock's frame, followed where it's read.
//
//	Hello :: ui.Video_Composition{width = 1280, height = 720, fps = 30, duration = 90}
//	report, err := ui.render_view(Hello, {output = "hello.mp4"}, proc(clock: ^ui.Video_Clock, _: rawptr) -> ui.Node {
//		return ui.column({ui.grow(1), ui.bg(ui.rgb(0x0d0a1f)),
//			// From frame 10, its own time starting then.
//			ui.video_sequence(clock, 10, nil, proc(local: ^ui.Video_Clock, _: rawptr) -> ui.Node {
//				return ui.text({"Hello", ui.text_size(96)})
//			}),
//		})
//	})
//
// Everything else keeps the video's time too: animations, timers, shaders
// and pictures follow the stage's clock while it draws.

// What a video is written as.
Video_Format :: enum u32 {
	// By the output's extension (`.mp4` H.264, `.mov` ProRes, `.webm`,
	// `.gif`, `.png`); a PNG sequence for a path with `%04d`.
	By_Extension,
	H264,
	HEVC,
	// ProRes 4444 in a MOV, alpha kept.
	ProRes,
	// VP9 in a WebM, alpha kept.
	WebM,
	AV1,
	// A numbered PNG for each frame, alpha kept.
	PNG,
	GIF,
}
// How to render a composition; a zero is its default.
Video_Render_Options :: struct {
	// Where it goes: a file, or for PNGs a directory (`00000.png` on) or a
	// path with `%04d`.
	output:       string,
	// A script's composition (`render_video`, `render_still`,
	// `script_film`): its script or the directory holding it, which one (the
	// first unless named), and its props over their defaults (JSON).
	script:       string,
	composition:  string,
	props:        string,
	format:       Video_Format,
	// Pixels per point (1).
	scale:        f32,
	// Frames per second of the file (the composition's): it plays at the
	// same speed, with more frames.
	fps:          f64,
	// First and last frame kept, of the file (inclusive).
	frames:       Maybe([2]int),
	// A transparent background, for formats keeping alpha.
	transparent:  bool,
	// Constant quality, lower better (16).
	quality:      int,
	// Frames blended into each, for motion blur (1), over `shutter` of a
	// frame's time (0.5).
	samples:      int,
	shutter:      f64,
	// Leave a script's sounds out.
	mute:         bool,
	// Seconds a frame waits for what a script holds it for (60).
	hold_timeout: f64,
	// Chunks of frames rendered at once, each on a thread of its own (1).
	concurrency:  int,
	// Keep one frame in this many (1): a GIF made light.
	every_nth:    int,
}
// What a render did: frames written, their size in pixels, the seconds it
// took and the frames a second it made them at.
Video_Render_Report :: struct {
	frames, width, height: int,
	elapsed, rate:         f64,
}
// A composition built here: its size in points, frames a second, and
// length in frames.
Video_Composition :: struct {
	width, height: f32,
	fps:           f64,
	duration:      int,
}
// A sequence's time: its `frame` (the composition's, as a number state,
// followed where it's read) less `offset`, for `duration` frames, at `fps`.
// `clock_frame` reads it.
Video_Clock :: struct {
	frame:                 Num,
	offset, duration, fps: f64,
}
// Builds a composition's view for `clock`, which lives as long as the
// video: a computed value may read it (`ui.computed(f, clock)`). A stage's
// build is given none.
Video_Build :: proc(clock: ^Video_Clock, data: rawptr) -> Node

@(private)
Raw_Render_Options :: struct {
	output, script, composition, props: Raw_Str,
	format:                             u32,
	scale:                              f32,
	fps:                                f64,
	ranged:                             bool,
	first, last:                        u64,
	transparent:                        bool,
	quality, samples:                   u32,
	shutter:                            f64,
	mute:                               bool,
	hold_timeout:                       f64,
	concurrency:                        u32,
	every_nth:                          u64,
}
@(private)
Raw_Render_Report :: struct {
	frames:        u64,
	width, height: u32,
	elapsed, rate: f64,
}
@(private)
Raw_Video_Composition :: struct {
	width, height: f32,
	fps:           f64,
	duration:      u64,
}
@(private)
Raw_Video_Clock :: struct {
	frame:                 rawptr,
	offset, duration, fps: f64,
}
@(private)
raw_render_options :: proc(o: Video_Render_Options) -> Raw_Render_Options {
	range, ranged := o.frames.?
	return {
		raw_str(o.output),
		raw_str(o.script),
		raw_str(o.composition),
		raw_str(o.props),
		u32(o.format),
		o.scale,
		o.fps,
		ranged,
		u64(max(range[0], 0)),
		u64(max(range[1], 0)),
		o.transparent,
		u32(max(o.quality, 0)),
		u32(max(o.samples, 0)),
		o.shutter,
		o.mute,
		o.hold_timeout,
		u32(max(o.concurrency, 0)),
		u64(max(o.every_nth, 0)),
	}
}
@(private)
raw_composition :: proc(c: Video_Composition) -> Raw_Video_Composition {
	return {c.width, c.height, c.fps, u64(max(c.duration, 1))}
}

// What a video's builds run in: its stage's runtime, and what its
// sequences keep while it lives.
@(private)
Video_Run :: struct {
	rt:        Raw_Runtime,
	build:     Video_Build,
	data:      rawptr,
	progress:  proc(done, total: int) -> bool,
	allocator: runtime.Allocator,
	kept:      [dynamic]rawptr,
	// The composition's clock.
	clock:     Video_Clock,
	// The run and runtime before it was entered.
	outer:     ^Video_Run,
	outer_rt:  Raw_Runtime,
}
@(private, thread_local)
video_now: ^Video_Run
@(private)
video_enter :: proc(run: ^Video_Run) {
	run.outer, run.outer_rt = video_now, current_runtime
	video_now = run
	if run.rt != nil {current_runtime = run.rt}
}
@(private)
video_leave :: proc(run: ^Video_Run) {
	video_now, current_runtime = run.outer, run.outer_rt
}
@(private)
video_free :: proc(run: ^Video_Run) {
	for p in run.kept {free(p, run.allocator)}
	delete(run.kept)
}
// Odin called back in a video call (its builds, errors, progress) runs in
// the caller's context, not the last `run`'s or `headless`'s (gone in a
// test that follows another; nothing before `run`), and the one before
// is back after.
@(private, deferred_out = video_calls_end)
video_calls :: proc() -> runtime.Context {
	outer := handler_context
	handler_context = context
	return outer
}
@(private)
video_calls_end :: proc(outer: runtime.Context) {handler_context = outer}
@(private)
video_built :: proc "c" (data, _: rawptr, rt: Raw_Runtime, clock: ^Raw_Video_Clock) -> Raw_View {
	context = handler_context
	run := (^Video_Run)(data)
	// The stage's runtime, for the rest of the run.
	run.rt, current_runtime = rt, rt
	run.clock = {Num(clock.frame), clock.offset, clock.duration, clock.fps}
	return take(run.build(&run.clock, run.data))
}
@(private)
video_progress :: proc "c" (data, _: rawptr, done, total: u64) -> bool {
	context = handler_context
	run := (^Video_Run)(data)
	return run.progress == nil || run.progress(int(done), int(total))
}
@(private)
video_error :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	video_said = strings.clone(string(at[:len]), context.temp_allocator)
}
// What the last call said went wrong, in the temporary allocator.
@(private, thread_local)
video_said: string
@(private)
video_why :: proc() -> string {
	why := video_said
	video_said = ""
	return why
}
@(private)
report_of :: proc(r: Raw_Render_Report) -> Video_Render_Report {
	return {int(r.frames), int(r.width), int(r.height), r.elapsed, r.rate}
}

// Renders the script composition `options` name to its output: `progress`
// (if given) hears after each frame, and stops it by returning false. What
// it did; or `err`, why it failed (temporary).
render_video :: proc(options: Video_Render_Options, progress: proc(done, total: int) -> bool = nil) -> (report: Video_Render_Report, err: string) {
	video_calls()
	o := raw_render_options(options)
	run := Video_Run{progress = progress}
	raw: Raw_Render_Report
	if !zgx_video_render(&o, video_progress, video_error, &run, nil, &raw) {return {}, video_why()}
	return report_of(raw), ""
}
// `render_video`, what it did told to `done` (or why it failed: `err`,
// temporary) rather than returned. In a page (the library's
// `video-render`), its frames are drawn through the browser's WebGPU and
// encoded by its WebCodecs at the page's later turns, the call returning
// at once, and the file is written where the page may write (a folder
// `open_folder` gave, a file `save_file` gave); on the desktop, before it
// returns. `progress` (if given) hears after each frame, and stops it by
// returning false.
render_video_then :: proc(options: Video_Render_Options, done: proc(report: Video_Render_Report, err: string), progress: proc(done, total: int) -> bool = nil) {
	video_calls()
	o := raw_render_options(options)
	then := new_clone(Video_Then{done = done, progress = progress, allocator = context.allocator})
	zgx_video_render_then(&o, video_then_progress, video_then_done, video_then_error, then, nil)
}
@(private)
Video_Then :: struct {
	done:      proc(report: Video_Render_Report, err: string),
	progress:  proc(done, total: int) -> bool,
	allocator: runtime.Allocator,
}
@(private)
video_then_progress :: proc "c" (data, _: rawptr, done, total: u64) -> bool {
	context = handler_context
	then := (^Video_Then)(data)
	return then.progress == nil || then.progress(int(done), int(total))
}
@(private)
video_then_done :: proc "c" (data, _: rawptr, r: ^Raw_Render_Report) {
	context = handler_context
	then := (^Video_Then)(data)
	done := then.done
	free(then, then.allocator)
	done(report_of(r^), "")
}
@(private)
video_then_error :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	then := (^Video_Then)(data)
	done := then.done
	free(then, then.allocator)
	done({}, strings.clone(string(at[:len]), context.temp_allocator))
}
// Renders `c`, `build`'s view at each frame, to `options`' output, as
// `render_video` does a script's.
render_view :: proc(c: Video_Composition, options: Video_Render_Options, build: Video_Build, data: rawptr = nil, progress: proc(done, total: int) -> bool = nil) -> (report: Video_Render_Report, err: string) {
	video_calls()
	o, rc := raw_render_options(options), raw_composition(c)
	// Entered while it renders: what its views build in.
	run := new_clone(Video_Run{build = build, data = data, progress = progress, allocator = context.allocator})
	video_enter(run)
	defer {
		video_leave(run)
		video_free(run)
		free(run)
	}
	raw: Raw_Render_Report
	if !zgx_video_render_view(&rc, &o, video_built, video_progress, video_error, run, nil, &raw) {return {}, video_why()}
	return report_of(raw), ""
}

// `render_view`, what it did told to `done` (or why it failed: `err`,
// temporary) rather than returned, as `render_video_then` tells: in a page
// (the library's `video-render`), once the file is written, its frames
// drawn and encoded at the page's later turns; on the desktop, before it
// returns. `build` runs in the composition's stage, as in `render_view`.
render_view_then :: proc(c: Video_Composition, options: Video_Render_Options, build: Video_Build, done: proc(report: Video_Render_Report, err: string), data: rawptr = nil, progress: proc(done, total: int) -> bool = nil) {
	video_calls()
	o, rc := raw_render_options(options), raw_composition(c)
	then := new_clone(Video_View_Then{run = {build = build, data = data, progress = progress, allocator = context.allocator}, done = done})
	zgx_video_render_view_then(&rc, &o, video_built, video_view_enter, video_progress, video_view_done, video_view_error, &then.run, nil)
}
// A view's render told later: its run first, so the run's callbacks take it.
@(private)
Video_View_Then :: struct {
	run:  Video_Run,
	done: proc(report: Video_Render_Report, err: string),
}
// Its run entered only while the render works (in a page, a turn at a
// time): the app's own handlers, between, run in the app's.
@(private)
video_view_enter :: proc "c" (data, _: rawptr, entering: bool) {
	context = handler_context
	run := (^Video_Run)(data)
	if entering {video_enter(run)} else {video_leave(run)}
}
@(private)
video_view_done :: proc "c" (data, _: rawptr, r: ^Raw_Render_Report) {
	context = handler_context
	then := (^Video_View_Then)(data)
	done := then.done
	video_free(&then.run)
	free(then, then.run.allocator)
	done(report_of(r^), "")
}
@(private)
video_view_error :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	then := (^Video_View_Then)(data)
	done, err := then.done, strings.clone(string(at[:len]), context.temp_allocator)
	video_free(&then.run)
	free(then, then.run.allocator)
	done({}, err)
}

// The frame `clock` stands at, from its start (followed where it's read).
clock_frame :: proc(c: ^Video_Clock) -> f64 {return get_num(c.frame) - c.offset}
// Seconds since its start.
clock_seconds :: proc(c: ^Video_Clock) -> f64 {return clock_frame(c) / c.fps}
// From 0 at its start to 1 at its end.
clock_progress :: proc(c: ^Video_Clock) -> f64 {return clamp(clock_frame(c) / max(c.duration - 1, 1), 0, 1)}
// `video_interpolate` of its frame.
clock_map :: proc(c: ^Video_Clock, input, output: []f64, ease := Video_Ease.Linear, clamp := true) -> f64 {
	return video_interpolate(clock_frame(c), input, output, ease, clamp)
}
// `video_spring` at its frame.
clock_spring :: proc(c: ^Video_Clock, s: Video_Spring) -> f64 {return video_spring(clock_frame(c), c.fps, s)}

@(private)
Video_Sequence :: struct {
	clock: Video_Clock,
	build: Video_Build,
	data:  rawptr,
}
// Shows what `build` makes only from frame `from` of `clock`'s sequence
// (its parent's) for `duration` frames (on to the end, unsaid), its time
// starting then: what starts as it mounts starts then. Sequences nest, and
// their offsets add up.
video_sequence :: proc(parent: ^Video_Clock, from: f64, duration: Maybe(f64), build: Video_Build, data: rawptr = nil) -> Node {
	run := video_now
	if run == nil {panic("zgx: video_sequence outside a video's build")}
	s := new(Video_Sequence, run.allocator)
	append(&run.kept, rawptr(s))
	s^ = {{parent.frame, parent.offset + from, duration.? or_else max(f64), parent.fps}, build, data}
	shown := computed_bool_with(proc(s: ^Video_Sequence) -> bool {
		at := clock_frame(&s.clock)
		return at >= 0 && at < s.clock.duration
	}, s)
	own := [2]Raw_Prop {
		{prop = in_containers(EXTRA_SHOW_WHEN), tag = TAG_STATE_BOOL, a = u64(uintptr(shown))},
		{prop = in_containers(EXTRA_SHOW_THEN), tag = TAG_FN, a = u64(uintptr(rawptr(call_sequence))), b = u64(uintptr(s))},
	}
	return node(in_containers(KIND_SHOW), nil, own[:])
}
@(private)
call_sequence :: proc "c" (data: rawptr, _: rawptr, _: u64, out: ^Raw_Tree) {
	context = handler_context
	row_tree(proc(r: Row) -> Node {s := (^Video_Sequence)(r.data); return s.build(&s.clock, s.data)}, {data = data}, out)
}

// Time: easings, interpolation, springs.

// Common easings, from 0 to 1.
Video_Ease :: enum u32 {
	Linear,
	In_Quad,
	Out_Quad,
	In_Cubic,
	Out_Cubic,
	In_Out_Cubic,
	Out_Expo,
	// Passes its end and comes back.
	Out_Back,
}
video_ease :: proc(e: Video_Ease, x: f64) -> f64 {return zgx_video_ease(u32(e), x)}
// `x` mapped from `input` (rising) to `output` a piece at a time, each
// piece eased, held at the ends unless `clamp` is false. Lists of the same
// length, two or more (`x` itself otherwise).
video_interpolate_eased :: proc(x: f64, input, output: []f64, ease := Video_Ease.Linear, clamp := true) -> f64 {
	n := min(len(input), len(output))
	return zgx_video_interpolate(x, raw_data(input), raw_data(output), uint(n), u32(ease), nil, nil, clamp)
}
// The same, each piece eased by the app's own easing.
video_interpolate_with :: proc(x: f64, input, output: []f64, ease: proc(x: f64) -> f64, clamp := true) -> f64 {
	video_calls()
	n := min(len(input), len(output))
	own :: proc "c" (data: rawptr, x: f64) -> f64 {
		context = handler_context
		return (proc(x: f64) -> f64)(data)(x)
	}
	return zgx_video_interpolate(x, raw_data(input), raw_data(output), uint(n), 0, own, rawptr(ease), clamp)
}
video_interpolate :: proc {
	video_interpolate_eased,
	video_interpolate_with,
}
// A damped spring, as a function of the frame: from `from` to `to` (unsaid
// 1), how hard it pulls (100), how much it slows (10), how heavy it is (1),
// its speed at the start (spans a second), frames before it starts, and
// whether it holds at its end rather than passing it.
Video_Spring :: struct {
	from:                     f64,
	to:                       Maybe(f64),
	stiffness, damping, mass: f64,
	velocity, delay:          f64,
	no_overshoot:             bool,
}
@(private)
Raw_Video_Spring :: struct {
	from, to, stiffness, damping, mass, velocity, delay: f64,
	overshoot:                                           bool,
}
// Where `s` is at `frame` of a `fps` video, in closed form: any frame on
// its own, whichever came before.
video_spring :: proc(frame, fps: f64, s: Video_Spring) -> f64 {
	raw := Raw_Video_Spring {
		s.from,
		s.to.? or_else 1,
		s.stiffness if s.stiffness > 0 else 100,
		s.damping if s.damping > 0 else 10,
		s.mass if s.mass > 0 else 1,
		s.velocity,
		s.delay,
		!s.no_overshoot,
	}
	return zgx_video_spring(frame, fps, &raw)
}

// Stills.

// A composition's frame, drawn.
Video_Still :: distinct rawptr
// Frame `frame` of the script composition `options` name, drawn as a render
// of the whole would draw it, encoding nothing; with `max_width`, no wider
// than that many pixels (a thumbnail). `options.output` and `format` are
// unused.
render_still :: proc(options: Video_Render_Options, frame: int, max_width := 0) -> (Video_Still, string) {
	video_calls()
	o := raw_render_options(options)
	s := zgx_video_render_still(&o, u64(max(frame, 0)), u32(max(max_width, 0)), video_error, nil, nil)
	if s == nil {return nil, video_why()}
	return Video_Still(s), ""
}
// Its pixels (RGBA, a row at a time, lent while it lives), and size.
still_pixels :: proc(s: Video_Still) -> (pixels: []u8, width, height: int) {
	size: [2]u32
	n: uint
	at := zgx_video_still_pixels(rawptr(s), &size, &n)
	return at[:n], int(size[0]), int(size[1])
}
// Writes it as a PNG at `path`: why not, if it couldn't.
write_still_png :: proc(s: Video_Still, path: string) -> string {
	video_calls()
	if zgx_video_still_write_png(rawptr(s), raw_str(path), video_error, nil, nil) {return ""}
	return video_why()
}
release_still :: proc(s: Video_Still) {zgx_video_still_release(rawptr(s))}
// `render_still`, the still (yours to release) told to `done`, or why not
// (`err`, temporary), rather than returned: in a page (the library's
// `video-render`), once drawn through the browser's WebGPU at the page's
// later turns; on the desktop, before it returns.
render_still_then :: proc(options: Video_Render_Options, frame: int, done: proc(still: Video_Still, err: string), max_width := 0) {
	video_calls()
	o := raw_render_options(options)
	then := new_clone(Still_Then{done = done, allocator = context.allocator})
	zgx_video_render_still_then(&o, u64(max(frame, 0)), u32(max(max_width, 0)), still_then_done, still_then_error, then, nil)
}
@(private)
Still_Then :: struct {
	done:      proc(still: Video_Still, err: string),
	allocator: runtime.Allocator,
}
@(private)
still_then_done :: proc "c" (data, _: rawptr, still: rawptr) {
	context = handler_context
	then := (^Still_Then)(data)
	done := then.done
	free(then, then.allocator)
	done(Video_Still(still), "")
}
@(private)
still_then_error :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	then := (^Still_Then)(data)
	done := then.done
	free(then, then.allocator)
	done(nil, strings.clone(string(at[:len]), context.temp_allocator))
}
// `write_still_png`, `done` told once it's written, or why not (`err`,
// temporary): in a page, at its later turns, where the page may write (a
// folder `open_folder` gave, a file `save_file` gave); on the desktop,
// before it returns. `s` may be released once the call returns.
write_still_png_then :: proc(s: Video_Still, path: string, done: proc(err: string)) {
	video_calls()
	then := new_clone(Written_Then{done = done, allocator = context.allocator})
	zgx_video_still_write_png_then(rawptr(s), raw_str(path), written_then_done, written_then_error, then, nil)
}
@(private)
Written_Then :: struct {
	done:      proc(err: string),
	allocator: runtime.Allocator,
}
@(private)
written_then_done :: proc "c" (data, _: rawptr) {
	context = handler_context
	then := (^Written_Then)(data)
	done := then.done
	free(then, then.allocator)
	done("")
}
@(private)
written_then_error :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	then := (^Written_Then)(data)
	done := then.done
	free(then, then.allocator)
	done(strings.clone(string(at[:len]), context.temp_allocator))
}

// A composition a script declares: its name, measure and props (JSON: what
// it's given, its defaults, and what each may be), lent for the call.
Video_Composition_Info :: struct {
	id:                      string,
	using measure:           Video_Composition,
	props, defaults, schema: string,
}
@(private)
Raw_Composition_Info :: struct {
	id:                      Raw_Str,
	width, height:           f32,
	fps:                     f64,
	duration:                u64,
	props, defaults, schema: Raw_Str,
}
@(private)
info_of :: proc(c: ^Raw_Composition_Info) -> Video_Composition_Info {
	return {str_of(c.id), {c.width, c.height, c.fps, int(c.duration)}, str_of(c.props), str_of(c.defaults), str_of(c.schema)}
}
@(private)
Video_Each :: struct {
	f:    proc(c: Video_Composition_Info, data: rawptr),
	data: rawptr,
}
@(private)
video_each :: proc "c" (data, _: rawptr, c: ^Raw_Composition_Info) {
	context = handler_context
	each := (^Video_Each)(data)
	each.f(info_of(c), each.data)
}
// Tells `each` the compositions the script at `script` declares, the one
// named `selected` given `props` (JSON) over its defaults; nothing mounted
// or drawn. Why not, if it couldn't be read.
video_compositions :: proc(script: string, each: proc(c: Video_Composition_Info, data: rawptr), data: rawptr = nil, selected := "", props := "") -> string {
	video_calls()
	e := Video_Each{each, data}
	if zgx_video_compositions(raw_str(script), raw_str(selected), raw_str(props), video_each, video_error, &e, nil) {return ""}
	return video_why()
}

// Stages: a view drawn offscreen a frame at a time.

// A stage's size in points, pace, scale, background (0xRRGGBBAA;
// transparent keeps the view's alpha) and font files its text may name.
Video_Stage_Options :: struct {
	width, height: f32,
	fps:           f64,
	scale:         f32,
	background:    u32,
	fonts:         []string,
}
@(private)
Raw_Video_Stage_Options :: struct {
	width, height: f32,
	fps:           f64,
	scale:         f32,
	background:    u32,
	fonts:         [^]Raw_Str,
	font_count:    uint,
}
// A view on a virtual clock of its own: each step one frame's time, for
// animations, timers and shaders alike. The thread's clock is the stage's
// while it lives: one stage a thread at a time.
Video_Stage :: struct {
	raw:  rawptr,
	run:  Video_Run,
	// A film's stage, lent.
	lent: bool,
}
@(private)
stage_built :: proc "c" (data, _: rawptr, rt: Raw_Runtime) -> Raw_View {
	context = handler_context
	run := (^Video_Run)(data)
	run.rt, current_runtime = rt, rt
	return take(run.build(nil, run.data))
}
// `build`'s view (given no clock) on a stage of its own, standing at frame
// 0; or why not.
video_stage :: proc(options: Video_Stage_Options, build: Video_Build, data: rawptr = nil, allocator := context.allocator) -> (^Video_Stage, string) {
	video_calls()
	s := new(Video_Stage, allocator)
	s.run = {build = build, data = data, allocator = allocator}
	fonts := make([]Raw_Str, len(options.fonts), context.temp_allocator)
	for f, i in options.fonts {fonts[i] = raw_str(f)}
	o := Raw_Video_Stage_Options{options.width, options.height, options.fps, options.scale, options.background, raw_data(fonts), uint(len(fonts))}
	video_enter(&s.run)
	s.raw = zgx_video_stage_new(&o, stage_built, video_error, &s.run, nil)
	video_leave(&s.run)
	if s.raw == nil {
		video_free(&s.run)
		free(s, allocator)
		return nil, video_why()
	}
	return s, ""
}
stage_frame :: proc(s: ^Video_Stage) -> int {return int(zgx_video_stage_frame(s.raw))}
// Its time at `frame`, in seconds.
stage_time_of :: proc(s: ^Video_Stage, frame: int) -> f64 {return zgx_video_stage_time_of(s.raw, u64(max(frame, 0)))}
stage_pixel_size :: proc(s: ^Video_Stage) -> (width, height: int) {
	size: [2]u32
	zgx_video_stage_pixel_size(s.raw, &size)
	return int(size[0]), int(size[1])
}
// On a frame, drawing nothing: why not, if the view failed.
stage_step :: proc(s: ^Video_Stage) -> string {
	video_calls()
	video_enter(&s.run)
	defer video_leave(&s.run)
	if zgx_video_stage_step(s.raw, false, 0, video_error, nil, nil) {return ""}
	return video_why()
}
// On to `frame` (behind it, it stays), drawing nothing.
stage_step_to :: proc(s: ^Video_Stage, frame: int) -> string {
	video_calls()
	video_enter(&s.run)
	defer video_leave(&s.run)
	if zgx_video_stage_step(s.raw, true, u64(max(frame, 0)), video_error, nil, nil) {return ""}
	return video_why()
}
// Runs what is due without moving its clock.
stage_settle :: proc(s: ^Video_Stage) {
	video_calls()
	video_enter(&s.run)
	defer video_leave(&s.run)
	zgx_video_stage_settle(s.raw)
}
// The GPU stages and films draw with, `done` told once it's there (or why
// not: `err`, temporary): on the desktop at once; in a page (the library's
// `video-render`), the device the page asks the browser for, once given.
// A page's stages and films are made after.
video_gpu_then :: proc(done: proc(err: string)) {
	video_calls()
	then := new_clone(Written_Then{done = done, allocator = context.allocator})
	zgx_video_gpu_then(written_then_done, written_then_error, then, nil)
}
// `stage_draw`, `done` told once drawn into `out` (or why not: `err`,
// temporary) rather than returned: in a page (`video-render`), at its
// later turns, the stage's view built only while it draws; on the desktop,
// before it returns. `s` and `out` stay live, and `s` unused, until then.
stage_draw_then :: proc(s: ^Video_Stage, out: []u8, done: proc(err: string)) {
	video_calls()
	then := new_clone(Written_Then{done = done, allocator = context.allocator})
	zgx_video_stage_draw_then(s.raw, raw_data(out), uint(len(out)), video_view_enter, drawn_then_done, drawn_then_error, &s.run, then)
}
// `film_draw`, told as `stage_draw_then` tells.
film_draw_then :: proc(f: ^Video_Film, frame: int, out: []u8, done: proc(err: string), hold_timeout: f64 = 60) {
	video_calls()
	then := new_clone(Written_Then{done = done, allocator = context.allocator})
	zgx_video_film_draw_then(f.raw, u64(max(frame, 0)), hold_timeout, raw_data(out), uint(len(out)), video_view_enter, drawn_then_done, drawn_then_error, &f.stage.run, then)
}
// A draw's `done`, given as `user` (`data` is the run it enters).
@(private)
drawn_then_done :: proc "c" (_, user: rawptr) {written_then_done(user, nil)}
@(private)
drawn_then_error :: proc "c" (_, user: rawptr, at: [^]u8, len: uint) {written_then_error(user, nil, at, len)}
// Draws the frame it stands at into `out` (RGBA, premultiplied, `width *
// height * 4` bytes as `stage_pixel_size` measures).
stage_draw :: proc(s: ^Video_Stage, out: []u8) -> string {
	video_calls()
	video_enter(&s.run)
	defer video_leave(&s.run)
	if zgx_video_stage_draw(s.raw, raw_data(out), uint(len(out)), video_error, nil, nil) {return ""}
	return video_why()
}
release_stage :: proc(s: ^Video_Stage) {
	video_calls()
	if s.lent {return}
	zgx_video_stage_release(s.raw)
	video_free(&s.run)
	free(s, s.run.allocator)
}

// Films: a composition's frames of a file, on a stage.

// How a composition's frames become a file's: its frames a second, the
// stage's ticks a frame, and those blended.
Video_Ticks :: struct {
	output_fps:         f64,
	per_frame, samples: u32,
}
// `options`' timing (`fps`, `samples`, `shutter`) of a composition at `fps`.
video_ticks :: proc(fps: f64, options: Video_Render_Options) -> Video_Ticks {
	return zgx_video_ticks(fps, options.fps, u32(max(options.samples, 0)), options.shutter)
}
Video_Film :: struct {
	raw:   rawptr,
	stage: Video_Stage,
}
// `c`, `build`'s view at each frame, as a film of the file `options`
// describe (its timing, scale and transparency), standing at its first
// frame; or why not.
video_film :: proc(c: Video_Composition, options: Video_Render_Options, build: Video_Build, data: rawptr = nil, allocator := context.allocator) -> (^Video_Film, string) {
	video_calls()
	f := new(Video_Film, allocator)
	f.stage.run = {build = build, data = data, allocator = allocator}
	o, rc := raw_render_options(options), raw_composition(c)
	video_enter(&f.stage.run)
	f.raw = zgx_video_film_new(&rc, &o, video_built, video_error, &f.stage.run, nil)
	video_leave(&f.stage.run)
	return filmed(f)
}
// The script composition `options` name, given their props, scale and
// timing, as a film; or why not.
script_film :: proc(options: Video_Render_Options, allocator := context.allocator) -> (^Video_Film, string) {
	video_calls()
	f := new(Video_Film, allocator)
	f.stage.run = {allocator = allocator}
	o := raw_render_options(options)
	f.raw = zgx_video_film_of_script(&o, video_error, nil, nil)
	return filmed(f)
}
@(private)
filmed :: proc(f: ^Video_Film) -> (^Video_Film, string) {
	video_calls()
	if f.raw == nil {
		video_free(&f.stage.run)
		free(f, f.stage.run.allocator)
		return nil, video_why()
	}
	f.stage.raw = zgx_video_film_stage(f.raw)
	f.stage.lent = true
	return f, ""
}
// How many frames its file has, the one it stands at, and its ticks.
film_frames :: proc(f: ^Video_Film) -> (total, at: int, ticks: Video_Ticks) {
	now: u64
	total = int(zgx_video_film_frames(f.raw, &ticks, &now))
	return total, int(now), ticks
}
// On to the file's frame `frame` (or, `composition`, until it has stood at
// the composition's), drawing nothing.
film_step_to :: proc(f: ^Video_Film, frame: int, composition := false) -> string {
	video_calls()
	video_enter(&f.stage.run)
	defer video_leave(&f.stage.run)
	if zgx_video_film_step_to(f.raw, u64(max(frame, 0)), composition, video_error, nil, nil) {return ""}
	return video_why()
}
// Whether its stage's ticks are longer than the composition's frames, so
// it may never stand inside some (what mounts only there never mounts).
film_skips_frames :: proc(f: ^Video_Film) -> bool {return zgx_video_film_skips_frames(f.raw)}
// The file's frame `frame` drawn into `out` (RGBA, premultiplied, as its
// stage measures): samples blended, what holds it waited for.
film_draw :: proc(f: ^Video_Film, frame: int, out: []u8, hold_timeout: f64 = 60) -> string {
	video_calls()
	video_enter(&f.stage.run)
	defer video_leave(&f.stage.run)
	if zgx_video_film_draw(f.raw, u64(max(frame, 0)), hold_timeout, raw_data(out), uint(len(out)), video_error, nil, nil) {return ""}
	return video_why()
}
// A script's film: the composition it plays (lent for the call); not ok
// for a view built here.
film_composition :: proc(f: ^Video_Film, each: proc(c: Video_Composition_Info, data: rawptr), data: rawptr = nil) -> bool {
	video_calls()
	e := Video_Each{each, data}
	return zgx_video_film_composition(f.raw, video_each, &e, nil)
}
// A sequence a script has shown: its name, first frame, and length (none,
// on to the end).
Video_Track :: struct {
	name:     string,
	from:     int,
	duration: Maybe(int),
}
// A script's film: the sequences it has shown so far (names in
// `allocator`).
film_tracks :: proc(f: ^Video_Film, allocator := context.allocator) -> []Video_Track {
	video_calls()
	out := make([dynamic]Video_Track, allocator)
	zgx_video_film_tracks(f.raw, video_track, &out, nil)
	return out[:]
}
delete_tracks :: proc(tracks: []Video_Track, allocator := context.allocator) {
	for t in tracks {delete(t.name, allocator)}
	delete(tracks, allocator)
}
@(private)
video_track :: proc "c" (data, _: rawptr, name: [^]u8, len: uint, from: u64, duration: i64) {
	context = handler_context
	out := (^[dynamic]Video_Track)(data)
	t := Video_Track{strings.clone(string(name[:len]), out.allocator), int(from), nil}
	if duration >= 0 {t.duration = int(duration)}
	append(out, t)
}
// A sound placed in a video: its file, first frame, length (none: as long
// as it runs), frames of it skipped, volume (and, given, its volume at each
// frame from its start), fades in frames, whether it repeats, and whether
// a missing one is silence.
Video_Audio_Clip :: struct {
	src:                    string,
	from:                   int,
	duration:               Maybe(int),
	trim:                   int,
	volume:                 f64,
	fade_in, fade_out:      int,
	looped, optional:       bool,
	volumes:                []f32,
}
@(private)
Raw_Audio_Clip :: struct {
	src:               Raw_Str,
	from:              u64,
	timed:             bool,
	duration, trim:    u64,
	volume:            f64,
	fade_in, fade_out: u64,
	looped, optional:  bool,
	volumes:           [^]f32,
	volumes_len:       uint,
}
// A script's film: the sounds it has placed so far (in `allocator`; free
// with `delete_audio_clips`).
film_audio :: proc(f: ^Video_Film, allocator := context.allocator) -> []Video_Audio_Clip {
	video_calls()
	out := make([dynamic]Video_Audio_Clip, allocator)
	zgx_video_film_audio(f.raw, proc "c" (data, _: rawptr, c: ^Raw_Audio_Clip) {
			context = handler_context
			out := (^[dynamic]Video_Audio_Clip)(data)
			a := Video_Audio_Clip {
				src      = strings.clone(str_of(c.src), out.allocator),
				from     = int(c.from),
				trim     = int(c.trim),
				volume   = c.volume,
				fade_in  = int(c.fade_in),
				fade_out = int(c.fade_out),
				looped   = c.looped,
				optional = c.optional,
			}
			if c.timed {a.duration = int(c.duration)}
			if c.volumes_len > 0 {
				a.volumes = make([]f32, c.volumes_len, out.allocator)
				copy(a.volumes, c.volumes[:c.volumes_len])
			}
			append(out, a)
		}, &out, nil)
	return out[:]
}
delete_audio_clips :: proc(clips: []Video_Audio_Clip, allocator := context.allocator) {
	for c in clips {
		delete(c.src, allocator)
		delete(c.volumes, allocator)
	}
	delete(clips, allocator)
}
release_film :: proc(f: ^Video_Film) {
	video_calls()
	zgx_video_film_release(f.raw)
	video_free(&f.stage.run)
	free(f, f.stage.run.allocator)
}

// Formats and encoding.

// The format a name says (`h264`, `hevc`, `prores`, `vp9` or `webm`, `av1`,
// `png`, `gif`); not ok for none.
video_format_named :: proc(name: string) -> (Video_Format, bool) {
	f := Video_Format(zgx_video_format_named(raw_str(name)))
	return f, f != .By_Extension
}
// The format an output path's extension says; not ok for none.
video_format_of_path :: proc(path: string) -> (Video_Format, bool) {
	f := Video_Format(zgx_video_format_of_path(raw_str(path)))
	return f, f != .By_Extension
}
// Whether it keeps alpha.
video_format_has_alpha :: proc(f: Video_Format) -> bool {return zgx_video_format_is(u32(f), 0)}
// Whether ffmpeg encodes it, its sound muxed in.
video_format_is_encoded :: proc(f: Video_Format) -> bool {return zgx_video_format_is(u32(f), 1)}
// ffmpeg's path (temporary): not ok if there's none, on the PATH or where a
// package manager puts it.
ffmpeg_path :: proc() -> (string, bool) {
	video_calls()
	found := zgx_video_ffmpeg(video_error, nil, nil)
	return video_why(), found
}
// Pixels premultiplied by their alpha (as `stage_draw` and `film_draw`
// give them) made straight, in place.
straighten_pixels :: proc(pixels: []u8) {
	for i := 0; i + 3 < len(pixels); i += 4 {
		alpha := u32(pixels[i + 3])
		if alpha == 0 || alpha == 255 {continue}
		for c in 0 ..< 3 {
			pixels[i + c] = u8(min((u32(pixels[i + c]) * 255 + alpha / 2) / alpha, 255))
		}
	}
}
// Whether `path` names a frame pattern (holding "%04d") or a directory (its
// name with no extension) rather than a file: where `render_video` writes
// a PNG a frame.
video_is_sequence :: proc(path: string) -> bool {
	if strings.contains(path, "%04d") {return true}
	name := strings.trim_right(path, "/")
	when ODIN_OS == .Windows {name = strings.trim_right(name, "\\/")}
	if at := strings.last_index_any(name, "/\\" when ODIN_OS == .Windows else "/"); at >= 0 {name = name[at + 1:]}
	if name == ".." {return true}
	return strings.last_index_byte(name, '.') <= 0
}
// Joins `parts` (segments of one encoding in `format`, in order) into
// `output` without encoding them again, muxing the WAV at `audio` in if
// given; why not, if ffmpeg couldn't.
concat_encoded :: proc(parts: []string, output: string, format: Video_Format, audio := "") -> string {
	video_calls()
	raw := make([]Raw_Str, len(parts), context.temp_allocator)
	for p, i in parts {raw[i] = raw_str(p)}
	if zgx_video_concat(raw_data(raw), uint(len(raw)), raw_str(output), u32(format), raw_str(audio), video_error, nil, nil) {return ""}
	return video_why()
}
@(private)
video_text :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	(^string)(data)^ = strings.clone(string(at[:len]), context.temp_allocator)
}
// `concat_encoded`, `done` told once written (or why not: `err`,
// temporary): in a page, which reads back MP4s and WebMs this library
// wrote (of one encoding) and joins them itself, where the page may
// write; on the desktop, before it returns.
concat_encoded_then :: proc(parts: []string, output: string, format: Video_Format, done: proc(err: string), audio := "") {
	video_calls()
	raw := make([]Raw_Str, len(parts), context.temp_allocator)
	for p, i in parts {raw[i] = raw_str(p)}
	then := new_clone(Written_Then{done = done, allocator = context.allocator})
	zgx_video_concat_then(raw_data(raw), uint(len(raw)), raw_str(output), u32(format), raw_str(audio), written_then_done, written_then_error, then, nil)
}
// The file the script at `path` starts at (in the temporary allocator):
// `path` if a file, else its directory's video.luau, app.luau, main.luau
// or init.luau; why not, with none.
video_entry_of :: proc(path: string) -> (entry: string, err: string) {
	video_calls()
	if zgx_video_entry_of(raw_str(path), video_text, video_error, &entry, nil) {return entry, ""}
	return "", video_why()
}

// A script followed as it's saved: loaded again, showing nothing, when a
// file of it changes, as the system says (nothing polls), on this thread's
// tasks (an app's, or a headless interface's once it mounts), until
// `release_script_watch`.
Video_Script_Watch :: distinct rawptr
@(private)
Script_Watch_Calls :: struct {
	changed: proc(data: rawptr),
	failed:  proc(why: string, data: rawptr),
	data:    rawptr,
}
@(private)
call_watch_changed :: proc "c" (data, _: rawptr) {
	context = handler_context
	c := (^Script_Watch_Calls)(data)
	if c.changed != nil {c.changed(c.data)}
}
@(private)
call_watch_failed :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	c := (^Script_Watch_Calls)(data)
	if c.failed != nil {c.failed(string(at[:len]), c.data)}
}
@(private)
call_watch_free :: proc "c" (data, _: rawptr) {
	context = handler_context
	free((^Script_Watch_Calls)(data))
}
// Follows the script at `script` (a file, or a directory holding
// video.luau): `changed` is told as each load lists its compositions
// (`script_watch_compositions` reads them), the first before this returns,
// and `failed` a load's error. Why not, with no script there.
video_script_watch :: proc(script: string, changed: proc(data: rawptr), failed: proc(why: string, data: rawptr) = nil, data: rawptr = nil) -> (Video_Script_Watch, string) {
	video_calls()
	calls := new(Script_Watch_Calls)
	calls^ = {changed, failed, data}
	w := zgx_video_watch_new(raw_str(script), call_watch_changed, call_watch_failed, video_error, calls, nil, call_watch_free)
	if w == nil {return nil, video_why()}
	return Video_Script_Watch(w), ""
}
// What the script last declared, each to `each`; how many.
script_watch_compositions :: proc(w: Video_Script_Watch, each: proc(c: Video_Composition_Info, data: rawptr), data: rawptr = nil) -> int {
	video_calls()
	e := Video_Each{each, data}
	return int(zgx_video_watch_compositions(rawptr(w), video_each, &e, nil))
}
// Stops following it, and lets it go.
release_script_watch :: proc(w: Video_Script_Watch) {zgx_video_watch_release(rawptr(w))}

// How to write a video: its format (by `output`'s extension unsaid), where,
// its size in pixels, frames a second, constant quality (16, lower
// better), a WAV to mux in, and the number a PNG sequence's first frame
// takes.
Encode_Options :: struct {
	format:        Video_Format,
	output:        string,
	width, height: int,
	fps:           f64,
	quality:       int,
	audio:         string,
	first_index:   int,
}
@(private)
Raw_Encode_Options :: struct {
	format:        u32,
	output:        Raw_Str,
	width, height: u32,
	fps:           f64,
	quality:       u32,
	audio:         Raw_Str,
	first_index:   uint,
}
// Frames going to an encoder on a thread of its own.
Video_Sink :: distinct rawptr
// Starts writing a video; or why not.
start_encode :: proc(o: Encode_Options) -> (Video_Sink, string) {
	video_calls()
	raw := Raw_Encode_Options{u32(o.format), raw_str(o.output), u32(max(o.width, 0)), u32(max(o.height, 0)), o.fps, u32(max(o.quality, 0)), raw_str(o.audio), uint(max(o.first_index, 0))}
	s := zgx_video_sink_start(&raw, video_error, nil, nil)
	if s == nil {return nil, video_why()}
	return Video_Sink(s), ""
}
// Queues a frame (RGBA, premultiplied), waiting while the encoder is
// behind: why not, if it stopped.
encode_frame :: proc(s: Video_Sink, pixels: []u8) -> string {
	video_calls()
	if zgx_video_sink_push(rawptr(s), raw_data(pixels), uint(len(pixels)), video_error, nil, nil) {return ""}
	return video_why()
}
// Every frame sent: waits for the file, and lets go of `s`.
finish_encode :: proc(s: Video_Sink) -> string {
	video_calls()
	if zgx_video_sink_finish(rawptr(s), video_error, nil, nil) {return ""}
	return video_why()
}
// `start_encode`, the encoder told to `done` (or why not: `err`,
// temporary) rather than returned: in a page (the library's
// `video-render`), the browser's encoder, once open (H.264, HEVC, VP9 or
// AV1; PNGs and GIFs written by the library); on the desktop, before it
// returns.
start_encode_then :: proc(o: Encode_Options, done: proc(s: Video_Sink, err: string)) {
	video_calls()
	raw := Raw_Encode_Options{u32(o.format), raw_str(o.output), u32(max(o.width, 0)), u32(max(o.height, 0)), o.fps, u32(max(o.quality, 0)), raw_str(o.audio), uint(max(o.first_index, 0))}
	then := new_clone(Sink_Then{done = done, allocator = context.allocator})
	zgx_video_sink_start_then(&raw, sink_then_done, sink_then_error, then, nil)
}
@(private)
Sink_Then :: struct {
	done:      proc(s: Video_Sink, err: string),
	allocator: runtime.Allocator,
}
@(private)
sink_then_done :: proc "c" (data, _: rawptr, sink: rawptr) {
	context = handler_context
	then := (^Sink_Then)(data)
	done := then.done
	free(then, then.allocator)
	done(Video_Sink(sink), "")
}
@(private)
sink_then_error :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	then := (^Sink_Then)(data)
	done := then.done
	free(then, then.allocator)
	done(nil, strings.clone(string(at[:len]), context.temp_allocator))
}
// `encode_frame`, `done` told once the encoder has the frame (copied at
// the call), or why not: in a page, at its later turns; on the desktop,
// before it returns. The next frame waits for `done`.
encode_frame_then :: proc(s: Video_Sink, pixels: []u8, done: proc(err: string)) {
	video_calls()
	then := new_clone(Written_Then{done = done, allocator = context.allocator})
	zgx_video_sink_push_then(rawptr(s), raw_data(pixels), uint(len(pixels)), written_then_done, written_then_error, then, nil)
}
// `finish_encode`, `done` told once the file is written (or why not): in a
// page, where the page may write (a folder `open_folder` gave, a file
// `save_file` gave), the WAV in `audio` read among the app's files or
// there; on the desktop, before it returns. Lets go of `s` at the call.
finish_encode_then :: proc(s: Video_Sink, done: proc(err: string)) {
	video_calls()
	then := new_clone(Written_Then{done = done, allocator = context.allocator})
	zgx_video_sink_finish_then(rawptr(s), written_then_done, written_then_error, then, nil)
}

// Sounds: decoded, mixed, analysed for drawing.

// The rate of a video's sounds: interleaved stereo, samples a second.
VIDEO_SAMPLE_RATE :: 48_000
// Decoded sound: interleaved stereo at 48 kHz.
Video_Sound :: distinct rawptr
// The sound file at `path`, decoded (WAV; others through ffmpeg, or
// macOS's afconvert; in a page, a WAV among the app's files); or why not.
decode_video_sound :: proc(path: string) -> (Video_Sound, string) {
	video_calls()
	s := zgx_video_sound_decode(raw_str(path), video_error, nil, nil)
	if s == nil {return nil, video_why()}
	return Video_Sound(s), ""
}
// Interleaved stereo samples at 48 kHz, copied, as a sound.
video_sound :: proc(samples: []f32) -> Video_Sound {return Video_Sound(zgx_video_sound_new(raw_data(samples), uint(len(samples))))}
// Its samples, lent while it lives.
video_sound_samples :: proc(s: Video_Sound) -> []f32 {
	n: uint
	at := zgx_video_sound_samples(rawptr(s), &n)
	return at[:n]
}
release_video_sound :: proc(s: Video_Sound) {zgx_video_sound_release(rawptr(s))}
// How bars read loudness: the lowest and highest frequency shown, hertz
// (40, 16,000), and the quietest level that shows, decibels (-70).
Video_Bars :: struct {
	low, high, floor_db: f32,
}
// `s`'s spectrum at `seconds`, as `len(out)` values from 0 to 1 in bands
// spaced as hearing spaces pitch: a function of the sound and the time
// alone.
video_bars :: proc(s: Video_Sound, seconds: f64, out: []f32, bars := Video_Bars{}) {
	raw := struct {
		count:               uint,
		low, high, floor_db: f32,
	}{uint(len(out)), bars.low if bars.low > 0 else 40, bars.high if bars.high > 0 else 16_000, bars.floor_db if bars.floor_db < 0 else -70}
	zgx_video_bars(rawptr(s), seconds, &raw, raw_data(out))
}
// Its loudness at `seconds`, from 0 (silence, or `floor_db` and below) to 1
// (a full-scale sine).
video_level :: proc(s: Video_Sound, seconds: f64, floor_db: f32 = -70) -> f32 {return zgx_video_level(rawptr(s), seconds, floor_db)}
// Its waveform from `seconds` for `span` seconds, as `len(out)` peaks from
// -1 to 1.
video_waveform :: proc(s: Video_Sound, seconds, span: f64, out: []f32) {
	zgx_video_waveform(rawptr(s), seconds, span, raw_data(out), uint(len(out)))
}
// `clips` mixed for a video of `frames` frames at `fps`, as a sound: each
// file decoded once, one that can't be silence.
mix_video_audio :: proc(clips: []Video_Audio_Clip, fps: f64, frames: int) -> Video_Sound {
	raw := make([]Raw_Audio_Clip, len(clips), context.temp_allocator)
	for c, i in clips {
		d, timed := c.duration.?
		raw[i] = {raw_str(c.src), u64(max(c.from, 0)), timed, u64(max(d, 0)), u64(max(c.trim, 0)), c.volume, u64(max(c.fade_in, 0)), u64(max(c.fade_out, 0)), c.looped, c.optional, raw_data(c.volumes), uint(len(c.volumes))}
	}
	return Video_Sound(zgx_video_mix(raw_data(raw), uint(len(raw)), fps, u64(max(frames, 0))))
}
// Interleaved stereo samples at 48 kHz written as a 24-bit WAV at `path`.
// A page has no disk to write at once: `wav_bytes`, then `write_file`.
write_wav :: proc(path: string, samples: []f32) -> string {
	video_calls()
	if zgx_video_write_wav(raw_str(path), raw_data(samples), uint(len(samples)), video_error, nil, nil) {return ""}
	return video_why()
}
// Interleaved stereo samples at 48 kHz as a 24-bit WAV file's bytes (in
// `allocator`).
wav_bytes :: proc(samples: []f32, allocator := context.allocator) -> []u8 {
	out := Video_Bytes{allocator = allocator}
	zgx_video_wav_bytes(raw_data(samples), uint(len(samples)), proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
			context = handler_context
			out := (^Video_Bytes)(data)
			out.bytes = make([]u8, len, out.allocator)
			copy(out.bytes, at[:len])
		}, &out, nil)
	return out.bytes
}
@(private)
Video_Bytes :: struct {
	bytes:     []u8,
	allocator: runtime.Allocator,
}

// A caption: shown from `start` to `end` seconds, saying `text` (its lines
// joined by `\n`, tags taken out).
Video_Cue :: struct {
	start, end: f64,
	text:       string,
}
// The cues of an SRT or WebVTT file's text, in order of their start (in
// `allocator`; free with `delete_cues`).
parse_captions :: proc(text: string, allocator := context.allocator) -> []Video_Cue {
	video_calls()
	out := make([dynamic]Video_Cue, allocator)
	zgx_video_captions(raw_str(text), proc "c" (data, _: rawptr, start, end: f64, at: [^]u8, len: uint) {
			context = handler_context
			out := (^[dynamic]Video_Cue)(data)
			append(out, Video_Cue{start, end, strings.clone(string(at[:len]), out.allocator)})
		}, &out, nil)
	return out[:]
}
delete_cues :: proc(cues: []Video_Cue, allocator := context.allocator) {
	for c in cues {delete(c.text, allocator)}
	delete(cues, allocator)
}

// A player: a script's compositions playing live in any app.

// A composition playing live: its frames made on a thread of its own, on
// that thread's virtual clock, through the film a render uses, so what
// plays is what a render writes. `player_view` shows it. Nothing runs
// while it's neither playing nor asked for a frame. In a page (no GPU to
// draw frames with, no thread to draw them on) it's a live preview: its
// view is the composition itself, placed at each frame as it plays, and
// what moves on the clock (a tween, a timer) moves on the app's.
Video_Player :: struct {
	raw:     rawptr,
	on:      proc(e: Player_Event, data: rawptr),
	on_data: rawptr,
}
// What a player's thread told: a frame drawn (its pixels lent for the
// call: none where its view shows the system's pixel buffers), a
// composition opened (`text` its name), the sequences shown changed,
// playing stopped, or why it couldn't go on (`text`).
Player_Event_Kind :: enum u32 {
	Frame,
	Opened,
	Tracks,
	Stopped,
	Error,
}
Player_Event :: struct {
	kind:          Player_Event_Kind,
	frame:         int,
	width, height: int,
	pixels:        []u8,
	text:          string,
}
@(private)
Raw_Player_Event :: struct {
	kind:          u32,
	frame:         u64,
	width, height: u32,
	pixels:        [^]u8,
	pixels_len:    uint,
	text:          Raw_Str,
}
// A player of the script at `path` (a file, or a directory holding
// `video.luau`; in a page, among the app's files), drawing `scale` pixels
// a point (no wider than 1280; in a page, shown `scale` times its size),
// showing nothing until `player_open`; or why not.
video_player :: proc(path: string, scale: f32 = 1) -> (^Video_Player, string) {
	video_calls()
	raw := zgx_video_player_new(current_runtime, raw_str(path), scale, video_error, nil, nil)
	if raw == nil {return nil, video_why()}
	p := new(Video_Player)
	p.raw = raw
	return p, ""
}
// What it shows, scaled to fit the box it's given (give it a size).
player_view :: proc(p: ^Video_Player, args: []Arg = nil) -> Node {
	n: uint
	at := zgx_video_player_name(p.raw, &n)
	return host_view(string(at[:n]), args)
}
// Hears what its thread tells, while its view shows it.
player_listen :: proc(p: ^Video_Player, f: proc(e: Player_Event, data: rawptr), data: rawptr = nil) {
	p.on, p.on_data = f, data
	zgx_video_player_listen(p.raw, proc "c" (data, _: rawptr, e: ^Raw_Player_Event) {
			context = handler_context
			p := (^Video_Player)(data)
			if p.on == nil {return}
			p.on({Player_Event_Kind(e.kind), int(e.frame), int(e.width), int(e.height), e.pixels[:e.pixels_len], str_of(e.text)}, p.on_data)
		}, p, nil)
}
// Shows composition `id` with `props` (JSON) over its defaults, at
// `frame`.
player_open :: proc(p: ^Video_Player, id: string, props := "", frame := 0) -> string {
	video_calls()
	if zgx_video_player_open(p.raw, raw_str(id), raw_str(props), u64(max(frame, 0)), video_error, nil, nil) {return ""}
	return video_why()
}
player_seek :: proc(p: ^Video_Player, frame: int) {zgx_video_player_seek(p.raw, u64(max(frame, 0)))}
// Plays at real speed, or stops.
player_play :: proc(p: ^Video_Player, on := true) {zgx_video_player_set(p.raw, 0, on)}
// Plays again from its start at its end (on to begin with), or stops there.
player_loop :: proc(p: ^Video_Player, on := true) {zgx_video_player_set(p.raw, 1, on)}
// Whether what it shows is seen: unseen, it draws nothing (its view says
// so itself).
player_watch :: proc(p: ^Video_Player, seen := true) {zgx_video_player_set(p.raw, 2, seen)}
// Builds the script again (it changed), staying at its frame.
player_reload :: proc(p: ^Video_Player) {zgx_video_player_reload(p.raw)}
// The frame it shows, and whether it plays (followed where read).
player_frame :: proc(p: ^Video_Player) -> (frame: int, playing: bool) {
	frame = int(zgx_video_player_frame(p.raw, &playing))
	return
}
// Why it couldn't go on (temporary), until it can (followed where read).
player_error :: proc(p: ^Video_Player) -> (why: string, failed: bool) {
	video_calls()
	failed = zgx_video_player_error(p.raw, video_error, nil, nil)
	return video_why(), failed
}
// What it opened, as `video_compositions` tells one (lent for the call):
// not ok before it opens one. Followed where read.
player_composition :: proc(p: ^Video_Player, each: proc(c: Video_Composition_Info, data: rawptr), data: rawptr = nil) -> bool {
	video_calls()
	e := Video_Each{each, data}
	return zgx_video_player_composition(p.raw, video_each, &e, nil)
}
// The sequences shown so far (names in `allocator`), followed where read.
player_tracks :: proc(p: ^Video_Player, allocator := context.allocator) -> []Video_Track {
	video_calls()
	out := make([dynamic]Video_Track, allocator)
	zgx_video_player_tracks(p.raw, video_track, &out, nil)
	return out[:]
}
// Lets go of it: its thread stops, its view shows nothing.
release_player :: proc(p: ^Video_Player) {
	video_calls()
	zgx_video_player_release(p.raw)
	free(p)
}
