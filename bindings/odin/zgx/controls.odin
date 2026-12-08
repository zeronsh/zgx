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
