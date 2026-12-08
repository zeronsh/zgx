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

// A 32-bit number state: a slider's or a progress bar's value, a scroll
// position, a split's size.
F32 :: Scroll
state_f32 :: scroll_state

// On or off; `ui.mixed(state)` shows it neither while that is true.
checkbox :: proc(args: []Arg) -> Node {return node(KIND_CHECKBOX, args)}
// A number in `ui.value_min`..`ui.value_max` (0 to 1 if not given), by
// `ui.step` if given; its value an `F32`.
slider :: proc(args: []Arg) -> Node {return node(KIND_SLIDER, args)}
// How far along, 0 to 1 (NaN: under way, how far unknown); an `F32`.
progress :: proc(args: []Arg) -> Node {return node(KIND_PROGRESS, args)}
// One of a group's choices: on while its value (an `Int`) holds its
// `ui.option(n)`, which picking it sets.
radio :: proc(args: []Arg) -> Node {return node(KIND_RADIO, args)}
// The radio buttons it holds, named as one group by its `ui.label`.
radio_group :: proc(args: []Arg) -> Node {return node(KIND_RADIO_GROUP, args)}
// A line between groups, across (`ui.vertical()`: down a toolbar).
separator :: proc(args: []Arg = nil) -> Node {return node(KIND_SEPARATOR, args)}
// Its `ui.option("…")`s side by side, one chosen: its value an `Int`, the
// chosen one's place (from 0).
segmented :: proc(args: []Arg) -> Node {return node(KIND_SEGMENTED, args)}
// A number typed or stepped: its value a `Num`, in `ui.value_min`..
// `ui.value_max`, by `ui.step` (1), shown with `ui.decimals` digits.
stepper :: proc(args: []Arg) -> Node {return node(KIND_STEPPER, args)}
// A button showing the chosen `ui.option("…")` (`ui.placeholder` when none
// is) that opens a menu of them: its value a `Str`, the chosen one's.
//
//	ui.select({ui.label("Fruit"), ui.value(fruit), ui.placeholder("Pick one"),
//		ui.option("apple"), ui.option_label("Apple"), ui.option("pear"), ui.option_label("Pear", disabled = true)})
select :: proc(args: []Arg) -> Node {return node(KIND_SELECT, args)}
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
	own[0] = {prop = EXTRA_TABS_ITEMS, a = u64(uintptr(t.items))}
	own[1] = {prop = EXTRA_VALUE, tag = TAG_STATE_INT, a = u64(uintptr(t.chosen))}
	own[2] = fn(EXTRA_TABS_LABEL, rawptr(tab_label_call), rawptr(t.tab), t.data)
	own[3] = fn(EXTRA_TABS_PANEL, rawptr(tab_panel_call), rawptr(t.panel), t.data)
	n := 4
	if t.reorderable {own[n] = {prop = EXTRA_TABS_REORDERABLE, tag = TAG_BOOL, word = 1}; n += 1}
	if t.keep {own[n] = {prop = EXTRA_TABS_KEEP, tag = TAG_BOOL, word = 1}; n += 1}
	if t.group != "" {own[n] = string_prop(EXTRA_TABS_GROUP, t.group); n += 1}
	if t.on_close != nil {own[n] = fn(EXTRA_TABS_ON_CLOSE, rawptr(tab_close_call), rawptr(t.on_close), t.data); n += 1}
	if t.on_move != nil {own[n] = fn(EXTRA_TABS_ON_MOVE, rawptr(tab_move_call), rawptr(t.on_move), t.data); n += 1}
	if t.on_tear_off != nil {own[n] = fn(EXTRA_TABS_ON_TEAR_OFF, rawptr(tab_tear_call), rawptr(t.on_tear_off), t.data); n += 1}
	return node(KIND_TABS, args, own[:n])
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
combobox :: proc(args: []Arg) -> Node {return node(KIND_COMBOBOX, args)}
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
	return {prop = EXTRA_COMBO_ITEMS, tag = TAG_FN, a = u64(uintptr(rawptr(items_plain))), b = u64(uintptr(rawptr(f)))}
}
combo_items_data :: proc(f: proc(list: Combo_List, data: ^$T), data: ^T) -> Prop {
	return {prop = EXTRA_COMBO_ITEMS, tag = TAG_FN, a = u64(uintptr(rawptr(items_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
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
combo_text :: proc(s: Str) -> Prop {return {prop = EXTRA_COMBO_TEXT, tag = TAG_STATE_STR, a = u64(uintptr(s))}}
// While `s` is true, a combobox's list says it is searching.
combo_loading :: proc(s: Bool) -> Prop {return {prop = EXTRA_COMBO_LOADING, tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
// What a combobox's list says when it lists nothing ("No results").
combo_empty :: proc(text: string) -> Prop {return Prop(string_prop(EXTRA_COMBO_EMPTY, text))}
// `summary` as a button opening and closing `content` below it, made as it
// opens; `open` says whether it is, both ways.
disclosure :: proc(open: Bool, summary: Node, content: proc() -> Node, args: []Arg = nil) -> Node {
	own := [2]Raw_Prop {
		{prop = EXTRA_VALUE, tag = TAG_STATE_BOOL, a = u64(uintptr(open))},
		{prop = EXTRA_CONTENT, tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(content)))},
	}
	// The summary its child, after its own arguments.
	kid := [1]Arg{summary}
	if len(args) == 0 {return node(KIND_DISCLOSURE, kid[:], own[:])}
	all := make([]Arg, len(args) + 1, context.temp_allocator)
	copy(all, args)
	all[len(args)] = summary
	return node(KIND_DISCLOSURE, all, own[:])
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
value_bool :: proc(s: Bool) -> Prop {return {prop = EXTRA_VALUE, tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
value_int :: proc(s: Int) -> Prop {return {prop = EXTRA_VALUE, tag = TAG_STATE_INT, a = u64(uintptr(s))}}
value_num :: proc(s: Num) -> Prop {return {prop = EXTRA_VALUE, tag = TAG_STATE_NUM, a = u64(uintptr(s))}}
value_f32 :: proc(s: F32) -> Prop {return {prop = EXTRA_VALUE, tag = TAG_STATE_F32, a = u64(uintptr(s))}}
// A checkbox neither on nor off while `s` is true (a "select all").
mixed :: proc(s: Bool) -> Prop {return {prop = EXTRA_MIXED, tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
// The smallest and largest a slider's or stepper's value goes (Luau's `min`
// and `max`, Odin's builtins).
value_min :: proc(v: f64) -> Prop {return {prop = EXTRA_VALUE_MIN, tag = TAG_NUM, a = transmute(u64)v}}
value_max :: proc(v: f64) -> Prop {return {prop = EXTRA_VALUE_MAX, tag = TAG_NUM, a = transmute(u64)v}}
step :: proc(v: f64) -> Prop {return {prop = EXTRA_STEP, tag = TAG_NUM, a = transmute(u64)v}}
decimals :: proc(n: int) -> Prop {return {prop = EXTRA_DECIMALS, tag = TAG_NUM, a = transmute(u64)f64(n)}}
// A choice: a radio button's number, or a segmented control's text.
option :: proc {
	option_int,
	option_text,
}
option_int :: proc(n: int) -> Prop {return {prop = EXTRA_OPTION, tag = TAG_NUM, a = transmute(u64)f64(n)}}
option_text :: proc(s: string) -> Prop {return Prop(string_prop(EXTRA_OPTION, s))}
// What the `ui.option` before it shows in a select, in place of its text;
// `disabled`: shown, not chosen.
option_label :: proc(label: string, disabled := false) -> Prop {
	p := Prop(string_prop(EXTRA_OPTION_LABEL, label))
	p.c = 1 if disabled else 0
	return p
}
