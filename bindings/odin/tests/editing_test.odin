// The editing area: an input's options past its value, a controlled input's
// change and commit, where a text area's caret and first line are.
package zgx_test

import "core:strings"
import "core:testing"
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
