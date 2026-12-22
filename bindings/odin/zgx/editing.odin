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

// A code editor's: its lines styled, ranges marked and underlined, a
// search's matches, its lines' room and the shapes beside them.

// A colour in a text area's spans, ranges and marks: fixed or the theme's
// (nil, the default's).
Text_Color :: union {
	Rgba,
	Color_Token,
	Token,
}
@(private)
text_color_raw :: proc "contextless" (c: Text_Color) -> (tag: u8, word: u32) {
	switch v in c {
	case Rgba:
		return TAG_COLOR, v.rgba
	case Color_Token:
		return TAG_TOKEN, u32(v)
	case Token:
		return TAG_TOKEN, v.id
	}
	return 0, 0
}

// How a range of a line shows: its bytes `from..to` of the line, its text's
// colour and a wash behind it, a weight (0 the text's), italics, a strike,
// an underline, a monospaced font, a size and a line pitch (0 the text's).
Span :: struct {
	from, to:                         int,
	color, bg:                        Text_Color,
	weight:                           int,
	italic, strike, underline, mono: bool,
	size, line_height:                f32,
}
// Styles a line, given its text and what the line before it left (0 before
// the first: a comment or a string running on is another number, the
// highlighter's own): appends its spans, returns what it leaves the next.
// It is asked for the lines in view, and again only for one that changes,
// so it reads nothing but its arguments.
Highlighter :: #type proc(line: string, state: u32, spans: ^[dynamic]Span, data: rawptr) -> (next: u32)
@(private)
Raw_Span :: struct {
	from, to, color, bg:        u32,
	size, line_height:          f32,
	weight:                     u16,
	color_tag, bg_tag, flags:   u8,
	_:                          [3]u8,
}
@(private, thread_local)
spans_made: [dynamic]Span
@(private, thread_local)
spans_raw: [dynamic]Raw_Span
@(private)
call_highlight :: proc "c" (data, user: rawptr, line: Raw_Str, state: u32, at: ^[^]Raw_Span, n: ^uint) -> u32 {
	context = handler_context
	scratch(&spans_made)
	next := (cast(Highlighter)data)(str_of(line), state, &spans_made, user)
	scratch(&spans_raw)
	for s in spans_made {
		if s.to <= s.from || s.from < 0 {continue}
		r := Raw_Span{from = u32(s.from), to = u32(s.to), weight = u16(clamp(s.weight, 0, 1000)), size = s.size, line_height = s.line_height}
		r.color_tag, r.color = text_color_raw(s.color)
		r.bg_tag, r.bg = text_color_raw(s.bg)
		r.flags = u8(s.italic) | u8(s.strike) << 1 | u8(s.underline) << 2 | u8(s.mono) << 3
		append(&spans_raw, r)
	}
	at^, n^ = raw_data(spans_raw), uint(len(spans_raw))
	return next
}
// Styles a text area's lines as `f` says, as a code editor colours its
// syntax (Rust's `highlighter` and `span_highlighter`).
//
//	ui.textarea({code, ui.highlight(proc(line: string, state: u32, spans: ^[dynamic]ui.Span, _: rawptr) -> u32 {
//		if strings.has_prefix(line, "--") {append(spans, ui.Span{to = len(line), color = .Text_Tertiary, italic = true})}
//		return 0
//	})})
highlight :: proc(f: Highlighter, data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_HIGHLIGHT), tag = TAG_FN, a = u64(uintptr(rawptr(call_highlight))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

@(private)
Raw_Range :: struct {
	from, to:         u64,
	color:            u32,
	color_tag, style: u8,
	_:                [2]u8,
}
@(private, thread_local)
ranges_raw: [dynamic]Raw_Range
// A range of a text area's text marked with a colour behind it (its bytes
// `from..to`; nil, the theme's selection colour): a search's matches.
Decoration :: struct {
	from, to: int,
	color:    Text_Color,
}
@(private, thread_local)
decorations_made: [dynamic]Decoration
@(private)
call_decorations :: proc "c" (data, user: rawptr, at: ^[^]Raw_Range, n: ^uint) {
	context = handler_context
	scratch(&decorations_made)
	(cast(proc(_: ^[dynamic]Decoration, _: rawptr))data)(&decorations_made, user)
	scratch(&ranges_raw)
	for d in decorations_made {
		if d.to < d.from || d.from < 0 {continue}
		r := Raw_Range{from = u64(d.from), to = u64(d.to)}
		r.color_tag, r.color = text_color_raw(d.color)
		append(&ranges_raw, r)
	}
	at^, n^ = raw_data(ranges_raw), uint(len(ranges_raw))
}
// Ranges of a text area's text marked with a colour behind them, as `f`
// appends them: run again as the states it reads change. Only those in view
// are drawn.
decorations :: proc(f: proc(ranges: ^[dynamic]Decoration, data: rawptr), data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_DECORATIONS), tag = TAG_FN, a = u64(uintptr(rawptr(call_decorations))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
// A range of a text area's text underlined (its bytes `from..to`): its
// colour (nil, the theme's danger colour) and line (nil, a wave).
Underline :: struct {
	from, to: int,
	color:    Text_Color,
	style:    Maybe(Underline_Style),
}
@(private, thread_local)
underlines_made: [dynamic]Underline
@(private)
call_underlines :: proc "c" (data, user: rawptr, at: ^[^]Raw_Range, n: ^uint) {
	context = handler_context
	scratch(&underlines_made)
	(cast(proc(_: ^[dynamic]Underline, _: rawptr))data)(&underlines_made, user)
	scratch(&ranges_raw)
	for u in underlines_made {
		if u.to < u.from || u.from < 0 {continue}
		r := Raw_Range{from = u64(u.from), to = u64(u.to)}
		r.color_tag, r.color = text_color_raw(u.color)
		if style, ok := u.style.?; ok {r.style = u8(style) + 1}
		append(&ranges_raw, r)
	}
	at^, n^ = raw_data(ranges_raw), uint(len(ranges_raw))
}
// Ranges of a text area's text underlined (a diagnostic's wave), as `f`
// appends them: run again as the states it reads change.
underlines :: proc(f: proc(ranges: ^[dynamic]Underline, data: rawptr), data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_UNDERLINES), tag = TAG_FN, a = u64(uintptr(rawptr(call_underlines))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// A search's matches in a text area's text marked as `query` changes: its
// case matched unless `match_case` (or its state) says not, at most `limit`
// (below 0, all), the `current`th (from 1; 0 none) in `current_color` (the
// theme's warning colour), the rest in `color` (its selection colour). A
// colour's `Int` state (`0xRRGGBBAA`, below 0 the theme's) is followed.
find_matches :: proc(query: Str, match_case: union {
		bool,
		Bool,
	} = true, current: Int = nil, limit := -1, color: Find_Color = nil, current_color: Find_Color = nil) -> Group {
	b := builder()
	start := u32(len(b.staged))
	append(&b.staged, Raw_Prop{prop = in_editing(EXTRA_FIND_QUERY), tag = TAG_STATE_STR, a = u64(uintptr(query))})
	append(&b.staged, Raw_Prop(editing_switch(in_editing(EXTRA_FIND_CASE), match_case)))
	if current != nil {
		append(&b.staged, Raw_Prop{prop = in_editing(EXTRA_FIND_CURRENT), tag = TAG_STATE_INT, a = u64(uintptr(current))})
	}
	append(&b.staged, Raw_Prop{prop = in_editing(EXTRA_FIND_LIMIT), tag = TAG_NUM, a = transmute(u64)f64(limit)})
	for c, i in ([2]Find_Color{color, current_color}) {
		prop := i == 0 ? in_editing(EXTRA_FIND_COLOR) : in_editing(EXTRA_FIND_CURRENT_COLOR)
		switch v in c {
		case Rgba:
			append(&b.staged, Raw_Prop(editing_color(prop, v)))
		case Color_Token:
			append(&b.staged, Raw_Prop(editing_color(prop, v)))
		case Token:
			append(&b.staged, Raw_Prop(editing_color(prop, v)))
		case Int:
			append(&b.staged, Raw_Prop(editing_color(prop, v)))
		}
	}
	return {start, u32(len(b.staged)) - start}
}
// A find match's colour: fixed, the theme's, or an `Int` state's followed.
Find_Color :: union {
	Rgba,
	Color_Token,
	Token,
	Int,
}

// Room around a line of a text area: points before, above and below it;
// hidden (no room taken: the app keeps the caret out); `group`, lines
// scrolling sideways together (a code block's); never wrapped.
Line_Inset :: struct {
	left, above, below: f32,
	hidden, nowrap:     bool,
	group:              Maybe(u32),
}
@(private)
Raw_Line_Inset :: struct {
	left, above, below: f32,
	group:              i64,
	hidden, nowrap:     bool,
}
@(private)
call_line_insets :: proc "c" (data, user: rawptr, index: u64, line: Raw_Str, state: u32, out: ^Raw_Line_Inset) {
	context = handler_context
	inset := (cast(proc(_: int, _: string, _: u32, _: rawptr) -> Line_Inset)data)(int(index), str_of(line), state, user)
	group, grouped := inset.group.?
	out^ = {inset.left, inset.above, inset.below, grouped ? i64(group) : -1, inset.hidden, inset.nowrap}
}
// Room around each line of a text area (a list item's indent, a heading's
// space above), given its index, its text and what the line before it left
// its highlighter: it reads nothing but those.
line_insets :: proc(f: proc(index: int, line: string, state: u32, data: rawptr) -> Line_Inset, data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_LINE_INSETS), tag = TAG_FN, a = u64(uintptr(rawptr(call_line_insets))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// A shape beside a line of a text area (a bullet, a quote's rule, a code
// block's wash): its box from the area's left content edge (its right with
// `from_right`) and the top of the line's text, `w` or `h` infinite to the
// area's edge or the line's bottom (less `bottom`); its fill, corner radius
// and border; a label drawn from its top left (monospaced, tabular); drawn
// over the text, or pinned as its group scrolls.
Line_Mark :: struct {
	x, y, w, h, bottom:                            f32,
	fill, border_color, label_color:               Text_Color,
	radius, border_width:                          f32,
	label:                                         string,
	label_size:                                    f32,
	from_right, mono, tabular, over_text, pinned: bool,
}
@(private)
Raw_Line_Mark :: struct {
	x, y, w, h, bottom, radius, border_width, label_size: f32,
	fill, border_color, label_color:                      u32,
	fill_tag, border_tag, label_tag, flags:               u8,
	label:                                                Raw_Str,
}
@(private, thread_local)
marks_made: [dynamic]Line_Mark
@(private, thread_local)
marks_raw: [dynamic]Raw_Line_Mark
@(private)
call_line_marks :: proc "c" (data, user: rawptr, index: u64, line: Raw_Str, state: u32, at: ^[^]Raw_Line_Mark, n: ^uint) {
	context = handler_context
	scratch(&marks_made)
	(cast(proc(_: int, _: string, _: u32, _: ^[dynamic]Line_Mark, _: rawptr))data)(int(index), str_of(line), state, &marks_made, user)
	scratch(&marks_raw)
	for m in marks_made {
		r := Raw_Line_Mark{x = m.x, y = m.y, w = m.w, h = m.h, bottom = m.bottom, radius = m.radius, border_width = m.border_width, label_size = m.label_size, label = raw_str(m.label)}
		r.fill_tag, r.fill = text_color_raw(m.fill)
		r.border_tag, r.border_color = text_color_raw(m.border_color)
		r.label_tag, r.label_color = text_color_raw(m.label_color)
		r.flags = u8(m.from_right) | u8(m.mono) << 1 | u8(m.tabular) << 2 | u8(m.over_text) << 3 | u8(m.pinned) << 4
		append(&marks_raw, r)
	}
	at^, n^ = raw_data(marks_raw), uint(len(marks_raw))
}
// Shapes beside each line of a text area, as `f` appends them, given the
// line's index, its text and what the line before it left its highlighter:
// it reads nothing but those. Its labels live until its next call.
line_marks :: proc(f: proc(index: int, line: string, state: u32, marks: ^[dynamic]Line_Mark, data: rawptr), data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_LINE_MARKS), tag = TAG_FN, a = u64(uintptr(rawptr(call_line_marks))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
// A text area's scroll groups (`Line_Inset.group`) get the scrollbar a
// scroll view shows: across the bottom of the group that moved last.
group_scrollbar :: proc(on := true) -> Prop {return editing_flag(in_editing(EXTRA_GROUP_SCROLLBAR), on)}

// How atoms show beyond a wash: their text's colour and weight (0 the
// text's), a line under them, an icon before their text, their text shown as
// a picture instead (an equation), room inside their wash (`left`, `right`,
// and above and below) and its corners.
Atom_Style :: struct {
	color:     Text_Color,
	weight:    int,
	underline: Maybe(Atom_Underline),
	icon:      Maybe(Atom_Icon),
	svg:       Maybe(Atom_Svg),
	padding:   Maybe([3]f32),
	radius:    Maybe(f32),
}
// A line under an atom's text: its colour (nil, the text's), `offset`
// points below the baseline (nil, the font's place), the font's thickness.
Atom_Underline :: struct {
	color:  Text_Color,
	offset: Maybe(f32),
}
// An icon in room before an atom's text, staying with its first word as it
// wraps: an SVG file (or its markup, `code`), `size` points square (nil,
// 12), `gap` points from the text (nil, 4), tinted (or in the text's colour,
// `tint_current`), in a rounded well (`bg`, `radius`, `pad` points around
// it).
Atom_Icon :: struct {
	src:               string,
	code:              bool,
	size, gap:         Maybe(f32),
	tint:              Text_Color,
	tint_current:      bool,
	bg:                Text_Color,
	radius, pad:       f32,
}
// An atom's text shown as a picture: an SVG file (or its markup, `code`),
// `width` and `height` in EM of the text area's text, `descent` of it below
// the baseline. Its text is kept for copy, search and screen readers.
Atom_Svg :: struct {
	src:                    string,
	code:                   bool,
	width, height, descent: f32,
}

@(private)
NAN_BITS :: u64(0x7FF8000000000000)
@(private)
atom_style_props :: proc(s: Atom_Style, out: ^[dynamic]Raw_Prop) {
	if s.color != nil {
		tag, word := text_color_raw(s.color)
		append(out, Raw_Prop{prop = in_editing(EXTRA_ATOM_COLOR), tag = tag, word = word})
	}
	if s.weight > 0 {
		append(out, Raw_Prop{prop = in_editing(EXTRA_ATOM_WEIGHT), tag = TAG_NUM, a = transmute(u64)f64(s.weight)})
	}
	if u, ok := s.underline.?; ok {
		tag, word := text_color_raw(u.color)
		offset, placed := u.offset.?
		a := placed ? transmute(u64)f64(offset) : NAN_BITS
		append(out, Raw_Prop{prop = in_editing(EXTRA_ATOM_UNDERLINE), tag = TAG_NUM, slot = tag, word = word, a = a})
	}
	if i, ok := s.icon.?; ok {
		tag, word := text_color_raw(i.tint)
		if i.tint_current {tag = TAG_BOOL}
		if i.code {tag |= 0x80}
		p := Raw_Prop{prop = in_editing(EXTRA_ATOM_ICON), tag = TAG_STR, slot = tag, word = word}
		p.a, p.b = u64(uintptr(raw_data(i.src))), u64(len(i.src))
		p.c = pack(i.size.? or_else 12, i.gap.? or_else 4)
		append(out, p)
		if i.bg != nil || i.radius != 0 || i.pad != 0 {
			bg_tag, bg := text_color_raw(i.bg)
			append(out, Raw_Prop{prop = in_editing(EXTRA_ATOM_ICON_WELL), tag = bg_tag, word = bg, a = pack(i.radius, i.pad)})
		}
	}
	if v, ok := s.svg.?; ok {
		p := Raw_Prop{prop = in_editing(EXTRA_ATOM_SVG), tag = TAG_STR, slot = v.code ? 0x80 : 0, word = transmute(u32)v.descent}
		p.a, p.b = u64(uintptr(raw_data(v.src))), u64(len(v.src))
		p.c = pack(v.width, v.height)
		append(out, p)
	}
	if room, ok := s.padding.?; ok {
		append(out, Raw_Prop{prop = in_editing(EXTRA_ATOM_PADDING), tag = TAG_NUM, a = pack(room[0], room[1]), word = transmute(u32)room[2]})
	}
	if r, ok := s.radius.?; ok {
		append(out, Raw_Prop{prop = in_editing(EXTRA_ATOM_RADIUS), tag = TAG_NUM, a = transmute(u64)f64(r)})
	}
}
// How a text area's atoms show beyond a wash, as a mention does (an atom's
// own `style` wins field by field).
//
//	ui.textarea({draft, ui.atoms(mentions), ui.atom_style({color = .Accent, weight = 600})})
atom_style :: proc(s: Atom_Style) -> Group {
	b := builder()
	start := u32(len(b.staged))
	atom_style_props(s, &b.staged)
	return {start, u32(len(b.staged)) - start}
}
// The wash behind a text area's atoms that have none of their own.
atom_wash :: proc(color: Text_Color) -> Prop {
	tag, word := text_color_raw(color)
	return {prop = in_editing(EXTRA_ATOM_WASH), tag = tag, word = word}
}

// An atom as the editing area gives and tells one: `Raw_Atom`'s fields
// (components.odin), then its style's properties.
@(private)
Raw_Styled_Atom :: struct {
	key:            Raw_Str,
	from, to:       u64,
	data, bg, name: Raw_Str,
	style:          [^]Raw_Prop,
	style_len:      uint,
}
@(private)
Raw_Lost_Atom :: struct {
	atom:  Raw_Styled_Atom,
	label: Raw_Str,
}
// An atom told, its texts lent.
@(private)
atom_of_raw :: proc(r: Raw_Styled_Atom) -> Atom {
	return {key = str_of(r.key), from = int(r.from), to = int(r.to), data = str_of(r.data), bg = str_of(r.bg), name = str_of(r.name)}
}

// Gives a text area's atoms: its text and its atoms now (lent for the
// call) in, its atoms out.
Atoms_Giver :: proc(text: string, now: []Atom, out: ^[dynamic]Atom, data: rawptr)
@(private, thread_local)
atoms_now, atoms_made: [dynamic]Atom
@(private, thread_local)
atoms_raw: [dynamic]Raw_Styled_Atom
@(private, thread_local)
atom_styles: [dynamic]Raw_Prop
@(private, thread_local)
atom_starts: [dynamic]int
@(private)
call_given_atoms :: proc "c" (data, user: rawptr, text: Raw_Str, now: [^]Raw_Styled_Atom, now_len: uint, at: ^[^]Raw_Styled_Atom, n: ^uint) {
	context = handler_context
	scratch(&atoms_now)
	for r in now[:now_len] {append(&atoms_now, atom_of_raw(r))}
	scratch(&atoms_made)
	(cast(Atoms_Giver)data)(str_of(text), atoms_now[:], &atoms_made, user)
	scratch(&atoms_raw)
	scratch(&atom_styles)
	// Where each one's style starts in `atom_styles`, placed once it has
	// stopped growing.
	scratch(&atom_starts)
	for a in atoms_made {
		if a.from < 0 || a.to <= a.from {continue}
		r := Raw_Styled_Atom{raw_str(a.key), u64(a.from), u64(a.to), raw_str(a.data), raw_str(a.bg), raw_str(a.name), nil, 0}
		start := len(atom_styles)
		if s, ok := a.style.?; ok {atom_style_props(s, &atom_styles)}
		r.style_len = uint(len(atom_styles)) - uint(start)
		append(&atom_starts, start)
		append(&atoms_raw, r)
	}
	for &r, i in atoms_raw {
		if r.style_len > 0 {r.style = raw_data(atom_styles[atom_starts[i]:])}
	}
	at^, n^ = raw_data(atoms_raw), uint(len(atoms_raw))
}
// A text area's atoms as `f` gives them (Luau's `atoms`, Rust's
// `atoms_when`), asked again as the states it reads change: a draft's
// mentions restored. `f` reads nothing of the text area's but its
// arguments. Edits make and lose atoms past what it gave: hear them with
// `ui.on_atoms` and keep what it reads up to date, as Luau's two-way state
// is.
//
//	ui.textarea({draft, ui.atoms(proc(text: string, now: []ui.Atom, out: ^[dynamic]ui.Atom, _: rawptr) {
//		for m in mentions {append(out, ui.Atom{key = m.key, from = m.from, to = m.to, name = m.full_name})}
//	})})
atoms :: proc(f: Atoms_Giver, data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_ATOMS), tag = TAG_FN, a = u64(uintptr(rawptr(call_given_atoms))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// An atom lost, with the text it had.
Lost_Atom :: struct {
	using atom: Atom,
	label:      string,
}
// What happened to a text area's atoms: why (`"edit"`, `"undo"`, `"redo"` or
// `"set"`), all of them as they are, those made and those lost, each lent
// for the call.
Atom_Change :: struct {
	reason:       string,
	atoms, added: []Atom,
	removed:      []Lost_Atom,
}
@(private, thread_local)
atoms_told, atoms_added: [dynamic]Atom
@(private, thread_local)
atoms_lost: [dynamic]Lost_Atom
@(private)
call_on_atoms :: proc "c" (data, user: rawptr, reason: Raw_Str, all: [^]Raw_Styled_Atom, all_len: uint, added: [^]Raw_Styled_Atom, added_len: uint, lost: [^]Raw_Lost_Atom, lost_len: uint) {
	context = handler_context
	scratch(&atoms_told)
	scratch(&atoms_added)
	scratch(&atoms_lost)
	for r in all[:all_len] {append(&atoms_told, atom_of_raw(r))}
	for r in added[:added_len] {append(&atoms_added, atom_of_raw(r))}
	for r in lost[:lost_len] {append(&atoms_lost, Lost_Atom{atom = atom_of_raw(r.atom), label = str_of(r.label)})}
	change := Atom_Change{str_of(reason), atoms_told[:], atoms_added[:], atoms_lost[:]}
	(cast(proc(_: Atom_Change, _: rawptr))data)(change, user)
}
// Tells `f` what happened to a text area's atoms whenever they are made,
// lost or moved (an edit, an undo, `ui.atoms` giving new ones).
on_atoms :: proc(f: proc(change: Atom_Change, data: rawptr), data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_ON_ATOMS), tag = TAG_FN, a = u64(uintptr(rawptr(call_on_atoms))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

@(private)
call_atom_press :: proc "c" (data, user: rawptr, atom: ^Raw_Styled_Atom, text: Raw_Str, x, y: f32) -> bool {
	context = handler_context
	return (cast(proc(_: Atom, _: string, _, _: f32, _: rawptr) -> bool)data)(atom_of_raw(atom^), str_of(text), x, y, user)
}
// Tells `f` of an atom pressed and let go in place (within 4 points, no
// text dragged over), the text its range is in, and where in the window:
// true takes the press, and the caret stays where it was, out of the chip.
on_atom_press :: proc(f: proc(atom: Atom, text: string, x, y: f32, data: rawptr) -> bool, data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_ON_ATOM_PRESS), tag = TAG_FN, a = u64(uintptr(rawptr(call_atom_press))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

@(private)
call_atom_hover :: proc "c" (data, user: rawptr, atom: ^Raw_Styled_Atom, text: Raw_Str, area: ^[4]f32) {
	context = handler_context
	over: Maybe(Atom)
	if atom != nil {over = atom_of_raw(atom^)}
	box: Maybe([4]f32)
	if area != nil {box = area^}
	(cast(proc(_: Maybe(Atom), _: string, _: Maybe([4]f32), _: rawptr))data)(over, str_of(text), box, user)
}
// Tells `f` of the atom the pointer comes onto, the text its range is in,
// and its box on the line under the pointer (`x`, `y`, width, height in the
// window's points), and nil, nil as it leaves one; again when a scroll or a
// new layout moves the one under it.
on_atom_hover :: proc(f: proc(atom: Maybe(Atom), text: string, area: Maybe([4]f32), data: rawptr), data: rawptr = nil) -> Prop {
	return {prop = in_editing(EXTRA_ON_ATOM_HOVER), tag = TAG_FN, a = u64(uintptr(rawptr(call_atom_hover))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// A long text's state: a document an editor holds once with its binding
// (Rust's `text_area_value` and `text_input_value`), past 64 KiB in chunks
// an edit's new value shares where it didn't touch them, instead of a copy
// of the whole text each keystroke. Read and written whole, as a text
// state is (`ui.get`, `ui.set`); never controlled (`ui.on_change` is a
// short text's).
//
//	doc := ui.state_text(read_file(path))
//	ui.textarea({ui.text_value(doc), ui.on_commit(save)})
Text :: distinct rawptr
state_text :: proc(value: string) -> Text {
	return Text(zgx_state_text_new(current_runtime, raw_data(value), uint(len(value))))
}
get_text :: proc(s: Text, allocator := context.temp_allocator) -> string {
	n := int(zgx_state_text_get(rawptr(s), nil, 0))
	out := make([]u8, n, allocator)
	zgx_state_text_get(rawptr(s), raw_data(out), uint(n))
	return string(out)
}
set_text :: #force_inline proc(s: Text, v: string) {zgx_state_text_set(rawptr(s), raw_data(v), uint(len(v)))}
// Adds `v` to the end of a long text state: its new value shares all but
// its last chunk (a log, a reply streamed in), as Luau's `state:append` and
// Rust's `Text::append` do.
append_text :: #force_inline proc(s: Text, v: string) {zgx_state_text_append(rawptr(s), raw_data(v), uint(len(v)))}
// An input's or text area's text, a long text's state: bound both ways.
text_value :: proc(s: Text) -> Prop {
	return {prop = EXTRA_INPUT_VALUE, tag = TAG_STATE_TEXT, a = u64(uintptr(s))}
}
