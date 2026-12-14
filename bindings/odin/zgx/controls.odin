// Controls past `ui.button`: checkbox, slider, progress, radio buttons,
// separator, segmented, stepper and disclosure. A control's name for
// assistive technology is its `ui.label`, its value a state of its own type,
// both ways (`ui.value`).
//
//	on := ui.state(false)
//	volume := ui.state_f32(0.5)
//	ui.column({
//		ui.checkbox({ui.label("Remember me"), ui.value(on)}),
//		ui.slider({ui.label("Volume"), ui.value(volume), ui.step(0.1)}),
//	})
//
// This area's numbers are `generated_controls.odin`'s, its views
// `zgx_script::native::areas::controls`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/controls.txt`'s.
package zgx

// The `controls` area works once enabled: the first of its procs an app uses
// enables it, so an app that uses none doesn't link it (zgx_area_controls).
@(private)
controls_on: bool
@(private)
in_controls :: #force_inline proc "contextless" (n: u16) -> u16 {
	if !controls_on {
		controls_on = true
		zgx_area_controls()
	}
	return n
}

// A 32-bit number state: a slider's or a progress bar's value, a scroll
// position, a split's size.
F32 :: Scroll
state_f32 :: scroll_state

// On or off; `ui.mixed(state)` shows it neither while that is true.
checkbox :: proc(args: []Arg) -> Node {return node(in_controls(KIND_CHECKBOX), args)}
// A number in `ui.value_min`..`ui.value_max` (0 to 1 if not given), by
// `ui.step` if given; its value an `F32`.
slider :: proc(args: []Arg) -> Node {return node(in_controls(KIND_SLIDER), args)}
// How far along, 0 to 1 (NaN: under way, how far unknown); an `F32`.
progress :: proc(args: []Arg) -> Node {return node(in_controls(KIND_PROGRESS), args)}
// One of a group's choices: on while its value (an `Int`) holds its
// `ui.option(n)`, which picking it sets.
radio :: proc(args: []Arg) -> Node {return node(in_controls(KIND_RADIO), args)}
// The radio buttons it holds, named as one group by its `ui.label`.
radio_group :: proc(args: []Arg) -> Node {return node(in_controls(KIND_RADIO_GROUP), args)}
// A line between groups, across (`ui.vertical()`: down a toolbar).
separator :: proc(args: []Arg = nil) -> Node {return node(in_controls(KIND_SEPARATOR), args)}
// Its `ui.option("…")`s side by side, one chosen: its value an `Int`, the
// chosen one's place (from 0).
segmented :: proc(args: []Arg) -> Node {return node(in_controls(KIND_SEGMENTED), args)}
// A number typed or stepped: its value a `Num`, in `ui.value_min`..
// `ui.value_max`, by `ui.step` (1), shown with `ui.decimals` digits.
stepper :: proc(args: []Arg) -> Node {return node(in_controls(KIND_STEPPER), args)}
// A button showing the chosen `ui.option("…")` (`ui.placeholder` when none
// is) that opens a menu of them: its value a `Str`, the chosen one's.
//
//	ui.select({ui.label("Fruit"), ui.value(fruit), ui.placeholder("Pick one"),
//		ui.option("apple"), ui.option_label("Apple"), ui.option("pear"), ui.option_label("Pear", disabled = true)})
select :: proc(args: []Arg) -> Node {return node(in_controls(KIND_SELECT), args)}
// A strip of tabs and the chosen one's panel: a tab per word of `items`
// (closing one takes it out, reordering moves it), `chosen` the chosen
// one's word, both ways. `tab` says what each shows and whether it closes,
// and runs again as the states it reads change; `panel` makes a tab's
// panel (`r.key` its word) as it is chosen. `ui.label` names the strip.
//
//	ui.tabs({items = files, chosen = open_file, tab = proc(w: u64, _: rawptr) -> ui.Tab {
//		return {names[w], true}
//	}, panel = editor}, {ui.label("Files")})
Tab :: struct {
	label:    string,
	// A × closes it (and Delete, and a middle click).
	closable: bool,
}
Tabs :: struct {
	items:       Items,
	chosen:      Int,
	tab:         proc(word: u64, data: rawptr) -> Tab,
	panel:       proc(r: Row) -> Node,
	// What each proc is given (`Row.data` too).
	data:        rawptr,
	// Tabs drag along the strip, and move with ⌘ (Ctrl) Shift and an arrow.
	reorderable: bool,
	// Each panel stays mounted once chosen, hidden while another is (an
	// editor keeps its undo, caret and scroll), until its tab closes.
	keep:        bool,
	// Strips of one group take each other's tabs, dragged between them
	// (reorderable strips).
	group:       string,
	// Asked before a tab closes: false keeps it (to ask to save first).
	on_close:    proc(word: u64, data: rawptr) -> bool,
	// Told a tab went to another strip of its group, labelled `strip`.
	on_move:     proc(word: u64, strip: string, data: rawptr),
	// Told a tab was released outside every window, and where (to open it
	// in a window of its own): true takes it off the strip.
	on_tear_off: proc(word: u64, at: Drag, data: rawptr) -> bool,
}
@(private)
tab_label_call :: proc "c" (data, user: rawptr, word: u64, out: rawptr) {
	context = handler_context
	tab := (cast(proc(_: u64, _: rawptr) -> Tab)data)(word, user)
	zgx_tab_label(out, raw_str(tab.label), tab.closable)
}
@(private)
tab_panel_call :: proc "c" (data, user: rawptr, word: u64, out: ^Raw_Tree) {
	context = handler_context
	row_tree(cast(proc(r: Row) -> Node)data, {key = word, data = user}, out)
}
@(private)
tab_close_call :: proc "c" (data, user: rawptr, word: u64, _: ^Drag) -> bool {
	context = handler_context
	return (cast(proc(_: u64, _: rawptr) -> bool)data)(word, user)
}
@(private)
tab_move_call :: proc "c" (data, user: rawptr, word: u64, strip: Raw_Str) {
	context = handler_context
	(cast(proc(_: u64, _: string, _: rawptr))data)(word, str_of(strip), user)
}
@(private)
tab_tear_call :: proc "c" (data, user: rawptr, word: u64, at: ^Drag) -> bool {
	context = handler_context
	return (cast(proc(_: u64, _: Drag, _: rawptr) -> bool)data)(word, at^, user)
}
tabs :: proc(t: Tabs, args: []Arg = nil) -> Node {
	fn :: proc(prop: u16, call: rawptr, f: rawptr, data: rawptr) -> Raw_Prop {
		return {prop = prop, tag = TAG_FN, a = u64(uintptr(call)), b = u64(uintptr(f)), c = u64(uintptr(data))}
	}
	own: [10]Raw_Prop
	own[0] = {prop = in_controls(EXTRA_TABS_ITEMS), a = u64(uintptr(t.items))}
	own[1] = {prop = in_controls(EXTRA_VALUE), tag = TAG_STATE_INT, a = u64(uintptr(t.chosen))}
	own[2] = fn(in_controls(EXTRA_TABS_LABEL), rawptr(tab_label_call), rawptr(t.tab), t.data)
	own[3] = fn(in_controls(EXTRA_TABS_PANEL), rawptr(tab_panel_call), rawptr(t.panel), t.data)
	n := 4
	if t.reorderable {own[n] = {prop = in_controls(EXTRA_TABS_REORDERABLE), tag = TAG_BOOL, word = 1}; n += 1}
	if t.keep {own[n] = {prop = in_controls(EXTRA_TABS_KEEP), tag = TAG_BOOL, word = 1}; n += 1}
	if t.group != "" {own[n] = string_prop(in_controls(EXTRA_TABS_GROUP), t.group); n += 1}
	if t.on_close != nil {own[n] = fn(in_controls(EXTRA_TABS_ON_CLOSE), rawptr(tab_close_call), rawptr(t.on_close), t.data); n += 1}
	if t.on_move != nil {own[n] = fn(in_controls(EXTRA_TABS_ON_MOVE), rawptr(tab_move_call), rawptr(t.on_move), t.data); n += 1}
	if t.on_tear_off != nil {own[n] = fn(in_controls(EXTRA_TABS_ON_TEAR_OFF), rawptr(tab_tear_call), rawptr(t.on_tear_off), t.data); n += 1}
	return node(in_controls(KIND_TABS), args, own[:n])
}

// A select's options as they change (relabelled in another locale, added,
// removed), in place of its `ui.option`s: `f` lists them with
// `ui.select_option`, and runs again as the states it reads change; the
// menu and what the select shows follow, options kept by their value.
Select_List :: distinct rawptr
select_options_plain :: proc(f: proc(list: Select_List)) -> Prop {
	return {prop = in_controls(EXTRA_SELECT_OPTIONS), tag = TAG_FN, a = u64(uintptr(rawptr(items_plain))), b = u64(uintptr(rawptr(f)))}
}
select_options_data :: proc(f: proc(list: Select_List, data: ^$T), data: ^T) -> Prop {
	return {prop = in_controls(EXTRA_SELECT_OPTIONS), tag = TAG_FN, a = u64(uintptr(rawptr(items_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
select_options :: proc {
	select_options_plain,
	select_options_data,
}
// Lists an option: its value, what it shows (`value` if ""), and whether
// it shows without being chosen.
select_option :: proc(list: Select_List, value: string, label := "", disabled := false) {
	zgx_select_option(rawptr(list), raw_str(value), raw_str(label), disabled)
}

// Sections, one open at most: `open` is the open one's place (from 0), or
// -1, both ways; opening one closes the one open. A section's content is
// made as it opens.
//
//	ui.accordion(open, {{"Shipping", shipping}, {"Payment", payment}})
Section :: struct {
	title:   string,
	content: proc() -> Node,
}
// Each section's content builds with `context.user_ptr` set to `data`, if
// given.
accordion :: proc(open: Int, sections: []Section, args: []Arg = nil, data: rawptr = nil) -> Node {
	own := make([]Raw_Prop, 1 + 2 * len(sections), context.temp_allocator)
	own[0] = {prop = in_controls(EXTRA_VALUE), tag = TAG_STATE_INT, a = u64(uintptr(open))}
	for s, i in sections {
		own[1 + 2 * i] = string_prop(in_controls(EXTRA_OPTION), s.title)
		own[2 + 2 * i] = {prop = in_controls(EXTRA_CONTENT), tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(s.content))), c = u64(uintptr(data))}
	}
	return node(in_controls(KIND_ACCORDION), args, own)
}

// A field editing `ui.combo_text(text)` with `ui.combo_items(f)` listed
// under it as it is typed in: choosing one sets its value (a `Str`, "" for
// none) to the item's, and the field to its label. `f` lists what should
// show now; it runs again as the states it reads change (the text, the
// app's results), like a computed value.
//
//	ui.combobox({ui.label("City"), ui.value(city), ui.combo_text(typed), ui.combo_items(proc(l: ui.Combo_List) {
//		for c in cities {if strings.contains(c, ui.get(typed)) {ui.combo_item(l, c)}}
//	})})
combobox :: proc(args: []Arg) -> Node {return node(in_controls(KIND_COMBOBOX), args)}
// Where `ui.combo_items`' proc lists its items, during its call.
Combo_List :: distinct rawptr
@(private)
items_plain :: proc "c" (data, _: rawptr, out: rawptr) {
	context = handler_context
	(cast(proc(_: Combo_List))data)(Combo_List(out))
}
@(private)
items_with :: proc "c" (data, user: rawptr, out: rawptr) {
	context = handler_context
	(cast(proc(_: Combo_List, _: rawptr))data)(Combo_List(out), user)
}
combo_items_plain :: proc(f: proc(list: Combo_List)) -> Prop {
	return {prop = in_controls(EXTRA_COMBO_ITEMS), tag = TAG_FN, a = u64(uintptr(rawptr(items_plain))), b = u64(uintptr(rawptr(f)))}
}
combo_items_data :: proc(f: proc(list: Combo_List, data: ^$T), data: ^T) -> Prop {
	return {prop = in_controls(EXTRA_COMBO_ITEMS), tag = TAG_FN, a = u64(uintptr(rawptr(items_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
combo_items :: proc {
	combo_items_plain,
	combo_items_data,
}
// Lists an item: what choosing it sets, what it shows (`value` if ""), and
// a detail after it (a path, a kind).
combo_item :: proc(list: Combo_List, value: string, label := "", detail := "") {
	zgx_combo_item(rawptr(list), raw_str(value), raw_str(label), raw_str(detail), detail != "")
}
// A combobox's field text, both ways.
combo_text :: proc(s: Str) -> Prop {return {prop = in_controls(EXTRA_COMBO_TEXT), tag = TAG_STATE_STR, a = u64(uintptr(s))}}
// While `s` is true, a combobox's list says it is searching.
combo_loading :: proc(s: Bool) -> Prop {return {prop = in_controls(EXTRA_COMBO_LOADING), tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
// What a combobox's list says when it lists nothing ("No results").
combo_empty :: proc(text: string) -> Prop {return Prop(string_prop(in_controls(EXTRA_COMBO_EMPTY), text))}
// `summary` as a button opening and closing `content` below it, made as it
// opens (with `context.user_ptr` set to `data`, if given); `open` says
// whether it is, both ways.
disclosure :: proc(open: Bool, summary: Node, content: proc() -> Node, args: []Arg = nil, data: rawptr = nil) -> Node {
	own := [2]Raw_Prop {
		{prop = in_controls(EXTRA_VALUE), tag = TAG_STATE_BOOL, a = u64(uintptr(open))},
		{prop = in_controls(EXTRA_CONTENT), tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(content))), c = u64(uintptr(data))},
	}
	// The summary its child, after its own arguments.
	kid := [1]Arg{summary}
	if len(args) == 0 {return node(in_controls(KIND_DISCLOSURE), kid[:], own[:])}
	all := make([]Arg, len(args) + 1, context.temp_allocator)
	copy(all, args)
	all[len(args)] = summary
	return node(in_controls(KIND_DISCLOSURE), all, own[:])
}

// A control's or an input's value, both ways: a state of its type (an
// input's a `Str`).
value :: proc {
	value_str,
	value_bool,
	value_int,
	value_num,
	value_f32,
}
value_bool :: proc(s: Bool) -> Prop {return {prop = in_controls(EXTRA_VALUE), tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
value_int :: proc(s: Int) -> Prop {return {prop = in_controls(EXTRA_VALUE), tag = TAG_STATE_INT, a = u64(uintptr(s))}}
value_num :: proc(s: Num) -> Prop {return {prop = in_controls(EXTRA_VALUE), tag = TAG_STATE_NUM, a = u64(uintptr(s))}}
value_f32 :: proc(s: F32) -> Prop {return {prop = in_controls(EXTRA_VALUE), tag = TAG_STATE_F32, a = u64(uintptr(s))}}
// A checkbox neither on nor off while `s` is true (a "select all").
mixed :: proc(s: Bool) -> Prop {return {prop = in_controls(EXTRA_MIXED), tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
// The smallest and largest a slider's or stepper's value goes (Luau's `min`
// and `max`, Odin's builtins).
value_min :: proc(v: f64) -> Prop {return {prop = in_controls(EXTRA_VALUE_MIN), tag = TAG_NUM, a = transmute(u64)v}}
value_max :: proc(v: f64) -> Prop {return {prop = in_controls(EXTRA_VALUE_MAX), tag = TAG_NUM, a = transmute(u64)v}}
step :: proc(v: f64) -> Prop {return {prop = in_controls(EXTRA_STEP), tag = TAG_NUM, a = transmute(u64)v}}
decimals :: proc(n: int) -> Prop {return {prop = in_controls(EXTRA_DECIMALS), tag = TAG_NUM, a = transmute(u64)f64(n)}}
// A choice: a radio button's number, or a segmented control's text.
option :: proc {
	option_int,
	option_text,
}
option_int :: proc(n: int) -> Prop {return {prop = in_controls(EXTRA_OPTION), tag = TAG_NUM, a = transmute(u64)f64(n)}}
option_text :: proc(s: string) -> Prop {return Prop(string_prop(in_controls(EXTRA_OPTION), s))}
// What the `ui.option` before it shows in a select, in place of its text;
// `disabled`: shown, not chosen.
option_label :: proc(label: string, disabled := false) -> Prop {
	p := Prop(string_prop(in_controls(EXTRA_OPTION_LABEL), label))
	p.c = 1 if disabled else 0
	return p
}

// Controlled, as React's controls are: a change the person makes (a
// checkbox's, a slider's, a radio button's, a segmented control's, a
// stepper's, a select's or an input's) goes to `f` instead of the control's value,
// which it shows again until the app changes it. Its value is then
// usually a computed one: an optimistic switch showing the loaded record.
//
//	ui.checkbox({ui.label("Done"), ui.value(done_of_task), ui.on_change(proc(on: bool) {save(on)})})
on_change :: proc {
	on_change_bool,
	on_change_bool_data,
	on_change_int,
	on_change_int_data,
	on_change_num,
	on_change_num_data,
	on_change_text,
	on_change_text_data,
}
@(private)
Raw_Changed :: #type proc "c" (data, user: rawptr, number: f64, text: Raw_Str)
@(private)
changed :: proc(call: Raw_Changed, f: rawptr, data: rawptr) -> Prop {
	return {prop = in_controls(EXTRA_ON_CHANGE), tag = TAG_FN, a = u64(uintptr(rawptr(call))), b = u64(uintptr(f)), c = u64(uintptr(data))}
}
on_change_bool :: proc(f: proc(on: bool)) -> Prop {
	return changed(proc "c" (data, _: rawptr, n: f64, _: Raw_Str) {
		context = handler_context
		(cast(proc(_: bool))data)(n != 0)
	}, rawptr(f), nil)
}
on_change_bool_data :: proc(f: proc(on: bool, data: ^$T), data: ^T) -> Prop {
	return changed(proc "c" (data, user: rawptr, n: f64, _: Raw_Str) {
		context = handler_context
		(cast(proc(_: bool, _: rawptr))data)(n != 0, user)
	}, rawptr(f), data)
}
on_change_int :: proc(f: proc(n: int)) -> Prop {
	return changed(proc "c" (data, _: rawptr, n: f64, _: Raw_Str) {
		context = handler_context
		(cast(proc(_: int))data)(int(n))
	}, rawptr(f), nil)
}
on_change_int_data :: proc(f: proc(n: int, data: ^$T), data: ^T) -> Prop {
	return changed(proc "c" (data, user: rawptr, n: f64, _: Raw_Str) {
		context = handler_context
		(cast(proc(_: int, _: rawptr))data)(int(n), user)
	}, rawptr(f), data)
}
on_change_num :: proc(f: proc(v: f64)) -> Prop {
	return changed(proc "c" (data, _: rawptr, n: f64, _: Raw_Str) {
		context = handler_context
		(cast(proc(_: f64))data)(n)
	}, rawptr(f), nil)
}
on_change_num_data :: proc(f: proc(v: f64, data: ^$T), data: ^T) -> Prop {
	return changed(proc "c" (data, user: rawptr, n: f64, _: Raw_Str) {
		context = handler_context
		(cast(proc(_: f64, _: rawptr))data)(n, user)
	}, rawptr(f), data)
}
// On an input, text: what is typed (`editing.odin`'s controlled input, so
// it enables that area too).
on_change_text :: proc(f: proc(s: string)) -> Prop {
	p := changed(proc "c" (data, _: rawptr, _: f64, s: Raw_Str) {
		context = handler_context
		(cast(proc(_: string))data)(str_of(s))
	}, rawptr(f), nil)
	p.prop = in_editing(p.prop)
	return p
}
on_change_text_data :: proc(f: proc(s: string, data: ^$T), data: ^T) -> Prop {
	p := changed(proc "c" (data, user: rawptr, _: f64, s: Raw_Str) {
		context = handler_context
		(cast(proc(_: string, _: rawptr))data)(str_of(s), user)
	}, rawptr(f), data)
	p.prop = in_editing(p.prop)
	return p
}

// A form's field, as the form keeps it (`ui.form`'s: it lives as long as
// the form): its value (a state, of the type `value_tag` says), whether it
// has been left, its error ("" for none), its ref, and what submits the
// form. `ui.field(f)` binds a control or an input to it: its value unless
// one is given, `touched` set as it loses focus, its error said, its ref
// held, and Enter in a one-line input submitting, after the input's own
// `on_key` (one that takes the key stops it).
Form_Field :: struct {
	value_tag: u8,
	value:     rawptr,
	touched:   Bool,
	error:     Str,
	ref:       Ref,
	submit:    proc "c" (data, user: rawptr),
	data:      rawptr,
	user:      rawptr,
}
field :: proc(f: ^Form_Field) -> Prop {return {prop = in_controls(EXTRA_FIELD), tag = TAG_INDEX, a = u64(uintptr(f))}}

// What assistive technology hears of any element (Luau's `role`,
// `heading`, `selected`, `expanded`, `live` ...): read by VoiceOver,
// Narrator and Orca, and by `role:` selectors' readers. A state given is
// followed.
//
//	ui.row({ui.aria_role("tab"), ui.selected(is_open), ui.on_click(open), "Inbox"})
//
// Its role, by ARIA's name ("button", "tab", "listbox", "switch" ...):
// what assistive technology takes it for (`ui.role` is what selectors
// match).
aria_role :: proc(name: string) -> Prop {return Prop(string_prop(in_controls(EXTRA_ARIA_ROLE), name))}
// Its name to assistive technology, fixed or followed (`ui.label` names a
// control or an input, and what selectors match).
aria_label :: proc {
	aria_label_text,
	aria_label_state,
}
aria_label_text :: proc(name: string) -> Prop {return Prop(string_prop(in_controls(EXTRA_ARIA_LABEL), name))}
aria_label_state :: proc(name: Str) -> Prop {return {prop = in_controls(EXTRA_ARIA_LABEL), tag = TAG_STATE_STR, a = u64(uintptr(name))}}
// A section title of `level`, 1 to 6 (`h1`...`h6`): readers list headings
// and move between them.
heading :: proc(level: int) -> Prop {return {prop = in_controls(EXTRA_HEADING), tag = TAG_NUM, a = transmute(u64)f64(level)}}
// Its level in a tree or an outline, from 1.
level :: proc {
	level_int,
	level_state,
}
level_int :: proc(n: int) -> Prop {return {prop = in_controls(EXTRA_LEVEL), tag = TAG_NUM, a = transmute(u64)f64(n)}}
level_state :: proc(n: Int) -> Prop {return {prop = in_controls(EXTRA_LEVEL), tag = TAG_STATE_INT, a = u64(uintptr(n))}}
@(private)
a11y_flag :: proc(prop: u16, on: bool) -> Prop {return {prop = prop, tag = TAG_BOOL, word = u32(on)}}
@(private)
a11y_state :: proc(prop: u16, s: Bool) -> Prop {return {prop = prop, tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
// Whether an option, tab or item is the chosen one.
// A proc is asked again as what it reads changes, as Luau's `selected =
// function() … end`: a row's own test, with no state made for it.
//
//	ui.selected(proc(m: ^Mail) -> bool {return ui.get(open) == m.id}, m)
selected :: proc {
	selected_bool,
	selected_state,
	selected_proc,
	selected_proc_with,
}
selected_bool :: proc(on: bool) -> Prop {return a11y_flag(in_controls(EXTRA_SELECTED), on)}
selected_state :: proc(s: Bool) -> Prop {return a11y_state(in_controls(EXTRA_SELECTED), s)}
selected_proc :: proc(f: proc() -> bool) -> Prop {
	return {prop = in_controls(EXTRA_SELECTED), tag = TAG_FN, a = u64(uintptr(rawptr(call_compute_bool))), b = u64(uintptr(rawptr(f)))}
}
// `data` lives as long as the element: in a row, what the row's item keeps.
selected_proc_with :: proc(f: proc(data: ^$T) -> bool, data: ^T) -> Prop {
	return {prop = in_controls(EXTRA_SELECTED), tag = TAG_FN, a = u64(uintptr(rawptr(call_compute_bool_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
// Whether what it opens shows.
expanded :: proc {
	expanded_bool,
	expanded_state,
}
expanded_bool :: proc(on: bool) -> Prop {return a11y_flag(in_controls(EXTRA_EXPANDED), on)}
expanded_state :: proc(s: Bool) -> Prop {return a11y_state(in_controls(EXTRA_EXPANDED), s)}
// Whether a toggle button is pressed in.
pressed :: proc {
	pressed_bool,
	pressed_state,
}
pressed_bool :: proc(on: bool) -> Prop {return a11y_flag(in_controls(EXTRA_PRESSED), on)}
pressed_state :: proc(s: Bool) -> Prop {return a11y_state(in_controls(EXTRA_PRESSED), s)}
// A checked element is one of a group's choices (a radio's).
radio_item :: proc() -> Prop {return a11y_flag(in_controls(EXTRA_RADIO_ITEM), true)}
Live :: enum {
	Off,
	// Announced once the reader is idle: a count, a "Sent" note.
	Polite,
	// Announced at once, interrupting.
	Assertive,
}
// Changes to the text in it are announced.
live :: proc(how: Live) -> Prop {return {prop = in_controls(EXTRA_LIVE), tag = TAG_NUM, a = transmute(u64)f64(int(how))}}
// Read after its name, as a hint.
description :: proc {
	description_text,
	description_state,
}
description_text :: proc(text: string) -> Prop {return Prop(string_prop(in_controls(EXTRA_DESCRIPTION), text))}
description_state :: proc(text: Str) -> Prop {return {prop = in_controls(EXTRA_DESCRIPTION), tag = TAG_STATE_STR, a = u64(uintptr(text))}}
// What is wrong with its value ("" while fine): heard as invalid, the
// message after its description.
error :: proc {
	error_text,
	error_state,
}
error_text :: proc(text: string) -> Prop {return Prop(string_prop(in_controls(EXTRA_ERROR), text))}
error_state :: proc(text: Str) -> Prop {return {prop = in_controls(EXTRA_ERROR), tag = TAG_STATE_STR, a = u64(uintptr(text))}}
// Left out of the accessibility tree, with what it holds: decoration, or
// what is said elsewhere.
aria_hidden :: proc() -> Prop {return a11y_flag(in_controls(EXTRA_HIDDEN), true)}
// While it shows, read alone (a sheet or dialog the app builds itself).
aria_modal :: proc() -> Prop {return a11y_flag(in_controls(EXTRA_MODAL), true)}
// What its value reads as ("High", "40%"): a slider's, or a `numeric` one's.
value_text :: proc {
	value_text_text,
	value_text_state,
}
value_text_text :: proc(text: string) -> Prop {return Prop(string_prop(in_controls(EXTRA_VALUE_TEXT), text))}
value_text_state :: proc(text: Str) -> Prop {return {prop = in_controls(EXTRA_VALUE_TEXT), tag = TAG_STATE_STR, a = u64(uintptr(text))}}
// The id (`ui.id`) of the descendant the focus is on in its place, "" for
// none: a list's highlighted row while its field keeps the keyboard.
active_descendant :: proc(id: Str) -> Prop {return {prop = in_controls(EXTRA_ACTIVE_DESCENDANT), tag = TAG_STATE_STR, a = u64(uintptr(id))}}
// A value in `ui.value_min`..`ui.value_max` (a control of the app's own:
// `ui.aria_role("slider")`).
numeric :: proc(value: Num) -> Prop {return {prop = in_controls(EXTRA_NUMERIC), tag = TAG_STATE_NUM, a = u64(uintptr(value))}}
// What moves a `numeric` value by `ui.step`: assistive technology's
// increment and decrement, given the value asked for.
adjust :: proc(f: proc(v: f64)) -> Prop {
	p := changed(proc "c" (data, _: rawptr, n: f64, _: Raw_Str) {
		context = handler_context
		(cast(proc(_: f64))data)(n)
	}, rawptr(f), nil)
	p.prop = in_controls(EXTRA_ADJUST)
	return p
}
// The arrow keys, Page Up and Down, Home and End move it too.
adjust_keys :: proc() -> Prop {return a11y_flag(in_controls(EXTRA_ADJUST_KEYS), true)}
