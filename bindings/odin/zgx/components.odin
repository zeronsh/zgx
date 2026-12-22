// zgx-components' controls: tree, data grid, calendar, date and time
// fields, command palette, editor, form, router.
//
// This area's numbers are `generated_components.odin`'s, its C functions
// `crates/zgx-c/src/components.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::components`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/components.txt`'s.
//
// Each is named by its `ui.label`, its value a state, both ways: a date as
// "2026-10-23", a time as "09:30", an id as itself, each empty for none. A
// list a state holds (a tree's open ids, a grid's selected rows) is one item
// a line: `lines_of` and `set_lines` read and write one. The procs given are
// called as the component shows; text they return is read as they return it.
//
//	ui.tree({children = files_in, open = open, value = chosen, on_activate = open_file}, {ui.label("Files")})
package zgx

import "base:runtime"
import "core:fmt"
import "core:strconv"
import "core:strings"

// A state's lines, empty ones left out (made with `allocator`).
lines_of :: proc(s: Str, allocator := context.temp_allocator) -> []string {
	text := get_str(s, allocator)
	out := make([dynamic]string, 0, 8, allocator)
	for line in strings.split_lines_iterator(&text) {
		if line != "" {append(&out, line)}
	}
	return out[:]
}
// Sets a state to `items`, one a line.
set_lines :: proc(s: Str, items: []string) {
	set_str(s, strings.join(items, "\n", context.temp_allocator))
}
// The rows (from 0) a state holds, one a line.
rows_of :: proc(s: Str, allocator := context.temp_allocator) -> []int {
	lines := lines_of(s, context.temp_allocator)
	out := make([dynamic]int, 0, len(lines), allocator)
	for l in lines {
		if n, ok := strconv.parse_int(l); ok {append(&out, n)}
	}
	return out[:]
}
// Sets a state to `rows`, one a line.
set_rows :: proc(s: Str, rows: []int) {
	b := strings.builder_make(context.temp_allocator)
	for r, i in rows {
		if i > 0 {strings.write_byte(&b, '\n')}
		strings.write_int(&b, r)
	}
	set_str(s, strings.to_string(b))
}

// Tree.

// An item: its id (unique in the tree), what it shows (empty: its id), and
// whether it has children (a chevron opens it).
Tree_Item :: struct {
	id, label: string,
	parent:    bool,
}
// A tree: `children` gives an item's children ("" the roots; nil while they
// load, until a state it read changes), `open` its open items' ids (one a
// line) and `value` the chosen id, both ways. `on_open` is told as an item
// first opens; `on_activate` on Enter or a double click. Each runs with
// `context.user_ptr` set to `data`: which tree, of several sharing procs.
Tree :: struct {
	children:    proc(parent: string) -> Maybe([]Tree_Item),
	open, value: Str,
	on_open:     proc(id: string),
	on_activate: proc(id: string),
	data:        rawptr,
}
@(private)
Raw_Tree_Item :: struct {
	id, label: Raw_Str,
	parent:    bool,
}
@(private)
call_tree_children :: proc "c" (data, user: rawptr, parent: [^]u8, n: uint, out: [^]Raw_Tree_Item, cap: uint) -> i64 {
	context = handler_context
	// (A block would scope it: `context` set in one lasts to its end.)
	context.user_ptr = user if user != nil else context.user_ptr
	items, ok := (cast(proc(parent: string) -> Maybe([]Tree_Item))data)(string(parent[:n])).?
	if !ok {return -1}
	for item, i in items[:min(len(items), int(cap))] {
		out[i] = {raw_str(item.id), raw_str(item.label), item.parent}
	}
	return i64(len(items))
}
// `f` called through `call`, with `user` (a component's `data`, as
// `context.user_ptr`).
@(private)
fn_prop :: #force_inline proc(prop: u16, call, f: rawptr, user: rawptr = nil) -> Raw_Prop {
	return {prop = prop, tag = TAG_FN, a = u64(uintptr(call)), b = u64(uintptr(f)), c = u64(uintptr(user))}
}
// A component's text handler (`on_open`, `on_change`, `on_run`), run with
// `context.user_ptr` its `data`.
@(private)
call_component_text :: proc "c" (data, user: rawptr, text: [^]u8, text_len: uint) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	(cast(proc(_: string))data)(string(text[:text_len]))
}
@(private)
state_prop :: #force_inline proc(prop: u16, tag: u8, s: rawptr) -> Raw_Prop {
	return {prop = prop, tag = tag, a = u64(uintptr(s))}
}
tree :: proc(t: Tree, args: []Arg = nil) -> Node {
	own: [5]Raw_Prop
	n := 0
	own[n] = state_prop(EXTRA_COMPONENT_VALUE, TAG_STATE_STR, rawptr(t.value));n += 1
	own[n] = state_prop(EXTRA_TREE_OPEN, TAG_STATE_STR, rawptr(t.open));n += 1
	own[n] = fn_prop(EXTRA_TREE_CHILDREN, rawptr(call_tree_children), rawptr(t.children), t.data);n += 1
	if t.on_open != nil {own[n] = fn_prop(EXTRA_ON_OPEN, rawptr(call_component_text), rawptr(t.on_open), t.data);n += 1}
	if t.on_activate != nil {own[n] = fn_prop(EXTRA_ON_ACTIVATE, rawptr(call_component_text), rawptr(t.on_activate), t.data);n += 1}
	return node(KIND_TREE, args, own[:n])
}

// Data grid.

// A column: its id, title (empty: its id), width and least width (points;
// 0: 120 and the grid's), and whether a header click sorts by it, its cells
// edit, and they align to the end (numbers).
Grid_Column :: struct {
	id, title:                     string,
	width, min_width:              f32,
	sortable, editable, align_end: bool,
}
// A grid of `rows` rows under `columns`, each cell's text `cell`'s (row
// from 0, as it shows). `sort` (a column's id, empty none) and
// `sort_descending` are set by its headers, and the app gives its rows in
// that order; with `sorts`, the grid sorts them itself and every row it
// gives and takes is the app's, as Luau's grid's are. The current cell is
// `row` (-1 none) and `column`, the selected rows `selection` (one a line:
// `rows_of`; with `key`, their keys), each both ways.
// `on_edit` keeps an edit (without it nothing edits), `on_activate` runs on
// a double click or Enter, `on_columns` hears them resized or moved. Each
// proc runs with `context.user_ptr` set to `data`: which grid, of several.
Data_Grid :: struct {
	columns:         []Grid_Column,
	rows:            Int,
	cell:            proc(row: int, column: string) -> string,
	sort:            Str,
	sort_descending: Bool,
	row:             Int,
	column:          Str,
	selection:       Str,
	on_edit:         proc(row: int, column, text: string),
	on_activate:     proc(row: int),
	on_columns:      proc(columns: []Grid_Column),
	data:            rawptr,
	// The grid sorts its rows as `sort` says, by `compare` (below 0: `a`
	// first) or else by their cells' text (numbers by value, text without
	// case, the empty last). `cell`, `on_edit`, `on_activate`, `row` and
	// `selection` then hold the app's rows, whatever the sort: the current
	// cell and the selection stay on their rows as the sort changes.
	sorts:           bool,
	compare:         proc(a, b: int, column: string) -> int,
	// A row's key, unique among them: `selection` then holds the selected
	// rows' keys, which keep them selected as rows move, come and go.
	key:             proc(row: int) -> u64,
	// The columns as they are now, in place of `columns`: read as a computed
	// value is, the grid's columns change as the states it reads do (a column
	// added, hidden or renamed). Their texts live until its next call.
	columns_of:      proc() -> []Grid_Column,
}
@(private)
Raw_Grid_Column :: struct {
	id, title:        Raw_Str,
	width, min_width: f32,
	flags:            u32,
}
@(private)
call_grid_cell :: proc "c" (data, user: rawptr, row: u64, column: [^]u8, n: uint) -> Raw_Str {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	return raw_str((cast(proc(row: int, column: string) -> string)data)(int(row), string(column[:n])))
}
@(private)
call_grid_edit :: proc "c" (data, user: rawptr, row: u64, column: [^]u8, column_len: uint, text: [^]u8, n: uint) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	(cast(proc(row: int, column, text: string))data)(int(row), string(column[:column_len]), string(text[:n]))
}
@(private)
call_grid_row :: proc "c" (data, user: rawptr, row: u64) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	(cast(proc(row: int))data)(int(row))
}
@(private)
call_grid_columns :: proc "c" (data, user: rawptr, raw: [^]Raw_Grid_Column, n: uint) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	columns := make([]Grid_Column, n, context.temp_allocator)
	for &c, i in columns {
		r := raw[i]
		c = {
			id        = string(r.id.at[:r.id.len]),
			title     = string(r.title.at[:r.title.len]),
			width     = r.width,
			min_width = r.min_width,
			sortable  = r.flags & 1 != 0,
			editable  = r.flags & 2 != 0,
			align_end = r.flags & 4 != 0,
		}
	}
	(cast(proc(columns: []Grid_Column))data)(columns)
}
@(private)
raw_grid_columns :: proc(given: []Grid_Column) -> []Raw_Grid_Column {
	columns := make([]Raw_Grid_Column, len(given), context.temp_allocator)
	for c, i in given {
		columns[i] = {
			raw_str(c.id),
			raw_str(c.title),
			c.width,
			c.min_width,
			u32(c.sortable) | u32(c.editable) << 1 | u32(c.align_end) << 2,
		}
	}
	return columns
}
@(private)
call_grid_compare :: proc "c" (data, user: rawptr, a, b: u64, column: [^]u8, n: uint) -> i32 {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	return i32(clamp((cast(proc(a, b: int, column: string) -> int)data)(int(a), int(b), string(column[:n])), -1, 1))
}
@(private)
call_grid_key :: proc "c" (data, user: rawptr, row: u64) -> u64 {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	return (cast(proc(row: int) -> u64)data)(int(row))
}
@(private)
call_grid_columns_of :: proc "c" (data, user: rawptr, n: ^uint) -> [^]Raw_Grid_Column {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	columns := raw_grid_columns((cast(proc() -> []Grid_Column)data)())
	n^ = len(columns)
	return raw_data(columns)
}
data_grid :: proc(g: Data_Grid, args: []Arg = nil) -> Node {
	columns := raw_grid_columns(g.columns)
	own: [15]Raw_Prop
	n := 0
	own[n] = {prop = EXTRA_GRID_COLUMNS, tag = TAG_INDEX, a = u64(uintptr(raw_data(columns))), b = u64(len(columns))};n += 1
	own[n] = state_prop(EXTRA_GRID_ROWS, TAG_STATE_INT, rawptr(g.rows));n += 1
	if g.cell != nil {own[n] = fn_prop(EXTRA_GRID_CELL, rawptr(call_grid_cell), rawptr(g.cell), g.data);n += 1}
	if g.sort != nil {own[n] = state_prop(EXTRA_GRID_SORT, TAG_STATE_STR, rawptr(g.sort));n += 1}
	if g.sort_descending != nil {own[n] = state_prop(EXTRA_GRID_SORT_DESCENDING, TAG_STATE_BOOL, rawptr(g.sort_descending));n += 1}
	if g.row != nil {own[n] = state_prop(EXTRA_COMPONENT_VALUE, TAG_STATE_INT, rawptr(g.row));n += 1}
	if g.column != nil {own[n] = state_prop(EXTRA_GRID_COLUMN, TAG_STATE_STR, rawptr(g.column));n += 1}
	if g.selection != nil {own[n] = state_prop(EXTRA_GRID_SELECTION, TAG_STATE_STR, rawptr(g.selection));n += 1}
	if g.on_edit != nil {own[n] = fn_prop(EXTRA_ON_EDIT, rawptr(call_grid_edit), rawptr(g.on_edit), g.data);n += 1}
	if g.on_activate != nil {own[n] = fn_prop(EXTRA_ON_ACTIVATE, rawptr(call_grid_row), rawptr(g.on_activate), g.data);n += 1}
	if g.on_columns != nil {own[n] = fn_prop(EXTRA_ON_COLUMNS, rawptr(call_grid_columns), rawptr(g.on_columns), g.data);n += 1}
	if g.sorts {own[n] = Raw_Prop(area_flag(EXTRA_GRID_SORTS, true));n += 1}
	if g.compare != nil {own[n] = fn_prop(EXTRA_GRID_COMPARE, rawptr(call_grid_compare), rawptr(g.compare), g.data);n += 1}
	if g.key != nil {own[n] = fn_prop(EXTRA_GRID_KEY, rawptr(call_grid_key), rawptr(g.key), g.data);n += 1}
	if g.columns_of != nil {own[n] = fn_prop(EXTRA_GRID_COLUMNS_OF, rawptr(call_grid_columns_of), rawptr(g.columns_of), g.data);n += 1}
	return node(KIND_DATA_GRID, args, own[:n])
}

// Dates and times.

// A calendar's or date picker's: its `value` (a `Str`, "2026-10-23"), the
// first and last day that can be chosen, the week's first day (0 Sunday),
// the days that can't be (`unavailable`, given the weekday), how the picker
// shows a date (`format`), and who is told it changed (`on_change`). Each
// proc runs with `context.user_ptr` set to `data`.
Calendar :: struct {
	value:         Str,
	min, max:      string,
	first_weekday: int,
	unavailable:   proc(day: string, weekday: int) -> bool,
	format:        proc(day: string) -> string,
	on_change:     proc(day: string),
	data:          rawptr,
}
@(private)
call_day :: proc "c" (data, user: rawptr, day: [^]u8, n: uint, weekday: u32) -> bool {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	return (cast(proc(day: string, weekday: int) -> bool)data)(string(day[:n]), int(weekday))
}
@(private)
call_day_text :: proc "c" (data, user: rawptr, day: [^]u8, n: uint) -> Raw_Str {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	return raw_str((cast(proc(day: string) -> string)data)(string(day[:n])))
}
@(private)
calendar_node :: proc(kind: u16, c: Calendar, args: []Arg) -> Node {
	own: [7]Raw_Prop
	n := 0
	own[n] = state_prop(EXTRA_COMPONENT_VALUE, TAG_STATE_STR, rawptr(c.value));n += 1
	if c.on_change != nil {own[n] = fn_prop(EXTRA_COMPONENT_ON_CHANGE, rawptr(call_component_text), rawptr(c.on_change), c.data);n += 1}
	if c.min != "" {own[n] = string_prop(EXTRA_DATE_MIN, c.min);n += 1}
	if c.max != "" {own[n] = string_prop(EXTRA_DATE_MAX, c.max);n += 1}
	if c.first_weekday != 0 {own[n] = {prop = EXTRA_FIRST_WEEKDAY, tag = TAG_NUM, a = transmute(u64)f64(c.first_weekday)};n += 1}
	if c.unavailable != nil {own[n] = fn_prop(EXTRA_UNAVAILABLE, rawptr(call_day), rawptr(c.unavailable), c.data);n += 1}
	if c.format != nil {own[n] = fn_prop(EXTRA_DATE_FORMAT, rawptr(call_day_text), rawptr(c.format), c.data);n += 1}
	return node(kind, args, own[:n])
}
// A month of days to choose `c.value` from, the month changing with its
// arrows or the keyboard.
calendar :: proc(c: Calendar, args: []Arg = nil) -> Node {return calendar_node(KIND_CALENDAR, c, args)}
// A button showing `c.value` that opens a calendar to choose it from.
date_picker :: proc(c: Calendar, args: []Arg = nil) -> Node {return calendar_node(KIND_DATE_PICKER, c, args)}
// A time of day in `value` (a `Str`, "09:30": empty until each segment has
// one), in hour and minute segments (and AM/PM with `hour12`), minutes by
// `minute_step` (1 to 30). `on_change` runs with `context.user_ptr` set to
// `data`.
Time_Field :: struct {
	value:       Str,
	hour12:      bool,
	minute_step: int,
	on_change:   proc(time: string),
	data:        rawptr,
}
time_field :: proc(t: Time_Field, args: []Arg = nil) -> Node {
	own: [4]Raw_Prop
	n := 0
	own[n] = state_prop(EXTRA_COMPONENT_VALUE, TAG_STATE_STR, rawptr(t.value));n += 1
	if t.on_change != nil {own[n] = fn_prop(EXTRA_COMPONENT_ON_CHANGE, rawptr(call_component_text), rawptr(t.on_change), t.data);n += 1}
	if t.hour12 {own[n] = {prop = EXTRA_HOUR12, tag = TAG_BOOL, word = 1};n += 1}
	if t.minute_step > 0 {own[n] = {prop = EXTRA_MINUTE_STEP, tag = TAG_NUM, a = transmute(u64)f64(t.minute_step)};n += 1}
	return node(KIND_TIME_FIELD, args, own[:n])
}
// A day's count in a month (1 to 12) of a year.
days_in_month :: proc(year, month: int) -> int {return int(zgx_days_in_month(i32(year), u8(month)))}
is_leap_year :: proc(year: int) -> bool {return zgx_is_leap_year(i32(year))}

// A day of the calendar: its year (negative before 1 BC's 0), month (1 for
// January) and day (from 1), as a calendar's value writes it
// ("2026-10-23": `date_parse`, `date_string`). Dates compare in order by
// `date_days`.
Date :: struct {
	year, month, day: int,
}
// The day, if there is one: `date(2026, 2, 30)` is none.
date :: proc(year, month, day: int) -> (d: Date, ok: bool) {
	if month < 1 || month > 12 || day < 1 || day > days_in_month(year, month) {return}
	return {year, month, day}, true
}
// The day `days` after 1 January 1970 (before it, negative).
date_from_days :: proc(days: i64) -> Date {
	// Howard Hinnant's `civil_from_days`.
	z := days + 719_468
	era := floor_div(z, 146_097)
	doe := z - era * 146_097
	yoe := (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365
	doy := doe - (365 * yoe + yoe / 4 - yoe / 100)
	mp := (5 * doy + 2) / 153
	day := doy - (153 * mp + 2) / 5 + 1
	month := mp + 3 if mp < 10 else mp - 9
	return {int(yoe + era * 400 + (1 if month <= 2 else 0)), int(month), int(day)}
}
// Days since 1 January 1970.
date_days :: proc(d: Date) -> i64 {
	year := i64(d.year) - (1 if d.month <= 2 else 0)
	era := floor_div(year, 400)
	yoe := year - era * 400
	mp := (i64(d.month) + 9) % 12
	doy := (153 * mp + 2) / 5 + i64(d.day) - 1
	doe := yoe * 365 + yoe / 4 - yoe / 100 + doy
	return era * 146_097 + doe - 719_468
}
@(private)
floor_div :: proc(a, b: i64) -> i64 {
	q := a / b
	return q - 1 if (a % b != 0) && ((a < 0) != (b < 0)) else q
}
// Its day of the week: 0 for Sunday to 6 for Saturday.
date_weekday :: proc(d: Date) -> int {
	w := (date_days(d) + 4) % 7
	return int(w + 7 if w < 0 else w)
}
// The day `n` days on (back, negative).
date_add_days :: proc(d: Date, n: i64) -> Date {return date_from_days(date_days(d) + n)}
// The same day `n` months on, or the month's last if it has fewer.
date_add_months :: proc(d: Date, n: int) -> Date {
	months := i64(d.year) * 12 + i64(d.month) - 1 + i64(n)
	year := floor_div(months, 12)
	month := int(months - year * 12) + 1
	return {int(year), month, min(d.day, days_in_month(int(year), month))}
}
// Its month's first day.
date_first_of_month :: proc(d: Date) -> Date {return {d.year, d.month, 1}}
// Today, here: the system's clock in the local time zone.
date_today :: proc() -> Date {return date_from_days(floor_div(zgx_local_seconds(), 86_400))}
// Seconds since 1 January 1970 here: UTC's moved by `utc_offset`.
local_seconds :: proc() -> i64 {return zgx_local_seconds()}
// Seconds east of UTC local time is now (daylight saving moves it): what
// the system says in an app's window, else 0.
utc_offset :: proc() -> int {return int(zgx_utc_offset())}
// A date written `2026-10-23` (ISO 8601's), if it is one.
date_parse :: proc(text: string) -> (d: Date, ok: bool) {
	parts := strings.split_n(strings.trim_space(text), "-", 3, context.temp_allocator)
	if len(parts) < 3 {return}
	year, y_ok := strconv.parse_int(parts[0], 10)
	month, m_ok := strconv.parse_int(parts[1], 10)
	day, d_ok := strconv.parse_int(parts[2], 10)
	if !y_ok || !m_ok || !d_ok {return}
	return date(year, month, day)
}
// It written `2026-10-23`, in `allocator`.
date_string :: proc(d: Date, allocator := context.temp_allocator) -> string {
	return fmt.aprintf("%04d-%02d-%02d", d.year, d.month, d.day, allocator = allocator)
}
// It no earlier than `lo` and no later than `hi`, each if given.
date_clamp :: proc(d: Date, lo: Maybe(Date) = nil, hi: Maybe(Date) = nil) -> Date {
	d := d
	if m, ok := lo.?; ok && date_days(d) < date_days(m) {d = m}
	if m, ok := hi.?; ok && date_days(d) > date_days(m) {d = m}
	return d
}

// A time of day, as a time field's value writes it ("09:30":
// `time_of_day_parse`, `time_of_day_string`).
Time_Of_Day :: struct {
	hour, minute: int,
}
// The time, if there is one: an hour 0 to 23 and a minute 0 to 59.
time_of_day :: proc(hour, minute: int) -> (t: Time_Of_Day, ok: bool) {
	if hour < 0 || hour > 23 || minute < 0 || minute > 59 {return}
	return {hour, minute}, true
}
// Now, here: the system's clock in the local time zone.
time_of_day_now :: proc() -> Time_Of_Day {
	s := zgx_local_seconds() % 86_400
	if s < 0 {s += 86_400}
	return {int(s / 3600), int(s / 60 % 60)}
}
// A time written `09:30` (24-hour), if it is one.
time_of_day_parse :: proc(text: string) -> (t: Time_Of_Day, ok: bool) {
	hour_text, sep, minute_text := strings.partition(strings.trim_space(text), ":")
	if sep == "" {return}
	hour, h_ok := strconv.parse_int(hour_text, 10)
	minute, m_ok := strconv.parse_int(minute_text, 10)
	if !h_ok || !m_ok {return}
	return time_of_day(hour, minute)
}
// It written `09:30`, in `allocator`.
time_of_day_string :: proc(t: Time_Of_Day, allocator := context.temp_allocator) -> string {
	return fmt.aprintf("%02d:%02d", t.hour, t.minute, allocator = allocator)
}

// Command palette.

// A command: its id (what `on_run` is given), title, and detail and keys
// shown beside it (empty: none).
Palette_Command :: struct {
	id, title, detail, keys: string,
}
@(private)
Raw_Palette_Command :: struct {
	id, title, detail, keys: Raw_Str,
}
// `commands` to search as typed, shown while `open`; Enter runs `on_run`
// with the highlighted one's id, after it closes. With no `commands` (nil)
// it lists the app's (`command`), and without `on_run` runs them. `on_run`
// runs with `context.user_ptr` set to `data`.
Command_Palette :: struct {
	open:     Bool,
	commands: []Palette_Command,
	on_run:   proc(id: string),
	data:     rawptr,
}
command_palette :: proc(p: Command_Palette, args: []Arg = nil) -> Node {
	commands := make([]Raw_Palette_Command, len(p.commands), context.temp_allocator)
	for c, i in p.commands {
		commands[i] = {raw_str(c.id), raw_str(c.title), raw_str(c.detail), raw_str(c.keys)}
	}
	own: [3]Raw_Prop
	n := 0
	own[n] = state_prop(EXTRA_COMPONENT_VALUE, TAG_STATE_BOOL, rawptr(p.open));n += 1
	if p.commands != nil {
		own[n] = {prop = EXTRA_COMMANDS, tag = TAG_INDEX, a = u64(uintptr(raw_data(commands))), b = u64(len(commands))};n += 1
	}
	if p.on_run != nil {own[n] = fn_prop(EXTRA_ON_RUN, rawptr(call_component_text), rawptr(p.on_run), p.data);n += 1}
	return node(KIND_COMMAND_PALETTE, args, own[:n])
}
// How well `candidate` matches `query` typed fuzzily (higher better), as the
// palette ranks; not ok if it doesn't.
fuzzy_score :: proc(query, candidate: string) -> (score: int, ok: bool) {
	s: i32
	ok = zgx_fuzzy_score(raw_data(query), uint(len(query)), raw_data(candidate), uint(len(candidate)), &s)
	return int(s), ok
}

// Editors: an input's or text area's, through a ref it holds (`ui.ref(r)`).

// Undoes its last step, as ⌘Z does; whether there was one.
editor_undo :: proc(r: Ref) -> bool {return zgx_editor_step(rawptr(r), 0)}
// Redoes the last step undone, as ⌘⇧Z does; whether there was one.
editor_redo :: proc(r: Ref) -> bool {return zgx_editor_step(rawptr(r), 1)}
editor_can_undo :: proc(r: Ref) -> bool {return zgx_editor_step(rawptr(r), 2)}
editor_can_redo :: proc(r: Ref) -> bool {return zgx_editor_step(rawptr(r), 3)}
// Puts line `line` (from 0) at `align` of its view, its caret left where it
// is; whether it is an editor.
editor_scroll_to_line :: proc(r: Ref, line: int, align := Row_Align.Nearest) -> bool {
	return zgx_editor_scroll_to_line(rawptr(r), u64(max(line, 0)), u32(align))
}
// The byte (from 0) a click at `x`, `y` (the window's points) would put the
// caret at: where a drop goes. Not ok before it is laid out.
editor_offset_at :: proc(r: Ref, x, y: f32) -> (offset: int, ok: bool) {
	at: u64
	ok = zgx_editor_offset_at(rawptr(r), x, y, &at)
	return int(at), ok
}
// An atom: a range of its text that edits as one unit (a mention, a chip),
// named by `key`, carrying `data` (JSON) and shown over `bg` (`"#3b82f6"`),
// `name` what a reader hears for it. Its bytes `from..<to`. `style` is how
// it shows over its text area's `ui.atom_style`, field by field: given by
// `ui.atoms` (editing.odin), never read back.
Atom :: struct {
	key:      string,
	from, to: int,
	data, bg: string,
	name:     string,
	style:    Maybe(Atom_Style),
}
@(private)
Raw_Atom :: struct {
	key:            Raw_Str,
	from, to:       u64,
	data, bg, name: Raw_Str,
}
// Makes `label` an atom over bytes `atom.from..<atom.to` (both 0: at the
// caret, over the selection), one undo step; its key (`atom.key`, or a fresh
// one), not ok for a read-only editor or a range that isn't text.
editor_insert_atom :: proc(r: Ref, label: string, atom: Atom = {}, allocator := context.temp_allocator) -> (key: string, ok: bool) {
	raw := Raw_Atom{raw_str(atom.key), u64(atom.from), u64(atom.to), raw_str(atom.data), raw_str(atom.bg), raw_str(atom.name)}
	if atom.from == 0 && atom.to == 0 {raw.from = 1}
	into := Read_Into{allocator = allocator}
	ok = zgx_editor_insert_atom(rawptr(r), raw_data(label), uint(len(label)), &raw, read_into, &into, nil)
	return into.text, ok
}
@(private)
Atoms_Into :: struct {
	out:       [dynamic]Atom,
	allocator: runtime.Allocator,
}
@(private)
call_atoms :: proc "c" (data, _: rawptr, atoms: [^]Raw_Atom, n: uint) {
	context = handler_context
	into := (^Atoms_Into)(data)
	text :: proc(s: Raw_Str, a: runtime.Allocator) -> string {return strings.clone(string(s.at[:s.len]), a)}
	for a in atoms[:n] {
		append(&into.out, Atom{
			key  = text(a.key, into.allocator),
			from = int(a.from),
			to   = int(a.to),
			data = text(a.data, into.allocator),
			bg   = text(a.bg, into.allocator),
			name = text(a.name, into.allocator),
		})
	}
}
// Its atoms in order (made with `allocator`); not ok if it isn't an editor.
editor_atoms :: proc(r: Ref, allocator := context.temp_allocator) -> (atoms: []Atom, ok: bool) {
	into := Atoms_Into{make([dynamic]Atom, allocator), allocator}
	ok = zgx_editor_atoms(rawptr(r), call_atoms, &into, nil)
	return into.out[:], ok
}
