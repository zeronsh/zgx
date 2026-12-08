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
// Kept clear on every side as what it holds scrolls into view.
scroll_padding :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SCROLL_PADDING), points)}

// Resizable panes, its first two children: the divider drags (no Odin
// runs), takes the arrow keys focused, and resets on a double click.
//
//	width := ui.scroll(240)
//	ui.split({ui.size(width), ui.split_min(160), sidebar(), content()})
split :: proc(args: []Arg) -> Node {return node(in_containers(KIND_SPLIT), args)}
// The sized pane's size, both ways.
size :: proc(s: Scroll) -> Prop {return {prop = in_containers(EXTRA_SPLIT_SIZE), tag = TAG_STATE_F32, a = u64(uintptr(s))}}
// One pane over the other (a divider across).
vertical :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SPLIT_VERTICAL), on)}
// The size is the second pane's (an inspector at the right).
second :: proc(on := true) -> Prop {return area_flag(in_containers(EXTRA_SPLIT_SECOND), on)}
split_min :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SPLIT_MIN), points)}
split_max :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SPLIT_MAX), points)}
// The other pane's smallest size: the divider stops short of it.
min_rest :: proc(points: f32) -> Prop {return area_num(in_containers(EXTRA_SPLIT_MIN_REST), points)}

// `then`'s elements while `cond` is true, else `otherwise`'s (or nothing),
// each made as it shows: a branch never shown is never made.
show :: proc(cond: Bool, then: proc() -> Node, otherwise: proc() -> Node = nil) -> Node {
	own: [3]Raw_Prop
	own[0] = {prop = in_containers(EXTRA_SHOW_WHEN), tag = TAG_STATE_BOOL, a = u64(uintptr(cond))}
	own[1] = {prop = in_containers(EXTRA_SHOW_THEN), tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(then)))}
	n := 2
	if otherwise != nil {
		own[2] = {prop = in_containers(EXTRA_SHOW_OTHERWISE), tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(otherwise)))}
		n = 3
	}
	return node(in_containers(KIND_SHOW), nil, own[:n])
}

// What `case` makes of `value`'s value, made again as it changes (Luau's
// `ui.switch`; `switch` is Odin's keyword).
//
//	ui.switch_view(tab, proc(tab: int) -> ui.Node {
//		switch Tab(tab) {
//		case .Inbox: return inbox()
//		case .Sent:  return sent()
//		}
//		return ui.div({})
//	})
switch_view :: proc(value: Int, case_of: proc(value: int) -> Node) -> Node {
	own := [2]Raw_Prop {
		{prop = in_containers(EXTRA_SWITCH_VALUE), tag = TAG_STATE_INT, a = u64(uintptr(value))},
		{prop = in_containers(EXTRA_SWITCH_CASE), tag = TAG_FN, a = u64(uintptr(rawptr(call_case))), b = u64(uintptr(rawptr(case_of)))},
	}
	return node(in_containers(KIND_SWITCH), nil, own[:])
}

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
	items: Items,
}
each :: proc(e: Each) -> Node {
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
		return node(in_containers(KIND_EACH), nil, own[:2])
	}
	if e.key != nil {
		own[1] = {prop = in_containers(EXTRA_EACH_KEYS), tag = TAG_FN, a = u64(uintptr(rawptr(call_keys))), b = u64(uintptr(rawptr(e.key))), c = data}
		own[2] = {prop = in_containers(EXTRA_EACH_KEYED_ROW), tag = TAG_FN, a = u64(uintptr(rawptr(call_keyed_row))), b = row, c = data}
		return node(in_containers(KIND_EACH), nil, own[:])
	}
	own[1] = {prop = in_containers(EXTRA_EACH_ROW), tag = TAG_FN, a = u64(uintptr(rawptr(call_row))), b = row, c = data}
	return node(in_containers(KIND_EACH), nil, own[:2])
}

@(private)
area_flag :: #force_inline proc(prop: u16, on: bool) -> Prop {return {prop = prop, tag = TAG_BOOL, word = u32(on)}}
@(private)
area_num :: #force_inline proc(prop: u16, v: f32) -> Prop {return {prop = prop, tag = TAG_NUM, a = transmute(u64)f64(v)}}

// A branch's tree, written as a row's is.
@(private)
call_branch :: proc "c" (data: rawptr, _: rawptr, _: u64, out: ^Raw_Tree) {
	context = handler_context
	row_tree(proc(r: Row) -> Node {return (cast(proc() -> Node)r.data)()}, {data = data}, out)
}
@(private)
call_case :: proc "c" (data: rawptr, _: rawptr, value: u64, out: ^Raw_Tree) {
	context = handler_context
	row_tree(proc(r: Row) -> Node {return (cast(proc(value: int) -> Node)r.data)(r.index)}, {index = int(i64(value)), data = data}, out)
}
