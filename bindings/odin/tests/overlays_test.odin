// The overlays area: modal, popover, menu, menu items, layer, tooltip.
package zgx_test

import "core:fmt"
import "core:testing"
import ui "lib:zgx"

ran: int
run_new :: proc() {ran += 1}

@(test)
overlays_open_and_close_by_their_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	dialog, pop, menu_open, toast := ui.state(false), ui.state(false), ui.state(false), ui.state(true)
	ran = 0
	ui.mount(h, ui.column({
		ui.button({ui.tooltip("Opens the dialog"), "Show"}),
		ui.modal(dialog, {ui.label("Settings"), ui.dismiss_on_backdrop(), ui.text({"in the dialog"})}),
		ui.popover(pop, ui.text({"anchor"}), {ui.label("Info"), ui.placement(.Top, .Start), ui.text({"popped"})}),
		ui.menu(menu_open, ui.text({"File"}), {
			ui.label("File"),
			ui.menu_item("New", {ui.on_click(run_new), ui.shortcut("cmd+n"), ui.keep_open()}),
			ui.text({"in menu"}),
		}),
		ui.layer(toast, {ui.label("Toasts"), ui.text({"saved"})}),
	}))
	testing.expect(t, ui.has_text(h, "anchor") && ui.has_text(h, "File"))
	testing.expect(t, !ui.has_text(h, "in the dialog"))
	testing.expect(t, !ui.has_text(h, "popped"))
	testing.expect(t, ui.has_text(h, "saved"))
	ui.set(dialog, true)
	testing.expect(t, ui.has_text(h, "in the dialog"))
	ui.set(dialog, false)
	ui.set(pop, true)
	testing.expect(t, ui.has_text(h, "popped"))
	ui.set(pop, false)
	ui.set(menu_open, true)
	testing.expect(t, ui.has_text(h, "in menu"))
	testing.expect(t, ui.has_text(h, "New"))
	testing.expect(t, ui.click(h, "New"))
	testing.expect_value(t, ran, 1)
}

Toasts_Seen :: struct {
	runs, showing: int,
}

@(test)
the_toasts_showing_are_read_followed_and_cleared :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text({"content"})}))
	seen: Toasts_Seen
	e := ui.effect(proc(s: ^Toasts_Seen) {
		s.runs += 1
		s.showing = len(ui.toasts_showing())
	}, &seen)
	defer ui.release_effect(e)
	testing.expect_value(t, seen.showing, 0)
	first := ui.toast({title = "Saved", kind = .Error})
	second := ui.toast({title = "Copied", kind = .Error})
	ui.wait(h, 0)
	shown := ui.toasts_showing()
	testing.expect_value(t, len(shown), 2)
	if len(shown) == 2 {
		testing.expect_value(t, shown[0], ui.Toast_Showing{first, "Saved"})
		testing.expect_value(t, shown[1], ui.Toast_Showing{second, "Copied"})
	}
	// Followed: an effect reading them runs again as they change.
	testing.expect_value(t, seen.showing, 2)
	ui.dismiss_toast(first)
	testing.expect_value(t, seen.showing, 1)
	ui.clear_toasts()
	testing.expect_value(t, seen.showing, 0)
	testing.expect_value(t, len(ui.toasts_showing()), 0)
	ui.wait(h, 1000)
	testing.expect(t, !ui.has_text(h, "Copied"))
}

undone: int

@(test)
a_toast_shows_over_the_window_until_dismissed_or_its_time :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text({"content"})}))
	undone = 0
	id := ui.toast({title = "Saved", body = "All changes", kind = .Success, action_label = "Undo", action = proc() {undone += 1}})
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Saved"))
	testing.expect(t, ui.has_text(h, "All changes"))
	testing.expect(t, ui.click(h, "Undo"))
	testing.expect_value(t, undone, 1)
	ui.wait(h, 1000)
	testing.expect(t, !ui.has_text(h, "Saved"))
	_ = id
	gone := ui.toast({title = "Failed", kind = .Error})
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Failed"))
	// An error's stays until dismissed.
	ui.wait(h, 10_000)
	testing.expect(t, ui.has_text(h, "Failed"))
	ui.dismiss_toast(gone)
	ui.wait(h, 1000)
	testing.expect(t, !ui.has_text(h, "Failed"))
	// Off the toasts: one under the pointer waits for it to leave.
	testing.expect(t, ui.hover_over(h, "content"))
	ui.toast({title = "Brief", duration_ms = 100})
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Brief"))
	ui.wait(h, 1000)
	testing.expect(t, !ui.has_text(h, "Brief"))
}

@(test)
a_tooltip_waits_its_delay_and_sits_where_placed :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.p(200),
		ui.button({ui.tooltip("Saves now"), ui.tooltip_delay(1000), ui.tooltip_placement(.Bottom), "Save"}),
	}))
	testing.expect(t, ui.hover_over(h, "Save"))
	ui.wait(h, 500)
	// Not yet: the system's delay (300 ms, 500 on Linux) would have shown it.
	testing.expect(t, !ui.has_text(h, "Saves now"))
	ui.wait(h, 600)
	testing.expect(t, ui.has_text(h, "Saves now"))
	button, _ := ui.headless_bounds(h, "Save", 1)
	tip, _ := ui.headless_bounds(h, "Saves now")
	// Below the button, not above it as by default.
	testing.expect(t, tip[1] >= button[1] + button[3])
}

@(thread_local)
tip_builds: int

// A tooltip of elements, made as it first shows (none while the tree
// builds), its procs given its data; placed as a text tip is.
@(test)
a_tooltip_shows_what_its_proc_builds :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	tip_builds = 0
	name := "Ada Lovelace"
	card :: proc() -> ui.Node {
		tip_builds += 1
		return ui.row({ui.gap(4), ui.text({(cast(^string)context.user_ptr)^}), ui.text({"online"})})
	}
	ui.mount(h, ui.column({ui.p(200), ui.button({ui.tooltip(card, &name), ui.tooltip_placement(.Bottom), "Author"})}))
	testing.expect_value(t, tip_builds, 0)
	testing.expect(t, ui.hover_over(h, "Author"))
	ui.wait(h, 700)
	testing.expect(t, ui.has_text(h, "Ada Lovelace"))
	testing.expect(t, ui.has_text(h, "online"))
	testing.expect_value(t, tip_builds, 1)
	button, _ := ui.headless_bounds(h, "Author", 1)
	tip, _ := ui.headless_bounds(h, "Ada Lovelace")
	testing.expect(t, tip[1] >= button[1] + button[3])
}

@(test)
an_interactive_tooltip_stays_under_the_pointer :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.p(200),
		ui.gap(100),
		ui.text({ui.tooltip("A card"), ui.tooltip_interactive(), "Person"}),
		ui.text({ui.tooltip("Just text"), "Plain"}),
	}))
	testing.expect(t, ui.hover_over(h, "Person"))
	ui.wait(h, 700)
	testing.expect(t, ui.has_text(h, "A card"))
	// Onto the card: it stays, as a hover card does.
	testing.expect(t, ui.hover_over(h, "A card"))
	ui.wait(h, 700)
	testing.expect(t, ui.has_text(h, "A card"))
	ui.wait(h, 2000)
	testing.expect(t, ui.hover_over(h, "Plain"))
	ui.wait(h, 700)
	testing.expect(t, ui.has_text(h, "Just text"))
}

@(private = "file")
menu_items :: proc() -> ui.Node {return ui.column({ui.menu_item("Copy"), ui.menu_item("Paste")})}

@(test)
a_context_menu_takes_its_style_and_says_it_shows :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	showing := ui.state(false)
	ui.mount(h, ui.column({
		ui.text({ui.context_menu(menu_items), ui.context_menu_style({ui.w(320)}), ui.context_menu_open(showing), "Target"}),
	}))
	testing.expect(t, ui.click_button(h, "Target", 2))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Copy"))
	testing.expect(t, ui.get(showing))
	// The panel is the style's width: its items fill it.
	row, _ := ui.headless_bounds(h, "Copy", 1)
	testing.expect(t, row[2] > 250)
	// Closed, it says so.
	testing.expect(t, ui.press_key(h, "Escape"))
	testing.expect(t, !ui.get(showing))
}

@(test)
a_menu_opens_with_its_chosen_item_over_the_trigger :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(false)
	chosen := ui.state("c")
	ui.mount(h, ui.column({
		ui.p(200),
		ui.menu(open, ui.text({"Pick"}), {
			ui.label("Letters"),
			ui.open_over(chosen),
			ui.menu_item("Alpha", {ui.id("a")}),
			ui.menu_item("Bravo", {ui.id("b")}),
			ui.menu_item("Charlie", {ui.id("c")}),
		}),
	}))
	ui.set(open, true)
	ui.wait(h, 0)
	trigger, _ := ui.headless_bounds(h, "Pick")
	item, _ := ui.headless_bounds(h, "Charlie")
	// Over the trigger, not below it: the third item where the trigger is.
	testing.expect(t, abs(item[1] - trigger[1]) < 12)
}

@(test)
tooltips_take_the_apps_timing :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.set_tooltip_timing(ui.Tooltip_Timing{delay_ms = 50, reshow_within_ms = 0})
	defer ui.set_tooltip_timing(nil)
	ui.mount(h, ui.column({ui.p(200), ui.text({ui.tooltip("Soon"), "Quick"})}))
	testing.expect(t, ui.hover_over(h, "Quick"))
	ui.wait(h, 100)
	testing.expect(t, ui.has_text(h, "Soon"))
}

@(test)
a_modals_content_is_made_each_time_it_opens :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(false)
	ui.mount(h, ui.column({ui.modal(open, {ui.label("Edit"), ui.build(proc(opened: int) -> ui.Node {
			return ui.text({opened == 1 ? "first" : "again"})
		})})}))
	testing.expect(t, !ui.has_text(h, "first"))
	ui.set(open, true)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "first"))
	ui.set(open, false)
	ui.wait(h, 1000)
	ui.set(open, true)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "again"))
}

submenu_closed: int

@(test)
a_submenu_says_it_closed_and_its_trigger_takes_an_id :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open, sub := ui.state(false), ui.state(false)
	submenu_closed = 0
	ui.mount(h, ui.column({
		ui.p(200),
		ui.menu(open, ui.text({"Pick"}), {
			ui.label("Things"),
			ui.open_over("more"),
			ui.menu_item("First"),
			ui.submenu(sub, ui.text({"More"}), {ui.trigger_id("more"), ui.on_close(proc() {submenu_closed += 1}), ui.menu_item("Inner")}),
		}),
	}))
	ui.set(open, true)
	ui.wait(h, 0)
	// Opened over its trigger, found by the id it was given.
	trigger, _ := ui.headless_bounds(h, "Pick")
	item, _ := ui.headless_bounds(h, "More")
	testing.expect(t, abs(item[1] - trigger[1]) < 12)
	ui.set(sub, true)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Inner"))
	testing.expect(t, ui.press_key(h, "Escape"))
	ui.wait(h, 0)
	testing.expect(t, submenu_closed >= 1)
}

asked_span: int
asked_text: [16]u8
asked_len: int

@(test)
a_context_menu_is_told_where_it_was_asked_for :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	asked_span = -2
	ui.mount(h, ui.column({ui.rich({ui.context_menu_span(proc(e: ui.Menu_Event) -> ui.Node {
			asked_span = e.span
			asked_len = copy(asked_text[:], e.text)
			return ui.column({ui.menu_item("Look up")})
		}), ui.span({"Word"})})}))
	testing.expect(t, ui.click_button(h, "Word", 2))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Look up"))
	testing.expect_value(t, asked_span, 0)
	testing.expect_value(t, string(asked_text[:asked_len]), "Word")
}

asked_held: bit_set[ui.Held;u32]

// It's told the keys held: from the keyboard, Shift+F10 with Alt.
@(test)
a_context_menu_is_told_the_keys_held :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	asked_held = {}
	ui.mount(h, ui.column({ui.button({ui.context_menu_span(proc(e: ui.Menu_Event) -> ui.Node {
			asked_held = e.held
			return ui.column({ui.menu_item("More" if .Alt in e.held else "Less")})
		}), "File"})}))
	testing.expect(t, ui.click(h, "File"))
	testing.expect(t, ui.press_key(h, "F10", {.Shift, .Alt}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "More"))
	testing.expect(t, .Shift in asked_held && .Alt in asked_held && .Ctrl not_in asked_held)
}

@(test)
hoisted_content_shows_over_its_holder :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	shown := ui.state(false)
	ui.mount(h, ui.column({
		ui.text({"above"}),
		ui.hoist(ui.column({ui.w(200), ui.h(100)}), ui.text({"video"}), "Player", fill_w = true, fill_h = true, shown = shown),
	}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "video"))
	testing.expect(t, ui.get(shown))
	above, _ := ui.headless_bounds(h, "above")
	video, _ := ui.headless_bounds(h, "video")
	// Where its holder is: below what comes before it.
	testing.expect(t, video[1] >= above[1] + above[3])
}

// The late menu's states: this test's alone.
late_open: ui.Bool
late_chosen: ui.Str

@(test)
a_menu_made_after_its_window_mounted_finds_its_chosen_item :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	late_open, late_chosen = ui.state(false), ui.state("c")
	which := ui.state(0)
	// Mounted first, with named elements and no open_over yet: on a thread
	// of its own, ids are off as this builds.
	ui.mount(h, ui.column({
		ui.p(200),
		ui.text({ui.id("c"), "Named early"}),
		ui.switch_view(which, proc(v: int) -> ui.Node {
			if v == 0 {return ui.text({"no menu yet"})}
			// The first open_over runs here, at run time, building this case.
			return ui.menu(late_open, ui.text({"Pick"}), {
				ui.label("Letters"),
				ui.open_over(late_chosen),
				ui.menu_item("Alpha", {ui.id("a")}),
				ui.menu_item("Bravo", {ui.id("b")}),
				ui.menu_item("Charlie", {ui.id("c")}),
			})
		}),
	}))
	ui.set(which, 1)
	ui.wait(h, 0)
	ui.set(late_open, true)
	ui.wait(h, 0)
	trigger, _ := ui.headless_bounds(h, "Pick")
	item, _ := ui.headless_bounds(h, "Charlie")
	// Over the trigger: its item found by id, though the window was built
	// before ids were on.
	testing.expect(t, abs(item[1] - trigger[1]) < 12)
}

// Each panel's builds: this test's alone.
panel_builds: [2]int

@(test)
an_overlay_made_eager_builds_its_panel_as_it_mounts :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	panel_builds = {}
	lazy_open, eager_open := ui.state(false), ui.state(false)
	built :: proc(data: rawptr) -> ui.Node {
		panel_builds[uintptr(data)] += 1
		return ui.text({"panel"})
	}
	ui.mount(h, ui.column({
		ui.popover(lazy_open, ui.text({"lazy anchor"}), {ui.label("Lazy"), ui.component(built, rawptr(uintptr(0)))}),
		ui.popover(eager_open, ui.text({"eager anchor"}), {ui.label("Eager"), ui.lazy(false), ui.component(built, rawptr(uintptr(1)))}),
	}))
	ui.wait(h, 0)
	// Closed: the eager panel is made, the lazy one not yet.
	testing.expect_value(t, panel_builds, [2]int{0, 1})
	ui.set(lazy_open, true)
	ui.wait(h, 0)
	testing.expect_value(t, panel_builds, [2]int{1, 1})
}

// Which row a shared menu proc serves: its `data`.
Menu_Row :: struct {
	name: string,
}
rename_menu :: proc() -> ui.Node {
	row := cast(^Menu_Row)context.user_ptr
	return ui.column({ui.menu_item(fmt.tprintf("Rename %s", row.name))})
}
delete_menu :: proc(e: ui.Menu_Event) -> ui.Node {
	row := cast(^Menu_Row)context.user_ptr
	return ui.column({ui.menu_item(fmt.tprintf("Delete %s (%d)", row.name, e.span))})
}

// Rows sharing one menu proc each open theirs, built with their own data;
// told the event, it is the same.
@(test)
a_context_menu_builds_with_its_rows_data :: proc(t: ^testing.T) {
	alpha, beta := Menu_Row{"alpha"}, Menu_Row{"beta"}
	for row, i in ([]^Menu_Row{&alpha, &beta}) {
		h := ui.headless()
		defer ui.destroy(h)
		ui.mount(h, ui.column({
			ui.text({ui.context_menu(rename_menu, &alpha), "Alpha"}),
			ui.text({ui.context_menu(rename_menu, &beta), "Beta"}),
			ui.text({ui.context_menu(delete_menu, row), "Gamma"}),
		}))
		testing.expect(t, ui.click_button(h, "Beta" if i == 1 else "Alpha", 2))
		ui.wait(h, 0)
		testing.expect(t, ui.has_text(h, fmt.tprintf("Rename %s", row.name)))
		testing.expect(t, !ui.has_text(h, fmt.tprintf("Rename %s", "alpha" if i == 1 else "beta")))
	}
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text({ui.context_menu(delete_menu, &beta), "Gamma"})}))
	testing.expect(t, ui.click_button(h, "Gamma", 2))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Delete beta (-1)"))
}

// What a toast's action undoes: its `data`.
Undoable :: struct {
	name:   string,
	undone: int,
}
undo_this :: proc() {(cast(^Undoable)context.user_ptr).undone += 1}

// Two toasts sharing one action proc each undo their own edit.
@(test)
a_toasts_action_runs_with_its_data :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text({"content"})}))
	renamed, moved := Undoable{name = "renamed"}, Undoable{name = "moved"}
	ui.toast({title = "Renamed", action_label = "Undo rename", action = undo_this, data = &renamed})
	ui.toast({title = "Moved", action_label = "Undo move", action = undo_this, data = &moved})
	ui.wait(h, 0)
	testing.expect(t, ui.click(h, "Undo move"))
	testing.expect_value(t, moved.undone, 1)
	testing.expect_value(t, renamed.undone, 0)
	testing.expect(t, ui.click(h, "Undo rename"))
	testing.expect_value(t, renamed.undone, 1)
	testing.expect_value(t, moved.undone, 1)
}

// The record a modal edits: its `data`.
Edited :: struct {
	title: string,
}
@(private = "file")
edit_form :: proc(opened: int) -> ui.Node {
	return ui.text({fmt.tprintf("Editing %s", (cast(^Edited)context.user_ptr).title)})
}

// Modals sharing one build proc each make their content from their own
// record.
@(test)
a_modals_content_is_made_with_its_data :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	first_open, second_open := ui.state(false), ui.state(false)
	first, second := Edited{"Groceries"}, Edited{"Taxes"}
	ui.mount(h, ui.column({
		ui.modal(first_open, {ui.label("First"), ui.build(edit_form, &first)}),
		ui.modal(second_open, {ui.label("Second"), ui.build(edit_form, &second)}),
	}))
	ui.set(second_open, true)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Editing Taxes"))
	testing.expect(t, !ui.has_text(h, "Editing Groceries"))
	ui.set(second_open, false)
	ui.set(first_open, true)
	ui.wait(h, 1000)
	testing.expect(t, ui.has_text(h, "Editing Groceries"))
}

// Where a sheet's text lands, placed at the window's top right.
@(private = "file")
sheet_at :: proc(placed: ui.Prop) -> [4]f32 {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(true)
	ui.mount(h, ui.column({ui.modal(open, {ui.label("Sheet"), placed, ui.text({"Sheet body"})})}))
	ui.wait(h, 1000)
	r, _ := ui.headless_bounds(h, "Sheet body")
	return r
}

// A modal's insets may differ by edge: top, right, bottom, left.
@(test)
a_modal_is_inset_from_each_edge_its_own :: proc(t: ^testing.T) {
	flush := sheet_at(ui.modal_placement(.End, .Start, 0))
	even := sheet_at(ui.modal_placement(.End, .Start, 12))
	sides := sheet_at(ui.modal_placement(.End, .Start, [4]f32{40, 8, 0, 0}))
	testing.expect(t, flush[2] > 0)
	testing.expect_value(t, even[0], flush[0] - 12)
	testing.expect_value(t, even[1], flush[1] + 12)
	testing.expect_value(t, sides[0], flush[0] - 8)
	testing.expect_value(t, sides[1], flush[1] + 40)
}
