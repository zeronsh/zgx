// The components area: tree, data grid, calendar, date picker, time field,
// command palette.
package zgx_test

import "core:strings"
import "core:testing"
import ui "lib:zgx"

opened_first: string
files_in :: proc(parent: string) -> Maybe([]ui.Tree_Item) {
	@(static) roots := [?]ui.Tree_Item{{id = "src", parent = true}, {id = "readme", label = "README.md"}}
	@(static) src := [?]ui.Tree_Item{{id = "src/main", label = "main.odin"}}
	switch parent {
	case "":
		return roots[:]
	case "src":
		return src[:]
	}
	// Still loading.
	return nil
}
heard_open :: proc(id: string) {opened_first = id}

@(test)
a_tree_shows_its_items_and_opens_them :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open, chosen := ui.state(""), ui.state("")
	ui.mount(h, ui.tree({children = files_in, open = open, value = chosen, on_open = heard_open}, {ui.label("Files")}))
	testing.expect(t, ui.has_text(h, "src"))
	testing.expect(t, ui.has_text(h, "README.md"))
	testing.expect(t, !ui.has_text(h, "main.odin"))
	ui.set_lines(open, {"src"})
	testing.expect(t, ui.has_text(h, "main.odin"))
	testing.expect_value(t, opened_first, "src")
	testing.expect(t, ui.click(h, "README.md"))
	testing.expect_value(t, ui.get(chosen), "readme")
	testing.expect(t, ui.click(h, "src"))
	testing.expect(t, ui.has_text(h, "main.odin"))
	testing.expect_value(t, ui.get(chosen), "src")
}

grid_names := [?]string{"alpha", "beta", "gamma"}
name_cell :: proc(row: int, column: string) -> string {
	if column == "name" {return grid_names[row]}
	return "1 KB"
}
edited: string
keep_edit :: proc(row: int, column, text: string) {edited = text}

@(test)
a_data_grid_shows_its_cells_and_its_current_one :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	rows, row, column, selection := ui.state(3), ui.state(-1), ui.state(""), ui.state("")
	sort, descending := ui.state(""), ui.state(false)
	ui.mount(h, ui.data_grid({
		columns = {{id = "name", title = "Name", sortable = true}, {id = "size", title = "Size", align_end = true}},
		rows = rows,
		cell = name_cell,
		sort = sort,
		sort_descending = descending,
		row = row,
		column = column,
		selection = selection,
		on_edit = keep_edit,
	}, {ui.label("Files"), ui.w(400), ui.h(300)}))
	testing.expect(t, ui.has_text(h, "Name"))
	testing.expect(t, ui.has_text(h, "gamma"))
	testing.expect(t, ui.click(h, "beta"))
	testing.expect_value(t, ui.get(row), 1)
	testing.expect_value(t, ui.get(column), "name")
	selected := ui.rows_of(selection)
	testing.expect(t, len(selected) == 1 && selected[0] == 1)
	// A header click sorts by its column.
	testing.expect(t, ui.click(h, "Name"))
	testing.expect_value(t, ui.get(sort), "name")
	testing.expect(t, !ui.get(descending))
	// Fewer rows: the third goes.
	ui.set(rows, 2)
	testing.expect(t, !ui.has_text(h, "gamma"))
	// Set from the app: the current cell moves.
	ui.set(row, 0)
	testing.expect_value(t, ui.get(row), 0)
}

weekends :: proc(day: string, weekday: int) -> bool {return weekday == 0 || weekday == 6}
spoken :: proc(day: string) -> string {return "on the day"}
heard_day: string
hear_day :: proc(day: string) {heard_day = strings.clone(day, context.temp_allocator)}

@(test)
dates_and_times_show_their_values :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	day, picked, time := ui.state("2026-10-23"), ui.state("2026-03-02"), ui.state("09:30")
	ui.mount(h, ui.column({
		ui.calendar({value = day, min = "2026-10-01", unavailable = weekends, on_change = hear_day}, {ui.label("Due")}),
		ui.date_picker({value = picked, format = spoken}, {ui.label("Start")}),
		ui.time_field({value = time, hour12 = true}, {ui.label("At")}),
	}))
	testing.expect(t, ui.has_text(h, "October 2026"))
	testing.expect(t, ui.has_text(h, "on the day"))
	// Set from the app: the month shown follows.
	ui.set(day, "2026-12-01")
	testing.expect(t, ui.has_text(h, "December 2026"))
	testing.expect_value(t, heard_day, "2026-12-01")
	testing.expect(t, ui.has_text(h, "AM"))
	testing.expect_value(t, ui.days_in_month(2028, 2), 29)
	testing.expect(t, !ui.is_leap_year(2026))
}

ran_command: string
run_command :: proc(id: string) {ran_command = strings.clone(id, context.temp_allocator)}

@(test)
a_command_palette_lists_its_commands_while_open :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(false)
	ui.mount(h, ui.command_palette({
		open = open,
		commands = {{id = "new", title = "New File", keys = "cmd+n"}, {id = "close", title = "Close Window", detail = "Window"}, {id = "untitled"}},
		on_run = run_command,
	}))
	testing.expect(t, !ui.has_text(h, "New File"))
	ui.set(open, true)
	testing.expect(t, ui.has_text(h, "New File"))
	testing.expect(t, ui.has_text(h, "Close Window"))
	// Keys as this platform writes them, an id for a missing title.
	shown := ui.shortcut_text("cmd+n")
	defer delete(shown)
	testing.expect(t, shown != "cmd+n" && ui.has_text(h, shown))
	testing.expect(t, !ui.has_text(h, "cmd+n"))
	testing.expect(t, ui.has_text(h, "untitled"))
	testing.expect(t, ui.click(h, "Close Window"))
	testing.expect_value(t, ran_command, "close")
	testing.expect(t, !ui.get(open))
	_, matched := ui.fuzzy_score("nf", "New File")
	testing.expect(t, matched)
	_, matched = ui.fuzzy_score("zz", "New File")
	testing.expect(t, !matched)
}

@(test)
an_editor_undoes_and_holds_atoms :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	draft := ui.state("")
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.textarea({draft, ui.ref(r), ui.label("Note")}))
	testing.expect(t, ui.focus(r))
	testing.expect(t, ui.type_text(h, "hello"))
	testing.expect_value(t, ui.get(draft), "hello")
	testing.expect(t, ui.editor_can_undo(r))
	testing.expect(t, ui.editor_undo(r))
	testing.expect_value(t, ui.get(draft), "")
	testing.expect(t, ui.editor_redo(r))
	testing.expect_value(t, ui.get(draft), "hello")
	// "hello" made one atom, keyed and carrying its data.
	key, made := ui.editor_insert_atom(r, "@hello", {key = "greeting", from = 0, to = 5, data = `{"id":7}`, bg = "#3b82f6"})
	testing.expect(t, made)
	testing.expect_value(t, key, "greeting")
	atoms, ok := ui.editor_atoms(r)
	testing.expect(t, ok && len(atoms) == 1)
	if len(atoms) == 1 {
		testing.expect_value(t, atoms[0].key, "greeting")
		testing.expect_value(t, atoms[0].data, `{"id":7}`)
		testing.expect_value(t, atoms[0].bg, "#3b82f6")
		testing.expect_value(t, atoms[0].from, 0)
	}
	testing.expect(t, ui.editor_scroll_to_line(r, 0))
	_, laid_out := ui.editor_offset_at(r, 1, 1)
	testing.expect(t, laid_out)
	// Not an editor: none of it.
	other := ui.ref()
	defer ui.release_ref(other)
	testing.expect(t, !ui.editor_undo(other))
}

saved: bool
save_it :: proc() {saved = true}

@(test)
a_commands_key_follows_its_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	key := ui.state("cmd+k")
	testing.expect(t, ui.command({id = "search", title = "Search", key = key, run = save_it}))
	owner, ok := ui.shortcut_owner("cmd+k")
	defer delete(owner)
	testing.expect(t, ok && owner == "search")
	// Rebound by the person: the command holds its new key, not the old.
	ui.set(key, "cmd+shift+f")
	now, held := ui.shortcut_owner("cmd+shift+f")
	defer delete(now)
	testing.expect(t, held && now == "search")
	_, still := ui.shortcut_owner("cmd+k")
	testing.expect(t, !still)
	// Removed, it follows the state no more.
	testing.expect(t, ui.remove_command("search"))
	ui.set(key, "cmd+j")
	_, back := ui.shortcut_owner("cmd+j")
	testing.expect(t, !back)
}

@(test)
the_apps_commands_run_and_show_in_a_palette :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	saved = false
	testing.expect(t, ui.command({id = "save", title = "Save Draft", key = "cmd+s", run = save_it}))
	testing.expect(t, ui.command({menu = "File", separator = true}))
	open := ui.state(true)
	ui.mount(h, ui.command_palette({open = open}))
	testing.expect(t, ui.has_text(h, "Save Draft"))
	testing.expect(t, ui.click(h, "Save Draft"))
	testing.expect(t, saved)
	saved = false
	testing.expect(t, ui.run_command("save"))
	testing.expect(t, saved)
	testing.expect(t, ui.remove_command("save"))
	testing.expect(t, !ui.run_command("save"))
}
