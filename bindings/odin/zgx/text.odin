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

import "base:runtime"
import "core:encoding/json"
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

@(private)
markdown_on: bool

// Markdown drawn: paragraphs and headings of styled runs, lists, quotes,
// rules, tables and code blocks with their language and a Copy button, in
// the theme's colours and sizes, selectable as prose is (`ui.selectable(false)`
// not). Its words (strings, and states followed) are the markdown; as they
// change it parses only what changed and builds only the blocks that did.
// The rest are a column's styles.
//
//	ui.markdown_view({reply, ui.w(520), ui.text_size(15), ui.autolinks()})
markdown_view :: proc(args: []Arg) -> Node {
	// The first enables markdown, so an app that draws none doesn't link
	// its parser (zgx_markdown_view_on).
	if !markdown_on {
		markdown_on = true
		zgx_markdown_view_on()
	}
	// Written as a text is (its words its own), then markdown.
	n := node(KIND_TEXT, args)
	builder().nodes[n].kind = KIND_MARKDOWN
	return n
}
// Markdown's single newlines break lines, as people's messages show them.
breaks :: proc(on := true) -> Prop {return area_flag(EXTRA_MARKDOWN_BREAKS, on)}
// Markdown's repository paths (`src/main.rs:12`) are files.
paths :: proc(on := true) -> Prop {return area_flag(EXTRA_MARKDOWN_PATHS, on)}
// Markdown's inline HTML marks (`b`, `em`, `code`, `a href`, `br`…) style
// their text, as GitHub-sanitized HTML shows them.
html_marks :: proc(on := true) -> Prop {return area_flag(EXTRA_MARKDOWN_HTML_MARKS, on)}
// Markdown's autolink literals (`https://…`, `www.…`, emails) are links.
autolinks :: proc(on := true) -> Prop {return area_flag(EXTRA_MARKDOWN_AUTOLINKS, on)}
// A Copy button on markdown's code blocks (there unless `code_copy(false)`).
code_copy :: proc(on := true) -> Prop {return area_flag(EXTRA_MARKDOWN_COPY, on)}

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
// language's fonts, read in it by screen readers. Of a `Str` state, an
// element's, followed as the app's language changes, and inherited.
lang :: proc {
	lang_tag,
	lang_followed,
}
lang_tag :: proc(tag: string) -> Prop {return Prop(string_prop(EXTRA_LANG, tag))}
lang_followed :: proc(s: Str) -> Group {return followed(.Lang, TAG_STATE_STR, rawptr(s))}
// A span's font family by name: `"mono"`, `"sans"`, `"serif"`, or a
// family's, installed or loaded (`ui.load_font`).
font_name :: proc(family: string) -> Prop {return Prop(string_prop(EXTRA_FONT_NAME, family))}

// Selection: on any element.

// The text in it, and in all it holds, selectable as a page's (false keeps
// a part out of a selection).
selectable :: proc(on := true) -> Prop {return area_flag(EXTRA_SELECTABLE, on)}
// The highlight behind its selected text, in place of the theme's: an
// `Int` state's (`0xRRGGBBAA`) is followed, below 0 the theme's.
selection_color :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
		Int,
	}) -> Prop {return selection_color_prop(EXTRA_SELECTION_COLOR, c)}
// Its selected text's colour, in place of the theme's: as
// `selection_color`.
selected_text_color :: proc(c: union {
		Rgba,
		Color_Token,
		Token,
		Int,
	}) -> Prop {return selection_color_prop(EXTRA_SELECTED_TEXT_COLOR, c)}
@(private)
selection_color_prop :: proc(prop: u16, c: union {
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
	return {prop = prop}
}
// Its selection highlight's corner radius, in points: a number, or a `Num`
// or `F32` state followed.
selection_radius :: proc {
	selection_radius_value,
	selection_radius_num,
	selection_radius_f32,
}
selection_radius_value :: proc(points: f32) -> Prop {return area_num(EXTRA_SELECTION_RADIUS, points)}
selection_radius_num :: proc(s: Num) -> Prop {return Prop(state_prop(EXTRA_SELECTION_RADIUS, TAG_STATE_NUM, rawptr(s)))}
selection_radius_f32 :: proc(s: F32) -> Prop {return Prop(state_prop(EXTRA_SELECTION_RADIUS, TAG_STATE_F32, rawptr(s)))}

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
// `load_font`, the families `bytes` holds shaped with it in place of the
// font they had (one loaded before, or the system's): every window's text
// measures, lays out and draws again. A family not had before is added.
replace_font :: proc(bytes: []u8, allocator := context.allocator) -> (families: []string, why: string) {
	f := Families {
		names = make([dynamic]string, allocator),
	}
	if !zgx_replace_font(raw_data(bytes), uint(len(bytes)), call_family, call_family_why, &f, nil) {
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

// Localized messages: locale files of ICU MessageFormat messages, the
// locale the user prefers, and text that follows both (Luau's `ui.i18n`,
// `ui.t` and `ui.locale`).
//
//	ui.i18n("locales")  // locales/en.json, locales/ar.json, …
//	count := ui.state(3)
//	ui.text({ui.t("inbox.count", {"n", count})})  // "3 messages"
//	ui.set_locale("ar")

// Loads the locale files in `dir` (`en.json`, `pt-BR.json`: each named by
// its locale; nested keys dotted), their keys written in `source`, as the
// catalog messages read; why not, if `dir` can't be read. A message that
// doesn't parse, a key no locale has, an argument not given, and a locale
// asked for that the app lacks are told once each on stderr.
i18n :: proc(dir: string, source := "en", allocator := context.allocator) -> (ok: bool, why: string) {
	into := Read_Into{allocator = allocator}
	ok = zgx_i18n_load(current_runtime, raw_data(dir), uint(len(dir)), raw_data(source), uint(len(source)), read_into, &into, nil)
	return ok, into.text
}
// A message's argument's value: a number (what plurals choose by), text
// (what selects choose by), or a state read each time it formats.
Message_Value :: union {
	f64,
	string,
	bool,
	Int,
	Num,
	Str,
	Bool,
}
// A message's argument: `{"n", count}`.
Message_Arg :: struct {
	name:  string,
	value: Message_Value,
}
@(private)
Raw_Message_Arg :: struct {
	name: Raw_Str,
	tag:  u8,
	a, b: u64,
}
// Message `key`'s text, as a text state: shown wherever one is (a text's
// part, `label_state`, `placeholder_state`), read by `get`, it follows its
// locale, its locale file and the states its arguments read, formatting
// again only as they change. With no catalog (`i18n`) it shows its key.
// It lives until `release_message`, or the app.
t :: proc(key: string, args: ..Message_Arg) -> Str {
	raw := make([]Raw_Message_Arg, len(args), context.temp_allocator)
	for arg, i in args {
		r := Raw_Message_Arg {
			name = raw_str(arg.name),
		}
		switch v in arg.value {
		case f64:
			r.tag, r.a = TAG_NUM, transmute(u64)v
		case string:
			r.tag, r.a, r.b = TAG_STR, u64(uintptr(raw_data(v))), u64(len(v))
		case bool:
			// As Luau's: the text "true" or "false", what selects choose by.
			text := "true" if v else "false"
			r.tag, r.a, r.b = TAG_STR, u64(uintptr(raw_data(text))), u64(len(text))
		case Int:
			r.tag, r.a = TAG_STATE_INT, u64(uintptr(v))
		case Num:
			r.tag, r.a = TAG_STATE_NUM, u64(uintptr(v))
		case Str:
			r.tag, r.a = TAG_STATE_STR, u64(uintptr(v))
		case Bool:
			r.tag, r.a = TAG_STATE_BOOL, u64(uintptr(v))
		}
		raw[i] = r
	}
	return Str(zgx_t(current_runtime, raw_data(key), uint(len(key)), raw_data(raw), uint(len(raw))))
}
// Message `m`'s key, made with `allocator`; not ok if `m` is no message.
message_key :: proc(m: Str, allocator := context.allocator) -> (key: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_message_key(rawptr(m), read_into, &into, nil)
	return into.text, ok
}
// Stops a message: what shows it keeps its last text.
release_message :: proc(m: Str) {zgx_computed_release(rawptr(m))}
// Asks for `locale` ("ar", "pt-BR"): messages show it, or the nearest the
// app has (its parents, then the source); nil follows the system's
// preferred languages again.
set_locale :: proc(locale: Maybe(string)) {
	if l, ok := locale.?; ok {
		zgx_locale_set(raw_data(l), uint(len(l)))
	} else {
		zgx_locale_set(nil, 0)
	}
}
// The locale asked for, followed (an effect or computed reading it runs
// again as it changes), made with `allocator`; not ok when none was (the
// system's are followed) or no catalog is loaded.
locale_get :: proc(allocator := context.temp_allocator) -> (locale: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_locale_get(true, read_into, &into, nil)
	return into.text, ok
}
// `locale_get`, not followed.
locale_peek :: proc(allocator := context.temp_allocator) -> (locale: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_locale_get(false, read_into, &into, nil)
	return into.text, ok
}
// The locale messages show (followed): the one asked for, or preferred,
// as the app has it; not ok with no catalog loaded.
locale :: proc(allocator := context.temp_allocator) -> (current: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_locale_current(read_into, &into, nil)
	return into.text, ok
}
Locale_Direction :: enum u32 {
	Ltr,
	Rtl,
}
// The way the locale shown runs (followed): right to left for Arabic or
// Hebrew; left to right with no catalog loaded.
locale_direction :: proc() -> Locale_Direction {return Locale_Direction(zgx_locale_direction())}
// The locales the app has, the source first, made with `allocator`; none
// with no catalog loaded.
locales :: proc(allocator := context.allocator) -> []string {
	Found :: struct {
		out: [dynamic]string,
	}
	found := Found{out = make([dynamic]string, allocator)}
	zgx_locales(proc "c" (data, _: rawptr, at: [^]u8, n: uint) {
		context = handler_context
		found := (^Found)(data)
		append(&found.out, strings.clone(string(at[:n]), found.out.allocator))
	}, &found, nil)
	return found.out[:]
}

// The window's text selection (its selectable text's, not a field's: that
// is `selection`), as its menus copy it (Luau's `ui.text_selection`).

// The selected text as a copy puts it on the clipboard, plain (made with
// `allocator`); not ok with nothing selected.
selected_text :: proc(w: Window_Id = 0, allocator := context.temp_allocator) -> (text: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_window_selected_text(win_of(w), false, read_into, &into, nil)
	return into.text, ok
}
// The selected text as HTML, for pasting into rich text.
selected_html :: proc(w: Window_Id = 0, allocator := context.temp_allocator) -> (html: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_window_selected_text(win_of(w), true, read_into, &into, nil)
	return into.text, ok
}
// Clears the window's text selection.
clear_text_selection :: proc(w: Window_Id = 0) {zgx_window_selection(win_of(w), false)}
// Shows the platform's definition of the selected word over it (Look Up on
// macOS); false where the platform has none.
look_up_selection :: proc(w: Window_Id = 0) -> bool {return zgx_window_selection(win_of(w), true)}
// Selects all of the selectable text holding `r`'s element; false where
// none holds it.
select_all_text :: proc(r: Ref) -> bool {return zgx_ref_select_all_text(rawptr(r))}

// A copy out of a selectable region, heard whole: what `on_selection_copy`
// is given, lent for the call (Luau's `on_copy` request).
Selection_Copy :: struct {
	// The selection's plain text and HTML, as they would go on the clipboard.
	text, html: string,
	// For each text node it spans, in order, the id of the element it is in
	// (its own, or the nearest around it inside the region; "" for none).
	leaves:     []string,
	// Each virtual list it spans: its id ("" for none) and its first and
	// last rows (from 0), mounted or not, so a Select All over rows
	// scrolled away still names them.
	rows:       []Selected_Rows,
}
Selected_Rows :: struct {
	list:        string,
	first, last: int,
}
@(private)
Raw_Selected_Rows :: struct {
	list:        Raw_Str,
	first, last: u64,
}
@(private)
Raw_Selection_Copy :: struct {
	text, html: Raw_Str,
	leaves:     [^]Raw_Str,
	leaves_len: uint,
	rows:       [^]Raw_Selected_Rows,
	rows_len:   uint,
}
@(private)
selection_copy_of :: proc(r: ^Raw_Selection_Copy) -> Selection_Copy {
	lent :: proc(s: Raw_Str) -> string {return string(s.at[:s.len])}
	leaves := make([]string, r.leaves_len, context.temp_allocator)
	for &leaf, i in leaves {leaf = lent(r.leaves[i])}
	rows := make([]Selected_Rows, r.rows_len, context.temp_allocator)
	for &row, i in rows {
		raw := r.rows[i]
		row = {lent(raw.list), int(raw.first), int(raw.last)}
	}
	return {lent(r.text), lent(r.html), leaves, rows}
}
@(private)
call_selection_copy_content :: proc "c" (data, _: rawptr, r: ^Raw_Selection_Copy, out: rawptr) -> bool {
	context = handler_context
	c, ok := (cast(proc(_: Selection_Copy) -> (Clipboard_Content, bool))data)(selection_copy_of(r))
	if !ok {return false}
	copy_answered(out, c)
	return true
}
@(private)
call_selection_copy :: proc "c" (data, _: rawptr, r: ^Raw_Selection_Copy, out: rawptr) -> bool {
	context = handler_context
	t, h, ok := (cast(proc(_: Selection_Copy) -> (string, string, bool))data)(selection_copy_of(r))
	if !ok {return false}
	zgx_copy_answer(out, raw_str(t), raw_str(h), len(h) > 0)
	return true
}
// What a copy out of this selectable region puts on the clipboard, `f`
// hearing it whole (`Selection_Copy`: its text, HTML, the ids its text is
// in and the list rows it spans) and answering with text and HTML (`ok`
// false: the selection's own): a quote copied with its source, say.
//
//	ui.on_selection_copy(proc(c: ui.Selection_Copy) -> (string, string, bool) {
//		if len(c.leaves) == 0 || c.leaves[0] != "q1" {return "", "", false}
//		return strings.concatenate({c.text, " (Darwin)"}, context.temp_allocator), "", true
//	})
//
// Answering with a `Clipboard_Content`, types of the app's own go beside
// the text and HTML.
on_selection_copy :: proc {
	on_selection_copy_text,
	on_selection_copy_content,
}
on_selection_copy_text :: proc(f: proc(c: Selection_Copy) -> (text, html: string, ok: bool)) -> Prop {
	// The ids its leaves are in: found from the tree this prop is in on.
	ids_on()
	return drag_prop(EXTRA_ON_SELECTION_COPY, rawptr(call_selection_copy), rawptr(f))
}
on_selection_copy_content :: proc(f: proc(c: Selection_Copy) -> (out: Clipboard_Content, ok: bool)) -> Prop {
	ids_on()
	return drag_prop(EXTRA_ON_SELECTION_COPY, rawptr(call_selection_copy_content), rawptr(f))
}

@(private)
call_link_open :: proc "c" (data, _: rawptr, url: Raw_Str) -> bool {
	context = handler_context
	return (cast(proc(url: string) -> bool)data)(string(url.at[:url.len]))
}
// Asked before a link in the element's text opens (a click on an `href`,
// the Open Link menu item), told the URL: false leaves it unopened (the
// app opens it in its own view, or not at all). A guard further out is
// asked too: both must let it.
on_link_open :: proc(f: proc(url: string) -> bool) -> Prop {
	return drag_prop(EXTRA_ON_LINK_OPEN, rawptr(call_link_open), rawptr(f))
}
// Selects all of the selectable region holding the text showing exactly
// `text` and copies it, as a person's Select All and copy do (its copy
// handlers first): the clipboard's text and HTML, made with `allocator`;
// not ok if no selectable text shows `text`.
copy_selection :: proc(h: Headless, text: string, allocator := context.temp_allocator) -> (copied, html: string, ok: bool) {
	Copied :: struct {
		parts:     [2]string,
		n:         int,
		allocator: runtime.Allocator,
	}
	got := Copied {
		allocator = allocator,
	}
	ok = zgx_headless_copy(Raw_Headless(h), raw_data(text), uint(len(text)), proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
			context = handler_context
			c := cast(^Copied)data
			if c.n < 2 {c.parts[c.n] = strings.clone(string(at[:len]), c.allocator)}
			c.n += 1
		}, &got, nil)
	return got.parts[0], got.parts[1], ok
}

// Markdown parsed into blocks, to draw your own way (Luau's `ui.markdown`):
// CommonMark with tables, strikethrough and task lists; raw HTML dropped,
// but for the inline marks `html_marks` reads. `markdown_view` draws them.
//
//	for b in ui.markdown("Some **bold** text.\n\n- one\n- two", allocator = context.temp_allocator) {
//		if b.kind == .Paragraph {for r in b.runs {draw_run(r.text, r.bold)}}
//	}

// How markdown is read.
Markdown_Options :: struct {
	// Single newlines break lines, as people's messages show them.
	breaks:     bool,
	// Repository paths (`src/main.rs:12`), code spans that are a path
	// whole and relative links that read as one are files (`file`).
	paths:      bool,
	// Inline HTML's marks style their text (`b`, `em`, `code`, `a href`, `br`).
	html_marks: bool,
	// GFM's autolink literals (`https://…`, `www.…`, emails) are links.
	autolinks:  bool,
}
// A styled run of a paragraph's, a heading's or a cell's text.
Markdown_Run :: struct {
	text:                       string,
	bold, italic, code, strike: bool,
	// Where it links ("" for no link).
	link:                       string,
	// The repository file it names, with `paths` ("" for none).
	file:                       string,
	// A picture among words: its source, `text` its alt text ("" for none).
	img:                        string,
}
Markdown_Block_Kind :: enum {
	Paragraph,
	Heading,
	Code,
	// `items`, unnumbered.
	Bullets,
	// `items`, from `start`.
	Numbered,
	// `blocks`, quoted.
	Quote,
	Rule,
	Table,
	// A picture on a line of its own: `src`, `alt`.
	Image,
	// Not parsed yet (`markdown_parse_lazy`): `hint` what it will be by
	// its first token (`"p"`, `"h"`, `"code"`, `"ul"`…), `lines` how many,
	// `from` and `to` its bytes in the text (from 1, inclusive), to stand
	// in at about its size.
	Pending,
}
Markdown_Block :: struct {
	kind:   Markdown_Block_Kind,
	// A paragraph's or a heading's runs.
	runs:   []Markdown_Run,
	// A heading's level (1 to 6).
	level:  int,
	// A tight list item's paragraph.
	tight:  bool,
	// A code block's language and text.
	lang:   string,
	text:   string,
	// A numbered list's first number.
	start:  int,
	// A list's items, each its blocks.
	items:  [][]Markdown_Block,
	// A quote's blocks.
	blocks: []Markdown_Block,
	// A table's header cells and rows of cells, each cell its runs; each
	// column's alignment ("start", "center", "end", "") where the source
	// aligns one.
	head:   [][]Markdown_Run,
	rows:   [][][]Markdown_Run,
	align:  []string,
	// A picture's source and alt text.
	src:    string,
	alt:    string,
	// A pending block's.
	hint:   string,
	lines:  int,
	from:   int,
	to:     int,
}
@(private)
markdown_flags :: proc(o: Markdown_Options) -> u32 {
	return u32(o.breaks) | u32(o.paths) << 1 | u32(o.html_marks) << 2 | u32(o.autolinks) << 3
}
// Markdown `text` parsed into blocks, made with `allocator` (an arena or
// the temp allocator frees them whole).
markdown :: proc(text: string, o := Markdown_Options{}, allocator := context.allocator) -> []Markdown_Block {
	into := Read_Into{allocator = context.temp_allocator}
	zgx_markdown(raw_data(text), uint(len(text)), markdown_flags(o), read_into, &into, nil)
	return markdown_read(into.text, allocator)
}
// A parser for markdown that grows (a reply streaming in): each text it is
// given (`markdown_parse`) parses only what an append can have changed, as
// Luau's `ui.markdown` with a `key`. Freed by `release_markdown_parser`.
Markdown_Parser :: distinct rawptr
markdown_parser :: proc(o := Markdown_Options{}) -> Markdown_Parser {return Markdown_Parser(zgx_markdown_parser_new(markdown_flags(o)))}
// The blocks of the text so far, made with `allocator`. A marker left open
// at the end (`**bold`, a link's address half there) shows closed until
// its closer comes, so the text doesn't restyle when it does.
markdown_parse :: proc(p: Markdown_Parser, text: string, allocator := context.allocator) -> []Markdown_Block {
	into := Read_Into{allocator = context.temp_allocator}
	zgx_markdown_parser_set(rawptr(p), raw_data(text), uint(len(text)), read_into, &into, nil)
	return markdown_read(into.text, allocator)
}
// A text landing whole (a long reply loaded at once), as Luau's
// `ui.markdown { key, lazy }`: one of `threshold` bytes or more comes back
// at once, each block but the last `.Pending` until `markdown_parse_pending`
// parses it; a shorter text, or one that extends the last, parses as
// `markdown_parse` does.
markdown_parse_lazy :: proc(p: Markdown_Parser, text: string, threshold := 4096, allocator := context.allocator) -> []Markdown_Block {
	into := Read_Into{allocator = context.temp_allocator}
	zgx_markdown_parser_set_lazy(rawptr(p), raw_data(text), uint(len(text)), uint(max(threshold, 0)), read_into, &into, nil)
	return markdown_read(into.text, allocator)
}
// Parses about `budget` bytes of the pending blocks, block `first` (from
// 1, as Luau's `first`; 0 for none) before the others, then from the end
// back: the blocks now, and whether any are still pending. Called a frame
// apart (`ui.every(8, …)`) until it says none are, as Luau's `lazy` does.
markdown_parse_pending :: proc(p: Markdown_Parser, first := 0, budget := 8192, allocator := context.allocator) -> (blocks: []Markdown_Block, more: bool) {
	into := Read_Into{allocator = context.temp_allocator}
	more = zgx_markdown_parser_step(rawptr(p), uint(max(budget, 0)), i64(first - 1), read_into, &into, nil)
	return markdown_read(into.text, allocator), more
}
release_markdown_parser :: proc(p: Markdown_Parser) {zgx_markdown_parser_free(rawptr(p))}

@(private)
markdown_read :: proc(text: string, allocator: runtime.Allocator) -> []Markdown_Block {
	value, err := json.parse_string(text, allocator = context.temp_allocator)
	if err != nil {return nil}
	return md_blocks(value, allocator)
}
@(private)
md_str :: proc(v: json.Value, allocator: runtime.Allocator) -> string {
	s, _ := v.(json.String)
	return strings.clone(s, allocator) if len(s) > 0 else ""
}
@(private)
md_int :: proc(v: json.Value) -> int {
	#partial switch n in v {
	case json.Integer:
		return int(n)
	case json.Float:
		return int(n)
	}
	return 0
}
@(private)
md_bool :: proc(v: json.Value) -> bool {b, _ := v.(json.Boolean); return b}
@(private)
md_runs :: proc(v: json.Value, allocator: runtime.Allocator) -> []Markdown_Run {
	list, _ := v.(json.Array)
	out := make([]Markdown_Run, len(list), allocator)
	for item, i in list {
		o, _ := item.(json.Object)
		out[i] = {
			text   = md_str(o["x"], allocator),
			bold   = md_bool(o["b"]),
			italic = md_bool(o["i"]),
			code   = md_bool(o["c"]),
			strike = md_bool(o["s"]),
			link   = md_str(o["a"], allocator),
			file   = md_str(o["f"], allocator),
			img    = md_str(o["img"], allocator),
		}
	}
	return out
}
@(private)
md_blocks :: proc(v: json.Value, allocator: runtime.Allocator) -> []Markdown_Block {
	list, _ := v.(json.Array)
	out := make([dynamic]Markdown_Block, 0, len(list), allocator)
	for item in list {
		o, _ := item.(json.Object)
		b: Markdown_Block
		t, _ := o["t"].(json.String)
		switch t {
		case "p":
			b.kind, b.runs, b.tight = .Paragraph, md_runs(o["s"], allocator), md_bool(o["tight"])
		case "h":
			b.kind, b.runs, b.level = .Heading, md_runs(o["s"], allocator), md_int(o["l"])
		case "code":
			b.kind, b.lang, b.text = .Code, md_str(o["lang"], allocator), md_str(o["text"], allocator)
		case "ul", "ol":
			b.kind = .Bullets if t == "ul" else .Numbered
			b.start = md_int(o["start"])
			items, _ := o["items"].(json.Array)
			b.items = make([][]Markdown_Block, len(items), allocator)
			for it, i in items {b.items[i] = md_blocks(it, allocator)}
		case "quote":
			b.kind, b.blocks = .Quote, md_blocks(o["b"], allocator)
		case "hr":
			b.kind = .Rule
		case "table":
			b.kind = .Table
			head, _ := o["head"].(json.Array)
			b.head = make([][]Markdown_Run, len(head), allocator)
			for cell, i in head {b.head[i] = md_runs(cell, allocator)}
			rows, _ := o["rows"].(json.Array)
			b.rows = make([][][]Markdown_Run, len(rows), allocator)
			for row, i in rows {
				cells, _ := row.(json.Array)
				b.rows[i] = make([][]Markdown_Run, len(cells), allocator)
				for cell, j in cells {b.rows[i][j] = md_runs(cell, allocator)}
			}
			align, _ := o["align"].(json.Array)
			b.align = make([]string, len(align), allocator)
			for a, i in align {b.align[i] = md_str(a, allocator)}
		case "img":
			b.kind, b.src, b.alt = .Image, md_str(o["src"], allocator), md_str(o["alt"], allocator)
		case "pending":
			b.kind, b.hint, b.lines = .Pending, md_str(o["hint"], allocator), md_int(o["lines"])
			b.from, b.to = md_int(o["from"]), md_int(o["to"])
		case:
			continue
		}
		append(&out, b)
	}
	return out[:]
}
