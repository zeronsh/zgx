// Containers past column, row and div (`ui.overlay`, `ui.grid`, `ui.scroll`,
// `ui.scroll_x`, `ui.split`), and what shows its children as state changes
// (`ui.show`, `ui.switch_view`, `ui.each`).
//
// This area's numbers are `generated_containers.odin`'s, its views
// `zgx_script::native::areas::containers`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/containers.txt`'s.
//
//	open := ui.state(false)
//	ui.scroll({ui.h(240), ui.follow(),
//		ui.show(open, details, summary),
//		ui.each({count = rows, row = message_row}),
//	})
package zgx

import "base:runtime"
import "core:fmt"
import "core:slice"
import "core:strings"

// The `containers` area works once enabled: the first of its procs an app uses
// enables it, so an app that uses none doesn't link it (zgx_area_containers).
@(private)
containers_on: bool
@(private)
in_containers :: #force_inline proc "contextless" (n: u16) -> u16 {
	if !containers_on {
		containers_on = true
		zgx_area_containers()
	}
	return n
}

// Children stacked in one box, each aligned on its own.
overlay :: proc(args: []Arg) -> Node {return node(in_containers(KIND_OVERLAY), args)}

// `ui.grid({…})`: a div laid out as a grid (`ui.cols`, `ui.rows`, `ui.gap`);
// `ui.grid()` alone is the style.
grid :: proc {
	grid_style,
	grid_view,
}
grid_view :: proc(args: []Arg) -> Node {return node(in_containers(KIND_GRID), args)}

// `ui.scroll({…})`: its children scrolled down (`ui.scroll_x`: across),
// where `ui.offset` says (a state made if not given); `ui.scroll()` alone,
// a position state for one (or a list).
scroll :: proc {
	scroll_state,
	scroll_view,
}
scroll_view :: proc(args: []Arg) -> Node {return scrolled(in_containers(KIND_SCROLL), args)}
scroll_x :: proc(args: []Arg) -> Node {return scrolled(in_containers(KIND_SCROLL_X), args)}

@(private)
scrolled :: proc(kind: u16, args: []Arg) -> Node {
	for arg in args {
		if p, ok := arg.(Prop); ok && p.prop == in_containers(EXTRA_SCROLL_OFFSET) {return node(kind, args)}
	}
	own := [1]Raw_Prop{{prop = in_containers(EXTRA_SCROLL_OFFSET), tag = TAG_STATE_F32, a = u64(uintptr(scroll_state()))}}
	return node(kind, args, own[:])
}

// Where a scroll view is scrolled to, both ways: `ui.offset(ui.scroll())`.
offset :: proc(s: Scroll) -> Prop {return {prop = in_containers(EXTRA_SCROLL_OFFSET), tag = TAG_STATE_F32, a = u64(uintptr(s))}}
// Kept at its end as its content grows, until scrolled away (a log, a chat).
follow :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SCROLL_FOLLOW), on)}
// A wheel over it stays with it, never moving what holds it
// (`overscroll = "contain"`).
overscroll_contain :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SCROLL_CONTAIN), on)}
// A mouse wheel moves a horizontal one.
wheel_across :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SCROLL_WHEEL_ACROSS), on)}
// It comes to rest on whole pages.
paging :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SCROLL_PAGING), on)}
// An interactive scrollbar over its edge.
scrollbar :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SCROLL_BAR), on)}
// Kept clear as what it holds scrolls into view: points on every side, a
// number state followed (a composer growing), or what `f` gives
// (`ui.scroll_padding_sides`, or points), asked again as the states it
// reads change.
scroll_padding :: proc {
	scroll_padding_points,
	scroll_padding_state,
	scroll_padding_followed,
}
scroll_padding_points :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SCROLL_PADDING), points)}
scroll_padding_state :: proc(points: Num) -> Prop {
	return {prop = in_containers(EXTRA_SCROLL_PADDING), tag = TAG_STATE_NUM, a = u64(uintptr(points))}
}
scroll_padding_followed :: proc(f: Style_Fn, data: rawptr = nil) -> Prop {
	return {prop = in_containers(EXTRA_SCROLL_PADDING), tag = TAG_FN, a = u64(uintptr(rawptr(call_follow))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
// Kept clear by side (a title bar's height at the top, a composer's at the
// bottom): `ui.scroll_padding_sides(top = 44, bottom = 80)`.
scroll_padding_sides :: proc(top: f32 = 0, right: f32 = 0, bottom: f32 = 0, left: f32 = 0) -> Prop {
	return {
		prop = in_containers(EXTRA_SCROLL_PADDING),
		tag = TAG_CORNERS,
		a = u64(transmute(u32)top) | u64(transmute(u32)right) << 32,
		b = u64(transmute(u32)bottom) | u64(transmute(u32)left) << 32,
	}
}

// A vertical scrollbar drawn apart from its scroll view: place it over the
// view's right edge, after what it shouldn't cover (a frosted bar the view
// scrolls under), as tall as the view. `offset` is the view's (`ui.offset`),
// `extent` its content's height, a number or a number state followed.
scrollbar_view :: proc(offset: Scroll, extent: union {
		f32,
		Num,
	}, args: []Arg = nil) -> Node {
	own: [2]Raw_Prop
	own[0] = {prop = in_containers(EXTRA_SCROLL_OFFSET), tag = TAG_STATE_F32, a = u64(uintptr(offset))}
	switch e in extent {
	case f32:
		own[1] = {prop = in_containers(EXTRA_SCROLLBAR_EXTENT), tag = TAG_NUM, a = transmute(u64)f64(e)}
	case Num:
		own[1] = {prop = in_containers(EXTRA_SCROLLBAR_EXTENT), tag = TAG_STATE_NUM, a = u64(uintptr(e))}
	}
	return node(in_containers(KIND_SCROLLBAR), args, own[:])
}

// Laid out as its last child would be in its place, as CSS's `display:
// contents`: the child's size and flex are its, and it fills this box; of
// its own styles only margins, paint and clipping apply. `false`: a box of
// its own again.
contents :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_CONTENTS), on)}

// `child` kept to this box, which fills its parent: drawn and hit inside
// it, and the modals, layers and popovers it opens mounted in it, cut to it
// too (a preview pane's app).
confined :: proc(child: Node) -> Node {return node(in_containers(KIND_CONFINED), {child})}

// `child`, moved with its nodes and state rather than made again when a
// build takes it out and mounts `key` elsewhere before the next frame (a
// wrapper coming or going around it, a panel moving to another column); a
// key not mounted again by then goes as any removal does. One mount per key
// at a time.
portable :: proc(key: string, child: Node) -> Node {
	own := [1]Raw_Prop{string_prop(in_containers(EXTRA_PORTABLE_KEY), key)}
	return node(in_containers(KIND_PORTABLE), {child}, own[:])
}

// A virtual list's rows built ahead of each edge of its view in spare time,
// in viewports (1 unless set; 0: what shows and its overscan alone).
list_ahead :: proc(viewports: f32) -> Prop {return area_num(in_containers(EXTRA_LIST_AHEAD), viewports)}
// A virtual list that doesn't scroll itself but with the scroll view
// around it (a panel scrolling whole, its sections lists): as tall as all
// its rows, building those the view shows (Luau's `virtualize =
// "ancestor"`).
virtualize_in_ancestor :: proc() -> Prop {return area_flag(in_containers(EXTRA_VIRTUALIZE_ANCESTOR), true)}

// Its descendants' `when_container` styles read its size, as CSS's
// `container-type` (Luau's `container = true`).
container :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_CONTAINER), on)}
// A container query's bounds, in points of the container's content box:
// each unset is no bound.
Query :: struct {
	min_w, max_w, min_h, max_h: Maybe(f32),
}
// Styles while the nearest container above (`ui.container()`) is within
// `q`, as a CSS `@container` rule (Luau's `queries`): they follow its size
// as layout changes it, in the frame it changes, with no Odin run. Several
// apply in order, the last that holds winning; interaction styles go over
// them. Without a container it never holds.
//
//	ui.div({ui.container(), ui.row({ui.flex_col(), ui.when_container({min_w = 600}, {ui.flex_row()}), a, b})})
when_container :: proc(q: Query, args: []Arg) -> Group {
	b := builder()
	start := u32(len(b.staged))
	bound :: proc(v: Maybe(f32), set: u32, word: ^u32) -> u64 {
		f, ok := v.?
		if !ok {return 0}
		word^ |= set
		return u64(transmute(u32)f)
	}
	query := Raw_Prop{prop = in_containers(EXTRA_QUERY)}
	query.a = bound(q.min_w, 1, &query.word) | bound(q.max_w, 2, &query.word) << 32
	query.b = bound(q.min_h, 4, &query.word) | bound(q.max_h, 8, &query.word) << 32
	append(&b.staged, query)
	for arg in args {
		#partial switch v in arg {
		case Prop:
			p := Raw_Prop(v)
			p.slot = SLOT_QUERY
			append(&b.staged, p)
		}
	}
	return {start, u32(len(b.staged)) - start}
}

// A scrollbar's own look and timing (Luau's `scrollbar = {…}`), each
// over the platform's where set: an app's floating rail, say, thin, its
// ends clear of a card's corners. Made once (`make_scrollbar_style`), given
// to scroll views, lists and text areas by `scrollbar_style`.
Scrollbar_Style :: struct {
	// false: over zgx's own look on every platform, the same bar wherever
	// the app runs.
	platform:                                                       Maybe(bool),
	// The thumb across, and under the pointer or dragged; the strip taking
	// the pointer, and the thumb from the view's edge; how far its track
	// stops short of each end; how far its drawing is inset; the shortest.
	thickness, active_thickness, strip, side, ends, inset, min_thumb: Maybe(f32),
	// How long it stays once the view stops scrolling, how long it fades
	// (ms), whether it fades in too, and on which curve.
	linger_ms, fade_ms:                                             Maybe(f64),
	fade_in:                                                        Maybe(bool),
	ease:                                                           Scrollbar_Ease,
	// How long its track is from the view's start, followed (a transcript's
	// rail stopping above a composer).
	track:                                                          Num,
	// Shown while this holds (what can't be seen to scroll until tried).
	hint:                                                           Bool,
	// Under the pointer, the theme's active thumb; whether its track is
	// drawn; a press beside the thumb brings its middle there (not a page);
	// let go, it lingers from the last scroll; a press focuses it; an
	// overlay even where scrollbars always show; assistive technology has it.
	active_color, track_fill, press_jumps, linger_from_scroll, focusable, always_overlay, accessible: Maybe(bool),
}
Scrollbar_Ease :: enum u8 {
	Platform,
	Linear,
	Out_Quad,
	Out_Cubic,
}
// A scrollbar style, made once: given by `scrollbar_style`, let go of with
// `release_scrollbar_style` once no tree being made uses it.
Scrollbar :: distinct rawptr

@(private)
Raw_Scrollbar_Style :: struct {
	platform:                                                                 i8,
	thickness, active_thickness, strip, side, ends, inset, min_thumb:           f32,
	linger, fade:                                                             f64,
	fade_in:                                                                  i8,
	ease:                                                                     u8,
	track, hint:                                                              rawptr,
	active_color, track_fill, press_jumps, linger_from_scroll, focusable, always_overlay, accessible: i8,
}

make_scrollbar_style :: proc(s: Scrollbar_Style) -> Scrollbar {
	yes :: proc(v: Maybe(bool)) -> i8 {
		b, ok := v.?
		return -1 if !ok else i8(b)
	}
	length :: proc(v: Maybe(f32)) -> f32 {
		f, ok := v.?
		return f if ok else transmute(f32)u32(0x7fc00000)
	}
	ms :: proc(v: Maybe(f64)) -> f64 {
		f, ok := v.?
		return f if ok else -1
	}
	raw := Raw_Scrollbar_Style {
		platform           = yes(s.platform),
		thickness          = length(s.thickness),
		active_thickness   = length(s.active_thickness),
		strip              = length(s.strip),
		side               = length(s.side),
		ends               = length(s.ends),
		inset              = length(s.inset),
		min_thumb          = length(s.min_thumb),
		linger             = ms(s.linger_ms),
		fade               = ms(s.fade_ms),
		fade_in            = yes(s.fade_in),
		ease               = u8(s.ease),
		track              = rawptr(s.track),
		hint               = rawptr(s.hint),
		active_color       = yes(s.active_color),
		track_fill         = yes(s.track_fill),
		press_jumps        = yes(s.press_jumps),
		linger_from_scroll = yes(s.linger_from_scroll),
		focusable          = yes(s.focusable),
		always_overlay     = yes(s.always_overlay),
		accessible         = yes(s.accessible),
	}
	return Scrollbar(zgx_scrollbar_style_new(&raw))
}
release_scrollbar_style :: proc(s: Scrollbar) {zgx_scrollbar_style_release(rawptr(s))}
// Its scrollbar shown, drawn and timed as `s` says: a scroll view's, a
// list's or a text area's.
scrollbar_style :: proc(s: Scrollbar) -> Prop {return {prop = in_containers(EXTRA_SCROLLBAR_STYLE), a = u64(uintptr(rawptr(s)))}}

// A subtree's theme (Luau's `theme`): an element and what it holds take
// another theme, or some tokens of their own, as a preview of a theme or a
// card in the accent of its team. Made once (`make_theme`); let go of once
// no tree being built names it (an element keeps its own).
//
//	inverted := ui.make_theme("zgx-dark")
//	team := ui.make_theme(tokens = {{ui.token("accent"), "#e5484d"}})
//	ui.column({ui.theme(team), ui.button({ui.button_variant(.Primary), "Join"})})
Theme :: distinct rawptr
@(private)
Raw_Theme_Token :: struct {
	token: u32,
	expr:  [^]u8,
	len:   uint,
}
Theme_Token :: struct {
	token: Token,
	// A theme expression: `"#e5484d"`, `"{surface.raised}"`.
	expr:  string,
}
// The theme named `name` (none, the window's, if empty) with `tokens` given
// these values over it; `fixed_text_size` keeps its font sizes whatever the
// system's text size (a terminal's grid). Nil if a token's expression is no
// value of it.
make_theme :: proc(name := "", tokens: []Theme_Token = nil, fixed_text_size := false) -> Theme {
	raw := make([]Raw_Theme_Token, len(tokens), context.temp_allocator)
	for t, i in tokens {raw[i] = {t.token.id, raw_data(t.expr), uint(len(t.expr))}}
	return Theme(zgx_theme_new(raw_data(name), uint(len(name)), raw_data(raw), uint(len(raw)), fixed_text_size))
}
release_theme :: proc(t: Theme) {zgx_theme_release(rawptr(t))}
// Its subtree's theme, itself included: `t`, or the one `pick` returns,
// asked again as a state it reads changes (nil: the window's).
//
//	ui.column({ui.theme(proc() -> ui.Theme {return dark if ui.get(night) else nil}), …})
theme :: proc {
	theme_fixed,
	theme_picked,
}
theme_fixed :: proc(t: Theme) -> Prop {return {prop = in_containers(EXTRA_THEME), a = u64(uintptr(rawptr(t)))}}
theme_picked :: proc(pick: proc() -> Theme) -> Prop {
	return {prop = in_containers(EXTRA_THEME), tag = TAG_FN, a = u64(uintptr(rawptr(call_theme))), b = u64(uintptr(rawptr(pick)))}
}
@(private)
call_theme :: proc "c" (data, _: rawptr) -> rawptr {
	context = handler_context
	return rawptr((cast(proc() -> Theme)data)())
}

// Resizable panes, its first two children: the divider drags (no Odin
// runs), takes the arrow keys focused, and resets on a double click.
//
//	width := ui.scroll(240)
//	ui.split({ui.size(width), ui.split_min(160), sidebar(), content()})
split :: proc(args: []Arg) -> Node {return node(in_containers(KIND_SPLIT), args)}
// `ui.size(width)`: the sized pane's size, both ways; `ui.size(40, 24)`
// (or `ui.size(40)`, both) the style, a box's width and height at once.
size :: proc {
	split_size,
	size_style_num,
	size_style_pair,
}
@(private)
split_size :: proc(s: Scroll) -> Prop {return {prop = in_containers(EXTRA_SPLIT_SIZE), tag = TAG_STATE_F32, a = u64(uintptr(s))}}
// One pane over the other (a divider across).
vertical :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SPLIT_VERTICAL), on)}
// The size is the second pane's (an inspector at the right).
second :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SPLIT_SECOND), on)}
split_min :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SPLIT_MIN), points)}
split_max :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SPLIT_MAX), points)}
// The other pane's smallest size: the divider stops short of it.
min_rest :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SPLIT_MIN_REST), points)}

// `then`'s elements while `cond` is true, else `otherwise`'s (or nothing),
// each made as it shows: a branch never shown is never made. Each builds
// with `context.user_ptr` set to `data`, if given.
show :: proc(cond: Bool, then: proc() -> Node, otherwise: proc() -> Node = nil, data: rawptr = nil) -> Node {
	own: [3]Raw_Prop
	own[0] = {prop = in_containers(EXTRA_SHOW_WHEN), tag = TAG_STATE_BOOL, a = u64(uintptr(cond))}
	own[1] = {prop = in_containers(EXTRA_SHOW_THEN), tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(then))), c = u64(uintptr(data))}
	n := 2
	if otherwise != nil {
		own[2] = {prop = in_containers(EXTRA_SHOW_OTHERWISE), tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(otherwise))), c = u64(uintptr(data))}
		n = 3
	}
	return node(in_containers(KIND_SHOW), nil, own[:n])
}

// What `case` makes of `value`'s value, made again as it changes (Luau's
// `ui.switch`; `switch` is Odin's keyword): a whole-number state, a text
// state (the case given its text, lent for the call) or a boolean state.
//
//	ui.switch_view(tab, proc(tab: int) -> ui.Node {
//		switch Tab(tab) {
//		case .Inbox: return inbox()
//		case .Sent:  return sent()
//		}
//		return ui.div({})
//	})
//
// `keep_focus`: focus in a branch it replaces is found again in the next
// (a focusable element of the same role and name, else the one in its
// place); with `hold`, where `take_focus` took it rather than as it
// switches (an interface built again).
switch_view :: proc {
	switch_view_int,
	switch_view_str,
	switch_view_bool,
}
switch_view_int :: proc(value: Int, case_of: proc(value: int) -> Node, keep_focus := false, hold: Focus_Hold = nil, data: rawptr = nil) -> Node {
	return switch_on({prop = in_containers(EXTRA_SWITCH_VALUE), tag = TAG_STATE_INT, a = u64(uintptr(value))}, rawptr(call_case), rawptr(case_of), keep_focus, hold, data)
}
switch_view_str :: proc(value: Str, case_of: proc(value: string) -> Node, keep_focus := false, hold: Focus_Hold = nil, data: rawptr = nil) -> Node {
	return switch_on({prop = in_containers(EXTRA_SWITCH_VALUE), tag = TAG_STATE_STR, a = u64(uintptr(value))}, rawptr(call_case_str), rawptr(case_of), keep_focus, hold, data)
}
switch_view_bool :: proc(value: Bool, case_of: proc(value: bool) -> Node, keep_focus := false, hold: Focus_Hold = nil, data: rawptr = nil) -> Node {
	return switch_on({prop = in_containers(EXTRA_SWITCH_VALUE), tag = TAG_STATE_BOOL, a = u64(uintptr(value))}, rawptr(call_case_bool), rawptr(case_of), keep_focus, hold, data)
}
@(private)
switch_on :: proc(value: Raw_Prop, call: rawptr, case_of: rawptr, keep_focus: bool, hold: Focus_Hold, data: rawptr) -> Node {
	own := [3]Raw_Prop {
		value,
		{prop = in_containers(EXTRA_SWITCH_CASE), tag = TAG_FN, a = u64(uintptr(rawptr(call))), b = u64(uintptr(case_of)), c = u64(uintptr(data))},
		{},
	}
	if hold != nil {
		own[2] = {prop = in_containers(EXTRA_SWITCH_KEEP_FOCUS), a = u64(uintptr(rawptr(hold)))}
	} else if keep_focus {
		own[2] = Raw_Prop(area_flag(in_containers(EXTRA_SWITCH_KEEP_FOCUS), true))
	} else {
		return node(in_containers(KIND_SWITCH), nil, own[:2])
	}
	return node(in_containers(KIND_SWITCH), nil, own[:])
}

// Where focus is in a `switch_view`'s branch, taken before it switches:
// `take_focus` before running what may move focus, then switch.
Focus_Hold :: distinct rawptr
focus_hold :: proc() -> Focus_Hold {return Focus_Hold(zgx_focus_hold_new())}
take_focus :: proc(h: Focus_Hold) {zgx_focus_hold_take(rawptr(h))}
// Forget what was taken (the switch doesn't come).
forget_focus :: proc(h: Focus_Hold) {zgx_focus_hold_forget(rawptr(h))}
free_focus_hold :: proc(h: Focus_Hold) {zgx_focus_hold_free(rawptr(h))}

// A row for each of `count`'s items, every one made (`ui.list` makes only
// those in view): by place, or by `key` (a row keeping its elements as its
// item moves, `Row.at` its place).
Each :: struct {
	count: union {
		int,
		Int,
	},
	row:   proc(r: Row) -> Node,
	key:   proc(r: Row) -> u64,
	data:  rawptr,
	// A row per word, keyed by it (`Row.key`), in place of `count` and
	// `key`.
	items:       Items,
	// Motion (keyed rows: `key` or `items`; each_motion.odin): rows that
	// stay slide to where a change puts them (`animate`, over `move_ms`
	// with `move_ease`, a spring by default); new rows play `enter`, rows
	// whose items went leave the flow where they stood and play `exit`
	// (anime's properties, timed by `opts`) before they unmount;
	// `initial` has the first rows enter too.
	animate:     bool,
	move_ms:     f32,
	move_ease:   string,
	enter, exit: []Anime_Prop,
	opts:        Animate,
	initial:     bool,
	// Rows the person drags into a new order, or moves with Alt+Up and
	// Alt+Down: `reorder(from, to, data)` moves the items (places from 0,
	// `to` where the row ends up). A keyboard move is heard as "Moved
	// Inbox to position 2 of 5", the row named by `item_label` (its key
	// without).
	reorder:     proc(from, to: int, data: rawptr),
	item_label:  proc(r: Row) -> string,
}
// `args` style the box the rows lay out in and name it (`id`, a class:
// what `filter_items` targets).
each :: proc(e: Each, args: []Arg = nil) -> Node {
	if moves(e) {return each_motion(e, args)}
	return each_with(e, args)
}
@(private)
each_with :: proc(e: Each, args: []Arg) -> Node {
	own: [3]Raw_Prop
	switch c in e.count {
	case int:
		own[0] = {prop = in_containers(EXTRA_EACH_COUNT), tag = TAG_NUM, a = transmute(u64)f64(c)}
	case Int:
		own[0] = {prop = in_containers(EXTRA_EACH_COUNT), tag = TAG_STATE_INT, a = u64(uintptr(c))}
	}
	row, data := u64(uintptr(rawptr(e.row))), u64(uintptr(e.data))
	if e.items != nil {
		own[0] = {prop = in_containers(EXTRA_EACH_LIST), a = u64(uintptr(e.items))}
		own[1] = {prop = in_containers(EXTRA_EACH_KEYED_ROW), tag = TAG_FN, a = u64(uintptr(rawptr(call_keyed_row))), b = row, c = data}
		return node(in_containers(KIND_EACH), args, own[:2])
	}
	if e.key != nil {
		own[1] = {prop = in_containers(EXTRA_EACH_KEYS), tag = TAG_FN, a = u64(uintptr(rawptr(call_keys))), b = u64(uintptr(rawptr(e.key))), c = data}
		own[2] = {prop = in_containers(EXTRA_EACH_KEYED_ROW), tag = TAG_FN, a = u64(uintptr(rawptr(call_keyed_row))), b = row, c = data}
		return node(in_containers(KIND_EACH), args, own[:])
	}
	own[1] = {prop = in_containers(EXTRA_EACH_ROW), tag = TAG_FN, a = u64(uintptr(rawptr(call_row))), b = row, c = data}
	return node(in_containers(KIND_EACH), args, own[:2])
}

@(private)
area_flag :: #force_inline proc(prop: u16, on: bool) -> Prop {return {prop = prop, tag = TAG_BOOL, word = u32(on)}}
@(private)
area_num :: #force_inline proc(prop: u16, v: f32) -> Prop {return {prop = prop, tag = TAG_NUM, a = transmute(u64)f64(v)}}

// A branch's tree, written as a row's is.
@(private)
call_branch :: proc "c" (data: rawptr, user: rawptr, _: u64, out: ^Raw_Tree) {
	context = handler_context
	// (A block would scope it: `context` set in one lasts to its end.)
	context.user_ptr = user if user != nil else context.user_ptr
	row_tree(proc(r: Row) -> Node {return (cast(proc() -> Node)r.data)()}, {data = data}, out)
}
@(private)
call_case :: proc "c" (data: rawptr, user: rawptr, value: u64, out: ^Raw_Tree) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	row_tree(proc(r: Row) -> Node {return (cast(proc(value: int) -> Node)r.data)(r.index)}, {index = int(i64(value)), data = data}, out)
}
@(private)
call_case_bool :: proc "c" (data: rawptr, user: rawptr, value: u64, out: ^Raw_Tree) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	row_tree(proc(r: Row) -> Node {return (cast(proc(value: bool) -> Node)r.data)(r.index != 0)}, {index = int(value), data = data}, out)
}
// A text switch's case and its value, for the row it builds.
@(private)
Case_Str :: struct {
	f:    proc(value: string) -> Node,
	text: string,
}
@(private)
call_case_str :: proc "c" (data: rawptr, user: rawptr, value: ^Raw_Str, out: ^Raw_Tree) {
	context = handler_context
	context.user_ptr = user if user != nil else context.user_ptr
	lent := value^
	c := Case_Str{cast(proc(value: string) -> Node)data, string(lent.at[:lent.len])}
	row_tree(proc(r: Row) -> Node {c := cast(^Case_Str)r.data; return c.f(c.text)}, {data = &c}, out)
}

// What `content` makes of `value`, entering and leaving as it changes
// (Luau's `ui.presence`): the new content plays `enter` as it mounts, the
// last plays `exit` over it and goes once that ends, both as `opts` says
// (anime's properties: `{{"opacity", ui.Tween{from = 0, to = 1}}}`). With
// `wait`, the new content mounts once the last has left; with `initial`,
// the first content enters too. `args` size the box its content fills
// (`ui.w`, `ui.grow`, `ui.absolute`…).
Presence :: struct {
	// An Int's value is made by `content`, a Str's by `text_content`: ""
	// shows nothing, as Luau's nil (a form's error until there is one).
	value:        union {
		Int,
		Str,
	},
	content:      proc(value: int) -> Node,
	text_content: proc(value: string) -> Node,
	enter, exit:  []Anime_Prop,
	opts:         Animate,
	wait:         bool,
	initial:      bool,
	// `context.user_ptr` while its content is made: which one, of several
	// sharing a proc.
	data:         rawptr,
}
// A presence's value, read: a Str's cloned for as long as it shows.
@(private)
Presence_Value :: union {
	int,
	string,
}
@(private)
presence_value :: proc(v: union {
		Int,
		Str,
	}) -> Presence_Value {
	switch s in v {
	case Int:
		return get(s)
	case Str:
		return get_str(s)
	}
	return nil
}
@(private)
presence_shows :: proc(v: Presence_Value) -> bool {
	text, is_text := v.(string)
	return v != nil && (!is_text || text != "")
}
@(private)
presence_keep :: proc(v: Presence_Value) -> Presence_Value {
	if text, ok := v.(string); ok {return strings.clone(text)}
	return v
}
@(private)
presence_drop :: proc(v: Presence_Value) {
	if text, ok := v.(string); ok {delete(text)}
}
presence :: proc(p: Presence, args: []Arg = nil) -> Node {
	s := new(Presence_State)
	s.p = p
	s.p.enter = slice.clone(p.enter)
	s.p.exit = slice.clone(p.exit)
	s.count = state(0)
	// Its first content now; each change after through the effect.
	if first := presence_value(p.value); presence_shows(first) {
		append(&s.entries, Presence_Entry{key = next_presence_key(), value = presence_keep(first)})
		set(s.count, 1)
		if p.initial {presence_enter(s)}
	}
	s.watch = effect(proc(s: ^Presence_State) {
		v := presence_value(s.p.value)
		if !s.started {
			s.started = true
			return
		}
		untracked_presence_change(s, v)
	}, s)
	own := make([]Arg, len(args) + 2, context.temp_allocator)
	copy(own, args)
	own[len(args)] = on_cleanup(proc(data: rawptr) {
			s := cast(^Presence_State)data
			release_effect(s.watch)
			if s.enter_timer != nil {stop(s.enter_timer)}
			gone := make([dynamic]Animation, context.temp_allocator)
			for a, owner in presence_leaving {
				if owner == s {append(&gone, a)}
			}
			for a in gone {delete_key(&presence_leaving, a)}
			for e in s.entries {presence_drop(e.value)}
			if v, ok := s.waiting.?; ok {presence_drop(v)}
			delete(s.p.enter)
			delete(s.p.exit)
			delete(s.entries)
			free(s)
		}, s)
	own[len(args) + 1] = each({count = s.count, data = s, key = proc(r: Row) -> u64 {
			return (cast(^Presence_State)r.data).entries[r.index].key
		}, row = proc(r: Row) -> Node {
			s := cast(^Presence_State)r.data
			e := s.entries[r.index]
			context.user_ptr = s.p.data if s.p.data != nil else context.user_ptr
			switch v in e.value {
			case int:
				return column({id(presence_id(e.key)), s.p.content(v)})
			case string:
				return column({id(presence_id(e.key)), s.p.text_content(v)})
			}
			return column({id(presence_id(e.key))})
		}})
	return overlay(own)
}

@(private)
Presence_Entry :: struct {
	key:     u64,
	value:   Presence_Value,
	leaving: bool,
}
@(private)
Presence_State :: struct {
	p:        Presence,
	entries:  [dynamic]Presence_Entry,
	count:    Int,
	watch:    Effect,
	started:  bool,
	// With `wait`: the value to show once what leaves has gone (kept).
	waiting:  Maybe(Presence_Value),
	// The entry to play `enter` on once it has mounted, and the timer
	// that does (stopped by the next, or as it goes: fired or not).
	entering:    u64,
	enter_timer: Timer,
}
@(private, thread_local)
presence_keys: u64
@(private)
next_presence_key :: proc() -> u64 {presence_keys += 1; return presence_keys}
@(private)
presence_id :: proc(key: u64) -> string {return fmt.tprintf("zgx-presence-%d", key)}
@(private, thread_local)
presence_leaving: map[Animation]^Presence_State

@(private)
untracked_presence_change :: proc(s: ^Presence_State, v: Presence_Value) {
	leaving := false
	for &e in s.entries {
		if e.leaving {
			leaving = true
			continue
		}
		e.leaving, leaving = true, true
		a := animate(fmt.tprintf("#%s", presence_id(e.key)), s.p.exit, s.p.opts)
		on_heap(&presence_leaving)
		presence_leaving[a] = s
		animation_then(a, proc(a: Animation) {
			s, ok := presence_leaving[a]
			if !ok {return}
			delete_key(&presence_leaving, a)
			release_animation(a)
			presence_gone(s)
		})
	}
	if s.p.wait && leaving {
		if was, ok := s.waiting.?; ok {presence_drop(was)}
		s.waiting = presence_keep(v)
		return
	}
	presence_add(s, presence_keep(v))
}

// Takes out what has left (each exit ended), then adds what waited.
@(private)
presence_gone :: proc(s: ^Presence_State) {
	// Exits end in the order they began: the first leaving entry is done.
	for e, i in s.entries {
		if e.leaving {
			presence_drop(e.value)
			ordered_remove(&s.entries, i)
			break
		}
	}
	set(s.count, len(s.entries))
	if v, ok := s.waiting.?; ok && !slice.any_of_proc(s.entries[:], proc(e: Presence_Entry) -> bool {return e.leaving}) {
		s.waiting = nil
		presence_add(s, v)
	}
}

@(private)
presence_add :: proc(s: ^Presence_State, v: Presence_Value) {
	// Nothing ("") enters nothing: what showed has left.
	if !presence_shows(v) {
		presence_drop(v)
		return
	}
	append(&s.entries, Presence_Entry{key = next_presence_key(), value = v})
	set(s.count, len(s.entries))
	presence_enter(s)
}

// Plays `enter` on the last entry once it has mounted: before the next frame.
@(private)
presence_enter :: proc(s: ^Presence_State) {
	if len(s.p.enter) == 0 {return}
	s.entering = s.entries[len(s.entries) - 1].key
	if s.enter_timer != nil {stop(s.enter_timer)}
	s.enter_timer = after(0, proc(s: ^Presence_State) {
		release_animation(animate(fmt.tprintf("#%s", presence_id(s.entering)), s.p.enter, s.p.opts))
	}, s)
}

// Themes, read, registered and followed (`set_theme`, `load_theme` and
// `declare` are zgx.odin's).

// Switches to `name` unless the app chose a theme: a default a reload
// keeps (Luau's `ui.theme.default`).
default_theme :: proc(name: string) -> bool {
	return zgx_theme_default(current_runtime, raw_data(name), uint(len(name)))
}
// Registers the theme `json` holds (a theme file's JSON, or a VS Code
// colour theme's): its name, made with `allocator`, or why not.
register_theme :: proc(json: string, allocator := context.allocator) -> (name: string, ok: bool) {
	said: string
	ok = zgx_theme_register(current_runtime, raw_data(json), uint(len(json)), keep_why, &said, nil)
	return strings.clone(said, allocator), ok
}
// Every theme's name, made with `allocator`.
theme_names :: proc(allocator := context.allocator) -> []string {
	Names :: struct {
		out: [dynamic]string,
	}
	names := Names{out = make([dynamic]string, allocator)}
	zgx_theme_names(current_runtime, proc "c" (data, _: rawptr, at: [^]u8, n: uint) {
		context = handler_context
		names := (^Names)(data)
		append(&names.out, strings.clone(string(at[:n]), names.out.allocator))
	}, &names, nil)
	return names.out[:]
}
Theme_Kind :: enum u32 {
	Dark,
	Light,
	High_Contrast,
	High_Contrast_Light,
}
// The applied theme's name (made with `allocator`) and kind, followed: an
// effect or computed reading them runs again as the theme changes.
current_theme :: proc(allocator := context.temp_allocator) -> (name: string, kind: Theme_Kind) {
	said: string
	kind = Theme_Kind(zgx_theme_current(current_runtime, keep_why, &said, nil))
	return strings.clone(said, allocator), kind
}
// Switches between `dark` and `light` as the system's appearance changes;
// `follow_system_theme(nil)` stops.
follow_system_theme :: proc(themes: Maybe([2]string)) {
	pair, on := themes.?
	if !on {
		zgx_theme_follow_system(current_runtime, nil, 0, nil, 0)
		return
	}
	zgx_theme_follow_system(current_runtime, raw_data(pair[0]), uint(len(pair[0])), raw_data(pair[1]), uint(len(pair[1])))
}
// What a token holds in the applied theme: a colour, a number, a font's
// name or text (`string`), or shadows; nil where nothing sets it.
Token_Value :: union {
	Rgba,
	f64,
	string,
	[]Shadow,
}
// Token `t`'s value, followed; strings and shadows made with `allocator`.
token_value :: proc(t: Token, allocator := context.temp_allocator) -> Token_Value {
	Got :: struct {
		text:      string,
		shadows:   []Shadow,
		allocator: runtime.Allocator,
	}
	got := Got{allocator = allocator}
	color: u32
	number: f64
	kind := zgx_theme_get(current_runtime, t.id, &color, &number, proc "c" (data, _: rawptr, at: [^]u8, n: uint) {
		context = handler_context
		got := (^Got)(data)
		got.text = strings.clone(string(at[:n]), got.allocator)
	}, proc "c" (data, _: rawptr, at: [^]Shadow, n: uint) {
		context = handler_context
		got := (^Got)(data)
		got.shadows = slice.clone(at[:n], got.allocator)
	}, &got, nil)
	switch kind {
	case 1:
		return Rgba{color}
	case 2:
		return number
	case 3, 5:
		return got.text
	case 4:
		return got.shadows
	}
	return nil
}
