// An Odin app in a page, as scripts/odin_web_smoke.py drives it in headless
// Chrome: its text shown, a button's press counted, f16 converted both
// ways through Odin's runtime helpers (wasm has no f16: compiler_builtins
// defines the same helpers, and the link must take Odin's, not trap),
// messages read from its locales folder, which build.sh puts in the page,
// work off the app's thread (`ui.background`: in a page, its next turn,
// once `main` has returned) posting what it made back to the interface, a
// PNG decoded (`ui.decode_image`) as on the desktop, and a drawing made into
// a PNG (`ui.render_canvas`: the page's Canvas 2D on a canvas no one sees)
// and decoded back, a menu the app opens (`ui.show_context_menu`: an
// in-page menu) whose item's action comes to its handler, a file picked in
// the browser's picker read (`ui.open_files`, `ui.read_file`), files saved
// through the browser's save picker and as a download (`ui.save_file`,
// `ui.write_file`), a prompt answered in the page (`ui.prompt`), and a
// folder of the page's own written, listed and read (`ui.open_folder`,
// `ui.list_folder`), kept and found again after the page reloads
// (`ui.remember_folder`, `ui.remembered_folder`), and other windows as
// panels over the page: one opened (`ui.open_window`), renamed, its close
// asked about and heard (`ui.on_close_request`, `ui.on_window_closed`),
// and one declared (`ui.window`), open while its state is true. And video
// as a page has it: a WAV among its files decoded, measured as a drawing
// would and made into a WAV's bytes again, a format's name read, a
// script's compositions listed, and one previewed live: opened, sought
// and played. And a 3D scene (`ui.scene3d`), drawn through the browser's
// WebGPU into a canvas: a red cube, lit, on a dark gray background. And a
// composition exported to a WebM in the page's folder
// (`ui.render_video_then`), and a view's composition to PNGs there
// (`ui.render_view_then`), and a still of a composition drawn, no wider
// than 32 pixels, and written as a PNG there (`ui.render_still_then`,
// `ui.write_still_png_then`), and a stage and a script's film drawn once
// the page's GPU is there (`ui.video_gpu_then`, `ui.stage_draw_then`,
// `ui.film_draw_then`), and frames encoded by the browser into a WebM there
// and joined to itself, a WAV in place of its sound (`ui.start_encode_then`,
// `ui.encode_frame_then`, `ui.finish_encode_then`, `ui.concat_encoded_then`).
//
//	bindings/odin/web/build.sh bindings/odin/tests/web target/odin-web-hello \
//	  -collection:lib=bindings/odin -collection:foreign=<folder>
//	python3 scripts/odin_web_smoke.py target/odin-web-hello
package hello

import "core:fmt"
import "core:strings"
import ui "lib:zgx"

LOCALES :: #directory + "/locales"
// A composition (`video.luau`) and a sound: a 200 Hz square at half scale
// for 0.125 seconds, then as long of silence.
VIDEO :: #directory + "/video"
// Two pixels: opaque red, then half-transparent blue.
TWO :: #load("two.png")

count: ui.Int
done: ui.Str
menu_said: ui.Str
file_said: ui.Str
saved_said: ui.Str
asked: ui.Str
folder_said: ui.Str
folder_path: string
folder_listed: string
export_said: ui.Str
view_said: ui.Str
still_said: ui.Str
stage_said: ui.Str
encode_said: ui.Str
watch_said: ui.Str
script_watch: ui.Video_Script_Watch
encode_sink: ui.Video_Sink
encode_index: int
encode_pixels: []u8
drawn_stage: ^ui.Video_Stage
drawn_film: ^ui.Video_Film
drawn: []u8
main_returned: bool
window_said: ui.Str
notes: ui.Window_Id
may_close: bool
settings_open: ui.Bool
settings_said: ui.Str
player: ^ui.Video_Player
player_said: ui.Str
cube: ^ui.Scene

add_one :: proc(n: ui.Int) {ui.add(n, 1)}
in_french :: proc() {ui.set_locale("fr")}

// A menu at a point of the page, as a desktop's pop-up menu: its item's
// action comes to the menu action handler.
open_menu :: proc() {
	entries := []ui.Menu_Entry {
		ui.Menu_Item{label = "Say hi", action = "hi", keys = "cmd+shift+h"},
		ui.Menu_Separator{},
		ui.Menu_Item{label = "Not now", action = "never", disabled = true},
	}
	if !ui.show_context_menu(entries, 40, 40) {ui.set(menu_said, "menu didn't open")}
}
heard_menu :: proc(action: string) {ui.set(menu_said, fmt.tprintf("menu chose %s", action))}

// A file the person picks, read: in a page, the page keeps it.
open_file :: proc() {
	ui.open_files({title = "Open", filters = {{name = "Text", extensions = {"txt"}}}}, proc(paths: []string, err: string) {
		if len(paths) == 0 {
			ui.set(file_said, fmt.tprintf("no file: %s", err))
			return
		}
		ui.read_file(paths[0], proc(bytes: []u8, err: string) {
			if err != "" {
				ui.set(file_said, fmt.tprintf("read failed: %s", err))
			} else {
				ui.set(file_said, fmt.tprintf("read %q", string(bytes)))
			}
		})
	})
}
// Where the person says, written: through the save picker's file, or
// downloaded.
save :: proc() {
	ui.save_file({title = "Save", file_name = "from-odin.txt"}, proc(path: string, err: string) {
		if path == "" {
			ui.set(saved_said, fmt.tprintf("not saved: %s", err))
			return
		}
		ui.write_file(path, transmute([]u8)string("saved by odin"), proc(err: string) {
			ui.set(saved_said, "saved" if err == "" else fmt.tprintf("save failed: %s", err))
		})
	})
}
// A folder of the page's own: a file written in it, listed, read back, and
// the folder kept for a later visit.
use_folder :: proc() {
	ui.open_folder({file_name = "notes"}, proc(path: string, err: string) {
		if path == "" {
			ui.set(folder_said, fmt.tprintf("no folder: %s", err))
			return
		}
		folder_path = strings.clone(path)
		ui.write_file(fmt.tprintf("%s/a.txt", path), transmute([]u8)string("in a folder"), proc(err: string) {
			if err != "" {
				ui.set(folder_said, fmt.tprintf("write failed: %s", err))
				return
			}
			ui.list_folder(folder_path, proc(entries: []ui.Folder_Entry, err: string) {
				if err != "" || len(entries) != 1 {
					ui.set(folder_said, fmt.tprintf("listed %d: %s", len(entries), err))
					return
				}
				folder_listed = fmt.aprintf("%s %d", entries[0].path, entries[0].size)
				ui.read_file(fmt.tprintf("%s/a.txt", folder_path), proc(bytes: []u8, err: string) {
					kept := ui.remember_folder(folder_path, "notes-folder")
					ui.set(folder_said, fmt.tprintf("folder %s | %s | kept %v", folder_listed, string(bytes) if err == "" else err, kept))
				})
			})
		})
	})
}
// The `Tone` composition rendered to a WebM in the page's folder: its
// frames drawn through WebGPU, encoded by WebCodecs, the beep mixed in.
export_tone :: proc() {
	if folder_path == "" {
		ui.set(export_said, "no folder to export to")
		return
	}
	output := fmt.tprintf("%s/tone.webm", folder_path)
	ui.render_video_then({script = VIDEO, composition = "Tone", output = output}, proc(r: ui.Video_Render_Report, err: string) {
		if err != "" {
			ui.set(export_said, fmt.tprintf("export failed: %s", err))
			return
		}
		ui.set(export_said, fmt.tprintf("exported %d frames %dx%d", r.frames, r.width, r.height))
	})
}
// A view's composition, red until its sequence shows blue from frame 4,
// rendered to PNGs in the page's folder. The sequence's view is built at
// one of the page's later turns, its state in the composition's stage.
Shift :: ui.Video_Composition{width = 16, height = 8, fps = 30, duration = 8}
shift :: proc(clock: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	return ui.column({ui.w_full(), ui.h_full(), ui.bg(ui.rgb(0xff0000)), ui.video_sequence(clock, 4, nil, proc(local: ^ui.Video_Clock, _: rawptr) -> ui.Node {
		shown := ui.computed(proc(c: ^ui.Video_Clock) -> bool {return ui.clock_frame(c) >= 0}, local)
		return ui.show(shown, proc() -> ui.Node {return ui.div({ui.w_full(), ui.h_full(), ui.bg(ui.rgb(0x0000ff))})})
	})})
}
export_view :: proc() {
	if folder_path == "" {
		ui.set(view_said, "no folder to export to")
		return
	}
	output := fmt.tprintf("%s/shift-%%04d.png", folder_path)
	ui.render_view_then(Shift, {output = output}, shift, proc(r: ui.Video_Render_Report, err: string) {
		if err != "" {
			ui.set(view_said, fmt.tprintf("view export failed: %s", err))
			return
		}
		ui.set(view_said, fmt.tprintf("view exported %d frames %dx%d", r.frames, r.width, r.height))
	})
}
// A still of `Tone`'s frame 3, no wider than 32 pixels: its left red and
// its right blue, written as a PNG in the page's folder.
draw_still :: proc() {
	if folder_path == "" {
		ui.set(still_said, "no folder to write to")
		return
	}
	ui.render_still_then({script = VIDEO, composition = "Tone"}, 3, proc(s: ui.Video_Still, err: string) {
		if err != "" {
			ui.set(still_said, fmt.tprintf("still failed: %s", err))
			return
		}
		pixels, w, h := ui.still_pixels(s)
		at := proc(pixels: []u8, w, x, y: int) -> []u8 {return pixels[(y * w + x) * 4:][:4]}
		left, right := at(pixels, w, 4, h / 2), at(pixels, w, w - 5, h / 2)
		red := left[0] > 160 && left[2] < 90
		blue := right[2] > 160 && right[0] < 90
		ui.set(still_said, fmt.tprintf("still %dx%d red %v blue %v", w, h, red, blue))
		ui.write_still_png_then(s, fmt.tprintf("%s/still.png", folder_path), proc(err: string) {
			ui.set(still_said, fmt.tprintf("%s, %s", ui.peek(still_said), err if err != "" else "written"))
		})
		ui.release_still(s)
	}, 32)
}
// A stage, a red box on black, drawn once the page's GPU is there; then
// `Tone`'s film at frame 3, red on the left and blue on the right.
draw_stage :: proc() {
	ui.video_gpu_then(proc(err: string) {
		if err != "" {
			ui.set(stage_said, fmt.tprintf("stage failed: %s", err))
			return
		}
		s, serr := ui.video_stage({width = 8, height = 4, fps = 30, background = 0x000000ff}, proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return ui.div({ui.w(4), ui.h(4), ui.bg(ui.rgb(0xff0000))})
		})
		if s == nil {
			ui.set(stage_said, fmt.tprintf("stage failed: %s", serr))
			return
		}
		drawn_stage = s
		w, h := ui.stage_pixel_size(s)
		drawn = make([]u8, w * h * 4)
		ui.stage_draw_then(s, drawn, proc(err: string) {
			w, _ := ui.stage_pixel_size(drawn_stage)
			ui.release_stage(drawn_stage)
			red := err == "" && drawn[(1 * w + 2) * 4] == 255
			black := err == "" && drawn[(1 * w + 6) * 4] == 0
			delete(drawn)
			if err != "" {
				ui.set(stage_said, fmt.tprintf("stage failed: %s", err))
				return
			}
			said := fmt.tprintf("stage red %v black %v", red, black)
			f, ferr := ui.script_film({script = VIDEO, composition = "Tone"})
			if f == nil {
				ui.set(stage_said, fmt.tprintf("%s, film failed: %s", said, ferr))
				return
			}
			ui.set(stage_said, said)
			drawn_film = f
			fw, fh := ui.stage_pixel_size(&f.stage)
			drawn = make([]u8, fw * fh * 4)
			ui.film_draw_then(f, 3, drawn, proc(err: string) {
				w, h := ui.stage_pixel_size(&drawn_film.stage)
				ui.release_film(drawn_film)
				defer delete(drawn)
				if err != "" {
					ui.set(stage_said, fmt.tprintf("%s, film failed: %s", ui.peek(stage_said), err))
					return
				}
				at := proc(x, y, w: int) -> []u8 {return drawn[(y * w + x) * 4:][:4]}
				left, right := at(4, h / 2, w), at(w - 5, h / 2, w)
				red := left[0] > 160 && left[2] < 90
				blue := right[2] > 160 && right[0] < 90
				ui.set(stage_said, fmt.tprintf("%s, film %dx%d red %v blue %v", ui.peek(stage_said), w, h, red, blue))
			})
		})
	})
}
// 15 frames at 30 fps, red then blue from the eighth, encoded by the
// browser into a WebM in the page's folder; then that part joined to
// itself (a second long), the beep in place of its sound.
encode_part :: proc() {
	if folder_path == "" {
		ui.set(encode_said, "no folder to write to")
		return
	}
	ui.start_encode_then({format = .WebM, output = fmt.tprintf("%s/part.webm", folder_path), width = 64, height = 48, fps = 30}, proc(s: ui.Video_Sink, err: string) {
		if err != "" {
			ui.set(encode_said, fmt.tprintf("encode failed: %s", err))
			return
		}
		encode_sink, encode_index = s, 0
		encode_pixels = make([]u8, 64 * 48 * 4)
		push_next()
	})
}
push_next :: proc() {
	if encode_index == 15 {
		delete(encode_pixels)
		ui.finish_encode_then(encode_sink, proc(err: string) {
			if err != "" {
				ui.set(encode_said, fmt.tprintf("encode failed: %s", err))
				return
			}
			part := fmt.tprintf("%s/part.webm", folder_path)
			ui.concat_encoded_then({part, part}, fmt.tprintf("%s/joined.webm", folder_path), .WebM, proc(err: string) {
				ui.set(encode_said, fmt.tprintf("join failed: %s", err) if err != "" else "encoded 15 frames, joined")
			}, VIDEO + "/beep.wav")
		})
		return
	}
	color := [4]u8{255, 0, 0, 255} if encode_index < 8 else {0, 0, 255, 255}
	for i := 0; i < len(encode_pixels); i += 4 {copy(encode_pixels[i:][:4], color[:])}
	ui.encode_frame_then(encode_sink, encode_pixels, proc(err: string) {
		if err != "" {
			ui.set(encode_said, fmt.tprintf("encode failed: %s", err))
			return
		}
		encode_index += 1
		push_next()
	})
}
// The folder kept on an earlier visit.
find_folder :: proc() {
	path, ok := ui.remembered_folder("notes-folder", context.temp_allocator)
	ui.set(folder_said, fmt.tprintf("found %s", path) if ok else "none found")
}

ask :: proc() {
	ui.prompt({title = "Discard changes?", description = "They can't be had back.", buttons = .Yes_No, level = .Warning}, proc(r: ui.Prompt_Response, _: string) {
		ui.set(asked, fmt.tprintf("answered %v", r))
	})
}

// Another window, a panel over the page: renamed from inside, and closed
// only once its close is allowed.
open_notes :: proc() {
	may_close = false
	notes = ui.open_window({title = "Notes", width = 260, height = 120}, notes_window)
	ui.set(window_said, "window open" if notes != 0 else "no window")
}
notes_window :: proc(w: ui.Window_Id) -> ui.Node {
	ui.on_close_request(proc() -> bool {
		if !may_close {ui.set(window_said, "close refused")}
		return may_close
	})
	ui.on_window_closed(proc() {ui.set(window_said, "window closed")})
	return ui.column({
		ui.p(.Space_2), ui.gap(.Space_2),
		ui.text({"Notes inside"}),
		ui.button({ui.on_click(rename_notes), "Rename"}),
		ui.button({ui.on_click(allow_close), "Allow close"}),
	})
}
rename_notes :: proc() {ui.set_window_title("Renamed notes", notes)}
allow_close :: proc() {may_close = true}
open_settings :: proc() {ui.set(settings_open, true)}
settings_window :: proc(w: ui.Window_Id) -> ui.Node {
	return ui.text({"Settings inside"})
}
// What the declared window's state says, shown.
say_settings :: proc() {ui.set(settings_said, "settings true" if ui.get(settings_open) else "settings false")}

// The sound among the app's files: its length, loud then quiet, its two
// halves' peaks, and its samples as a WAV's bytes again.
sounded :: proc() -> string {
	s, why := ui.decode_video_sound(VIDEO + "/beep.wav")
	if s == nil {return fmt.aprintf("sound: %s", why)}
	defer ui.release_video_sound(s)
	samples := ui.video_sound_samples(s)
	peaks: [2]f32
	ui.video_waveform(s, 0, 0.25, peaks[:])
	wav := ui.wav_bytes(samples, context.temp_allocator)
	return fmt.aprintf("sound %d samples, level %.2f then %.2f, peaks %.2f %.2f, wav %d bytes", len(samples), ui.video_level(s, 0.05), ui.video_level(s, 0.2), peaks[0], peaks[1], len(wav))
}
// The compositions `video.luau` declares, a format a name says, and the
// file the script starts at, its folder given or itself.
listed :: proc() -> string {
	names := make([dynamic]string, context.temp_allocator)
	why := ui.video_compositions(VIDEO, proc(c: ui.Video_Composition_Info, data: rawptr) {
		append((^[dynamic]string)(data), fmt.tprintf("%s %vx%v %d frames", c.id, c.width, c.height, c.duration))
	}, &names)
	if why != "" {return fmt.aprintf("compositions: %s", why)}
	webm, _ := ui.video_format_named("webm")
	entry, ew := ui.video_entry_of(VIDEO)
	itself, iw := ui.video_entry_of(entry)
	_, none := ui.video_entry_of(VIDEO + "/nowhere")
	starts := strings.trim_prefix(entry, VIDEO + "/") if ew == "" && iw == "" && itself == entry && none != "" else fmt.tprintf("%s %s %s %s", entry, ew, iw, none)
	return fmt.aprintf("compositions %s, webm alpha %v, starts at %s", strings.join(names[:], ", ", context.temp_allocator), ui.video_format_has_alpha(webm), starts)
}
// The compositions the followed script last declared, with their sizes:
// under `zgx serve`, as each save of it loads.
say_watched :: proc() {
	names := make([dynamic]string, context.temp_allocator)
	ui.script_watch_compositions(script_watch, proc(c: ui.Video_Composition_Info, data: rawptr) {
		append((^[dynamic]string)(data), fmt.tprintf("%s %vx%v", c.id, c.width, c.height))
	}, &names)
	ui.set(watch_said, fmt.tprintf("watching %s", strings.join(names[:], ", ", context.temp_allocator)))
}
// What the player tells: the frame it shows, and what it opened.
heard_player :: proc(e: ui.Player_Event, _: rawptr) {
	#partial switch e.kind {
	case .Opened:
		ui.set(player_said, fmt.tprintf("opened %s", e.text))
	case .Frame:
		ui.set(player_said, fmt.tprintf("showing %d", e.frame))
	case .Error:
		ui.set(player_said, fmt.tprintf("player: %s", e.text))
	}
}
seek_pulse :: proc() {ui.player_seek(player, 30)}
play_pulse :: proc() {ui.player_play(player)}
stop_pulse :: proc() {ui.player_play(player, false)}

// Off the app's thread, its result posted back.
work :: proc() {ui.post(show_work)}
show_work :: proc() {ui.set(done, "background ok" if main_returned else "background ran in main")}

// 0.1 to f16 and back: 0.0999755859375, f16's nearest, in f32 exactly. The
// value is read from state, so the conversions happen as the app runs.
half_trip :: proc() -> string {
	x := f32(ui.get(count)) + 0.1
	h := f16(x)
	back := f32(h)
	return fmt.aprintf("half %s", "ok" if back == 0.0999755859375 else fmt.tprint(back))
}

// The PNG's size and pixels, straight RGBA.
decoded :: proc() -> string {
	b, why := ui.decode_image(TWO)
	if b == nil {return fmt.aprintf("decode: %s", why)}
	defer ui.release_bitmap(b)
	w, h := ui.bitmap_size(b)
	p := ui.bitmap_pixels(b, context.temp_allocator)
	if len(p) != 8 {return fmt.aprintf("decoded %dx%d, %d bytes", w, h, len(p))}
	return fmt.aprintf("decoded %dx%d %02x%02x%02x%02x %02x%02x%02x%02x", w, h, p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7])
}

// Three squares, red, blue and green, one point each.
squares :: proc(c: ui.Canvas, w, h: f32) {
	colors := [3]u32{0xff0000, 0x0000ff, 0x00ff00}
	for color, i in colors {
		p := ui.path()
		defer ui.release_path(p)
		ui.path_rect(p, f32(i), 0, 1, 1)
		ui.canvas_fill(c, p, ui.rgb(color))
	}
}

// The squares from the drawing's point 1 on, two points wide: blue, then
// green, as a PNG's pixels read back.
rendered :: proc() -> string {
	png, why := ui.render_canvas(squares, {width = 2, height = 1, x = 1}, context.temp_allocator)
	if why != "" {return fmt.aprintf("render: %s", why)}
	b, bad := ui.decode_image(png)
	if b == nil {return fmt.aprintf("rendered, undecoded: %s", bad)}
	defer ui.release_bitmap(b)
	w, h := ui.bitmap_size(b)
	p := ui.bitmap_pixels(b, context.temp_allocator)
	if len(p) != 8 {return fmt.aprintf("rendered %dx%d, %d bytes", w, h, len(p))}
	return fmt.aprintf("rendered %dx%d %02x%02x%02x%02x %02x%02x%02x%02x", w, h, p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7])
}

app :: proc() -> ui.Node {
	count = ui.state(0)
	done = ui.state("background waits")
	menu_said = ui.state("menu waits")
	file_said = ui.state("file waits")
	saved_said = ui.state("save waits")
	asked = ui.state("prompt waits")
	folder_said = ui.state("folder waits")
	export_said = ui.state("export waits")
	view_said = ui.state("view export waits")
	still_said = ui.state("still waits")
	stage_said = ui.state("stage waits")
	encode_said = ui.state("encode waits")
	window_said = ui.state("window waits")
	settings_open = ui.state(false)
	settings_said = ui.state("settings waits")
	ui.window(settings_open, {title = "Settings", width = 200, height = 80}, settings_window)
	ui.effect(say_settings)
	player_said = ui.state("player waits")
	if player == nil {
		why: string
		if player, why = ui.video_player(VIDEO); player != nil {
			ui.player_listen(player, heard_player)
			why = ui.player_open(player, "Pulse")
		}
		if why != "" {ui.set(player_said, fmt.tprintf("no player: %s", why))}
	}
	watch_said = ui.state("watch waits")
	if script_watch == nil {
		w, why := ui.video_script_watch(VIDEO, proc(_: rawptr) {if script_watch != nil {say_watched()}}, proc(why: string, _: rawptr) {
			ui.set(watch_said, fmt.tprintf("watch failed: %s", why))
		})
		script_watch = w
		if w != nil {say_watched()} else {ui.set(watch_said, fmt.tprintf("no watch: %s", why))}
	}
	if cube == nil {
		cube = ui.scene()
		ui.scene_background(cube, ui.rgb(0x202020))
		ui.light(cube, {kind = .Hemisphere})
		ui.light(cube, {direction = ui.Vec3{0, -1, 0}, intensity = 3})
		_ = ui.mesh(cube, {material = {color = ui.rgb(0xff2020), roughness = 0.5}})
	}
	ui.on_menu_action(heard_menu)
	if !ui.background(work) {ui.set(done, "background didn't start")}
	loaded := "i18n ok"
	if ok, why := ui.i18n(LOCALES, allocator = context.temp_allocator); !ok {
		loaded = fmt.aprintf("i18n: %s", why)
	}
	return ui.column({
		ui.p(.Space_4), ui.gap(.Space_2),
		ui.text({"Hello from Odin"}),
		ui.text({half_trip()}),
		ui.text({"Clicked ", count, " times"}),
		ui.button({ui.on_click(add_one, count), "Add one"}),
		ui.text({loaded}),
		ui.text({ui.t("files", {"n", 2.0})}),
		ui.button({ui.on_click(in_french), "Français"}),
		ui.text({done}),
		ui.text({decoded()}),
		ui.text({rendered()}),
		ui.button({ui.on_click(open_menu), "Open menu"}),
		ui.text({menu_said}),
		ui.button({ui.on_click(open_file), "Open file"}),
		ui.text({file_said}),
		ui.button({ui.on_click(save), "Save file"}),
		ui.text({saved_said}),
		ui.button({ui.on_click(ask), "Ask"}),
		ui.text({asked}),
		ui.button({ui.on_click(use_folder), "Use folder"}),
		ui.button({ui.on_click(find_folder), "Find folder"}),
		ui.text({folder_said}),
		ui.button({ui.on_click(export_tone), "Export"}),
		ui.text({export_said}),
		ui.button({ui.on_click(export_view), "Export view"}),
		ui.text({view_said}),
		ui.button({ui.on_click(draw_still), "Still"}),
		ui.text({still_said}),
		ui.button({ui.on_click(draw_stage), "Stage"}),
		ui.text({stage_said}),
		ui.button({ui.on_click(encode_part), "Encode"}),
		ui.text({encode_said}),
		ui.button({ui.on_click(open_notes), "Open window"}),
		ui.text({window_said}),
		ui.button({ui.on_click(open_settings), "Settings"}),
		ui.text({settings_said}),
		ui.text({sounded()}),
		ui.text({listed()}),
		ui.text({watch_said}),
		ui.player_view(player) if player != nil else ui.text({"no preview"}),
		ui.button({ui.on_click(seek_pulse), "Seek"}),
		ui.button({ui.on_click(play_pulse), "Play"}),
		ui.button({ui.on_click(stop_pulse), "Stop"}),
		ui.text({player_said}),
		ui.scene3d(cube, {ui.w(120), ui.h(120), ui.scene_label("A red cube")}),
	})
}

main :: proc() {
	ui.run({title = "Odin in a page", width = 480, height = 320}, app)
	main_returned = true
}
