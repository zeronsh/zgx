// Effects, batches, timers, the time and refs: Luau's `ui.effect`,
// `ui.batch`, `ui.every`, `ui.after`, `ui.now`, `ui.on_cleanup` and
// `ui.ref`, made as zgx-script makes a script's.
//
//	shown := ui.ref()
//	ui.input({ui.ref(shown)})
//	ui.button({ui.on_click(proc() {ui.focus(shown)}), "Edit"})
//	tick := ui.every(1000, proc() {ui.add(seconds, 1)})
//
// This area's numbers are `generated_reactive.odin`'s, its C functions
// `crates/zgx-c/src/reactive.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::reactive`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/reactive.txt`'s.
package zgx

import "base:runtime"
import "core:slice"

import "core:strings"

@(private)
Raw_Tick :: #type proc "c" (data: rawptr, user: rawptr) -> bool

// Effects: `f` now, then again each time a state it read changes, until
// `release_effect` (or the app ends). What it sets updates what shows it
// after it returns.
Effect :: distinct rawptr

effect_plain :: proc(f: proc()) -> Effect {
	return Effect(zgx_effect_new(current_runtime, call_plain, rawptr(f), nil))
}
effect_data :: proc(f: proc(data: ^$T), data: ^T) -> Effect {
	return Effect(zgx_effect_new(current_runtime, call_with, rawptr(f), data))
}
effect :: proc {
	effect_plain,
	effect_data,
}
release_effect :: proc(e: Effect) {zgx_effect_release(rawptr(e))}

// Calls `f`, what it sets updating what follows it once, after it returns.
batch_plain :: proc(f: proc()) {zgx_batch(current_runtime, call_plain, rawptr(f), nil)}
batch_data :: proc(f: proc(data: ^$T), data: ^T) {zgx_batch(current_runtime, call_with, rawptr(f), data)}
batch :: proc {
	batch_plain,
	batch_data,
}

// Timers, on zgx's clock: the app wakes only as one fires. They run on the
// tasks of the interface shown (one made before it shows starts as it
// does), until `stop`.
Timer :: distinct rawptr

@(private)
tick_plain :: proc "c" (data: rawptr, _: rawptr) -> bool {
	context = handler_context
	(cast(proc())data)()
	return true
}
@(private)
tick_while :: proc "c" (data: rawptr, _: rawptr) -> bool {
	context = handler_context
	return (cast(proc() -> bool)data)()
}
@(private)
tick_with :: proc "c" (data: rawptr, user: rawptr) -> bool {
	context = handler_context
	(cast(proc(_: rawptr))data)(user)
	return true
}

// `f` every `ms` milliseconds (no faster than each millisecond); one
// returning false stops.
every_plain :: proc(ms: f64, f: proc()) -> Timer {
	return Timer(zgx_timer_new(ms, true, tick_plain, rawptr(f), nil))
}
every_while :: proc(ms: f64, f: proc() -> bool) -> Timer {
	return Timer(zgx_timer_new(ms, true, tick_while, rawptr(f), nil))
}
every_data :: proc(ms: f64, f: proc(data: ^$T), data: ^T) -> Timer {
	return Timer(zgx_timer_new(ms, true, tick_with, rawptr(f), data))
}
every :: proc {
	every_plain,
	every_while,
	every_data,
}
// `f` once, after `ms` milliseconds (0: before the next frame).
after_plain :: proc(ms: f64, f: proc()) -> Timer {
	return Timer(zgx_timer_new(ms, false, tick_plain, rawptr(f), nil))
}
after_data :: proc(ms: f64, f: proc(data: ^$T), data: ^T) -> Timer {
	return Timer(zgx_timer_new(ms, false, tick_with, rawptr(f), data))
}
after :: proc {
	after_plain,
	after_data,
}
// Whether a timer still runs: not once its proc stopped it, or it fired
// once after `after`.
running :: proc(t: Timer) -> bool {return zgx_timer_running(rawptr(t))}
// Stops a timer and lets go of it.
stop :: proc(t: Timer) {zgx_timer_stop(rawptr(t))}

// Context, as React's: `value` given to this node's subtree under `name`,
// read by `use_context` in the builds of the components below it, the
// nearest winning. A theme, a session, a store: what every level would
// otherwise pass on. `name` lives until the tree is built.
provide :: proc(name: string, value: rawptr) -> Prop {
	return {prop = EXTRA_PROVIDE, tag = TAG_NUM, a = u64(uintptr(value)), b = u64(uintptr(raw_data(name))), c = u64(len(name))}
}
// In a component's build: what the nearest node above provided under
// `name`; not ok when none did.
use_context :: proc(name: string) -> (value: rawptr, ok: bool) {
	v: u64
	ok = zgx_use_context(raw_data(name), uint(len(name)), &v)
	return rawptr(uintptr(v)), ok
}
// A component, as Luau's `ui.component`: an instance of `build`, which
// makes its tree as the instance mounts, given its own copy of `props`
// (what Luau's constructor is called with: `Card { title = "…" }`).
// `use_state`, `use_effect`, `use_computed` and `use_new` in it are the
// instance's and go as it does; `use_context` reads what is provided above
// it. `args` are the instance's: an `id` or `class` names it for selectors,
// and its nodes are its children (Luau's `props.children`), shown where its
// tree puts `children()`. The copy is freed as the instance goes (or as its
// tree does, if it never mounts); what it points to (a string's bytes) must
// live as long.
//
//	Card :: struct {title: string}
//	card :: proc(c: ^Card) -> ui.Node {
//		open := ui.use_state(false)
//		return ui.column({ui.button({ui.on_click(ui.toggle, open), c.title}), ui.children()})
//	}
//	ui.component(card, Card{title = "Disk"}, {ui.id("disk"), ui.text({"3 GB free"})})
component_props :: proc(build: proc(props: ^$P) -> Node, props: P, args: []Arg = nil) -> Node {
	held := new_clone(props, runtime.heap_allocator())
	own := [2]Raw_Prop {
		{prop = EXTRA_BUILD_FN, tag = TAG_FN, a = u64(uintptr(rawptr(call_component))), b = u64(uintptr(rawptr(build))), c = u64(uintptr(held))},
		{prop = EXTRA_BUILD_FREE, tag = TAG_FN, a = u64(uintptr(rawptr(free_props))), b = u64(uintptr(held))},
	}
	return node(KIND_COMPONENT, args, own[:])
}
// A component with no props (Luau's `ui.component(build)` given none):
// `component_props`'s instance, `args` the instance's.
component_plain :: proc(build: proc() -> Node, args: []Arg = nil) -> Node {
	own := [1]Raw_Prop{{prop = EXTRA_BUILD_FN, tag = TAG_FN, a = u64(uintptr(rawptr(call_component))), b = u64(uintptr(rawptr(build_plain))), c = u64(uintptr(rawptr(build)))}}
	return node(KIND_COMPONENT, args, own[:])
}
// A component given `data` itself, not a copy: what it points to lives as
// long as the instance does.
component_data :: proc(build: proc(data: rawptr) -> Node, data: rawptr = nil, args: []Arg = nil) -> Node {
	own := [1]Raw_Prop{{prop = EXTRA_BUILD_FN, tag = TAG_FN, a = u64(uintptr(rawptr(call_component))), b = u64(uintptr(rawptr(build))), c = u64(uintptr(data))}}
	return node(KIND_COMPONENT, args, own[:])
}
component :: proc {
	component_props,
	component_plain,
	component_data,
}
// In a component's build: where the children its instance was given show
// (Luau's `props.children`), in the tree the build returns (not in what
// that tree builds later: a `show`'s branch, a list's rows). Elsewhere,
// nothing.
children :: proc() -> Node {return node(KIND_CHILDREN, nil)}
@(private)
build_plain :: proc(data: rawptr) -> Node {return (cast(proc() -> Node)data)()}
@(private)
free_props :: proc "c" (data, _: rawptr) {
	context = runtime.default_context()
	free(data, runtime.heap_allocator())
}
@(private)
call_component :: proc "c" (data, user: rawptr, _: u64, out: ^Raw_Tree) {
	context = handler_context
	component_build = cast(proc(data: rawptr) -> Node)data
	row_tree(proc(r: Row) -> Node {return component_build(r.data)}, {data = user}, out)
}
@(private, thread_local)
component_build: proc(data: rawptr) -> Node

// How smoothly the interface's frames came after an action, or over a
// gesture (`measure_frames`, `begin_frames`): each frame's time from the
// start in ms (lent for the call); `duration_ms` to the second frame;
// `settled_ms` the later of that and the end of the last gap over 50 ms;
// `blocked_ms` the sum of those gaps (each nil when too few frames came,
// or a window hidden before it was covered); `capped` if it ran 30 s.
Frame_Sample :: struct {
	start_ms:                            f64,
	times:                               []f64,
	long_frames:                         int,
	duration_ms, settled_ms, blocked_ms: Maybe(f64),
	capped:                              bool,
}
@(private)
Raw_Frames :: struct {
	start_ms:                            f64,
	times:                               [^]f64,
	count, long_frames:                  uint,
	duration_ms, settled_ms, blocked_ms: f64,
	capped:                              bool,
}
// A gesture's measure, until `finish_frames`.
Frame_Measure :: distinct rawptr
@(private)
call_frames :: proc "c" (data, _: rawptr, raw: ^Raw_Frames) {
	context = handler_context
	maybe :: proc(v: f64) -> Maybe(f64) {return nil if v != v else v}
	(cast(proc(_: Frame_Sample))data)({
		raw.start_ms,
		raw.times[:raw.count],
		int(raw.long_frames),
		maybe(raw.duration_ms),
		maybe(raw.settled_ms),
		maybe(raw.blocked_ms),
		raw.capped,
	})
}
// Runs `action`, then records the frames for `window_ms` (two at least)
// and tells `done` how they came, as the web's rAF measures a switch.
// Nothing runs while no measure does.
measure_frames :: proc(action: proc(), done: proc(s: Frame_Sample), window_ms := 1000.0) {
	m := zgx_frames_begin(window_ms, call_frames, rawptr(done), nil)
	action()
	zgx_frames_free(m)
}
// Records frames until `finish_frames` (a drag, a resize), 30 s at most;
// `done` then hears how they came.
begin_frames :: proc(done: proc(s: Frame_Sample)) -> Frame_Measure {
	return Frame_Measure(zgx_frames_begin(0, call_frames, rawptr(done), nil))
}
finish_frames :: proc(m: Frame_Measure) {zgx_frames_finish(rawptr(m))}

// The time, in milliseconds since 1970 (a headless interface's own clock's).
// Not followed: a computed reading it isn't run again as it passes.
now :: proc() -> f64 {return zgx_now()}

// Called as the element goes (its own, or what holds it, unmounted).
on_cleanup_plain :: proc(f: proc()) -> Prop {
	return {prop = EXTRA_ON_CLEANUP, tag = TAG_FN, a = u64(uintptr(rawptr(call_plain))), b = u64(uintptr(rawptr(f)))}
}
on_cleanup_data :: proc(f: proc(data: rawptr), data: rawptr) -> Prop {
	return {prop = EXTRA_ON_CLEANUP, tag = TAG_FN, a = u64(uintptr(rawptr(call_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
on_cleanup :: proc {
	on_cleanup_plain,
	on_cleanup_data,
}

// What a build owns, as Luau's `ui.use_state` and the effects and computeds
// a component makes: made in a component's build, a row's (`list`,
// `each`), or what `show`, `switch_view`, `tabs` and the rest build, each
// lives while what that build made is mounted, and is let go as it goes (an
// effect stops, a computed keeps its last value where it shows). Made
// anywhere else (the app's proc, a handler), it is the app's, as `state`,
// `effect` and `computed` are.
//
//	row :: proc(r: ui.Row) -> ui.Node {
//		open := ui.use_state(false)
//		return ui.column({ui.button({ui.on_click(ui.toggle, open), "More"}), ui.show(open, more)})
//	}
use_state_int :: proc(value: int) -> Int {s := state_int(value); own(.State_Int, rawptr(s)); return s}
use_state_num :: proc(value: f64) -> Num {s := state_num(value); own(.State_Num, rawptr(s)); return s}
use_state_bool :: proc(value: bool) -> Bool {s := state_bool(value); own(.State_Bool, rawptr(s)); return s}
use_state_str :: proc(value: string) -> Str {s := state_str(value); own(.State_Str, rawptr(s)); return s}
use_state :: proc {
	use_state_int,
	use_state_num,
	use_state_bool,
	use_state_str,
}
use_effect_plain :: proc(f: proc()) -> Effect {e := effect_plain(f); own(.Effect, rawptr(e)); return e}
use_effect_data :: proc(f: proc(data: ^$T), data: ^T) -> Effect {e := effect_data(f, data); own(.Effect, rawptr(e)); return e}
use_effect :: proc {
	use_effect_plain,
	use_effect_data,
}
use_computed_int :: proc(f: proc() -> int) -> Int {c := computed_int(f); own(.Computed, rawptr(c)); return c}
use_computed_int_with :: proc(f: proc(data: ^$T) -> int, data: ^T) -> Int {
	c := computed_int_with(f, data)
	own(.Computed, rawptr(c))
	return c
}
use_computed_num :: proc(f: proc() -> f64) -> Num {c := computed_num(f); own(.Computed, rawptr(c)); return c}
use_computed_num_with :: proc(f: proc(data: ^$T) -> f64, data: ^T) -> Num {
	c := computed_num_with(f, data)
	own(.Computed, rawptr(c))
	return c
}
use_computed_bool :: proc(f: proc() -> bool) -> Bool {c := computed_bool(f); own(.Computed, rawptr(c)); return c}
use_computed_bool_with :: proc(f: proc(data: ^$T) -> bool, data: ^T) -> Bool {
	c := computed_bool_with(f, data)
	own(.Computed, rawptr(c))
	return c
}
use_computed :: proc {
	use_computed_int,
	use_computed_int_with,
	use_computed_num,
	use_computed_num_with,
	use_computed_bool,
	use_computed_bool_with,
}
// A `T`, zeroed, that the build owns: freed as what it built goes. What a
// row's effects and handlers are given, in place of a closure's captures.
use_new :: proc($T: typeid) -> ^T {
	p := new(T, runtime.heap_allocator())
	own(.Memory, p)
	return p
}

// Lets go of a state's handle (one `state` made): what shows it keeps it
// while it does.
release_state_int :: proc(s: Int) {zgx_state_int_release(rawptr(s))}
release_state_num :: proc(s: Num) {zgx_state_num_release(rawptr(s))}
release_state_bool :: proc(s: Bool) {zgx_state_bool_release(rawptr(s))}
release_state_str :: proc(s: Str) {zgx_state_str_release(rawptr(s))}
release_state :: proc {
	release_state_int,
	release_state_num,
	release_state_bool,
	release_state_str,
}

@(private)
Owned_Kind :: enum u8 {
	State_Int,
	State_Num,
	State_Bool,
	State_Str,
	Computed,
	Effect,
	Memory,
}
@(private)
Owned :: struct {
	kind:   Owned_Kind,
	handle: rawptr,
}
// What the builds running now made (`use_state`, …), the innermost's last;
// `builds` deep (`row_tree`).
@(private, thread_local)
owned: [dynamic]Owned
@(private, thread_local)
builds: int

// A thread's buffer or table, kept from call to call, given the heap to
// grow in: the allocator of the call it first grew in (a test's, an
// arena's) may be gone by a later call's.
@(private)
on_heap :: proc {
	on_heap_array,
	on_heap_map,
}
@(private)
on_heap_array :: proc(a: ^[dynamic]$T) {
	if a.allocator.procedure == nil {a.allocator = runtime.heap_allocator()}
}
@(private)
on_heap_map :: proc(m: ^map[$K]$V) {
	raw := (^runtime.Raw_Map)(m)
	if raw.allocator.procedure == nil {raw.allocator = runtime.heap_allocator()}
}
// `a` emptied for a call to fill, on the heap (`on_heap`).
@(private)
scratch :: proc(a: ^[dynamic]$T) {
	on_heap(a)
	clear(a)
}

@(private)
own :: proc(kind: Owned_Kind, handle: rawptr) {
	if builds == 0 {
		return
	}
	if owned.allocator.procedure == nil {
		owned = make([dynamic]Owned, runtime.heap_allocator())
	}
	append(&owned, Owned{kind, handle})
}

// What the build that wrote the last node made since `mark`, the node's to
// let go of as it goes (`on_cleanup`, among its properties: the last
// node's are the last written).
@(private)
hold_owned :: proc(mark: int) {
	heap := runtime.heap_allocator()
	held := new([]Owned, heap)
	held^ = make([]Owned, len(owned) - mark, heap)
	copy(held^, owned[mark:])
	resize(&owned, mark)
	b := builder()
	append(&b.props, Raw_Prop(on_cleanup_data(release_owned, held)))
	root := &b.nodes[len(b.nodes) - 1]
	root.props_len += 1
	root.flags |= NODE_AREA
}
@(private)
release_owned :: proc(data: rawptr) {
	heap := runtime.heap_allocator()
	held := (^[]Owned)(data)
	// The last made first: an effect stops before the states it reads go.
	#reverse for o in held^ {
		switch o.kind {
		case .State_Int:
			zgx_state_int_release(o.handle)
		case .State_Num:
			zgx_state_num_release(o.handle)
		case .State_Bool:
			zgx_state_bool_release(o.handle)
		case .State_Str:
			zgx_state_str_release(o.handle)
		case .Computed:
			zgx_computed_release(o.handle)
		case .Effect:
			zgx_effect_release(o.handle)
		case .Memory:
			free(o.handle, heap)
		}
	}
	delete(held^, heap)
	free(held, heap)
}

// Refs: the elements mounted with `ref(r)` among their properties, focused,
// measured and scrolled to through it. `count`, `mounted` and `bounds`
// read in an effect or computed follow it as they mount and go. Each acts
// on the first mounted, if any.
Ref :: distinct rawptr

// A ref, for elements to hold with `ref(r)`; it lives until `release_ref`.
make_ref :: proc() -> Ref {return Ref(zgx_ref_new(current_runtime))}
// The element holds `r` while it is mounted; `animated`: animations of
// `r` move it too (`ui.animate(r, …)`), as one of an id or class does,
// costing what a named element does.
ref_prop :: proc(r: Ref, animated := false) -> Prop {return {prop = EXTRA_REF, a = u64(uintptr(r)), c = u64(animated)}}
ref :: proc {
	make_ref,
	ref_prop,
}
release_ref :: proc(r: Ref) {zgx_ref_release(rawptr(r))}

// How many elements hold `r` now.
count_ref :: proc(r: Ref) -> int {return int(zgx_ref_count(rawptr(r)))}
count :: proc {
	count_ref,
	count_items,
}
// Whether an element holding `r` is mounted.
mounted :: proc(r: Ref) -> bool {return zgx_ref_count(rawptr(r)) > 0}
// Where the first element holding `r` is laid out in the window: x, y,
// width and height. Not ok while none is mounted.
ref_bounds :: proc(r: Ref) -> (rect: [4]f32, ok: bool) {
	ok = zgx_ref_bounds(rawptr(r), &rect)
	return
}
bounds :: proc {
	headless_bounds,
	ref_bounds,
}
// Focuses the element (scrolled into view); whether it took focus.
focus_ref :: proc(r: Ref) -> bool {return zgx_ref_focus(rawptr(r))}
// `focus(r)` focuses an element; `focus({...})` styles it while focused.
focus :: proc {
	focus_style,
	focus_ref,
}
@(private)
blur_ref :: proc(r: Ref) {zgx_ref_blur(rawptr(r))}
// A ref's element lets focus go (`blur(r)`), or the style: its content
// blurred by a radius in points (`blur(4)`).
blur :: proc {blur_ref, blur_style_num, blur_style_token}
// Selects all of its text (an input's, or selectable text's); whether it
// holds text.
select_all :: proc(r: Ref) -> bool {return zgx_ref_select_all(rawptr(r))}

// Where a scroll places what it shows.
Row_Align :: enum u32 {
	Start,
	Center,
	End,
	// As little scrolling as shows it all (none if it does).
	Nearest,
}
// Scrolls what holds the element until it shows, eased unless the system
// reduces motion; whether anything holds it.
scroll_into_view :: proc(r: Ref, block := Row_Align.Start, across := Row_Align.Nearest) -> bool {
	return zgx_ref_scroll_into_view(rawptr(r), u32(block), u32(across))
}
// Scrolls the element (a list) to row `index`; whether it is a list.
scroll_to_row :: proc(r: Ref, index: int, align := Row_Align.Nearest) -> bool {
	return zgx_ref_scroll_to_row(rawptr(r), u64(index), u32(align))
}
// Locks the pointer to the element (hidden, its moves told as deltas);
// whether the system locked it.
lock_pointer :: proc(r: Ref) -> bool {return zgx_ref_lock_pointer(rawptr(r))}
unlock_pointer :: proc(r: Ref) {zgx_ref_unlock_pointer(rawptr(r))}

// An input's selection, `anchor` to `focus` (where the caret is), in
// characters (Unicode code points from 0); not ok for other elements.
selection :: proc(r: Ref) -> (anchor, focus: int, ok: bool) {
	out: [2]u64
	ok = zgx_ref_selection(rawptr(r), false, &out)
	return int(out[0]), int(out[1]), ok
}
// The same in bytes from 0 (a search's match, as `strings.index` counts).
selection_bytes :: proc(r: Ref) -> (anchor, focus: int, ok: bool) {
	out: [2]u64
	ok = zgx_ref_selection(rawptr(r), true, &out)
	return int(out[0]), int(out[1]), ok
}
// Selects an input's text from `anchor` to `focus` in characters (`focus`
// -1: a caret at `anchor`); false for other elements.
set_selection :: proc(r: Ref, anchor: int, focus := -1) -> bool {
	f := anchor if focus < 0 else focus
	return zgx_ref_set_selection(rawptr(r), u64(max(anchor, 0)), u64(max(f, 0)), false)
}
// The same in bytes: the selection scrolls into view, focused or not.
set_selection_bytes :: proc(r: Ref, anchor: int, focus := -1) -> bool {
	f := anchor if focus < 0 else focus
	return zgx_ref_set_selection(rawptr(r), u64(max(anchor, 0)), u64(max(f, 0)), true)
}
// An input's selected text, as its Copy puts it on the clipboard (empty in
// a password field); not ok for other elements.
copy_text :: proc(r: Ref, allocator := context.temp_allocator) -> (text: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_ref_copy(rawptr(r), false, read_into, &into, nil)
	return into.text, ok
}
// The same, then deleted where the field is editable, as its Cut does.
cut_text :: proc(r: Ref, allocator := context.temp_allocator) -> (text: string, ok: bool) {
	into := Read_Into{allocator = allocator}
	ok = zgx_ref_copy(rawptr(r), true, read_into, &into, nil)
	return into.text, ok
}
// The box (x, y, width, height in the window's points) of each line an
// input's text from `start` to `finish` (characters) runs on, in order: a
// mention's chip wrapped across lines has one on each. Empty for other
// elements.
range_boxes :: proc(r: Ref, start, finish: int, allocator := context.temp_allocator) -> [][4]f32 {
	s, f := u64(max(start, 0)), u64(max(finish, 0))
	n := zgx_ref_range_boxes(rawptr(r), s, f, false, nil, 0)
	if n == 0 {return nil}
	out := make([][4]f32, n, allocator)
	zgx_ref_range_boxes(rawptr(r), s, f, false, raw_data(out), n)
	return out
}
// Replaces an input's selection with `text` as typing it would (one step
// of undo): a search's Replace, a snippet. False for other elements.
replace_selection :: proc(r: Ref, text: string) -> bool {
	return zgx_ref_replace_selection(rawptr(r), raw_data(text), uint(len(text)))
}
// A caret move or a deletion `edit` runs, as its key does it (Luau's
// `el:edit`).
Edit :: enum u32 {
	Left,
	Right,
	Word_Left,
	Word_Right,
	Line_Start,
	Line_End,
	Paragraph_Up,
	Paragraph_Down,
	Paragraph_Start_Up,
	Paragraph_Start_Down,
	Document_Start,
	Document_End,
	Backspace,
	Delete_Word_Backward,
	Delete_Forward,
	Delete_Word_Forward,
	Delete_To_Line_Start,
	Delete_To_Line_End,
	Transpose,
}
// Runs `e` on an input as its key would, a move extending the selection
// with `extend` (one step of undo for a change): whether the selection or
// the text changed. False for other elements, and for a change to a
// read-only field.
edit :: proc(r: Ref, e: Edit, extend := false) -> bool {return zgx_ref_edit(rawptr(r), u32(e), extend)}
// Bounds an input's undo and redo stacks each to `entries` steps and
// `bytes` of the text they keep: a long log's field that keeps little
// history. False for other elements.
set_history_limits :: proc(r: Ref, entries, bytes: int) -> bool {
	return zgx_ref_history_limits(rawptr(r), u64(max(entries, 0)), u64(max(bytes, 0)))
}
// How far a scroll view or list is scrolled along its axis and how far it
// can go, in points; `at_start`, `at_end` within half a point of either.
// Not ok for other elements.
Scroll_Info :: struct {
	offset, range:   f32,
	at_start, at_end: bool,
}
scroll_info :: proc(r: Ref) -> (info: Scroll_Info, ok: bool) {
	out: [2]f32
	ok = zgx_ref_scroll_info(rawptr(r), &out)
	return {out[0], out[1], out[0] <= 0.5, out[0] >= out[1] - 0.5}, ok
}
// An input's text measured as if laid out `width` points wide, whatever
// its own size: its widest line, its width unwrapped, its height wrapped
// and a line's, without borders or padding; `revision` its text's.
Text_Metrics :: struct {
	width, unwrapped_width, wrapped_height, line_height: f32,
	revision:                                           u64,
}
text_metrics :: proc(r: Ref, width: f32) -> (m: Text_Metrics, ok: bool) {
	ok = zgx_ref_text_metrics(rawptr(r), width, &m)
	return
}
// A picture of the first element as the window last showed it, at most
// `max_width` pixels wide (a pane's thumbnail: `ui.image({ui.src(b)})`);
// release it with `release_bitmap`. Nil if it isn't laid out or the host
// takes none.
snapshot :: proc(r: Ref, max_width := 480) -> Bitmap {
	return Bitmap(zgx_ref_snapshot(rawptr(r), u32(max(max_width, 1))))
}

// Items: a state holding words in order (the app's ids, indexes or
// handles), changed in place, each change updating what follows it once.
// `each({items = ids, row = item_row})` makes a row per word, keyed by it:
// a row keeps its view as its word moves, and only rows whose words came
// or went are made or dropped. Reads (`count`, `item_at`, `read_items`,
// `index_of`) in a computed value or an effect follow it.
//
//	ids := ui.items_of(1, 2, 3)
//	ui.push(ids, 4)
//	ui.remove_at(ids, 0)
Items :: distinct rawptr

items_of :: proc(words: ..u64) -> Items {
	return Items(zgx_list_new(current_runtime, raw_data(words), uint(len(words))))
}
release_items :: proc(l: Items) {zgx_list_release(rawptr(l))}
// How many words it holds.
count_items :: proc(l: Items) -> int {return int(zgx_list_len(rawptr(l)))}
// The word at `index`; not ok past its end.
item_at :: proc(l: Items, index: int) -> (word: u64, ok: bool) {
	ok = zgx_list_at(rawptr(l), u64(index), &word)
	return
}
// Its words, made with `allocator`.
read_items :: proc(l: Items, allocator := context.allocator) -> []u64 {
	n := zgx_list_len(rawptr(l))
	out := make([]u64, n, allocator)
	zgx_list_read(rawptr(l), raw_data(out), n)
	return out
}
// Where `word` first is, or -1.
index_of :: proc(l: Items, word: u64) -> int {return int(zgx_list_index_of(rawptr(l), word))}
// Adds `word` at its end.
push :: proc(l: Items, word: u64) {zgx_list_push(rawptr(l), word)}
// Puts `word` at `index` (its end, past it).
insert_at :: proc(l: Items, index: int, word: u64) {zgx_list_insert(rawptr(l), u64(index), word)}
// Takes out the word at `index`; not ok (nothing changed) past its end.
remove_at :: proc(l: Items, index: int) -> (word: u64, ok: bool) {
	ok = zgx_list_remove(rawptr(l), u64(index), &word)
	return
}
// Sets the word at `index`; false (nothing changed) past its end.
set_key :: proc(l: Items, index: int, word: u64) -> bool {return zgx_list_set(rawptr(l), u64(index), word)}
// Moves the word at `from` to `to`: its row moves with it, keeping its view.
move_item :: proc(l: Items, from, to: int) {zgx_list_move(rawptr(l), u64(from), u64(to))}
// Holds `words` in place of what it held.
replace_items :: proc(l: Items, words: []u64) {zgx_list_replace(rawptr(l), raw_data(words), uint(len(words)))}
// Adds `words` at its end, in one change.
append_items :: proc(l: Items, words: ..u64) {
	if len(words) == 0 {return}
	now := read_items(l, context.temp_allocator)
	all := make([]u64, len(now) + len(words), context.temp_allocator)
	copy(all, now)
	copy(all[len(now):], words)
	replace_items(l, all)
}

// A list kept in order (Luau's `ui.sorted(list, { by, descending, filter
// })`): `items` holds `source`'s words `keep` is true for (all, without
// one), ordered by `less` (`descending`: last first), equal words in the
// source's order. It follows the source and any state `less` or `keep`
// reads, sorted again in compiled code; an `each` over it moves rows with
// their words, keeping their views. `release_sorted` stops it.
//
//	by_price := ui.sorted_items(rows, proc(a, b: u64) -> bool {return prices[a] < prices[b]})
//	ui.each({items = by_price.items, row = row})
Sorted :: struct {
	items:      Items,
	source:     Items,
	less:       proc(a, b: u64) -> bool,
	keep:       proc(word: u64) -> bool,
	descending: bool,
	effect:     Effect,
	shown:      [dynamic]u64,
}
sorted_items :: proc(source: Items, less: proc(a, b: u64) -> bool, keep: proc(word: u64) -> bool = nil, descending := false) -> ^Sorted {
	s := new(Sorted)
	s^ = {items = items_of(), source = source, less = less, keep = keep, descending = descending}
	s.effect = effect(sort_again, s)
	return s
}
@(private)
sort_again :: proc(s: ^Sorted) {
	words := read_items(s.source, context.temp_allocator)
	n := 0
	for w in words {
		if s.keep == nil || s.keep(w) {
			words[n] = w
			n += 1
		}
	}
	kept := words[:n]
	// Last first, equal words still in the source's order: sorted
	// reversed, and turned back.
	if s.descending {slice.reverse(kept)}
	slice.stable_sort_by(kept, s.less)
	if s.descending {slice.reverse(kept)}
	if slice.equal(kept, s.shown[:]) {return}
	clear(&s.shown)
	append(&s.shown, ..kept)
	replace_items(s.items, kept)
}
release_sorted :: proc(s: ^Sorted) {
	release_effect(s.effect)
	release_items(s.items)
	delete(s.shown)
	free(s)
}

// What a component reads of its node, through a ref's first: Rust's
// `NodeHandle`'s.

// Whether `inner`'s first node lies inside `r`'s (a descendant, not the
// node itself), in the same window.
ref_holds :: proc(r, inner: Ref) -> bool {return zgx_ref_holds(rawptr(r), rawptr(inner))}
// Whether a text field holds keyboard focus in `r`'s interface: a bare-key
// shortcut (`j`, `k`) gives way to typing then.
editing :: proc(r: Ref) -> bool {return zgx_ref_editing(rawptr(r))}
// Whether assistive technology reads `r`'s interface now: in a computed
// value or an effect, followed as a reader starts and stops (what only a
// reader needs is made then).
assistive_technology :: proc(r: Ref) -> bool {return zgx_ref_assistive(rawptr(r))}
// The refresh period of the display `r`'s interface shows on, in
// milliseconds (0 while none shows): how often what arrives from elsewhere
// is worth reading for a frame.
refresh_interval :: proc(r: Ref) -> f64 {return zgx_ref_refresh_ms(rawptr(r))}
// Where the pointer last was over `r`'s window (where it stays while
// locked), in points; not ok outside it.
pointer_at :: proc(r: Ref) -> (at: [2]f32, ok: bool) {
	ok = zgx_ref_pointer(rawptr(r), &at)
	return
}
// Where `r`'s first element is laid out (x, y, width, height), followed:
// a computed value or an effect reading it runs again after a layout moves
// or resizes it (`ref_bounds` reads once). Not ok while none is mounted.
layout_bounds :: proc(r: Ref) -> (rect: [4]f32, ok: bool) {
	ok = zgx_ref_layout_bounds(rawptr(r), &rect)
	return
}
// A number that changes when text's geometry may have (the window's scale
// factor, the font backend), followed: what measures text by device pixels
// measures again then. 0 while `r` holds no element.
text_geometry :: proc(r: Ref) -> u64 {return zgx_ref_text_geometry(rawptr(r))}
// `f` once after the next frame's layout, before it is drawn: where a
// change just put things (`ref_bounds`). False if `r` holds no node.
after_layout_plain :: proc(r: Ref, f: proc()) -> bool {return zgx_ref_after_layout(rawptr(r), call_plain, rawptr(f), nil)}
after_layout_data :: proc(r: Ref, f: proc(data: ^$T), data: ^T) -> bool {
	return zgx_ref_after_layout(rawptr(r), call_with, rawptr(f), data)
}
after_layout :: proc {
	after_layout_plain,
	after_layout_data,
}
// `f` after every layout pass that changes the layout (not frames that only
// move, fade or scroll), until `r`'s first node is removed.
on_layout_plain :: proc(r: Ref, f: proc()) -> bool {return zgx_ref_on_layout(rawptr(r), call_plain, rawptr(f), nil)}
on_layout_data :: proc(r: Ref, f: proc(data: ^$T), data: ^T) -> bool {
	return zgx_ref_on_layout(rawptr(r), call_with, rawptr(f), data)
}
on_layout :: proc {
	on_layout_plain,
	on_layout_data,
}
// Calls `f`, what it reads not followed by the computed value or effect
// running it (a component built inside one).
untracked_plain :: proc(f: proc()) {zgx_untracked(current_runtime, call_plain, rawptr(f), nil)}
untracked_data :: proc(f: proc(data: ^$T), data: ^T) {zgx_untracked(current_runtime, call_with, rawptr(f), data)}
untracked :: proc {
	untracked_plain,
	untracked_data,
}
// Runs what waits to follow the states set so far now, even inside a
// `batch` (React's `flushSync`): for code about to read what an effect
// writes.
flush_sync :: proc() {zgx_settle(current_runtime)}

// A state's value, not followed: a computed value or an effect reading it
// isn't run again as it changes (Luau's `state:peek()`). For handlers, and
// what an effect should read but not follow.
peek_int :: proc(s: Int) -> int {return int(zgx_state_int_peek(rawptr(s)))}
peek_num :: proc(s: Num) -> f64 {return zgx_state_num_peek(rawptr(s))}
peek_bool :: proc(s: Bool) -> bool {return zgx_state_bool_peek(rawptr(s))}
// Copied into the temporary allocator unless given one.
peek_str :: proc(s: Str, allocator := context.temp_allocator) -> string {
	n := zgx_state_str_peek(rawptr(s), nil, 0)
	out := make([]u8, n, allocator)
	zgx_state_str_peek(rawptr(s), raw_data(out), n)
	return string(out)
}
peek :: proc {
	peek_int,
	peek_num,
	peek_bool,
	peek_str,
}

// Sets a state to what `f` makes of its value (read, not followed).
update_int :: proc(s: Int, f: proc(v: int) -> int) {set_int(s, f(peek_int(s)))}
update_num :: proc(s: Num, f: proc(v: f64) -> f64) {set_num(s, f(peek_num(s)))}
update_bool :: proc(s: Bool, f: proc(v: bool) -> bool) {set_bool(s, f(peek_bool(s)))}
update_str :: proc(s: Str, f: proc(v: string) -> string) {set_str(s, f(peek_str(s)))}
update :: proc {
	update_int,
	update_num,
	update_bool,
	update_str,
}

// Bytes `from` to `to` (not included; past its end, cut short) of a text
// state's text, only those copied: a draft's line at its caret, not the
// whole draft. Followed as `get` is; made with `allocator`.
sub :: proc(s: Str, from, to: int, allocator := context.temp_allocator) -> string {
	from, to := uint(max(from, 0)), uint(max(to, 0))
	room: [256]u8
	n := zgx_state_str_sub(rawptr(s), from, to, &room[0], len(room))
	out := make([]u8, n, allocator)
	if n <= len(room) {
		copy(out, room[:n])
	} else {
		zgx_state_str_sub(rawptr(s), from, to, raw_data(out), n)
	}
	return string(out)
}

// Where `query` is in a text state's text, searched where the text is
// held (a long document isn't copied out): each match's bytes `[from, to)`,
// not overlapping, at most `limit` (-1: all), ASCII letters' case folded
// unless `match_case`; `more` whether there were more than `limit`.
// Followed as `get` is; made with `allocator`.
Match :: struct {
	from, to: int,
}
find :: proc(s: Str, query: string, match_case := true, limit := -1, allocator := context.temp_allocator) -> (found: []Match, more: bool) {
	cap := uint(limit) if limit >= 0 else max(uint)
	room: [32][2]u64
	n := int(zgx_state_str_find(rawptr(s), raw_data(query), uint(len(query)), match_case, cap, cast([^]u64)&room, len(room), &more))
	words := room[:min(n, len(room))]
	if n > len(room) {
		all := make([][2]u64, n, context.temp_allocator)
		zgx_state_str_find(rawptr(s), raw_data(query), uint(len(query)), match_case, cap, cast([^]u64)raw_data(all), uint(n), &more)
		words = all
	}
	found = make([]Match, len(words), allocator)
	for w, i in words {found[i] = {int(w[0]), int(w[1])}}
	return
}


// A style following a number state at once, mapped in zgx with no proc
// called as the state changes (`ui.map`): `from`'s start gives `to`'s
// start, its end `to`'s end, in a line between; `clamp` holds it within
// `to`. Each end is a number, or a state followed. A range of no width (or
// an end not a finite number) gives `to`'s start, or 0. A scrollbar
// thumb's `top` following a list's offset:
//
//	ui.mapped(.Top, offset, {0, limit}, {0, track}, clamp = true)
Map_End :: union {
	f64,
	Num,
}
mapped_num :: proc(style: Style, source: Num, from, to: [2]Map_End, clamp := false) -> Group {
	return map_group(style, TAG_STATE_NUM, rawptr(source), from, to, clamp)
}
mapped_scroll :: proc(style: Style, source: Scroll, from, to: [2]Map_End, clamp := false) -> Group {
	return map_group(style, TAG_STATE_F32, rawptr(source), from, to, clamp)
}
mapped :: proc {
	mapped_num,
	mapped_scroll,
}
@(private)
map_group :: proc(style: Style, tag: u8, source: rawptr, from, to: [2]Map_End, clamp: bool) -> Group {
	word := u32(style)
	if clamp {word |= 1 << 16}
	ends: [4]u64
	for e, i in ([4]Map_End{from[0], from[1], to[0], to[1]}) {
		switch v in e {
		case f64:
			ends[i] = transmute(u64)v
		case Num:
			ends[i] = u64(uintptr(v))
			word |= 1 << (17 + u32(i))
		}
	}
	b := builder()
	start := u32(len(b.staged))
	append(&b.staged, Raw_Prop{prop = EXTRA_MAP, tag = tag, word = word, a = u64(uintptr(source)), b = ends[0], c = ends[1]})
	append(&b.staged, Raw_Prop{prop = EXTRA_MAP_TO, a = ends[2], b = ends[3]})
	return {start, 2}
}

// Loads an interface shows as states (Luau's `ui.resource`): `load` runs
// now, and again as a state it read changes (the record a page shows, a
// search) or on `reload`. It starts the work (a fetch, a thread) and
// answers later, on the interface's thread, through its `Load`:
// `answer(l)` is true while that answer is still wanted (the newest load,
// the resource not released), and the app then keeps what it brought in
// its own states; `fail(l, why)` likewise. An earlier load answering after
// a newer one is dropped.
//
//	people := ui.resource(proc(l: ui.Load) {
//		// `id` read here: a new id loads again.
//		start_fetch(ui.get(id), l)
//	})
//	// Later, as the fetch answers: if ui.answer(l) {ui.set(name, got)}
//	ui.switch_view(people.status, status_view)
Load_Status :: enum int {
	// Until a load has answered, and again while a failed one is tried again.
	Loading,
	Ready,
	Failed,
}
Resource :: struct {
	// A load is under way.
	loading: Bool,
	// A `Load_Status`.
	status:  Int,
	// The last load's failure, or "".
	error:   Str,
	using loads: Loads,
	load:        proc(l: Load),
}
// A load's answer to give: `answer` or `fail` it.
Load :: struct {
	id, generation: u64,
}
// What a resource or pages keep of their loads: which is the newest.
Loads :: struct {
	id, newest: u64,
	trigger:    Int,
	effect:     Effect,
	owner:      rawptr,
}
@(private, thread_local)
loading_now: map[u64]^Loads
@(private, thread_local)
loads_made: u64

resource :: proc(load: proc(l: Load)) -> ^Resource {
	r := new(Resource)
	loads_made += 1
	r^ = {loading = state(true), status = state(int(Load_Status.Loading)), error = state("")}
	r.id, r.load, r.trigger, r.owner = loads_made, load, state(0), r
	on_heap(&loading_now)
	loading_now[r.id] = &r.loads
	r.effect = effect(load_again, r)
	return r
}
@(private)
load_again :: proc(r: ^Resource) {
	_ = get(r.trigger)
	r.newest += 1
	set(r.loading, true)
	if peek(r.status) == int(Load_Status.Failed) {set(r.status, int(Load_Status.Loading))}
	r.load({r.id, r.newest})
}
@(private)
wanted :: proc(id, generation: u64) -> (rawptr, bool) {
	at, live := loading_now[id]
	if !live || at.newest != generation {return nil, false}
	return at.owner, true
}
// The answer to `l` is still wanted: the resource is ready, and the app
// keeps what it brought. False: drop it.
answer_load :: proc(l: Load) -> bool {
	at, ok := wanted(l.id, l.generation)
	if !ok {return false}
	r := (^Resource)(at)
	set(r.loading, false)
	set(r.status, int(Load_Status.Ready))
	set(r.error, "")
	return true
}
// `l` failed with `why`, told if it is still wanted.
fail_load :: proc(l: Load, why: string) -> bool {
	at, ok := wanted(l.id, l.generation)
	if !ok {return false}
	r := (^Resource)(at)
	set(r.loading, false)
	set(r.status, int(Load_Status.Failed))
	set(r.error, why)
	return true
}
// Loads again (a Retry button).
reload_resource :: proc(r: ^Resource) {set(r.trigger, peek(r.trigger) + 1)}
@(private)
unregister_loads :: proc(id: u64) {
	delete_key(&loading_now, id)
	if len(loading_now) == 0 {
		delete(loading_now)
		loading_now = nil
	}
}
// Stops it: an answer still out is dropped.
release_resource :: proc(r: ^Resource) {
	unregister_loads(r.id)
	release_effect(r.effect)
	free(r)
}

// A list loaded a page at a time (Luau's `ui.paged`): an inbox, a feed,
// search results. `load(l, cursor)` asks for a page, "" the first and the
// last page's `next` after it, and answers through `l`: `answer(l, words,
// next)` adds its words to `items` (the first page's in place of what it
// held), "" for `next` once it was the last. Keyed by what the first
// page's `load` reads, as `resource` is: a change, or `reload_pages`, loads
// again from the start, an answer to an earlier load dropped.
Paged :: struct {
	// The words of every page so far, in order.
	items:   Items,
	// A page is under way.
	loading: Bool,
	// A `Load_Status`: `Loading` until the first page answers.
	status:  Int,
	// The last page had no `next`: `more` asks nothing.
	done:    Bool,
	// The last load's failure, or "".
	error:   Str,
	using loads: Loads,
	pages:       proc(l: Page_Load, cursor: string),
	next:        string,
}
// A page's answer to give: `answer` or `fail` it.
Page_Load :: struct {
	id, generation: u64,
	first:          bool,
}
paged :: proc(load: proc(l: Page_Load, cursor: string)) -> ^Paged {
	p := new(Paged)
	loads_made += 1
	p^ = {items = items_of(), loading = state(true), status = state(int(Load_Status.Loading)), done = state(false), error = state(""), pages = load}
	p.id, p.trigger, p.owner = loads_made, state(0), p
	on_heap(&loading_now)
	loading_now[p.id] = &p.loads
	p.effect = effect(first_page, p)
	return p
}
@(private)
first_page :: proc(p: ^Paged) {
	_ = get(p.trigger)
	p.newest += 1
	set(p.loading, true)
	set(p.status, int(Load_Status.Loading))
	p.pages({p.id, p.newest, true}, "")
}
// The next page: a list's `on_end`. Nothing while one loads or once `done`.
more :: proc(p: ^Paged) {
	if peek(p.loading) || peek(p.done) {return}
	p.newest += 1
	set(p.loading, true)
	p.pages({p.id, p.newest, false}, p.next)
}
// The page `l` asked for: `words`, and the cursor after it ("" if it was
// the last). False (nothing kept) if it is no longer wanted.
answer_page :: proc(l: Page_Load, words: []u64, next: string) -> bool {
	at, ok := wanted(l.id, l.generation)
	if !ok {return false}
	p := (^Paged)(at)
	if l.first {replace_items(p.items, words)} else {append_items(p.items, ..words)}
	delete(p.next)
	p.next = strings.clone(next)
	set(p.done, next == "")
	set(p.loading, false)
	set(p.status, int(Load_Status.Ready))
	set(p.error, "")
	return true
}
// The page `l` asked for failed with `why`.
fail_page :: proc(l: Page_Load, why: string) -> bool {
	at, ok := wanted(l.id, l.generation)
	if !ok {return false}
	p := (^Paged)(at)
	set(p.loading, false)
	if l.first {set(p.status, int(Load_Status.Failed))}
	set(p.error, why)
	return true
}
answer :: proc {
	answer_load,
	answer_page,
}
fail :: proc {
	fail_load,
	fail_page,
}
// Loads again from the first page.
reload_pages :: proc(p: ^Paged) {set(p.trigger, peek(p.trigger) + 1)}
reload :: proc {
	reload_resource,
	reload_pages,
}
release_paged :: proc(p: ^Paged) {
	unregister_loads(p.id)
	release_effect(p.effect)
	release_items(p.items)
	delete(p.next)
	free(p)
}

// Optimistic writes (Luau's `ui.optimistic`, React's `useOptimistic`):
// `optimistic(s, next)` writes `next` now, while a save is out; `settle(o,
// kept)` as it answers. Kept, the write stays (and settles the older ones
// still out); not, the state goes back to what it replaced, unless a newer
// write shows, which then goes back, if it fails, to what this one
// replaced.
//
//	o := ui.optimistic(liked, true)
//	// As the save answers: ui.settle(o, response.ok)
Optimistic :: struct {
	state: rawptr,
	token: u64,
}
@(private)
Write_Before :: union {
	i64,
	f64,
	bool,
	string,
}
@(private)
Written :: struct {
	token:  u64,
	before: Write_Before,
}
@(private, thread_local)
writes_out: map[rawptr][dynamic]Written
@(private, thread_local)
writes_made: u64

@(private)
write_out :: proc(state: rawptr, before: Write_Before) -> Optimistic {
	writes_made += 1
	on_heap(&writes_out)
	if state not_in writes_out {writes_out[state] = make([dynamic]Written, runtime.heap_allocator())}
	append(&writes_out[state], Written{writes_made, before})
	return {state, writes_made}
}
optimistic_int :: proc(s: Int, next: int) -> Optimistic {
	o := write_out(rawptr(s), i64(peek(s)))
	set(s, next)
	return o
}
optimistic_num :: proc(s: Num, next: f64) -> Optimistic {
	o := write_out(rawptr(s), peek(s))
	set(s, next)
	return o
}
optimistic_bool :: proc(s: Bool, next: bool) -> Optimistic {
	o := write_out(rawptr(s), peek(s))
	set(s, next)
	return o
}
optimistic_str :: proc(s: Str, next: string) -> Optimistic {
	o := write_out(rawptr(s), strings.clone(peek(s)))
	set(s, next)
	return o
}
optimistic :: proc {
	optimistic_int,
	optimistic_num,
	optimistic_bool,
	optimistic_str,
}
@(private)
let_go :: proc(h: Write_Before) {if text, ok := h.(string); ok {delete(text)}}
// The save behind `o` answered: `kept`, or not (the write undone).
settle :: proc(o: Optimistic, kept: bool) {
	writes, ok := &writes_out[o.state]
	if !ok {return}
	i := -1
	for w, at in writes {if w.token == o.token {i = at}}
	if i < 0 {return}
	if kept {
		// It and every older write are settled: what one of those does
		// after cannot put back over it.
		for w in writes[:i + 1] {let_go(w.before)}
		remove_range(writes, 0, i + 1)
	} else {
		before := writes[i].before
		ordered_remove(writes, i)
		if i == len(writes) {
			// The newest failed: back to what it replaced.
			switch v in before {
			case i64:
				zgx_state_int_set(o.state, v)
			case f64:
				zgx_state_num_set(o.state, v)
			case bool:
				zgx_state_bool_set(o.state, v)
			case string:
				zgx_state_str_set(o.state, raw_data(v), uint(len(v)))
			}
			let_go(before)
		} else {
			// An older one failed: the newer write showing stays, and goes
			// back (if it fails) to what this one replaced.
			let_go(writes[i].before)
			writes[i].before = before
		}
	}
	if len(writes) == 0 {
		delete(writes^)
		delete_key(&writes_out, o.state)
		if len(writes_out) == 0 {
			delete(writes_out)
			writes_out = nil
		}
	}
}

// Persisted states (Luau's `ui.persist(key, initial)`): a state saved
// across runs, each key one JSON file in the app's storage, read the first
// time it is asked for (`initial` with none) and the same state after;
// what it is set to is saved within 250 ms, off the interface's thread,
// and at quit. `run` with an `application_id` stores them in the
// platform's directory for its data; `persist_storage` says where
// otherwise. Nil if `key` holds another type's state.
//
//	sidebar := ui.persist("sidebar_width", 240.0)
persist_int :: proc(key: string, initial: int) -> Int {
	return Int(zgx_persist_int(current_runtime, raw_data(key), uint(len(key)), i64(initial)))
}
persist_num :: proc(key: string, initial: f64) -> Num {
	return Num(zgx_persist_num(current_runtime, raw_data(key), uint(len(key)), initial))
}
persist_bool :: proc(key: string, initial: bool) -> Bool {
	return Bool(zgx_persist_bool(current_runtime, raw_data(key), uint(len(key)), initial))
}
persist_str :: proc(key: string, initial: string) -> Str {
	return Str(zgx_persist_str(current_runtime, raw_data(key), uint(len(key)), raw_data(initial), uint(len(initial))))
}
persist :: proc {
	persist_int,
	persist_num,
	persist_bool,
	persist_str,
}
// Where persisted states are saved from now on: the platform's directory
// for application `app_id`'s data, or `dir` itself. False for an id that
// isn't one name.
persist_storage :: proc(app_id := "", dir := "") -> bool {
	return zgx_persist_storage(raw_data(app_id), uint(len(app_id)), raw_data(dir), uint(len(dir)))
}
// Saves what changed now, returning once it is on disk.
save_persisted :: proc() {zgx_persist_save()}
