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

// The app's records, in its own order: the grid sorts them.
crew_names := [4]string{"delta", "alpha", "charlie", "bravo"}
crew_sizes := [4]string{"4", "30", "200", "1000"}
crew_cell :: proc(row: int, column: string) -> string {
	return crew_names[row] if column == "name" else crew_sizes[row]
}
crew_activated := -1
crew_edited := -1
@(test)
a_grid_that_sorts_keeps_its_rows_the_apps :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	rows, row, column, selection := ui.state(4), ui.state(-1), ui.state(""), ui.state("")
	sort, descending := ui.state(""), ui.state(false)
	ui.mount(h, ui.data_grid({
		columns = {{id = "name", title = "Name", sortable = true}, {id = "size", title = "Size", sortable = true, align_end = true}},
		rows = rows,
		cell = crew_cell,
		sort = sort,
		sort_descending = descending,
		row = row,
		column = column,
		selection = selection,
		sorts = true,
		on_activate = proc(row: int) {crew_activated = row},
		on_edit = proc(row: int, column, text: string) {crew_edited = row},
	}, {ui.label("Crew"), ui.w(400), ui.h(300)}))
	y :: proc(h: ui.Headless, s: string) -> f32 {r, _ := ui.headless_bounds(h, s);return r[1]}
	testing.expect(t, ui.click(h, "charlie"))
	testing.expect_value(t, ui.get(row), 2)
	testing.expect_value(t, ui.get(selection), "2")
	// Sorted by name: shown alpha, bravo, charlie, delta.
	testing.expect(t, ui.click(h, "Name"))
	testing.expect_value(t, ui.get(sort), "name")
	testing.expect(t, y(h, "alpha") < y(h, "bravo") && y(h, "bravo") < y(h, "charlie") && y(h, "charlie") < y(h, "delta"))
	// The current cell and the selection stay on charlie, the app's row 2,
	// now shown third.
	testing.expect_value(t, ui.get(row), 2)
	testing.expect_value(t, ui.get(selection), "2")
	// What a click, an edit and Enter hear is the app's row, not the place.
	testing.expect(t, ui.click(h, "delta"))
	testing.expect_value(t, ui.get(row), 0)
	testing.expect_value(t, ui.get(selection), "0")
	testing.expect(t, ui.press_key(h, "Enter"))
	testing.expect_value(t, crew_activated, 0)
	// Sizes by value, not as text ("1000" before "200").
	ui.set(sort, "size")
	testing.expect(t, y(h, "4") < y(h, "30") && y(h, "30") < y(h, "200") && y(h, "200") < y(h, "1000"))
	ui.set(descending, true)
	testing.expect(t, y(h, "1000") < y(h, "200") && y(h, "30") < y(h, "4"))
	// The app's order again.
	ui.set(sort, "")
	testing.expect(t, y(h, "delta") < y(h, "alpha") && y(h, "charlie") < y(h, "bravo"))
}

// Records the app keeps in its own order, keyed by id.
keyed_ids := [3]u64{10, 20, 30}
keyed_names := [3]string{"alpha", "beta", "gamma"}
// The first record the app still has.
keyed_from: ui.Int
@(test)
a_grids_selection_by_key_stays_on_rows_that_move :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	rows, selection := ui.state(3), ui.state("")
	keyed_from = ui.state(0)
	ui.mount(h, ui.data_grid({
		columns = {{id = "name", title = "Name"}},
		rows = rows,
		cell = proc(row: int, column: string) -> string {return keyed_names[ui.get(keyed_from) + row]},
		selection = selection,
		key = proc(row: int) -> u64 {return keyed_ids[ui.get(keyed_from) + row]},
	}, {ui.label("Keyed"), ui.w(400), ui.h(300)}))
	testing.expect(t, ui.click(h, "beta"))
	testing.expect_value(t, ui.get(selection), "20")
	testing.expect(t, ui.press_key(h, "ArrowDown", {.Shift}))
	testing.expect_value(t, ui.get(selection), "20\n30")
	// Alpha goes: beta and gamma, now the first two rows, stay selected.
	ui.set(rows, 2)
	ui.set(keyed_from, 1)
	testing.expect_value(t, ui.get(selection), "20\n30")
	testing.expect(t, ui.press_key(h, "c", {.Cmd}))
	copied, ok := ui.clipboard_read()
	defer delete(copied)
	testing.expect(t, ok && strings.contains(copied, "beta") && strings.contains(copied, "gamma"))
	testing.expect(t, !strings.contains(copied, "alpha"))
	// Set by the app, by key: the rows they name show selected.
	testing.expect(t, ui.click(h, "gamma"))
	testing.expect_value(t, ui.get(selection), "30")
	ui.set(selection, "30\n20")
	testing.expect(t, ui.press_key(h, "c", {.Cmd}))
	again, _ := ui.clipboard_read()
	defer delete(again)
	testing.expect(t, strings.contains(again, "beta") && strings.contains(again, "gamma"))
}

// Columns the app changes after the grid is built.
shown_columns: ui.Int
all_columns := [3]ui.Grid_Column{{id = "name", title = "Name"}, {id = "size", title = "Size"}, {id = "kind", title = "Kind"}}
columns_now :: proc() -> []ui.Grid_Column {return all_columns[:ui.get(shown_columns)]}
@(test)
a_grids_columns_follow_the_state_they_read :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	shown_columns = ui.state(1)
	ui.mount(h, ui.data_grid({
		columns_of = columns_now,
		rows = ui.state(2),
		cell = proc(row: int, column: string) -> string {return column == "name" ? "file" : column},
	}, {ui.label("Files"), ui.w(400), ui.h(300)}))
	testing.expect(t, ui.has_text(h, "Name"))
	testing.expect(t, !ui.has_text(h, "Size"))
	ui.set(shown_columns, 3)
	testing.expect(t, ui.has_text(h, "Size"))
	testing.expect(t, ui.has_text(h, "Kind"))
	testing.expect(t, ui.has_text(h, "kind"))
	ui.set(shown_columns, 2)
	testing.expect(t, !ui.has_text(h, "Kind"))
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

@(test)
dates_and_times_count_as_the_calendar_does :: proc(t: ^testing.T) {
	d, ok := ui.date_parse(" 2026-10-23 ")
	testing.expect(t, ok)
	testing.expect_value(t, d, ui.Date{2026, 10, 23})
	testing.expect_value(t, ui.date_string(d), "2026-10-23")
	_, ok = ui.date(2026, 2, 29)
	testing.expect(t, !ok)
	_, ok = ui.date_parse("2026-13-01")
	testing.expect(t, !ok)
	_, ok = ui.date_parse("2026-10")
	testing.expect(t, !ok)
	// Days from 1 January 1970, either way.
	testing.expect_value(t, ui.date_days({1970, 1, 1}), 0)
	testing.expect_value(t, ui.date_days({1969, 12, 31}), -1)
	testing.expect_value(t, ui.date_days(d), 20_749)
	testing.expect_value(t, ui.date_from_days(20_749), d)
	testing.expect_value(t, ui.date_from_days(-719_528), ui.Date{0, 1, 1})
	testing.expect_value(t, ui.date_weekday(d), 5)
	testing.expect_value(t, ui.date_weekday({1969, 12, 28}), 0)
	testing.expect_value(t, ui.date_add_days(d, 10), ui.Date{2026, 11, 2})
	testing.expect_value(t, ui.date_add_days(d, -300), ui.Date{2025, 12, 27})
	// A month on keeps the day, or the month's last.
	testing.expect_value(t, ui.date_add_months({2026, 1, 31}, 1), ui.Date{2026, 2, 28})
	testing.expect_value(t, ui.date_add_months({2026, 1, 31}, -2), ui.Date{2025, 11, 30})
	testing.expect_value(t, ui.date_add_months({2028, 3, 31}, -1), ui.Date{2028, 2, 29})
	testing.expect_value(t, ui.date_first_of_month(d), ui.Date{2026, 10, 1})
	testing.expect_value(t, ui.date_clamp(d, ui.Date{2026, 11, 1}), ui.Date{2026, 11, 1})
	testing.expect_value(t, ui.date_clamp(d, nil, ui.Date{2026, 1, 1}), ui.Date{2026, 1, 1})
	testing.expect_value(t, ui.date_clamp(d), d)
	today := ui.date_today()
	_, ok = ui.date(today.year, today.month, today.day)
	testing.expect(t, ok && today.year >= 2026)

	at, at_ok := ui.time_of_day_parse("9:05")
	testing.expect(t, at_ok)
	testing.expect_value(t, at, ui.Time_Of_Day{9, 5})
	testing.expect_value(t, ui.time_of_day_string(at), "09:05")
	_, at_ok = ui.time_of_day_parse("24:00")
	testing.expect(t, !at_ok)
	_, at_ok = ui.time_of_day_parse("0930")
	testing.expect(t, !at_ok)
	_, at_ok = ui.time_of_day(23, 60)
	testing.expect(t, !at_ok)
	now := ui.time_of_day_now()
	_, at_ok = ui.time_of_day(now.hour, now.minute)
	testing.expect(t, at_ok)
	// Local time is UTC moved by the offset.
	testing.expect(t, abs(ui.local_seconds() - (i64(ui.now() / 1000) + i64(ui.utc_offset()))) <= 2)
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

// One set of procs for two trees and two grids, each told which by its
// `data` (`context.user_ptr`).
Folder :: struct {
	name:   string,
	opened: string,
}
folder_items :: proc(parent: string) -> Maybe([]ui.Tree_Item) {
	f := (^Folder)(context.user_ptr)
	if parent != "" {return []ui.Tree_Item{}}
	items := make([]ui.Tree_Item, 1, context.temp_allocator)
	items[0] = {id = f.name, label = strings.concatenate({f.name, " root"}, context.temp_allocator), parent = true}
	return items
}
folder_opened :: proc(id: string) {(^Folder)(context.user_ptr).opened = strings.clone(id, context.temp_allocator)}
folder_cell :: proc(row: int, column: string) -> string {
	return strings.concatenate({(^Folder)(context.user_ptr).name, " cell"}, context.temp_allocator)
}
folder_branch :: proc() -> ui.Node {
	return ui.text({strings.concatenate({(^Folder)(context.user_ptr).name, " shown"}, context.temp_allocator)})
}

@(test)
components_sharing_procs_are_told_apart_by_their_data :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	left, right := Folder{name = "left"}, Folder{name = "right"}
	open_left, open_right := ui.state(""), ui.state("")
	rows := ui.state(1)
	shown := ui.state(true)
	ui.mount(h, ui.column({
		ui.tree({children = folder_items, open = open_left, value = ui.state(""), on_open = folder_opened, data = &left}),
		ui.tree({children = folder_items, open = open_right, value = ui.state(""), on_open = folder_opened, data = &right}),
		ui.data_grid({columns = {{id = "a"}}, rows = rows, cell = folder_cell, data = &left}, {ui.w(200), ui.h(80)}),
		ui.data_grid({columns = {{id = "a"}}, rows = rows, cell = folder_cell, data = &right}, {ui.w(200), ui.h(80)}),
		ui.show(shown, folder_branch, nil, &left),
		ui.disclosure(shown, ui.text({"more"}), folder_branch, nil, &right),
	}))
	for want in ([]string{"left root", "right root", "left cell", "right cell", "left shown", "right shown"}) {
		testing.expectf(t, ui.has_text(h, want), "%q shown", want)
	}
	ui.set_lines(open_right, {"right"})
	testing.expect_value(t, right.opened, "right")
	testing.expect_value(t, left.opened, "")
}
