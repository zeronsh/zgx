// What shows above the window's content: `ui.modal`, `ui.popover`,
// `ui.menu`, `ui.menu_item`, `ui.submenu`, `ui.layer`, tooltips and context
// menus. Each overlay is made as it first opens, and opens and closes by a
// boolean state, both ways (Escape or a click outside sets it false).
//
//	open := ui.state(false)
//	ui.menu(open, ui.button({ui.on_click(ui.toggle, open), "File"}), {
//		ui.menu_item("New", {ui.on_click(new_file), ui.shortcut("cmd+n")}),
//		ui.menu_item("Open…", {ui.on_click(open_file)}),
//	})
//
// This area's numbers are `generated_overlays.odin`'s, its views
// `zgx_script::native::areas::overlays`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/overlays.txt`'s.
package zgx

// The `overlays` area works once enabled: the first of its procs an app uses
// enables it, so an app that uses none doesn't link it (zgx_area_overlays).
@(private)
overlays_on: bool
@(private)
in_overlays :: #force_inline proc "contextless" (n: u16) -> u16 {
	if !overlays_on {
		overlays_on = true
		zgx_area_overlays()
	}
	return n
}

// A dialog over the window while `open`: its children. Named by `ui.label`.
modal :: proc(open: Bool, args: []Arg) -> Node {return opened(in_overlays(KIND_MODAL), open, args)}
// `anchor`, and beside it while `open`, the rest.
popover :: proc(open: Bool, anchor: Node, args: []Arg) -> Node {
	return opened(in_overlays(KIND_POPOVER), open, first(anchor, args))
}
// `anchor`, and beside it while `open`, a menu of the rest: menu items,
// submenus, separators.
menu :: proc(open: Bool, anchor: Node, args: []Arg) -> Node {
	return opened(in_overlays(KIND_MENU), open, first(anchor, args))
}
// In a menu: `trigger` (a menu item) the row it opens from, the rest its
// items, while `open`.
submenu :: proc(open: Bool, trigger: Node, args: []Arg) -> Node {
	return opened(in_overlays(KIND_SUBMENU), open, first(trigger, args))
}
// A menu's row showing `label`, run by `ui.on_click`.
menu_item :: proc(label: string, args: []Arg = nil) -> Node {
	own := [1]Raw_Prop{string_prop(EXTRA_LABEL, label)}
	all := make([]Arg, len(args) + 1, context.temp_allocator)
	all[0] = label
	copy(all[1:], args)
	return node(in_overlays(KIND_MENU_ITEM), all, own[:])
}
// Over the window and non-modal (toasts): no focus, no backdrop; the pointer
// passes through but for what it holds. Shown while `open`.
layer :: proc(open: Bool, args: []Arg) -> Node {return opened(in_overlays(KIND_LAYER), open, args)}

// Focus moves into it as it opens (true unless given).
autofocus :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_AUTOFOCUS), on)}
// A click outside closes it.
dismiss_on_backdrop :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_DISMISS_ON_BACKDROP), on)}
Placement_Side :: enum u32 {
	Bottom,
	Top,
	Left,
	Right,
}
Edge :: enum u32 {
	Start,
	Center,
	End,
}
// Where an anchored overlay opens: which side of its anchor, aligned how,
// `offset` points away (4 if not given).
placement :: proc(side: Placement_Side, align := Edge.Center, offset := f32(4)) -> Prop {
	return {prop = in_overlays(EXTRA_PLACEMENT), tag = TAG_NUM, word = u32(side) | u32(align) << 4, a = transmute(u64)f64(offset)}
}
// Where a modal sits, across and down, `inset` points in from the window's
// edges.
modal_placement :: proc(x := Edge.Center, y := Edge.Center, inset := f32(0)) -> Prop {
	return {prop = in_overlays(EXTRA_MODAL_PLACEMENT), tag = TAG_NUM, word = u32(x) | u32(y) << 4, a = transmute(u64)f64(inset)}
}
// A popover's arrow toward its anchor, `size` points.
arrow :: proc(size: f32) -> Prop {return area_num(in_overlays(EXTRA_ARROW), size)}
// As wide as its anchor.
match_anchor_width :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_MATCH_ANCHOR_WIDTH), on)}
// At the text caret of the field it anchors to.
at_caret :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_AT_CARET), on)}
// A modal raised as a layer.
in_layer :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_IN_LAYER), on)}
// Called as it is dismissed (Escape, a click outside).
on_close :: proc {
	on_close_plain,
	on_close_data,
}
on_close_plain :: proc(handler: proc()) -> Prop {
	return {prop = in_overlays(EXTRA_ON_CLOSE), tag = TAG_FN, a = u64(uintptr(rawptr(call_plain))), b = u64(uintptr(rawptr(handler)))}
}
on_close_data :: proc(handler: proc(data: rawptr), data: rawptr) -> Prop {
	return {prop = in_overlays(EXTRA_ON_CLOSE), tag = TAG_FN, a = u64(uintptr(rawptr(call_with))), b = u64(uintptr(rawptr(handler))), c = u64(uintptr(data))}
}
// A menu item that leaves its menu open as it runs.
keep_open :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_KEEP_OPEN), on)}
// A menu item's check, shown while `s` is true. On any element, whether a
// control of the app's own is checked (a switch, a radio), as assistive
// technology hears it.
checked :: proc {
	checked_state,
	checked_bool,
}
checked_state :: proc(s: Bool) -> Prop {return {prop = in_overlays(EXTRA_CHECKED), tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
checked_bool :: proc(on: bool) -> Prop {return area_flag(in_overlays(EXTRA_CHECKED), on)}
// A menu item that is one of a group's choices (Luau's `radio`).
menu_radio :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_RADIO), on)}
// A menu item's keys, shown beside it ("cmd+shift+z").
shortcut :: proc(keys: string) -> Prop {return Prop(string_prop(in_overlays(EXTRA_SHORTCUT), keys))}

// Text shown as the pointer rests on it (any element).
tooltip :: proc(text: string) -> Prop {return Prop(string_prop(in_overlays(EXTRA_TOOLTIP), text))}
// The menu a secondary click on it opens (any element): `items` returns an
// element whose children are the menu's items, made as it opens.
context_menu :: proc(items: proc() -> Node) -> Prop {
	return {prop = in_overlays(EXTRA_CONTEXT_MENU), tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(items)))}
}
// Its context menu opens below it, as a button's would.
context_menu_below :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_CONTEXT_MENU_BELOW), on)}
// How tooltips wait from now on, on this thread (nil: the system's again,
// 300 ms, 500 on Linux): the rest before one shows; how soon after another
// the next is a reshow, and how long that waits; whether the soon counts
// from the last one's opening. A tooltip's own `tooltip_delay` waits its own.
Tooltip_Timing :: struct {
	delay_ms, reshow_within_ms, reshow_delay_ms: f64,
	reshow_from_open:                            bool,
}
set_tooltip_timing :: proc(timing: Maybe(Tooltip_Timing)) {
	t, ok := timing.?
	zgx_set_tooltip_timing(&t if ok else nil)
}
// Where its tooltip sits (above it, centred, 6 points off unless given).
tooltip_placement :: proc(side: Placement_Side, align := Edge.Center, offset := f32(6)) -> Prop {
	return {prop = in_overlays(EXTRA_TOOLTIP_PLACEMENT), tag = TAG_NUM, word = u32(side) | u32(align) << 4, a = transmute(u64)f64(offset)}
}
// How long the pointer rests on it before its tooltip shows, in ms (the
// system's 300 unless given). Keyboard focus shows it too.
tooltip_delay :: proc(ms: f64) -> Prop {return {prop = in_overlays(EXTRA_TOOLTIP_DELAY), tag = TAG_NUM, a = transmute(u64)ms}}
// Its tooltip is a hover card the pointer can move into and click in: it
// stays while the pointer is over the element or the card, typing goes to
// its fields, and Escape closes it.
tooltip_interactive :: proc(on := true) -> Prop {return area_flag(in_overlays(EXTRA_TOOLTIP_INTERACTIVE), on)}
// Its context menu panel's look (plain values, as `hover` takes):
//
//	ui.context_menu(items), ui.context_menu_style({ui.bg(.Surface), ui.rounded(10), ui.p(4)})
context_menu_style :: proc(args: []Arg) -> Group {return staged(args, SLOT_CONTEXT_MENU)}
// Internal, subject to change (Luau's too): `open` kept saying whether its
// context menu shows, true as it opens and false as it closes however it
// does; written false, the menu closes. For a floating panel that hides
// while the menu shows.
context_menu_open :: proc(open: Bool) -> Prop {
	return {prop = in_overlays(EXTRA_CONTEXT_MENU_OPEN), tag = TAG_STATE_BOOL, a = u64(uintptr(open))}
}
// A menu opens with its item of this `id` over the trigger, highlighted,
// as a pop-up button's (a select's) does: a string, or a string state read
// as it opens. One not in the menu places it as usual.
open_over_id :: proc(id: string) -> Prop {
	ids_on()
	return Prop(string_prop(in_overlays(EXTRA_OPEN_OVER), id))
}
open_over_state :: proc(id: Str) -> Prop {
	ids_on()
	return {prop = in_overlays(EXTRA_OPEN_OVER), tag = TAG_STATE_STR, a = u64(uintptr(id))}
}
// Elements' ids found from now on (`zgx_ids_on`): asked once, by the first
// `open_over`, so an app without one pays nothing for its ids.
@(private, thread_local)
ids_asked: bool
@(private)
ids_on :: #force_inline proc "contextless" () {
	if !ids_asked {
		ids_asked = true
		zgx_ids_on()
	}
}
open_over :: proc {
	open_over_id,
	open_over_state,
}

@(private)
opened :: proc(kind: u16, open: Bool, args: []Arg) -> Node {
	own := [1]Raw_Prop{{prop = in_overlays(EXTRA_OPEN), tag = TAG_STATE_BOOL, a = u64(uintptr(open))}}
	return node(kind, args, own[:])
}
// `node` first, then `args`: an anchor or trigger before what it opens.
@(private)
first :: proc(n: Node, args: []Arg) -> []Arg {
	all := make([]Arg, len(args) + 1, context.temp_allocator)
	all[0] = n
	copy(all[1:], args)
	return all
}

// Toasts: shown in the window's corner, over its content, from anywhere.
//
//	ui.toast({title = "Saved", kind = .Success, action_label = "Undo", action = undo})
Toast_Kind :: enum u32 {
	// Something happened (announced politely).
	Info,
	Success,
	// Something needs attention.
	Warning,
	// Something failed: announced at once, and stays until dismissed.
	Error,
}
Toast :: struct {
	title, body:  string,
	kind:         Toast_Kind,
	// How long it stays, in milliseconds: 0, its kind's default (5 s, 7 for
	// a warning, an error's until dismissed).
	duration_ms:  f64,
	// A button on it ("Undo", "Retry"): what it says and runs; the toast
	// goes after.
	action_label: string,
	action:       proc(),
}
@(private)
Raw_Toast :: struct {
	title, body:  Raw_Str,
	kind:         u32,
	duration_ms:  f64,
	action_label: Raw_Str,
	action:       proc "c" (data, user: rawptr),
	data, user:   rawptr,
}

// Shows a toast; its id dismisses it.
toast :: proc(t: Toast) -> u64 {
	raw := Raw_Toast {
		title        = raw_str(t.title),
		body         = raw_str(t.body),
		kind         = u32(t.kind),
		duration_ms  = t.duration_ms if t.duration_ms > 0 else -1,
		action_label = raw_str(t.action_label),
		action       = call_plain if t.action != nil else nil,
		data         = rawptr(t.action),
	}
	return zgx_toast(current_runtime, &raw)
}
// Takes the toast `id` away, if it still shows.
dismiss_toast :: proc(id: u64) {zgx_dismiss_toast(current_runtime, id)}
