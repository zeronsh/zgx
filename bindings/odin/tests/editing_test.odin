// The editing area: an input's options past its value, a controlled input's
// change and commit, where a text area's caret and first line are.
package zgx_test

import "base:runtime"
import "core:strings"
import "core:testing"
import "core:thread"
import ui "lib:zgx"

@(private = "file")
Heard :: struct {
	texts:    [dynamic]string,
	commits:  [dynamic]string,
	caret:    ui.Caret,
	carets:   int,
	top_line: int,
}
@(private = "file")
heard_change :: proc(text: string, h: ^Heard) {append(&h.texts, strings.clone(text))}
@(private = "file")
heard_commit :: proc(h: ^Heard, text: string) {append(&h.commits, strings.clone(text))}
@(private = "file")
heard_caret :: proc(h: ^Heard, c: ui.Caret) {h.caret = c; h.carets += 1}
@(private = "file")
heard_top_line :: proc(h: ^Heard, line: int) {h.top_line = line}
@(private = "file")
forget :: proc(h: ^Heard) {
	for s in h.texts {delete(s)}
	for s in h.commits {delete(s)}
	delete(h.texts)
	delete(h.commits)
}

@(test)
an_inputs_looks_and_hints_mount_and_it_still_types :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	typed := ui.state("")
	checked := ui.state(true)
	line := ui.state(0x33333340)
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({
		ui.input({
			typed,
			ui.ref(r),
			ui.label("Email"),
			ui.placeholder("you@example.com"),
			ui.placeholder_color(ui.rgb(0x888888)),
			ui.caret_color(.Accent),
			ui.caret_width(2),
			ui.select_on_focus(),
			ui.input_mode(.Email),
			ui.spellcheck(checked),
			ui.autocorrect(),
			ui.smart_punctuation(),
			ui.active_descendant(ui.state("")),
		}),
		ui.textarea({ui.line_numbers(), ui.current_line(line), ui.drop_caret(false), ui.overscroll_contain(), ui.caret_color(line)}),
	}))
	testing.expect(t, ui.type_text(h, "ada@example.com"))
	testing.expect_value(t, ui.get(typed), "ada@example.com")
	said, ok := ui.describe(h, r)
	testing.expect(t, ok && said.name == "Email")
	// Its followed states change under it.
	ui.set(checked, false)
	ui.set(line, -1)
	testing.expect_value(t, ui.get(typed), "ada@example.com")
}

@(test)
a_secure_input_takes_its_text :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	password := ui.state("")
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.input({password, ui.ref(r), ui.label("Password"), ui.secure()})}))
	testing.expect(t, ui.type_text(h, "hunter2"))
	testing.expect_value(t, ui.get(password), "hunter2")
	// (Masked and never copied: zgx-script's editing_native test reads it.)
	said, ok := ui.describe(h, r)
	testing.expect(t, ok && said.name == "Password")
}

@(test)
a_read_only_input_follows_its_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	typed := ui.state("fixed")
	locked := ui.state(true)
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.input({typed, ui.ref(r), ui.read_only(locked)})}))
	testing.expect(t, ui.focus(r))
	ui.type_text(h, "x")
	testing.expect_value(t, ui.get(typed), "fixed")
	ui.set(locked, false)
	testing.expect(t, ui.type_text(h, "!"))
	testing.expect(t, ui.get(typed) != "fixed")
	// A fixed one alike.
	other := ui.state("kept")
	ui.mount(h, ui.column({ui.input({other, ui.read_only()})}))
	ui.type_text(h, "y")
	testing.expect_value(t, ui.get(other), "kept")
}

@(test)
tab_indents_a_text_area_that_asks :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	code := ui.state("")
	ui.mount(h, ui.column({ui.textarea({code, ui.tab_indent("  ")})}))
	testing.expect(t, ui.type_text(h, "a"))
	testing.expect(t, ui.press_key(h, "Tab"))
	testing.expect(t, ui.type_text(h, "b"))
	testing.expect_value(t, ui.get(code), "a  b")
}

@(test)
an_input_commits_on_enter_and_as_it_is_left_changed :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	heard: Heard
	defer forget(&heard)
	name := ui.state("")
	other := ui.state("")
	first, second := ui.ref(), ui.ref()
	defer {ui.release_ref(first); ui.release_ref(second)}
	ui.mount(h, ui.column({ui.input({name, ui.ref(first), ui.on_commit(heard_commit, &heard)}), ui.input({other, ui.ref(second)})}))
	testing.expect(t, ui.focus(first))
	testing.expect(t, ui.type_text(h, "Ada\n"))
	testing.expect_value(t, len(heard.commits), 1)
	if len(heard.commits) == 1 {testing.expect_value(t, heard.commits[0], "Ada")}
	// Left unchanged since: nothing more.
	testing.expect(t, ui.focus(second))
	testing.expect_value(t, len(heard.commits), 1)
	// Left changed.
	testing.expect(t, ui.focus(first))
	testing.expect(t, ui.type_text(h, " L"))
	testing.expect(t, ui.focus(second))
	testing.expect_value(t, len(heard.commits), 2)
	if len(heard.commits) == 2 {testing.expect_value(t, heard.commits[1], "Ada L")}
}

@(test)
a_controlled_input_tells_what_is_typed_and_shows_its_value :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	heard: Heard
	defer forget(&heard)
	shown := ui.state("1")
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.input({shown, ui.ref(r), ui.on_change(heard_change, &heard), ui.on_commit(heard_commit, &heard)})}))
	said, _ := ui.describe(h, r)
	testing.expect_value(t, said.value, "1")
	testing.expect(t, ui.focus(r))
	testing.expect(t, ui.type_text(h, "2"))
	// Told, not written.
	testing.expect(t, len(heard.texts) >= 1)
	if len(heard.texts) >= 1 {testing.expect_value(t, heard.texts[len(heard.texts) - 1], "12")}
	testing.expect_value(t, ui.get(shown), "1")
	// Enter commits what was typed, and it shows its value again.
	testing.expect(t, ui.type_text(h, "\n"))
	testing.expect_value(t, len(heard.commits), 1)
	if len(heard.commits) == 1 {testing.expect_value(t, heard.commits[0], "12")}
	said, _ = ui.describe(h, r)
	testing.expect_value(t, said.value, "1")
	// The value's next change is its answer to the commit: shown as it is
	// left, not under the person's caret.
	ui.set(shown, "7")
	ui.blur(r)
	said, _ = ui.describe(h, r)
	testing.expect_value(t, said.value, "7")
	// Not focused, a change shows at once.
	ui.set(shown, "8")
	said, _ = ui.describe(h, r)
	testing.expect_value(t, said.value, "8")
}

@(test)
a_text_area_tells_where_its_caret_and_first_line_are :: proc(t: ^testing.T) {
	h := ui.headless(300, 200)
	defer ui.destroy(h)
	heard: Heard
	defer forget(&heard)
	code := ui.state("")
	ui.mount(h, ui.column({ui.textarea({code, ui.h(60), ui.on_caret(heard_caret, &heard), ui.on_top_line(heard_top_line, &heard)})}))
	testing.expect(t, ui.type_text(h, "ab\ncd"))
	testing.expect(t, heard.carets > 0)
	testing.expect_value(t, heard.caret.line, 2)
	testing.expect_value(t, heard.caret.column, 3)
	testing.expect_value(t, heard.caret.focus, 5)
	// Typed past its height: its first line in view moves on.
	testing.expect(t, ui.type_text(h, "\n3\n4\n5\n6\n7\n8\n9\n10"))
	testing.expect(t, heard.top_line > 1, "its first line in view moved on")
}

@(private = "file")
Lines :: struct {
	heard:  [dynamic]string,
	states: [dynamic]u32,
}
@(private = "file")
each_line :: proc(line: string, state: u32, spans: ^[dynamic]ui.Span, data: rawptr) -> u32 {
	l := cast(^Lines)data
	append(&l.heard, strings.clone(line))
	append(&l.states, state)
	append(spans, ui.Span{to = len(line), color = .Accent, weight = 600})
	return state + 1
}

@(test)
a_highlighter_hears_each_line_and_what_the_one_before_left :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	lines: Lines
	defer {for s in lines.heard {delete(s)}; delete(lines.heard); delete(lines.states)}
	code := ui.state("one\ntwo")
	ui.mount(h, ui.column({ui.textarea({code, ui.highlight(each_line, &lines)})}))
	found := false
	for line, i in lines.heard {
		if line == "two" {found = true; testing.expect_value(t, lines.states[i], 1)}
	}
	testing.expect(t, found, "the second line asked, with what the first left")
}

// A text area's ranges, a search's matches, washes and marks, drawn by a
// video stage (no window): its pixels say what shows where.
@(private = "file")
Code :: struct {
	query:         ui.Str,
	insets, marks: int,
}
@(private = "file")
code: Code
@(private = "file")
green_word :: proc(out: ^[dynamic]ui.Decoration, _: rawptr) {append(out, ui.Decoration{0, 4, ui.rgb(0x00ff00)})}
@(private = "file")
magenta_wave :: proc(out: ^[dynamic]ui.Underline, _: rawptr) {append(out, ui.Underline{from = 5, to = 9, color = ui.rgb(0xff00ff), style = .Solid})}
@(private = "file")
yellow_wash :: proc(line: string, state: u32, spans: ^[dynamic]ui.Span, _: rawptr) -> u32 {
	append(spans, ui.Span{from = 10, to = min(14, len(line)), bg = ui.rgb(0xffff00)})
	return 0
}
@(private = "file")
roomy :: proc(index: int, line: string, state: u32, _: rawptr) -> ui.Line_Inset {
	code.insets += 1
	return {left = 12, above = 2, group = 1}
}
@(private = "file")
blue_rule :: proc(index: int, line: string, state: u32, marks: ^[dynamic]ui.Line_Mark, _: rawptr) {
	code.marks += 1
	// In the gutter left of its scroll group, held there as the group scrolls.
	append(marks, ui.Line_Mark{x = 0, y = 0, w = 6, h = 12, fill = ui.rgb(0x0000ff), pinned = true})
}
@(private = "file")
code_view :: proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	code.query = ui.state("here")
	return ui.column({
		ui.w(240),
		ui.h(80),
		ui.bg(ui.rgb(0x000000)),
		ui.textarea({
			ui.state("find me here and more"),
			ui.w(240),
			ui.h(80),
			ui.text_size(16),
			ui.find_matches(code.query, color = ui.rgb(0xff0000)),
			ui.decorations(green_word),
			ui.underlines(magenta_wave),
			ui.highlight(yellow_wash),
			ui.line_insets(roomy),
			ui.line_marks(blue_rule),
			ui.group_scrollbar(),
		}),
	})
}
@(private = "file")
count_of :: proc(pixels: []u8, like: proc(p: [4]u8) -> bool) -> (n: int) {
	for i := 0; i + 3 < len(pixels); i += 4 {
		if like({pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]}) {n += 1}
	}
	return
}

@(test)
a_text_areas_ranges_matches_washes_and_marks_are_drawn :: proc(t: ^testing.T) {
	code = {}
	s, err := ui.video_stage({width = 240, height = 80, fps = 30, scale = 1, background = 0x000000ff}, code_view)
	testing.expect_value(t, err, "")
	if s == nil {return}
	defer ui.release_stage(s)
	w, h := ui.stage_pixel_size(s)
	pixels := make([]u8, w * h * 4)
	defer delete(pixels)
	ui.stage_settle(s)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	red := count_of(pixels, proc(p: [4]u8) -> bool {return p.r > 200 && p.g < 60 && p.b < 60})
	green := count_of(pixels, proc(p: [4]u8) -> bool {return p.g > 200 && p.r < 60 && p.b < 60})
	blue := count_of(pixels, proc(p: [4]u8) -> bool {return p.b > 200 && p.r < 60 && p.g < 60})
	yellow := count_of(pixels, proc(p: [4]u8) -> bool {return p.r > 200 && p.g > 200 && p.b < 60})
	magenta := count_of(pixels, proc(p: [4]u8) -> bool {return p.r > 200 && p.b > 200 && p.g < 60})
	testing.expect(t, red > 20, "a match marked")
	testing.expect(t, green > 20, "a range marked")
	testing.expect(t, code.marks > 0, "its lines' marks asked")
	testing.expect(t, blue > 20, "a line's mark drawn")
	testing.expect(t, yellow > 20, "a span's wash drawn")
	testing.expect(t, magenta > 4, "a range underlined")
	testing.expect(t, code.insets > 0, "its lines' room asked")
	// No query, no match.
	ui.set(code.query, "")
	ui.stage_settle(s)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	testing.expect_value(t, count_of(pixels, proc(p: [4]u8) -> bool {return p.r > 200 && p.g < 60 && p.b < 60}), 0)
}

@(private = "file", thread_local)
found_in: ui.Int
@(private = "file")
found_view :: proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	found_in = ui.state(int(0xff0000ff))
	return ui.column({
		ui.w(240),
		ui.h(40),
		ui.bg(ui.rgb(0x000000)),
		ui.textarea({ui.state("find me here"), ui.w(240), ui.h(40), ui.text_size(16), ui.find_matches(ui.state("here"), color = found_in)}),
	})
}

// A match's colour followed from a state: red, then blue, then (below 0)
// the theme's selection colour, neither.
@(test)
a_find_matchs_colour_follows_its_state :: proc(t: ^testing.T) {
	s, err := ui.video_stage({width = 240, height = 40, fps = 30, scale = 1, background = 0x000000ff}, found_view)
	testing.expect_value(t, err, "")
	if s == nil {return}
	defer ui.release_stage(s)
	w, h := ui.stage_pixel_size(s)
	pixels := make([]u8, w * h * 4)
	defer delete(pixels)
	red :: proc(p: [4]u8) -> bool {return p.r > 200 && p.g < 60 && p.b < 60}
	blue :: proc(p: [4]u8) -> bool {return p.b > 200 && p.r < 60 && p.g < 60}
	ui.stage_settle(s)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	testing.expect(t, count_of(pixels, red) > 20, "marked red")
	ui.set(found_in, int(0x0000ffff))
	ui.stage_settle(s)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	testing.expect_value(t, count_of(pixels, red), 0)
	testing.expect(t, count_of(pixels, blue) > 20, "then blue")
	ui.set(found_in, -1)
	ui.stage_settle(s)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	testing.expect_value(t, count_of(pixels, blue), 0)
}

@(private = "file")
Chips :: struct {
	shown:            ui.Int,
	reasons:          [dynamic]string,
	keys, added, lost: [dynamic]string,
	labels:            [dynamic]string,
	names:             [dynamic]string,
	pressed, hovered:  string,
	hover_width:      f32,
	left:             bool,
}
@(private = "file")
forget_chips :: proc(c: ^Chips) {
	for s in c.reasons {delete(s)}
	for s in c.labels {delete(s)}
	for s in c.names {delete(s)}
	for s in c.keys {delete(s)}
	for s in c.added {delete(s)}
	for s in c.lost {delete(s)}
	delete(c.reasons)
	delete(c.labels)
	delete(c.names)
	delete(c.keys)
	delete(c.added)
	delete(c.lost)
	delete(c.pressed)
	delete(c.hovered)
}
// "hi @ana and @bo": the first `shown` of its two mentions.
@(private = "file")
mentions :: proc(text: string, now: []ui.Atom, out: ^[dynamic]ui.Atom, data: rawptr) {
	c := cast(^Chips)data
	n := ui.get(c.shown)
	if n >= 1 {append(out, ui.Atom{key = "ana", from = 3, to = 7, data = `{"id":7}`, name = "Ana Lee"})}
	if n >= 2 {append(out, ui.Atom{key = "bo", from = 12, to = 15, bg = "#00ff00"})}
}
@(private = "file")
heard_atoms :: proc(change: ui.Atom_Change, data: rawptr) {
	c := cast(^Chips)data
	append(&c.reasons, strings.clone(change.reason))
	for s in c.keys {delete(s)}
	for s in c.names {delete(s)}
	clear(&c.keys)
	clear(&c.names)
	for a in change.atoms {
		append(&c.keys, strings.clone(a.key))
		append(&c.names, strings.clone(a.name))
	}
	for a in change.added {append(&c.added, strings.clone(a.key))}
	for a in change.removed {
		append(&c.lost, strings.clone(a.key))
		append(&c.labels, strings.clone(a.label))
	}
}

@(test)
a_text_areas_atoms_follow_what_it_gives_and_tell_what_happens_to_them :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	c: Chips
	defer forget_chips(&c)
	c.shown = ui.state(1)
	draft := ui.state("hi @ana and @bo")
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.textarea({draft, ui.ref(r), ui.atoms(mentions, &c), ui.on_atoms(heard_atoms, &c)})}))
	testing.expect(t, len(c.reasons) > 0 && c.reasons[len(c.reasons) - 1] == "set", "given as it mounts")
	testing.expect_value(t, len(c.keys), 1)
	testing.expect(t, len(c.names) == 1 && c.names[0] == "Ana Lee", "its name told")
	testing.expect(t, len(c.added) == 1 && c.added[0] == "ana")
	// The state it reads changes: it gives again.
	ui.set(c.shown, 2)
	ui.wait(h, 0)
	testing.expect_value(t, len(c.keys), 2)
	testing.expect(t, len(c.added) == 2 && c.added[1] == "bo", "the second made")
	// Its data kept with it, as `editor_atoms` reads it.
	held, ok := ui.editor_atoms(r)
	testing.expect(t, ok && len(held) == 2 && held[0].data == `{"id":7}` && held[1].bg == "#00ff00", "its data and wash kept")
	// An edit through the last one loses it, with the text it had.
	testing.expect(t, ui.focus(r))
	testing.expect(t, ui.press_key(h, "End"))
	testing.expect(t, ui.press_key(h, "Backspace"))
	testing.expect(t, c.reasons[len(c.reasons) - 1] == "edit", "lost to an edit")
	testing.expect(t, len(c.lost) == 1 && c.lost[0] == "bo", "the second lost")
	testing.expect(t, len(c.labels) == 1 && c.labels[0] == "@bo", "with its text")
	testing.expect(t, len(c.keys) == 1 && c.keys[0] == "ana", "the first kept")
}

@(private = "file")
one_mention :: proc(text: string, now: []ui.Atom, out: ^[dynamic]ui.Atom, _: rawptr) {
	append(out, ui.Atom{key = "a5", from = 0, to = len(text)})
}
@(private = "file")
pressed_atom :: proc(atom: ui.Atom, text: string, x, y: f32, data: rawptr) -> bool {
	c := cast(^Chips)data
	delete(c.pressed)
	c.pressed = strings.clone(atom.key)
	return true
}
@(private = "file")
hovered_atom :: proc(atom: Maybe(ui.Atom), text: string, area: Maybe([4]f32), data: rawptr) {
	c := cast(^Chips)data
	a, on := atom.?
	if !on {c.left = true; return}
	delete(c.hovered)
	c.hovered = strings.clone(a.key)
	if box, ok := area.?; ok {c.hover_width = box[2]}
}

@(test)
an_atom_pressed_or_pointed_at_is_told :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	c: Chips
	defer forget_chips(&c)
	// Narrow, so the middle of its text is on the chip.
	ui.mount(h, ui.column({ui.textarea({ui.state("@ana"), ui.w(44), ui.atoms(one_mention), ui.on_atom_press(pressed_atom, &c), ui.on_atom_hover(hovered_atom, &c)})}))
	testing.expect(t, ui.hover_over(h, "@ana"), "its text shown")
	testing.expect_value(t, c.hovered, "a5")
	testing.expect(t, c.hover_width > 0, "with its box")
	testing.expect(t, ui.click(h, "@ana"))
	testing.expect_value(t, c.pressed, "a5")
}

@(private = "file")
BLUE_SQUARE :: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#0000ff"/></svg>`
// "x @ana @bo": the first washed as its text area says, the second its own
// way, with an icon.
@(private = "file")
styled_mentions :: proc(text: string, now: []ui.Atom, out: ^[dynamic]ui.Atom, _: rawptr) {
	append(out, ui.Atom{from = 2, to = 6})
	append(out, ui.Atom{from = 7, to = 10, bg = "#00ff00", style = ui.Atom_Style{icon = ui.Atom_Icon{src = BLUE_SQUARE, code = true, size = 10}}})
}
@(private = "file")
chips_view :: proc(_: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	return ui.column({
		ui.w(240),
		ui.h(60),
		ui.bg(ui.rgb(0x000000)),
		ui.textarea({
			ui.state("x @ana @bo"),
			ui.w(240),
			ui.h(60),
			ui.text_size(16),
			ui.atoms(styled_mentions),
			ui.atom_wash(ui.rgb(0xff0000)),
			ui.atom_style({underline = ui.Atom_Underline{color = ui.rgb(0xffff00)}, padding = [3]f32{2, 2, 1}, radius = 3}),
		}),
	})
}

@(test)
a_text_areas_atoms_are_washed_underlined_and_given_icons :: proc(t: ^testing.T) {
	s, err := ui.video_stage({width = 240, height = 60, fps = 30, scale = 1, background = 0x000000ff}, chips_view)
	testing.expect_value(t, err, "")
	if s == nil {return}
	defer ui.release_stage(s)
	w, h := ui.stage_pixel_size(s)
	pixels := make([]u8, w * h * 4)
	defer delete(pixels)
	ui.stage_settle(s)
	testing.expect_value(t, ui.stage_draw(s, pixels), "")
	red := count_of(pixels, proc(p: [4]u8) -> bool {return p.r > 200 && p.g < 60 && p.b < 60})
	green := count_of(pixels, proc(p: [4]u8) -> bool {return p.g > 200 && p.r < 60 && p.b < 60})
	blue := count_of(pixels, proc(p: [4]u8) -> bool {return p.b > 200 && p.r < 60 && p.g < 60})
	yellow := count_of(pixels, proc(p: [4]u8) -> bool {return p.r > 200 && p.g > 200 && p.b < 60})
	testing.expect(t, red > 20, "the text area's wash")
	testing.expect(t, green > 20, "an atom's own wash")
	testing.expect(t, blue > 40, "an atom's icon")
	testing.expect(t, yellow > 10, "their underline")
}

@(test)
a_long_text_is_held_by_its_text_area_and_written_back :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	long := strings.repeat("a line of a long document\n", 4000)
	defer delete(long)
	doc := ui.state_text(long)
	testing.expect_value(t, len(ui.get(doc)), len(long))
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.textarea({ui.text_value(doc), ui.ref(r), ui.h(80)})}))
	testing.expect(t, ui.focus(r))
	testing.expect(t, ui.type_text(h, "x"))
	now := ui.get(doc)
	testing.expect_value(t, len(now), len(long) + 1)
	testing.expect(t, strings.contains(now, "x"), "the edit written back")
	// Set from the app: shown.
	ui.set(doc, "short now")
	testing.expect(t, ui.has_text(h, "short now"))
}

// An input moved through and edited as its keys do, a move extending the
// selection with `extend`, and its undo bounded: Luau's `el:edit` and
// `el:set_history_limits`.
@(test)
an_input_moves_and_deletes_as_its_keys_do :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	words := ui.state("one two three")
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.input({ui.ref(r), ui.value(words)})}))
	testing.expect(t, ui.set_selection(r, 13))
	testing.expect(t, ui.edit(r, .Word_Left, extend = true))
	a, f, _ := ui.selection(r)
	testing.expect(t, a == 13 && f == 8)
	testing.expect(t, ui.edit(r, .Backspace))
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(words), "one two ")
	testing.expect(t, !ui.edit(r, .Document_End), "at the end already")
	testing.expect(t, ui.edit(r, .Line_Start))
	a, f, _ = ui.selection(r)
	testing.expect(t, a == 0 && f == 0)
	testing.expect(t, ui.edit(r, .Delete_Forward))
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(words), "ne two ")
	testing.expect(t, ui.editor_can_undo(r))
	// Nothing kept: nothing to undo.
	testing.expect(t, ui.set_history_limits(r, 0, 0))
	testing.expect(t, !ui.editor_can_undo(r))
	// No input, nothing to move.
	plain := ui.ref()
	defer ui.release_ref(plain)
	ui.mount(h, ui.column({ui.text({ui.ref(plain), "plain"})}))
	testing.expect(t, !ui.edit(plain, .Left))
	testing.expect(t, !ui.set_history_limits(plain, 1, 1))
}

// A long text state grown at its end, past where it goes into chunks.
@(test)
a_long_text_state_grows_at_its_end :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	doc := ui.state_text("log\n")
	ui.append_text(doc, "more\n")
	testing.expect_value(t, ui.get(doc), "log\nmore\n")
	big := strings.repeat("x", 70_000)
	defer delete(big)
	ui.append_text(doc, big)
	ui.append_text(doc, "end")
	now := ui.get(doc)
	testing.expect_value(t, len(now), 9 + 70_000 + 3)
	testing.expect(t, strings.has_prefix(now, "log\nmore\nxx") && strings.has_suffix(now, "xxend"))
}

@(test)
an_input_on_a_long_text_state_commits_and_finds :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	heard: Heard
	defer forget(&heard)
	name := ui.state_text("")
	ui.mount(h, ui.column({ui.input({ui.text_value(name), ui.label("Name"), ui.on_commit(heard_commit, &heard), ui.find_matches(ui.state("d"))})}))
	testing.expect(t, ui.type_text(h, "Ada"))
	testing.expect_value(t, ui.get(name), "Ada")
	testing.expect(t, ui.press_key(h, "Enter"))
	testing.expect(t, len(heard.commits) == 1 && heard.commits[0] == "Ada", "committed")
}

// An allocator that counts the calls it hears once it's gone (a test's
// tracking allocator after its test, an arena after its frame).
@(private = "file")
Gone :: struct {
	gone:  bool,
	late:  int,
	spans: int,
}
@(private = "file")
gone_proc :: proc(data: rawptr, mode: runtime.Allocator_Mode, size, alignment: int, old: rawptr, old_size: int, loc := #caller_location) -> ([]byte, runtime.Allocator_Error) {
	g := (^Gone)(data)
	if g.gone {g.late += 1}
	return runtime.heap_allocator_proc(nil, mode, size, alignment, old, old_size, loc)
}
@(private = "file")
spans_of :: proc(line: string, state: u32, spans: ^[dynamic]ui.Span, data: rawptr) -> u32 {
	for i in 0 ..< (^Gone)(data).spans {append(spans, ui.Span{from = 0, to = min(1, len(line)), weight = 600})}
	return state
}

// What the bindings keep from call to call on a thread (the buffers a
// highlighter fills) grows on the heap, not with the allocator of the
// call it first grew in: that one may be gone by the next call (the
// crash: a test's tracking allocator called after its test, its freed
// memory written).
@(test)
a_threads_buffers_outlive_the_allocator_they_first_grew_in :: proc(t: ^testing.T) {
	g := Gone{spans = 2}
	// A thread of its own: none of its buffers has grown yet.
	th := thread.create_and_start_with_poly_data(&g, proc(g: ^Gone) {
		{
			context.allocator = {gone_proc, g}
			h := ui.headless()
			ui.mount(h, ui.column({ui.textarea({ui.state("one\ntwo"), ui.highlight(spans_of, g)})}))
			ui.destroy(h)
		}
		g.gone, g.spans = true, 64
		h := ui.headless()
		ui.mount(h, ui.column({ui.textarea({ui.state("one\ntwo\nthree"), ui.highlight(spans_of, g)})}))
		ui.destroy(h)
	})
	thread.join(th)
	thread.destroy(th)
	testing.expect_value(t, g.late, 0)
}
