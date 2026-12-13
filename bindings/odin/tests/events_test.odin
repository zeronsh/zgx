// The events area: handlers given an `Event`, and input flags.
package zgx_test

import "core:fmt"
import "core:os"
import "core:path/filepath"
import "core:strings"
import "core:testing"
import ui "lib:zgx"

Heard :: struct {
	presses, releases, mounts, resizes: int,
	hovered:                            bool,
	clicks:                             int,
	width:                              f32,
	local_x:                            f32,
}

heard_press :: proc(e: ui.Event, data: rawptr) -> bool {
	h := cast(^Heard)data
	h.presses += 1
	h.clicks = e.clicks
	h.local_x = e.local_x
	return false
}
heard_release :: proc(e: ui.Event, data: rawptr) -> bool {(cast(^Heard)data).releases += 1; return false}
heard_hover :: proc(e: ui.Event, data: rawptr) -> bool {(cast(^Heard)data).hovered = .On in e.held; return false}
heard_mount :: proc(e: ui.Event, data: rawptr) -> bool {(cast(^Heard)data).mounts += 1; return false}
heard_resize :: proc(e: ui.Event, data: rawptr) -> bool {
	h := cast(^Heard)data
	h.resizes += 1
	h.width = e.width
	return false
}

@(test)
pointer_mount_and_resize_handlers_hear_their_events :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	heard: Heard
	ui.mount(h, ui.column({
		ui.button({
			ui.w(120), ui.focusable(), ui.focus_on_press(false),
			ui.on_press(heard_press, &heard),
			ui.on_release(heard_release, &heard),
			ui.on_hover(heard_hover, &heard),
			ui.on_mount(heard_mount, &heard),
			ui.on_resize(heard_resize, &heard),
			"target",
		}),
	}))
	testing.expect_value(t, heard.mounts, 1)
	testing.expect(t, ui.hover_over(h, "target"))
	testing.expect(t, heard.hovered)
	testing.expect(t, ui.click(h, "target"))
	testing.expect_value(t, heard.presses, 1)
	testing.expect_value(t, heard.releases, 1)
	testing.expect_value(t, heard.clicks, 1)
	testing.expect(t, heard.local_x >= 0 && heard.local_x <= 120)
	testing.expect_value(t, heard.resizes, 1)
	testing.expect_value(t, heard.width, 120)
}

Seen :: struct {
	told: int,
	on:   bool,
}

@(test)
on_visible_tells_as_it_scrolls_into_view_and_out :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	at := ui.scroll_state(0)
	seen := Seen{}
	ui.mount(h, ui.scroll({
		ui.offset(at),
		ui.h(300),
		ui.column({
			ui.h(1000),
			ui.text({"far down"}),
		}),
		ui.text({ui.on_visible(proc(e: ui.Event, data: rawptr) -> bool {
				s := cast(^Seen)data
				s.told += 1
				s.on = .On in e.held
				return false
			}, &seen), "below"}),
	}))
	ui.wait(h, 0)
	// Its first layout's answer: out of view, below the fold.
	testing.expect_value(t, seen.told, 1)
	testing.expect(t, !seen.on)
	ui.set(at, 900)
	ui.wait(h, 2)
	testing.expect_value(t, seen.told, 2)
	testing.expect(t, seen.on)
	ui.set(at, 0)
	ui.wait(h, 2)
	testing.expect_value(t, seen.told, 3)
	testing.expect(t, !seen.on)
}

Dropped :: struct {
	payload: u64,
	drops:   int,
	ended:   bool,
	inside:  bool,
}

@(test)
a_drag_carries_its_payload_to_the_destination_that_takes_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	got := Dropped{}
	ui.mount(h, ui.column({
		ui.gap(40),
		ui.text({ui.on_drag(proc() -> (u64, bool) {return 42, true}), ui.on_drag_end(proc(payload: u64, dropped: bool) {
				drag_ended = dropped
			}), "source"}),
		ui.column({
			ui.p(20),
			ui.drop_when(proc(payload: u64) -> bool {return payload == 42}),
			ui.on_drop(proc(payload: u64, at: ui.Drag, data: rawptr) {
					d := cast(^Dropped)data
					d.payload, d.drops = payload, d.drops + 1
					d.inside = at.local_x >= 0 && at.local_x <= at.width && at.local_y >= 0 && at.local_y <= at.height
				}, &got),
			ui.text({"target"}),
		}),
		ui.text({"elsewhere"}),
	}))
	drag_ended = false
	testing.expect(t, ui.drag_to(h, "source", "target"))
	testing.expect_value(t, got.drops, 1)
	testing.expect_value(t, got.payload, 42)
	testing.expect(t, got.inside)
	testing.expect(t, drag_ended)
	// Dropped where nothing takes it: no drop, and the end says so.
	testing.expect(t, ui.drag_to(h, "source", "elsewhere"))
	testing.expect_value(t, got.drops, 1)
	testing.expect(t, !drag_ended)
}

drag_ended: bool

// What the export below was asked for: this test's alone.
exported_payload: u64
exports: int

@(test)
a_drag_lists_what_it_carries_to_other_apps_as_it_starts :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.gap(40),
		ui.text({ui.on_drag(proc() -> (u64, bool) {return 9, true}), ui.drag_export(proc(payload: u64, out: ui.Drag_Export) {
				exported_payload, exports = payload, exports + 1
				ui.export_text(out, "notes.txt")
				ui.export_url(out, "https://example.com/notes")
				ui.export_file(out, "/tmp/notes.txt")
				ui.export_image(out, {0x89, 'P', 'N', 'G'})
			}), "file"}),
		ui.text({"elsewhere"}),
	}))
	testing.expect(t, ui.drag_to(h, "file", "elsewhere"))
	testing.expect_value(t, exports, 1)
	testing.expect_value(t, exported_payload, 9)
}

Steps :: struct {
	back, forward: int,
}

@(test)
a_swipe_steps_back_or_forward_at_the_nearest_that_takes_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	outer, inner := Steps{}, Steps{}
	step :: proc(forward: bool, s: ^Steps) {
		if forward {s.forward += 1} else {s.back += 1}
	}
	ui.mount(h, ui.column({
		ui.on_navigate(step, &outer),
		ui.column({ui.on_navigate(step, &inner), ui.text({"page"})}),
		ui.text({"around"}),
	}))
	testing.expect(t, ui.swipe(h, "page"))
	testing.expect(t, ui.swipe(h, "page", forward = true))
	testing.expect_value(t, inner.back, 1)
	testing.expect_value(t, inner.forward, 1)
	testing.expect_value(t, outer.back, 0)
	testing.expect(t, ui.swipe(h, "around"))
	testing.expect_value(t, outer.back, 1)
}

// The button the focus last came to: this test's alone.
focused_label: string

@(test)
a_focus_group_is_one_tab_stop_its_arrows_moving_inside :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	first := ui.ref()
	defer ui.release_ref(first)
	labels := [?]string{"Before", "Bold", "Italic", "Under", "After"}
	took :: proc(e: ui.Event, data: rawptr) -> bool {
		focused_label = (cast(^string)data)^
		return false
	}
	ui.mount(h, ui.column({
		ui.button({ui.ref(first), ui.on_focus(took, &labels[0]), labels[0]}),
		ui.row({
			ui.focus_group(.Horizontal),
			ui.button({ui.on_focus(took, &labels[1]), labels[1]}),
			ui.button({ui.on_focus(took, &labels[2]), labels[2]}),
			ui.button({ui.on_focus(took, &labels[3]), labels[3]}),
		}),
		ui.button({ui.on_focus(took, &labels[4]), labels[4]}),
	}))
	testing.expect(t, ui.focus(first))
	ui.wait(h, 0)
	testing.expect_value(t, focused_label, "Before")
	// Tab lands on the group's first, the arrows move along it, and Tab
	// leaves the group whole.
	testing.expect(t, ui.press_key(h, "Tab"))
	testing.expect_value(t, focused_label, "Bold")
	testing.expect(t, ui.press_key(h, "ArrowRight"))
	testing.expect_value(t, focused_label, "Italic")
	testing.expect(t, ui.press_key(h, "Tab"))
	testing.expect_value(t, focused_label, "After")
	// Back in, Shift-Tab lands where it left.
	testing.expect(t, ui.press_key(h, "Tab", {.Shift}))
	testing.expect_value(t, focused_label, "Italic")
	testing.expect(t, !ui.press_key(h, "NoSuchKey"))
}

@(test)
a_zoomable_element_holds_its_zoom_in_a_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	zoom := ui.state(1.0)
	ui.mount(h, ui.column({ui.zoomable(zoom), ui.text({"map"})}))
	testing.expect(t, ui.has_text(h, "map"))
	ui.set(zoom, 2.0)
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(zoom), 2.0)
}

Pasted :: struct {
	heard:    int,
	had_text: bool,
	took:     bool,
}

@(test)
an_input_hears_a_paste_before_it_goes_in_and_can_take_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	draft := ui.state("")
	p := Pasted{}
	ui.mount(h, ui.column({ui.input({ui.value(draft), ui.on_paste(proc(text: string, has_text: bool, p: ^Pasted) -> bool {
			p.heard += 1
			p.had_text = has_text && text == "a picture, say"
			return p.took
		}, &p)})}))
	testing.expect(t, ui.clipboard_write("a picture, say"))
	// Not taken: it goes in.
	testing.expect(t, ui.paste(h))
	testing.expect_value(t, p.heard, 1)
	testing.expect(t, p.had_text)
	testing.expect_value(t, ui.get(draft), "a picture, say")
	// Taken: nothing goes in.
	ui.set(draft, "")
	p.took = true
	testing.expect(t, ui.paste(h))
	testing.expect_value(t, p.heard, 2)
	testing.expect_value(t, ui.get(draft), "")
}

// What a drop heard: this test's alone.
@(private = "file")
dropped: [dynamic]ui.File

// Files dropped from a file manager: each as Luau's `File` (path, name,
// size, media type).
@(test)
a_drop_hears_each_files_name_size_and_type :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	dir, _ := os.temp_directory(context.allocator)
	defer delete(dir)
	notes, _ := filepath.join({dir, fmt.tprintf("zgx-drop-test-%p.txt", t)})
	defer delete(notes)
	testing.expect(t, os.write_entire_file(notes, []u8{'h', 'i', '!'}) == nil)
	defer os.remove(notes)
	dropped = {}
	defer {
		for f in dropped {delete(f.path); delete(f.name); delete(f.media_type)}
		delete(dropped)
	}
	ui.mount(h, ui.column({ui.w(200), ui.h(100), ui.on_file_drop(proc(files: []ui.File, _: ui.Drag) {
			for f in files {append(&dropped, ui.File{strings.clone(f.path), strings.clone(f.name), f.size, strings.clone(f.media_type)})}
		}), ui.text({"Drop here"})}))
	testing.expect(t, ui.drop_files(h, "Drop here", notes))
	testing.expect_value(t, len(dropped), 1)
	if len(dropped) == 1 {
		testing.expect_value(t, dropped[0].path, notes)
		testing.expect_value(t, dropped[0].name, filepath.base(notes))
		testing.expect_value(t, dropped[0].size, 3)
		testing.expect_value(t, dropped[0].media_type, "text/plain")
	}
}

Pasted_Files :: struct {
	heard:    int,
	had_text: bool,
	files:    [dynamic]ui.File,
}

// A file manager's copy pasted: no text, its files as Luau's `File`s
// (path, name, size, media type); a handler taking only text hears none.
@(test)
a_paste_hears_the_files_on_the_clipboard :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	dir, _ := os.temp_directory(context.allocator)
	defer delete(dir)
	photo, _ := filepath.join({dir, fmt.tprintf("zgx-paste-test-%p.png", t)})
	defer delete(photo)
	testing.expect(t, os.write_entire_file(photo, []u8{1, 2, 3, 4, 5}) == nil)
	defer os.remove(photo)
	p: Pasted_Files
	defer delete(p.files)
	ui.mount(h, ui.column({ui.input({ui.value(ui.state("")), ui.on_paste(proc(e: ui.Paste, p: ^Pasted_Files) -> bool {
			p.heard += 1
			p.had_text = e.has_text
			for f in e.files {append(&p.files, ui.File{path = strings.clone(f.path, context.allocator), name = strings.clone(f.name, context.allocator), size = f.size, media_type = strings.clone(f.media_type, context.allocator)})}
			return true
		}, &p)})}))
	ui.copy_files(h, photo, dir)
	testing.expect(t, ui.paste(h))
	testing.expect_value(t, p.heard, 1)
	testing.expect(t, !p.had_text)
	testing.expect_value(t, len(p.files), 2)
	if len(p.files) == 2 {
		testing.expect_value(t, p.files[0].path, photo)
		testing.expect_value(t, p.files[0].name, filepath.base(photo))
		testing.expect_value(t, p.files[0].size, 5)
		testing.expect_value(t, p.files[0].media_type, "image/png")
		// A folder: no size, no type.
		testing.expect_value(t, p.files[1].size, 0)
		testing.expect_value(t, p.files[1].media_type, "")
	}
	for f in p.files {delete(f.path); delete(f.name); delete(f.media_type)}
	// Read anywhere, as the clipboard's text is.
	testing.expect_value(t, len(ui.clipboard_files(context.temp_allocator)), 2)
}

Locks :: struct {
	target:  ui.Ref,
	changes: [4]bool,
	count:   int,
}

@(test)
an_element_hears_it_took_the_pointers_lock_and_lost_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	l := Locks{target = ui.ref()}
	defer ui.release_ref(l.target)
	ui.mount(h, ui.column({
		ui.div({ui.ref(l.target), ui.w(100), ui.h(100), ui.on_pointer_lock(proc(locked: bool, l: ^Locks) {
				l.changes[l.count] = locked
				l.count += 1
			}, &l), ui.text({"view"})}),
		ui.button({ui.on_click(proc(l: ^Locks) {_ = ui.lock_pointer(l.target)}, &l), "Look around"}),
	}))
	// No press just before: refused.
	testing.expect(t, !ui.lock_pointer(l.target))
	testing.expect_value(t, l.count, 0)
	// From a click's handler: locked, then let go.
	testing.expect(t, ui.click(h, "Look around"))
	testing.expect_value(t, l.count, 1)
	testing.expect(t, l.changes[0])
	ui.unlock_pointer(l.target)
	ui.wait(h, 0)
	testing.expect_value(t, l.count, 2)
	testing.expect(t, !l.changes[1])
}

Told :: struct {
	keys, clicks, ends, starts: int,
	at_end:                     bool,
	held:                       bit_set[ui.Held;u32],
	key:                        [16]u8,
	key_len:                    int,
}

told_key :: proc(e: ui.Event, data: rawptr) -> bool {
	d := cast(^Told)data
	if e.kind == .Key {
		d.keys += 1
		d.key_len = copy(d.key[:], e.key)
	}
	return false
}

@(test)
the_document_hears_every_key_and_unfocused_keys_reach_their_element :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	doc, app := Told{}, Told{}
	ui.mount(h, ui.column({
		ui.on_document_event(told_key, &doc),
		ui.column({ui.unfocused_keys(), ui.on_key(told_key, &app), ui.text({"app"})}),
	}))
	// Nothing focused: the document hears it, and the app's shortcuts take it.
	testing.expect(t, ui.press_key(h, "k"))
	testing.expect_value(t, doc.keys, 1)
	testing.expect_value(t, string(doc.key[:doc.key_len]), "k")
	testing.expect_value(t, app.keys, 1)
}

@(test)
a_click_says_which_keys_were_held :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	d := Told{}
	ui.mount(h, ui.column({ui.button({ui.on_click_with(proc(e: ui.Event, data: rawptr) -> bool {
			d := cast(^Told)data
			d.clicks += 1
			d.held = e.held
			return false
		}, &d), "Open"})}))
	testing.expect(t, ui.click(h, "Open"))
	testing.expect_value(t, d.clicks, 1)
	testing.expect_value(t, d.held, bit_set[ui.Held;u32]{})
	// Pressed from the keyboard with Shift held: told so.
	testing.expect(t, ui.press_key(h, "Enter", {.Shift}))
	testing.expect_value(t, d.clicks, 2)
	testing.expect(t, .Shift in d.held)
}

// Clicks reaching the button, and the cover over it: this test's alone.
reached, covered: int

@(test)
pointer_events_follow_a_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	reach := ui.state(true)
	reached, covered = 0, 0
	ui.mount(h, ui.column({ui.overlay({
		ui.button({ui.on_click(proc() {reached += 1}), "Hit"}),
		ui.column({ui.w_full(), ui.h_full(), ui.pointer_events(reach), ui.on_click(proc() {covered += 1})}),
	})}))
	// The cover takes the click.
	testing.expect(t, ui.click(h, "Hit"))
	testing.expect_value(t, covered, 1)
	testing.expect_value(t, reached, 0)
	// Through it, as the state says: the button under it takes it.
	ui.set(reach, false)
	ui.wait(h, 0)
	testing.expect(t, ui.click(h, "Hit"))
	testing.expect_value(t, covered, 1)
	testing.expect_value(t, reached, 1)
}

@(test)
a_virtual_list_tells_its_ends_coming_near :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	d := Told{}
	ui.mount(h, ui.list({count = 100, height = 20, row = proc(r: ui.Row) -> ui.Node {return ui.text({"row"})}}, {
		ui.h(300),
		ui.list_keys(),
		ui.on_list_end(100, proc(e: ui.Event, data: rawptr) -> bool {(cast(^Told)data).ends += 1; return false}, &d),
		ui.on_list_start(100, proc(e: ui.Event, data: rawptr) -> bool {(cast(^Told)data).starts += 1; return false}, &d),
		ui.on_at_end(proc(e: ui.Event, data: rawptr) -> bool {(cast(^Told)data).at_end = .On in e.held; return false}, &d),
	}))
	ui.wait(h, 0)
	// At its start, far from its end.
	testing.expect_value(t, d.ends, 0)
	testing.expect(t, !d.at_end)
	// End moves the view to its last row: the end comes, and it rests there.
	testing.expect(t, ui.click(h, "row"))
	testing.expect(t, ui.press_key(h, "End"))
	ui.wait(h, 100)
	testing.expect_value(t, d.ends, 1)
	testing.expect(t, d.at_end)
	testing.expect(t, ui.press_key(h, "Home"))
	ui.wait(h, 100)
	testing.expect(t, d.starts >= 1)
	testing.expect(t, !d.at_end)
}

@(test)
a_selectable_region_takes_a_copy_handler :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	// Headless has no copy to drive: this mounts it and its trampoline.
	ui.mount(h, ui.column({ui.selectable(), ui.on_copy(proc(text, html: string) -> (string, string, bool) {return text, "<b>" , true}), ui.text({"copied"})}))
	testing.expect(t, ui.has_text(h, "copied"))
}

@(test)
a_shortcut_names_the_command_holding_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text({"app"})}))
	testing.expect(t, ui.command({id = "export", title = "Export", key = "cmd+shift+e"}))
	defer ui.remove_command("export")
	// Its parts in any order.
	id, ok := ui.shortcut_owner("shift+cmd+e", context.temp_allocator)
	testing.expect(t, ok)
	testing.expect_value(t, id, "export")
	_, held := ui.shortcut_owner("cmd+e")
	testing.expect(t, !held)
}

// Clicks the sliding buttons took: this test's alone.
slid_shown, slid_target: int

@(test)
an_element_sliding_away_takes_hits_where_it_is_going :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	away := ui.state(0.0)
	slid_shown, slid_target = 0, 0
	ui.mount(h, ui.column({
		ui.button({ui.animated(.X, ui.tween(away, ms = 5000)), ui.on_click(proc() {slid_shown += 1}), "Shown"}),
		ui.button({ui.animated(.X, ui.tween(away, ms = 5000)), ui.hit_target(), ui.on_click(proc() {slid_target += 1}), "Target"}),
	}))
	// At rest both are where they show.
	testing.expect(t, ui.click(h, "Shown"))
	testing.expect(t, ui.click(h, "Target"))
	testing.expect_value(t, slid_shown, 1)
	testing.expect_value(t, slid_target, 1)
	// Sent 600 points away over 5 s, a moment in: each still shows where it
	// was; the one hit at its target no longer takes a click there.
	ui.set(away, 600)
	ui.wait(h, 16)
	ui.click(h, "Shown")
	ui.click(h, "Target")
	testing.expect_value(t, slid_shown, 2)
	testing.expect_value(t, slid_target, 1)
}

Bubbled :: struct {
	inner, outer: int,
	stop:         bool,
}

@(test)
an_event_bubbles_up_until_a_listener_stops_it :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	b := Bubbled{}
	field := ui.ref()
	defer ui.release_ref(field)
	ui.mount(h, ui.column({
		ui.on_event(proc(e: ui.Event, data: rawptr) -> bool {
				if e.kind == .Key {(cast(^Bubbled)data).outer += 1}
				return false
			}, &b),
		ui.column({
			ui.on_event(proc(e: ui.Event, data: rawptr) -> bool {
					b := cast(^Bubbled)data
					if e.kind != .Key {return false}
					b.inner += 1
					return b.stop
				}, &b),
			ui.button({ui.ref(field), "Inside"}),
		}),
	}))
	testing.expect(t, ui.focus(field))
	ui.wait(h, 0)
	testing.expect(t, ui.press_key(h, "x"))
	testing.expect_value(t, b.inner, 1)
	testing.expect_value(t, b.outer, 1)
	// Stopped by the nearer: the outer doesn't hear it.
	b.stop = true
	testing.expect(t, ui.press_key(h, "x"))
	testing.expect_value(t, b.inner, 2)
	testing.expect_value(t, b.outer, 1)
}

// The actions heard, in order: this test's alone.
Acted :: struct {
	actions: [dynamic]u64,
}
Act_Global :: 1
Act_Erase :: 2
Act_Chord :: 3
Act_Save :: 4

@(test)
a_keymap_sends_actions_to_on_action_nearest_context_first :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	heard: Acted
	defer delete(heard.actions)
	draft := ui.state("hello")
	editor, outside := ui.ref(), ui.ref()
	defer ui.release_ref(editor)
	defer ui.release_ref(outside)
	ui.mount(h, ui.column({
		ui.keymap({
			{keys = "f5", action = Act_Global},
			{keys = "backspace", action = Act_Erase, scope = "editor"},
			{keys = "cmd+k cmd+s", action = Act_Chord},
			{keys = "cmd+s", action = Act_Save},
		}),
		ui.on_action(proc(action: u64, data: rawptr) -> bool {
			append(&(cast(^Acted)data).actions, action)
			return true
		}, &heard),
		ui.input({draft, ui.ref(editor), ui.label("Text"), ui.key_context("editor")}),
		ui.button({ui.ref(outside), "Outside"}),
	}))
	// In the editor: its context's Backspace is the app's, handled, so the
	// text keeps its last letter.
	testing.expect(t, ui.focus(editor))
	ui.press_key(h, "Backspace")
	testing.expect_value(t, ui.get(draft), "hello")
	ui.press_key(h, "F5")
	ui.press_key(h, "s", {.Cmd})
	ui.press_key(h, "S", {.Cmd, .Shift})
	// Two strokes.
	ui.press_key(h, "k", {.Cmd})
	ui.press_key(h, "s", {.Cmd})
	// Outside the editor its Backspace binds nothing.
	testing.expect(t, ui.focus(outside))
	ui.press_key(h, "Backspace")
	testing.expect_value(t, len(heard.actions), 4)
	if len(heard.actions) == 4 {
		testing.expect_value(t, heard.actions[0], Act_Erase)
		testing.expect_value(t, heard.actions[1], Act_Global)
		testing.expect_value(t, heard.actions[2], Act_Save)
		testing.expect_value(t, heard.actions[3], Act_Chord)
	}
}

@(test)
an_action_left_unhandled_bubbles_to_the_element_above :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	inner, outer: Acted
	defer delete(inner.actions)
	defer delete(outer.actions)
	button := ui.ref()
	defer ui.release_ref(button)
	ui.mount(h, ui.column({
		ui.on_action(proc(action: u64, data: rawptr) -> bool {
			append(&(cast(^Acted)data).actions, action)
			return true
		}, &outer),
		ui.button({
			ui.ref(button),
			ui.keymap({{keys = "f1", action = 7}, {keys = "f2", action = 8}}),
			ui.on_action(proc(action: u64, data: rawptr) -> bool {
				append(&(cast(^Acted)data).actions, action)
				// Handles 7 alone: 8 goes on up.
				return action == 7
			}, &inner),
			"Go",
		}),
	}))
	testing.expect(t, ui.focus(button))
	ui.press_key(h, "F1")
	ui.press_key(h, "F2")
	testing.expect_value(t, len(inner.actions), 2)
	testing.expect_value(t, len(outer.actions), 1)
	if len(outer.actions) == 1 {testing.expect_value(t, outer.actions[0], 8)}
}
