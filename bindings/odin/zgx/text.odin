// Text past `ui.text`: rich text and its spans, selectable text, fonts and
// measuring.
//
//	ui.rich({
//		ui.wrap(), ui.text_size(15),
//		"Read the ",
//		ui.span({"guide", ui.href("https://example.com/guide"), ui.color(.Accent)}),
//		" or run ",
//		ui.span({"zgx check", ui.font(.Mono), ui.bg(.Surface_Raised), ui.px(4), ui.rounded(4)}),
//		".",
//	})
//
// A paragraph's runs are its children, spans and texts alike, in order; its
// own styles (`ui.text_size`, `ui.color`, `ui.wrap`…) are its runs'
// defaults. A span takes the text styles a text does (`ui.color`, `ui.bg`,
// `ui.text_size`, `ui.weight`, `ui.bold`, `ui.italic`, `ui.font`,
// `ui.line_height`, `ui.style(.Underline, true)`, `ui.style(.Underline_Offset, 2)`,
// `ui.p`, `ui.px`, `ui.py`, `ui.pe`, `ui.rounded`), `ui.on_click`,
// `ui.label`, `ui.context_menu` and this file's; a state among its words
// is followed, as a text's is.
//
// This area's numbers are `generated_text.odin`'s, its C functions
// `crates/zgx-c/src/text.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::text`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/text.txt`'s.
package zgx

import "core:strings"

// A paragraph of runs: its children.
rich :: proc(args: []Arg) -> Node {return node(KIND_RICH, args)}
// A styled run of a paragraph: its words (strings, and states followed),
// its look. Outside a paragraph, a paragraph of it alone.
span :: proc(args: []Arg) -> Node {
	// Written as a text is (its words its own), then a span.
	n := node(KIND_TEXT, args)
	builder().nodes[n].kind = KIND_SPAN
	return n
}

// A span struck through.
strike :: proc(on := true) -> Prop {return area_flag(EXTRA_STRIKE, on)}
Underline_Style :: enum u32 {
	Solid,
	Double,
	Dotted,
	Dashed,
	// A spelling mistake's or a diagnostic's.
	Wavy,
}
// How a span's underline is drawn; it underlines it.
underline_style :: proc(s: Underline_Style) -> Prop {return {prop = EXTRA_UNDERLINE_STYLE, tag = TAG_WORD, word = u32(s)}}
@(private)
color_prop :: proc(prop: u16, c: union {
		Rgba,
		Color_Token,
		Token,
	}) -> Prop {
	switch v in c {
	case Rgba:
		return {prop = prop, tag = TAG_COLOR, word = v.rgba}
	case Color_Token:
		return {prop = prop, tag = TAG_TOKEN, word = u32(v)}
	case Token:
		return {prop = prop, tag = TAG_TOKEN, word = v.id}
	}
	return {prop = prop}
}
// A span's underline's colour; it underlines it.
underline_color :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
	}) -> Prop {return color_prop(EXTRA_UNDERLINE_COLOR, c)}
// A span's underline's thickness in points; it underlines it.
underline_thickness :: proc(points: f32) -> Prop {return area_num(EXTRA_UNDERLINE_THICKNESS, points)}
// Where a span links (`https:`, `mailto:`): a link, underlined, opened with
// the system's handler after its `on_click`, with Open Link and Copy Link.
href :: proc(url: string) -> Prop {return Prop(string_prop(EXTRA_HREF, url))}
// A link's look under the pointer (CSS's `a:hover`): its colour (nil, its
// own), underlined. With it, a link isn't underlined at rest unless asked.
link_hover :: proc(color: union {
		Rgba,
		Color_Token,
		Token,
	} = nil, underline := false) -> Prop {
	p := color_prop(EXTRA_LINK_HOVER, color)
	p.b = 1 if underline else 0
	return p
}
// A span's text fading in, colour only: clear at `start` (ms, as
// `ui.fade_now` says) to its colour `ms` later, its alpha easing out as
// `1 - (1 - t)^power`. A streamed reply's new words.
fade_in :: proc(start, ms: f64, power: f64 = 2) -> Prop {
	return {prop = EXTRA_FADE_IN, a = transmute(u64)start, b = transmute(u64)ms, c = transmute(u64)power}
}
// Now, in milliseconds since the Unix epoch on zgx's clock: a fade's start.
fade_now :: proc() -> f64 {return zgx_fade_now()}
// An icon before a span's text, in the line: an SVG file (or its markup,
// `code`), `size` square, `gap` from the text, tinted (or in the span's
// colour, `tint_current`).
span_icon :: proc(src: string, size: f32 = 12, gap: f32 = 4, tint: union {
		Rgba,
		Color_Token,
		Token,
	} = nil, tint_current := false, code := false) -> Prop {
	p := Prop(string_prop(EXTRA_ICON, src))
	p.c = pack(size, gap)
	t := color_prop(0, tint)
	p.slot, p.word = t.tag, t.word
	if tint_current {p.slot = TAG_BOOL}
	if code {p.slot |= 0x80}
	return p
}
// A span kept whole on one line, as an inline box.
inline_box :: proc(on := true) -> Prop {return area_flag(EXTRA_INLINE_BOX, on)}
// The language a span is in (`"zh-TW"`): its Han characters in that
// language's fonts, read in it by screen readers.
lang :: proc(tag: string) -> Prop {return Prop(string_prop(EXTRA_LANG, tag))}
// A span's font family by name: `"mono"`, `"sans"`, `"serif"`, or a
// family's, installed or loaded (`ui.load_font`).
font_name :: proc(family: string) -> Prop {return Prop(string_prop(EXTRA_FONT_NAME, family))}

// Selection: on any element.

// The text in it, and in all it holds, selectable as a page's (false keeps
// a part out of a selection).
selectable :: proc(on := true) -> Prop {return area_flag(EXTRA_SELECTABLE, on)}
// The highlight behind its selected text, in place of the theme's.
selection_color :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
	}) -> Prop {return color_prop(EXTRA_SELECTION_COLOR, c)}
// Its selected text's colour, in place of the theme's.
selected_text_color :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
	}) -> Prop {return color_prop(EXTRA_SELECTED_TEXT_COLOR, c)}
// Its selection highlight's corner radius, in points.
selection_radius :: proc(points: f32) -> Prop {return area_num(EXTRA_SELECTION_RADIUS, points)}

@(private)
call_row_text :: proc "c" (data, user: rawptr, index: u64, out_len: ^uint) -> [^]u8 {
	context = handler_context
	s, ok := (cast(proc(index: int, data: rawptr) -> (string, bool))data)(int(index), user)
	if !ok {return nil}
	out_len^ = uint(len(s))
	return raw_data(s)
}
// A list's row `index`'s text for copying (false past its end): a copy of
// a selection over rows it hasn't made takes theirs from it. The text is
// copied as it returns.
row_text :: proc(f: proc(index: int, data: rawptr) -> (string, bool), data: rawptr = nil) -> Prop {
	return {prop = EXTRA_ROW_TEXT, tag = TAG_FN, a = u64(uintptr(rawptr(call_row_text))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// Fonts and measuring.

@(private)
Families :: struct {
	names: [dynamic]string,
	why:   string,
}
@(private)
call_family :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	f := cast(^Families)data
	append(&f.names, strings.clone(string(at[:len]), f.names.allocator))
}
@(private)
call_family_why :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	(cast(^Families)data).why = strings.clone(string(at[:len]), context.temp_allocator)
}
// A TrueType or OpenType file's bytes (a `.ttf`, `.otf` or `.ttc`, up to 64
// MiB) shaping text from now on, in every window and with none: the
// families it holds, as `ui.font_name` names them (made with `allocator`);
// nil, and why, if it isn't a font.
load_font :: proc(bytes: []u8, allocator := context.allocator) -> (families: []string, why: string) {
	f := Families {
		names = make([dynamic]string, allocator),
	}
	if !zgx_load_font(raw_data(bytes), uint(len(bytes)), call_family, call_family_why, &f, nil) {
		delete(f.names)
		return nil, f.why
	}
	return f.names[:], ""
}
// The points `text` takes, as the app lays it out, without mounting
// anything (as `ui.canvas_measure_text`; `style.width` wraps it).
measure_text :: proc(text: string, style := Text_Style{size = 14}) -> (w, h: f32) {
	return canvas_measure_text(text, style)
}

// Which sign a formatted number shows.
Number_Sign :: enum u32 {
	// A minus on negative numbers.
	Auto,
	// A plus on positive ones and zero too.
	Always,
	// A plus on positive ones, none on zero.
	Except_Zero,
	// None.
	Never,
}
// How `number` writes a number (Luau's `NumberOptions`).
Number_Options :: struct {
	// Digits after the point; nil: none for whole numbers, else 2
	// (compact: 1 under 100).
	decimals:    Maybe(int),
	// `n` is a fraction, shown as a percent: 0.05 is "5%".
	percent:     bool,
	// "1.2K", "3.4M", "5.6B", "7.8T".
	compact:     bool,
	sign:        Number_Sign,
	// No thousands separators.
	no_grouping: bool,
	// A symbol before the number, after its sign: "$".
	currency:    string,
}
// `n` written as `Intl.NumberFormat` does (Luau's `ui.number`), made with
// `allocator`: `number(1234.5)` is "1,234.50", `number(0.05, {percent = true})`
// "5%", `number(1500, {compact = true})` "1.5K".
number :: proc(n: f64, o := Number_Options{}, allocator := context.allocator) -> string {
	into := Read_Into{allocator = allocator}
	decimals := i32(-1)
	if d, ok := o.decimals.?; ok {decimals = i32(clamp(d, 0, 20))}
	flags := u32(o.percent) | u32(o.compact) << 1 | u32(o.no_grouping) << 2
	zgx_number(n, decimals, flags, u32(o.sign), raw_data(o.currency), uint(len(o.currency)), read_into, &into, nil)
	return into.text
}
// Keys ("cmd+shift+s") as this platform's menus show them, made with
// `allocator`: "⇧⌘S" on macOS, "Ctrl+Shift+S" elsewhere (Luau's
// `ui.shortcut_text`), for a tooltip or a list of keys.
shortcut_text :: proc(keys: string, allocator := context.allocator) -> string {
	into := Read_Into{allocator = allocator}
	zgx_shortcut_text(raw_data(keys), uint(len(keys)), read_into, &into, nil)
	return into.text
}
