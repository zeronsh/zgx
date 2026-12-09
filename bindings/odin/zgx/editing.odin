// An input's options past its value, label and placeholder: its caret and
// placeholder colours, password and read-only fields, spelling, what Tab
// inserts, a code editor's line numbers and current line, where its caret
// and first line are, and what it commits.
//
//	ui.input({draft, ui.label("Search"), ui.input_mode(.Search), ui.select_on_focus(), ui.on_commit(search)})
//	ui.textarea({code, ui.line_numbers(), ui.tab_indent("    "), ui.current_line(.Surface_Raised), ui.on_caret(show_caret)})
//
// `ui.on_change(proc(text: string))` makes an input controlled: its value
// (usually computed) is what it shows, and what is typed goes to the
// handler instead, as a controlled control's does.
//
// This area's numbers are `generated_editing.odin`'s, its views
// `zgx_script::native::areas::editing`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/editing.txt`'s.
package zgx

// The `editing` area works once enabled: the first of its procs an app uses
// enables it, so an app that uses none doesn't link it (zgx_area_editing).
@(private)
editing_on: bool
@(private)
in_editing :: #force_inline proc "contextless" (n: u16) -> u16 {
	if !editing_on {
		editing_on = true
		zgx_area_editing()
	}
	return n
}

// A colour an input's look follows: fixed, the theme's, or a state's (its
// value `0xRRGGBBAA`, below 0 for the default's).
@(private)
editing_color :: proc(prop: u16, c: union {
		Rgba,
		Color_Token,
		Token,
		Int,
	}) -> Prop {
	switch v in c {
	case Rgba:
		return {prop = prop, tag = TAG_COLOR, word = v.rgba}
	case Color_Token:
		return {prop = prop, tag = TAG_TOKEN, word = u32(v)}
	case Token:
		return {prop = prop, tag = TAG_TOKEN, word = v.id}
	case Int:
		return {prop = prop, tag = TAG_STATE_INT, a = u64(uintptr(v))}
	}
	return {}
}
@(private)
editing_flag :: #force_inline proc(prop: u16, on: bool) -> Prop {return {prop = prop, tag = TAG_BOOL, word = u32(on)}}
@(private)
editing_switch :: proc(prop: u16, s: union {
		bool,
		Bool,
	}) -> Prop {
	switch v in s {
	case bool:
		return editing_flag(prop, v)
	case Bool:
		return {prop = prop, tag = TAG_STATE_BOOL, a = u64(uintptr(v))}
	}
	return editing_flag(prop, false)
}

// The placeholder's colour, instead of the theme's tertiary text: an
// `Int` state's (`0xRRGGBBAA`, below 0 the default) is followed.
placeholder_color :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
		Int,
	}) -> Prop {return editing_color(in_editing(EXTRA_PLACEHOLDER_COLOR), c)}
// The caret's colour, instead of the text's: an `Int` state's is followed
// (below 0, the text's).
caret_color :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
		Int,
	}) -> Prop {return editing_color(in_editing(EXTRA_CARET_COLOR), c)}
// The caret's width in points, instead of the app's.
caret_width :: proc(points: f32) -> Prop {
	return {prop = in_editing(EXTRA_CARET_WIDTH), tag = TAG_NUM, a = transmute(u64)f64(points)}
}
// Its whole text selected whenever it takes focus, as an address bar's: the
// first click selects all, the next places the caret.
select_on_focus :: proc(on := true) -> Prop {return editing_flag(in_editing(EXTRA_SELECT_ON_FOCUS), on)}
// A password field: its text shows masked and can't be copied.
secure :: proc(on := true) -> Prop {return editing_flag(in_editing(EXTRA_SECURE), on)}

// What kind of text an input takes, as HTML's `inputmode` says: which touch
// keyboard shows, what an input method offers. A hint, not a check.
Input_Mode :: enum u32 {
	Text,
	Decimal,
	Numeric,
	Tel,
	Search,
	Email,
	Url,
	// No virtual keyboard: the field brings its own keys.
	None,
}
input_mode :: proc(mode: Input_Mode) -> Prop {return {prop = in_editing(EXTRA_INPUT_MODE), word = u32(mode)}}
// Its spelling checked as it is typed, misspellings marked and the context
// menu offering guesses: a `Bool` state is followed (a setting).
spellcheck :: proc(on: union {
		bool,
		Bool,
	} = true) -> Prop {return editing_switch(in_editing(EXTRA_SPELLCHECK), on)}
// A misspelled word corrected as it ends, and the person's text
// replacements expanded, where the system has them on.
autocorrect :: proc(on := true) -> Prop {return editing_flag(in_editing(EXTRA_AUTOCORRECT), on)}
// Curly quotes and dashes for straight ones as they are typed, where the
// system has them on.
smart_punctuation :: proc(on := true) -> Prop {return editing_flag(in_editing(EXTRA_SMART_PUNCTUATION), on)}
// Read, selected and copied, but not edited: a `Bool` state is followed.
read_only :: proc(on: union {
		bool,
		Bool,
	} = true) -> Prop {return editing_switch(in_editing(EXTRA_READ_ONLY), on)}
// A text area's lines numbered in a gutter at its left, as a code editor's.
line_numbers :: proc(on := true) -> Prop {return editing_flag(in_editing(EXTRA_LINE_NUMBERS), on)}
// What Tab inserts in a text area (`"    "`, `"\t"`) instead of moving
// focus: with lines selected it indents each, and Shift+Tab takes one off.
tab_indent :: proc(indent: string) -> Prop {return Prop(string_prop(in_editing(EXTRA_TAB), indent))}
// A colour behind a text area's caret line, as a code editor's: an `Int`
// state's is followed (below 0, none).
current_line :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
		Int,
	}) -> Prop {return editing_color(in_editing(EXTRA_CURRENT_LINE), c)}
// Whether text dragged over a text area moves its caret to where it would
// drop (on by default). Off, the app shows where it would drop.
drop_caret :: proc(shows: bool) -> Prop {return editing_flag(in_editing(EXTRA_DROP_CARET), shows)}

// Called with the input's text on Enter, and as it is left changed since it
// was focused: a field saved as it is done with. On a controlled input (one
// with `ui.on_change`) it is told what was typed, and the input shows its
// value again. The text lives for the call.
on_commit :: proc {
	on_commit_plain,
	on_commit_typed,
}
on_commit_plain :: proc(handler: proc(text: string)) -> Prop {
	return {prop = in_editing(EXTRA_ON_COMMIT), tag = TAG_FN, a = u64(uintptr(rawptr(call_submit))), b = u64(uintptr(rawptr(handler)))}
}
on_commit_typed :: proc(handler: proc(data: ^$T, text: string), data: ^T) -> Prop {
	return {prop = in_editing(EXTRA_ON_COMMIT), tag = TAG_FN, a = u64(uintptr(rawptr(call_submit_with))), b = u64(uintptr(rawptr(handler))), c = u64(uintptr(data))}
}

// Where a text area's caret is: its line and column (characters), from 1;
// where its selection starts and where the caret is (bytes into its text).
Caret :: struct {
	line, column:  int,
	anchor, focus: int,
}
// Called with where a text area's caret is whenever it moves: a status
// bar's line and column.
on_caret :: proc {
	on_caret_plain,
	on_caret_typed,
}
@(private)
call_caret :: proc "c" (data, _: rawptr, line, column, anchor, focus: u64) {
	context = handler_context
	(cast(proc(_: Caret))data)({int(line), int(column), int(anchor), int(focus)})
}
@(private)
call_caret_with :: proc "c" (data, user: rawptr, line, column, anchor, focus: u64) {
	context = handler_context
	(cast(proc(_: rawptr, _: Caret))data)(user, {int(line), int(column), int(anchor), int(focus)})
}
on_caret_plain :: proc(handler: proc(c: Caret)) -> Prop {
	return {prop = in_editing(EXTRA_ON_CARET), tag = TAG_FN, a = u64(uintptr(rawptr(call_caret))), b = u64(uintptr(rawptr(handler)))}
}
on_caret_typed :: proc(handler: proc(data: ^$T, c: Caret), data: ^T) -> Prop {
	return {prop = in_editing(EXTRA_ON_CARET), tag = TAG_FN, a = u64(uintptr(rawptr(call_caret_with))), b = u64(uintptr(rawptr(handler))), c = u64(uintptr(data))}
}
// Called with a text area's first line in view, from 1, whenever it changes.
on_top_line :: proc {
	on_top_line_plain,
	on_top_line_typed,
}
@(private)
call_top_line :: proc "c" (data, _: rawptr, line: u64) {
	context = handler_context
	(cast(proc(_: int))data)(int(line))
}
@(private)
call_top_line_with :: proc "c" (data, user: rawptr, line: u64) {
	context = handler_context
	(cast(proc(_: rawptr, _: int))data)(user, int(line))
}
on_top_line_plain :: proc(handler: proc(line: int)) -> Prop {
	return {prop = in_editing(EXTRA_ON_TOP_LINE), tag = TAG_FN, a = u64(uintptr(rawptr(call_top_line))), b = u64(uintptr(rawptr(handler)))}
}
on_top_line_typed :: proc(handler: proc(data: ^$T, line: int), data: ^T) -> Prop {
	return {prop = in_editing(EXTRA_ON_TOP_LINE), tag = TAG_FN, a = u64(uintptr(rawptr(call_top_line_with))), b = u64(uintptr(rawptr(handler))), c = u64(uintptr(data))}
}
