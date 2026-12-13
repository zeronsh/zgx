// Handlers past `ui.on_click`: keys, pointer, wheel, pinch, focus, double
// and aux clicks, resize and mount; and the flags that steer input. Each
// handler gets an `Event` (and its data, if given) and returns whether it
// took the event (keys, wheels and pinches; ignored for the rest).
//
//	on_key :: proc(e: ui.Event) -> bool {
//		if e.key == "Escape" {close(); return true}
//		return false
//	}
//	ui.column({ui.focusable(), ui.on_key(on_key), ...})
//
// This area's numbers are `generated_events.odin`'s, its handlers heard by
// `zgx_script::native::areas::events`; what it still lacks of Luau's API is
// `bindings/odin/parity/events.txt`'s.
package zgx

// The `events` area works once enabled: the first of its procs an app uses
// enables it, so an app that uses none doesn't link it (zgx_area_events).
@(private)
events_on: bool
@(private)
in_events :: #force_inline proc "contextless" (n: u16) -> u16 {
	if !events_on {
		events_on = true
		zgx_area_events()
	}
	return n
}

Event_Kind :: enum u32 {
	Key,
	Key_Up,
	Press,
	Release,
	Pointer_Move,
	Hover,
	Focus,
	Blur,
	Wheel,
	Pinch,
	Double_Click,
	Aux_Click,
	Resize,
	Mount,
	// Any of it came into view (`.On` held), or all of it left.
	Visible,
	// Files from another app came over it (`.On` held), or left.
	File_Hover,
	// A step back (`button` 0) or forward (1): `on_navigate`.
	Navigate,
	// It took the pointer's lock (`.On` held), or lost it.
	Pointer_Lock,
	// Clicked, `held` the keys held: `on_click_with`.
	Click,
	// A virtual list's end, or start, came within reach: `on_list_end`, `on_list_start`.
	List_End,
	List_Start,
	// A virtual list rests at its end (`.On` held), or left it: `on_at_end`.
	At_End,
}

// What is held, and what else is true of an event.
Held :: enum u32 {
	Shift,
	Ctrl,
	Alt,
	Meta,
	// The platform's shortcut key: Command on macOS, Control elsewhere.
	Cmd,
	// A key held down, repeating.
	Repeat,
	// A key while text is being edited in it.
	Editing,
	// Hover: the pointer came over it.
	On,
	// A move while the pointer is locked.
	Locked,
}

// An event: where (in the window's points, and its own), what is held, and
// what is its own. Its strings live for the handler's call.
Event :: struct {
	kind:             Event_Kind,
	held:             bit_set[Held;u32],
	clicks, button:   int,
	x, y:             f32,
	local_x, local_y: f32,
	dx, dy:           f32,
	scale:            f32,
	width, height:    f32,
	key, code:        string,
}

// Keys go to it before the focused element's own handling.
capture_keys :: proc(on := true) -> Prop {return area_flag(in_events(EXTRA_CAPTURE_KEYS), on)}
// It takes keyboard focus (and so `on_key`).
focusable :: proc(on := true) -> Prop {return area_flag(in_events(EXTRA_FOCUSABLE), on)}
// Pressing it moves focus to it (false: focus stays where it was).
focus_on_press :: proc(on := true) -> Prop {return area_flag(in_events(EXTRA_FOCUS_ON_PRESS), on)}
// Whether the pointer reaches it (false: it goes through to what is under).
pointer_events :: proc {
	pointer_events_bool,
	pointer_events_state,
}
pointer_events_bool :: proc(on := true) -> Prop {return area_flag(in_events(EXTRA_POINTER_EVENTS), on)}
// Followed: a boolean state.
pointer_events_state :: proc(on: Bool) -> Prop {return {prop = in_events(EXTRA_POINTER_EVENTS), tag = TAG_STATE_BOOL, a = u64(uintptr(on))}}
// With nothing focused, keys go to it and bubble from it, as a page's go to
// its body: where an app's shortcuts listen (the last mounted takes them).
unfocused_keys :: proc(on := true) -> Prop {return area_flag(in_events(EXTRA_UNFOCUSED_KEYS), on)}
// Every key, press, release, move and wheel the window is given while it is
// mounted, before it goes where it goes, and a key with nothing focused:
// `e.kind` says which, `e.x`, `e.y` in the window's points. Its answer is
// unread: it only hears.
on_document_event :: proc {on_document_event_plain, on_document_event_data}
on_document_event_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_DOCUMENT_EVENT), h)}
on_document_event_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_DOCUMENT_EVENT), h, data)}
// Every key, press, release, move and wheel coming to it or bubbling up
// through it from what it holds, `e.kind` saying which: answering true
// stops it there (an ancestor's doesn't hear it).
on_event :: proc {on_event_plain, on_event_data}
on_event_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_EVENT), h)}
on_event_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_EVENT), h, data)}

// Key bindings, as a Rust app's keymap (`View::keymap`): a key pressed
// where focus is in this element (or anywhere, for the root's) sends its
// action, a number of the app's, to `on_action` on the focused element
// and up through those above it. The nearest element's bindings win, and
// a binding's `scope` (a context expression: `"editor"`, `"editor &&
// !readonly"`) limits it to where an element above the focus set that
// context (`key_context`).
//
//	Save :: 1
//	ui.column({ui.keymap({{keys = "cmd+s", action = Save}}), ui.on_action(save), ...})
Key_Binding :: struct {
	// One to four strokes apart by spaces ("cmd+k cmd+s", "shift+f5",
	// "escape"); `cmd` is Command on macOS, Control elsewhere. With
	// `code`, the modifiers alone ("ctrl").
	keys:     string,
	action:   u64,
	scope:    string,
	// A physical key bound in place of `keys`' key ("Numpad1"), whatever
	// the layout makes of it.
	code:     string,
	// Pages and terminals never get it first.
	reserved: bool,
}
@(private)
Raw_Key_Binding :: struct {
	keys, scope, code: Raw_Str,
	action:            u64,
	reserved:          bool,
}
// Bindings that don't parse are left out.
keymap :: proc(bindings: []Key_Binding) -> Prop {
	raw := make([]Raw_Key_Binding, len(bindings), context.temp_allocator)
	for b, i in bindings {
		raw[i] = {raw_str(b.keys), raw_str(b.scope), raw_str(b.code), b.action, b.reserved}
	}
	return {prop = in_events(EXTRA_KEYMAP), a = u64(uintptr(raw_data(raw))), b = u64(len(raw))}
}
// A context flag set on this element, what a binding's `scope` names.
key_context :: proc(name: string) -> Prop {return Prop(string_prop(in_events(EXTRA_KEY_CONTEXT), name))}
// An action a keymap sent, coming to this element or bubbling up through
// it; true handles it: it goes no further and its key does nothing else
// (an editor's Backspace).
on_action :: proc {on_action_plain, on_action_data}
on_action_plain :: proc(h: proc(action: u64) -> bool) -> Prop {
	return {prop = in_events(EXTRA_ON_ACTION), tag = TAG_FN, a = u64(uintptr(rawptr(call_action))), b = u64(uintptr(rawptr(h)))}
}
on_action_data :: proc(h: proc(action: u64, data: rawptr) -> bool, data: rawptr) -> Prop {
	return {prop = in_events(EXTRA_ON_ACTION), tag = TAG_FN, a = u64(uintptr(rawptr(call_action_data))), b = u64(uintptr(rawptr(h))), c = u64(uintptr(data))}
}
@(private)
call_action :: proc "c" (data, _: rawptr, action: u64) -> bool {
	context = handler_context
	return (cast(proc(action: u64) -> bool)data)(action)
}
@(private)
call_action_data :: proc "c" (data, user: rawptr, action: u64) -> bool {
	context = handler_context
	return (cast(proc(action: u64, data: rawptr) -> bool)data)(action, user)
}
// Clicked, or pressed from the keyboard once focused, told the keys held
// (`e.held`): a Command-click opening in full, a Shift-click a range.
on_click_with :: proc {on_click_with_plain, on_click_with_data}
on_click_with_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_CLICK_WITH), h)}
on_click_with_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_CLICK_WITH), h, data)}
// A virtual list's end within `distance` points of its view's bottom (an
// infinite scroll's next page): once each time, and again once its content
// has grown; watched with no Odin run as it scrolls short of it.
on_list_end :: proc {on_list_end_plain, on_list_end_data}
on_list_end_plain :: proc(distance: f32, h: proc(e: Event) -> bool) -> Prop {return edge_prop(distance, event_prop(in_events(EXTRA_ON_LIST_END), h))}
on_list_end_data :: proc(distance: f32, h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {
	return edge_prop(distance, event_prop_data(in_events(EXTRA_ON_LIST_END), h, data))
}
// Its start within `distance` points of the top (a history's earlier page:
// rows added above keep those in view where they are).
on_list_start :: proc {on_list_start_plain, on_list_start_data}
on_list_start_plain :: proc(distance: f32, h: proc(e: Event) -> bool) -> Prop {return edge_prop(distance, event_prop(in_events(EXTRA_ON_LIST_START), h))}
on_list_start_data :: proc(distance: f32, h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {
	return edge_prop(distance, event_prop_data(in_events(EXTRA_ON_LIST_START), h, data))
}
@(private)
edge_prop :: proc(distance: f32, p: Prop) -> Prop {
	q := p
	q.word = transmute(u32)distance
	return q
}
// Whether a virtual list rests at its end (`.On` held), once laid out and as
// that changes: a "jump to the latest" button shows while it doesn't.
on_at_end :: proc {on_at_end_plain, on_at_end_data}
on_at_end_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_AT_END), h)}
on_at_end_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_AT_END), h, data)}
// A virtual list's rows moved among with the arrow keys, Home, End and the
// page keys (Luau's list `keyboard`).
list_keys :: proc(on := true) -> Prop {return area_flag(in_events(EXTRA_LIST_NAVIGATION), on)}

// A copy out of a selectable region (Command-C, the Edit menu, its context
// menu): `f` gets the selection's text and HTML and answers with what goes
// on the clipboard (`ok` false: the selection's own text): text and HTML,
// or a `Clipboard_Content` with types of the app's own beside them.
//
//	ui.on_copy(proc(text, html: string) -> (string, string, bool) {return strings.to_upper(text), "", true})
on_copy :: proc {
	on_copy_text,
	on_copy_content,
}
on_copy_text :: proc(f: proc(text, html: string) -> (out_text, out_html: string, ok: bool)) -> Prop {
	return drag_prop(in_events(EXTRA_ON_COPY), rawptr(call_copy), rawptr(f))
}
on_copy_content :: proc(f: proc(text, html: string) -> (out: Clipboard_Content, ok: bool)) -> Prop {
	return drag_prop(in_events(EXTRA_ON_COPY), rawptr(call_copy_content), rawptr(f))
}
@(private)
call_copy_content :: proc "c" (data, _: rawptr, text: [^]u8, text_len: uint, html: [^]u8, html_len: uint, out: rawptr) -> bool {
	context = handler_context
	c, ok := (cast(proc(_, _: string) -> (Clipboard_Content, bool))data)(string(text[:text_len]), string(html[:html_len]))
	if !ok {return false}
	copy_answered(out, c)
	return true
}
// A copy handler's answer, written into `out`.
@(private)
copy_answered :: proc(out: rawptr, c: Clipboard_Content) {
	zgx_copy_answer(out, raw_str(c.text), raw_str(c.html), len(c.html) > 0)
	for t in c.types {zgx_copy_answer_type(out, raw_str(t.mime), raw_str(t.text))}
}
@(private)
call_copy :: proc "c" (data, _: rawptr, text: [^]u8, text_len: uint, html: [^]u8, html_len: uint, out: rawptr) -> bool {
	context = handler_context
	t, h, ok := (cast(proc(_, _: string) -> (string, string, bool))data)(string(text[:text_len]), string(html[:html_len]))
	if !ok {return false}
	zgx_copy_answer(out, raw_str(t), raw_str(h), len(h) > 0)
	return true
}
// While its animated styles (`animated` with a tween or spring) move it,
// it and what it holds take clicks and hover where they're going, not
// where they show (Luau's `hit = "target"`): a list's row sliding away
// can't be clicked on its way out. A loop has no goal: it hits as shown.
hit_target :: proc(on := true) -> Prop {return {prop = EXTRA_HIT, tag = TAG_BOOL, word = u32(on)}}
// Dragging it drags the window (a title bar of the app's own).
window_drag :: proc(on := true) -> Prop {return area_flag(in_events(EXTRA_WINDOW_DRAG), on)}

// A key pressed while it (or what it holds) has focus: `e.key` ("a", "Enter", "ArrowLeft"), `e.code`, `e.held`; true back takes it.
on_key :: proc {on_key_plain, on_key_data}
on_key_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_KEY), h)}
on_key_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_KEY), h, data)}
// A key let go: `e.key`.
on_key_up :: proc {on_key_up_plain, on_key_up_data}
on_key_up_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_KEY_UP), h)}
on_key_up_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_KEY_UP), h, data)}
// The primary button pressed on it (`e.clicks`: 2 for a double click's second). With `on_pointer_move` or `on_release` too, the pointer is its until released, wherever it goes.
on_press :: proc {on_press_plain, on_press_data}
on_press_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_PRESS), h)}
on_press_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_PRESS), h, data)}
// The primary button released.
on_release :: proc {on_release_plain, on_release_data}
on_release_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_RELEASE), h)}
on_release_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_RELEASE), h, data)}
// The pointer moved over it: `e.dx`, `e.dy` since the last move (`.Locked` held: the mouse's motion while the pointer is locked).
on_pointer_move :: proc {on_pointer_move_plain, on_pointer_move_data}
on_pointer_move_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_POINTER_MOVE), h)}
on_pointer_move_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_POINTER_MOVE), h, data)}
// The pointer came over it (`.On in e.held`) or left.
on_hover :: proc {on_hover_plain, on_hover_data}
on_hover_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_HOVER), h)}
on_hover_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_HOVER), h, data)}
// It took keyboard focus.
on_focus :: proc {on_focus_plain, on_focus_data}
on_focus_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_FOCUS), h)}
on_focus_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_FOCUS), h, data)}
// It lost keyboard focus.
on_blur :: proc {on_blur_plain, on_blur_data}
on_blur_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_BLUR), h)}
on_blur_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_BLUR), h, data)}
// A wheel or trackpad scroll over it: `e.dx`, `e.dy` in its own points; true back takes it from the scroll views around it.
on_wheel :: proc {on_wheel_plain, on_wheel_data}
on_wheel_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_WHEEL), h)}
on_wheel_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_WHEEL), h, data)}
// A pinch over it: `e.scale`; true back takes it.
on_pinch :: proc {on_pinch_plain, on_pinch_data}
on_pinch_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_PINCH), h)}
on_pinch_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_PINCH), h, data)}
// A double click on it.
on_double_click :: proc {on_double_click_plain, on_double_click_data}
on_double_click_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_DOUBLE_CLICK), h)}
on_double_click_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_DOUBLE_CLICK), h, data)}
// A click of a button past the primary: `e.button` (1 the middle, 2 the secondary, 3 and up others).
on_aux_click :: proc {on_aux_click_plain, on_aux_click_data}
on_aux_click_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_AUX_CLICK), h)}
on_aux_click_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_AUX_CLICK), h, data)}
// A step back or forward made over it, `forward` saying which: on macOS a
// trackpad's swipe between pages (two fingers across, or three, as the
// system's setting has it), where nothing under the fingers scrolls that
// way, as Safari goes back and forward. The nearest with it takes it.
on_navigate :: proc {on_navigate_plain, on_navigate_data}
on_navigate_plain :: proc(f: proc(forward: bool)) -> Prop {
	return drag_prop(in_events(EXTRA_ON_NAVIGATE), rawptr(call_navigate), rawptr(f))
}
on_navigate_data :: proc(f: proc(forward: bool, data: ^$T), data: ^T) -> Prop {
	return drag_prop(in_events(EXTRA_ON_NAVIGATE), rawptr(call_navigate_data), rawptr(f), data)
}
@(private)
call_navigate :: proc "c" (data, _: rawptr, e: ^Raw_Event) -> bool {
	context = handler_context
	(cast(proc(_: bool))data)(e.button == 1)
	return true
}
@(private)
call_navigate_data :: proc "c" (data, user: rawptr, e: ^Raw_Event) -> bool {
	context = handler_context
	(cast(proc(_: bool, _: rawptr))data)(e.button == 1, user)
	return true
}
// It took the pointer's lock (`ui.lock_pointer`: `locked`), then lost it:
// let go, Escape, the window losing focus, it leaving, another locking it.
on_pointer_lock :: proc {on_pointer_lock_plain, on_pointer_lock_data}
on_pointer_lock_plain :: proc(f: proc(locked: bool)) -> Prop {
	return drag_prop(in_events(EXTRA_ON_POINTER_LOCK), rawptr(call_locked), rawptr(f))
}
on_pointer_lock_data :: proc(f: proc(locked: bool, data: ^$T), data: ^T) -> Prop {
	return drag_prop(in_events(EXTRA_ON_POINTER_LOCK), rawptr(call_locked_data), rawptr(f), data)
}
@(private)
call_locked :: proc "c" (data, _: rawptr, e: ^Raw_Event) -> bool {
	context = handler_context
	(cast(proc(_: bool))data)(e.flags & u32(1 << uint(Held.On)) != 0)
	return true
}
@(private)
call_locked_data :: proc "c" (data, user: rawptr, e: ^Raw_Event) -> bool {
	context = handler_context
	(cast(proc(_: bool, _: rawptr))data)(e.flags & u32(1 << uint(Held.On)) != 0, user)
	return true
}
// How a focus group's arrows move.
Focus_Axis :: enum {
	// Up and Down: a list box, a menu.
	Vertical,
	// Left and Right: a toolbar, tabs.
	Horizontal,
	// All four: a grid of choices.
	Both,
}
// One Tab stop for the focusable things inside, as ARIA's composite
// widgets are: Tab lands on the one last focused there (else the selected
// one, else the first), and the arrows along `axis`, Home and End move
// among them.
focus_group :: proc(axis: Focus_Axis) -> Prop {return area_num(in_events(EXTRA_FOCUS_GROUP), f32(int(axis)))}
// Its zoom, bound both ways to `zoom`: Control with the wheel over it steps
// through the window's levels (Windows, Linux), a pinch over it changes it
// (every platform), from 0.25 to 5. The innermost under the pointer takes
// the gesture; elsewhere the window zooms.
zoomable :: proc(zoom: Num) -> Prop {return {prop = in_events(EXTRA_ZOOMABLE), tag = TAG_STATE_NUM, a = u64(uintptr(zoom))}}
// A paste into an input before it goes in, from a key, a menu or a middle
// click: `text` the clipboard's (`has_text` false where it holds none, as
// with an image), lent for the call. True takes it: nothing goes in (a
// composer making a pasted picture an attachment).
on_paste :: proc {on_paste_plain, on_paste_data}
on_paste_plain :: proc(f: proc(text: string, has_text: bool) -> bool) -> Prop {
	return drag_prop(in_events(EXTRA_ON_PASTE), rawptr(call_paste), rawptr(f))
}
on_paste_data :: proc(f: proc(text: string, has_text: bool, data: ^$T) -> bool, data: ^T) -> Prop {
	return drag_prop(in_events(EXTRA_ON_PASTE), rawptr(call_paste_data), rawptr(f), data)
}
@(private)
call_paste :: proc "c" (data, _: rawptr, text: [^]u8, n: uint, has_text: bool) -> bool {
	context = handler_context
	return (cast(proc(_: string, _: bool) -> bool)data)(string(text[:n]), has_text)
}
@(private)
call_paste_data :: proc "c" (data, user: rawptr, text: [^]u8, n: uint, has_text: bool) -> bool {
	context = handler_context
	return (cast(proc(_: string, _: bool, _: rawptr) -> bool)data)(string(text[:n]), has_text, user)
}
// Its size changed (`e.width`, `e.height`), first as it is laid out; moving doesn't call it.
on_resize :: proc {on_resize_plain, on_resize_data}
on_resize_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_RESIZE), h)}
on_resize_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_RESIZE), h, data)}
// It was mounted.
on_mount :: proc {on_mount_plain, on_mount_data}
on_mount_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_MOUNT), h)}
on_mount_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_MOUNT), h, data)}
// Any of it came into view (`.On in e.held`), or all of it left (inside
// every clip and scroll viewport above it), and at its first layout: told
// after the frame, so what it builds lays out next. Build what only matters
// on screen.
on_visible :: proc {on_visible_plain, on_visible_data}
on_visible_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_VISIBLE), h)}
on_visible_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_VISIBLE), h, data)}
// With `on_visible`: it counts as in view once any of it comes within
// `points` of showing (build what is about to scroll in before it does).
visible_margin :: proc(points: f32) -> Prop {return area_num(in_events(EXTRA_VISIBLE_MARGIN), points)}

@(private)
Raw_Event :: struct {
	kind, flags, clicks, button: u32,
	x, y, local_x, local_y:      f32,
	dx, dy, scale:               f32,
	width, height:               f32,
	key:                         [^]u8,
	key_len:                     uint,
	code:                        [^]u8,
	code_len:                    uint,
}

@(private)
event_of :: proc(r: ^Raw_Event) -> Event {
	return {
		kind = Event_Kind(r.kind),
		held = transmute(bit_set[Held;u32])r.flags,
		clicks = int(r.clicks),
		button = int(r.button),
		x = r.x,
		y = r.y,
		local_x = r.local_x,
		local_y = r.local_y,
		dx = r.dx,
		dy = r.dy,
		scale = r.scale,
		width = r.width,
		height = r.height,
		key = string(r.key[:r.key_len]) if r.key != nil else "",
		code = string(r.code[:r.code_len]) if r.code != nil else "",
	}
}
@(private)
event_prop :: proc(prop: u16, h: proc(e: Event) -> bool) -> Prop {
	return {prop = prop, tag = TAG_FN, a = u64(uintptr(rawptr(call_event))), b = u64(uintptr(rawptr(h)))}
}
@(private)
event_prop_data :: proc(prop: u16, h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {
	return {prop = prop, tag = TAG_FN, a = u64(uintptr(rawptr(call_event_data))), b = u64(uintptr(rawptr(h))), c = u64(uintptr(data))}
}
@(private)
call_event :: proc "c" (data, _: rawptr, e: ^Raw_Event) -> bool {
	context = handler_context
	return (cast(proc(e: Event) -> bool)data)(event_of(e))
}
@(private)
call_event_data :: proc "c" (data, user: rawptr, e: ^Raw_Event) -> bool {
	context = handler_context
	return (cast(proc(e: Event, data: rawptr) -> bool)data)(event_of(e), user)
}

// Drag and drop: a source's payload is a word of the app's (an index, a
// handle), carried to the destinations that take it.
//
//	ui.text({ui.on_drag(proc() -> (u64, bool) {return 7, true}), "drag me"})
//	ui.column({ui.on_drop(proc(payload: u64, at: ui.Drag) {moved(int(payload))}), ...})

// Where a drag is: in the window's points and the element's own, the
// element's size; where it was grabbed (`on_drag_outside`), and whether it
// was dropped on a destination (`on_drag_end`).
Drag :: struct {
	x, y, local_x, local_y: f32,
	width, height:          f32,
	grab_x, grab_y:         f32,
	dropped:                bool,
}
@(private)
Raw_Drag :: Drag
@(private)
Raw_Str_Array :: [^]Raw_Str

@(private)
drag_prop :: proc(prop: u16, trampoline: rawptr, f: rawptr, data: rawptr = nil) -> Prop {
	return {prop = prop, tag = TAG_FN, a = u64(uintptr(trampoline)), b = u64(uintptr(f)), c = u64(uintptr(data))}
}
@(private)
call_drag :: proc "c" (data, _: rawptr, out: ^u64) -> bool {
	context = handler_context
	payload, ok := (cast(proc() -> (u64, bool))data)()
	out^ = payload
	return ok
}
@(private)
call_drag_data :: proc "c" (data, user: rawptr, out: ^u64) -> bool {
	context = handler_context
	payload, ok := (cast(proc(_: rawptr) -> (u64, bool))data)(user)
	out^ = payload
	return ok
}
@(private)
call_payload_at :: proc "c" (data, _: rawptr, payload: u64, at: ^Raw_Drag) -> bool {
	context = handler_context
	(cast(proc(_: u64, _: Drag))data)(payload, at^)
	return true
}
@(private)
call_payload_at_data :: proc "c" (data, user: rawptr, payload: u64, at: ^Raw_Drag) -> bool {
	context = handler_context
	(cast(proc(_: u64, _: Drag, _: rawptr))data)(payload, at^, user)
	return true
}
@(private)
call_payload :: proc "c" (data, _: rawptr, payload: u64, _: ^Raw_Drag) -> bool {
	context = handler_context
	(cast(proc(_: u64))data)(payload)
	return true
}
@(private)
call_payload_data :: proc "c" (data, user: rawptr, payload: u64, _: ^Raw_Drag) -> bool {
	context = handler_context
	(cast(proc(_: u64, _: rawptr))data)(payload, user)
	return true
}
@(private)
call_payload_bool :: proc "c" (data, _: rawptr, payload: u64, _: ^Raw_Drag) -> bool {
	context = handler_context
	return (cast(proc(_: u64) -> bool)data)(payload)
}
@(private)
call_payload_end :: proc "c" (data, _: rawptr, payload: u64, at: ^Raw_Drag) -> bool {
	context = handler_context
	(cast(proc(_: u64, _: bool))data)(payload, at.dropped)
	return true
}
@(private)
call_payload_data :: proc "c" (data, user: rawptr, payload: u64, _: ^Raw_Drag) -> bool {
	context = handler_context
	(cast(proc(_: u64, _: rawptr))data)(payload, user)
	return true
}
@(private)
call_payload_bool_data :: proc "c" (data, user: rawptr, payload: u64, _: ^Raw_Drag) -> bool {
	context = handler_context
	return (cast(proc(_: u64, _: rawptr) -> bool)data)(payload, user)
}
@(private)
call_payload_end_data :: proc "c" (data, user: rawptr, payload: u64, at: ^Raw_Drag) -> bool {
	context = handler_context
	(cast(proc(_: u64, _: bool, _: rawptr))data)(payload, at.dropped, user)
	return true
}
@(private)
call_files_data :: proc "c" (data, user: rawptr, paths: Raw_Str_Array, count: uint, at: ^Raw_Drag) -> bool {
	context = handler_context
	picked := make([]string, count, context.temp_allocator)
	for i in 0 ..< int(count) {
		picked[i] = string(paths[i].at[:paths[i].len])
	}
	(cast(proc(_: []string, _: Drag, _: rawptr))data)(picked, at^, user)
	return true
}
@(private)
call_preview_data :: proc "c" (data, user: rawptr, value: u64, out: ^Raw_Tree) {
	context = handler_context
	Preview :: struct {
		f:    proc(payload: int, data: rawptr) -> Node,
		data: rawptr,
	}
	p := Preview{cast(proc(payload: int, data: rawptr) -> Node)data, user}
	row_tree(proc(r: Row) -> Node {p := cast(^Preview)r.data;return p.f(r.index, p.data)}, {index = int(i64(value)), data = &p}, out)
}
@(private)
call_files :: proc "c" (data, _: rawptr, paths: Raw_Str_Array, count: uint, at: ^Raw_Drag) -> bool {
	context = handler_context
	picked := make([]string, count, context.temp_allocator)
	for i in 0 ..< int(count) {
		picked[i] = string(paths[i].at[:paths[i].len])
	}
	(cast(proc(_: []string, _: Drag))data)(picked, at^)
	return true
}

// A drag starts from it as a press moves past the system's threshold,
// carrying what `f` returns; not ok starts none (the press stays a press).
on_drag :: proc {on_drag_plain, on_drag_data}
on_drag_plain :: proc(f: proc() -> (payload: u64, ok: bool)) -> Prop {return drag_prop(in_events(EXTRA_ON_DRAG), rawptr(call_drag), rawptr(f))}
on_drag_data :: proc(f: proc(data: rawptr) -> (payload: u64, ok: bool), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_DRAG), rawptr(call_drag_data), rawptr(f), data)
}
// What follows the pointer while it drags, made for its payload.
drag_preview :: proc {drag_preview_plain, drag_preview_data}
drag_preview_plain :: proc(f: proc(payload: int) -> Node) -> Prop {return drag_prop(in_events(EXTRA_DRAG_PREVIEW), rawptr(call_case), rawptr(f))}
drag_preview_data :: proc(f: proc(payload: int, data: rawptr) -> Node, data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_DRAG_PREVIEW), rawptr(call_preview_data), rawptr(f), data)
}
// The preview's point `x`, `y` (fractions of its size: 0.5, 0 its top
// middle) goes `drag_preview_offset` points from the pointer.
drag_preview_anchor :: proc(x, y: f32) -> Prop {return pair_prop(in_events(EXTRA_DRAG_PREVIEW_ANCHOR), x, y)}
drag_preview_offset :: proc(x, y: f32) -> Prop {return pair_prop(in_events(EXTRA_DRAG_PREVIEW_OFFSET), x, y)}
@(private)
pair_prop :: proc(prop: u16, x, y: f32) -> Prop {
	return {prop = prop, tag = TAG_NUM, a = transmute(u64)f64(x), b = transmute(u64)f64(y)}
}
// The drag from it ended: dropped on a destination, or not.
on_drag_end :: proc {on_drag_end_plain, on_drag_end_data}
on_drag_end_plain :: proc(f: proc(payload: u64, dropped: bool)) -> Prop {return drag_prop(in_events(EXTRA_ON_DRAG_END), rawptr(call_payload_end), rawptr(f))}
on_drag_end_data :: proc(f: proc(payload: u64, dropped: bool, data: rawptr), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_DRAG_END), rawptr(call_payload_end_data), rawptr(f), data)
}
// Released outside every window of the app (macOS): a tab torn off.
on_drag_outside :: proc {on_drag_outside_plain, on_drag_outside_data}
on_drag_outside_plain :: proc(f: proc(payload: u64, at: Drag)) -> Prop {return drag_prop(in_events(EXTRA_ON_DRAG_OUTSIDE), rawptr(call_payload_at), rawptr(f))}
on_drag_outside_data :: proc(f: proc(payload: u64, at: Drag, data: rawptr), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_DRAG_OUTSIDE), rawptr(call_payload_at_data), rawptr(f), data)
}
// As the drag starts: true moves its window with the pointer instead of
// showing a preview (macOS), as a window's only tab does.
drag_moves_window :: proc {drag_moves_window_plain, drag_moves_window_data}
drag_moves_window_plain :: proc(f: proc(payload: u64) -> bool) -> Prop {return drag_prop(in_events(EXTRA_DRAG_MOVES_WINDOW), rawptr(call_payload_bool), rawptr(f))}
drag_moves_window_data :: proc(f: proc(payload: u64, data: rawptr) -> bool, data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_DRAG_MOVES_WINDOW), rawptr(call_payload_bool_data), rawptr(f), data)
}
// What a drag from it carries to other apps as it leaves the window
// (macOS: Finder, Mail or a browser take it; `on_drag_end` hears whether
// one did): `f` lists it with `export_text`, `export_url`, `export_file`
// and `export_image`.
//
//	ui.drag_export(proc(payload: u64, out: ui.Drag_Export) {ui.export_file(out, paths[payload])})
Drag_Export :: distinct rawptr
drag_export :: proc {drag_export_plain, drag_export_data}
drag_export_plain :: proc(f: proc(payload: u64, out: Drag_Export)) -> Prop {
	return drag_prop(in_events(EXTRA_DRAG_EXPORT), rawptr(call_export), rawptr(f))
}
drag_export_data :: proc(f: proc(payload: u64, out: Drag_Export, data: rawptr), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_DRAG_EXPORT), rawptr(call_export_data), rawptr(f), data)
}
@(private)
call_export :: proc "c" (data, _: rawptr, payload: u64, out: rawptr) {
	context = handler_context
	(cast(proc(_: u64, _: Drag_Export))data)(payload, Drag_Export(out))
}
@(private)
call_export_data :: proc "c" (data, user: rawptr, payload: u64, out: rawptr) {
	context = handler_context
	(cast(proc(_: u64, _: Drag_Export, _: rawptr))data)(payload, Drag_Export(out), user)
}
export_text :: proc(out: Drag_Export, text: string) {zgx_drag_export_item(rawptr(out), 0, raw_str(text))}
export_url :: proc(out: Drag_Export, url: string) {zgx_drag_export_item(rawptr(out), 1, raw_str(url))}
// A file, by its path.
export_file :: proc(out: Drag_Export, path: string) {zgx_drag_export_item(rawptr(out), 2, raw_str(path))}
// An encoded image (PNG, JPEG, TIFF).
export_image :: proc(out: Drag_Export, bytes: []u8) {
	zgx_drag_export_item(rawptr(out), 3, {at = raw_data(bytes), len = uint(len(bytes))})
}
// Whether it takes a payload coming over it (without it, every one).
drop_when :: proc {drop_when_plain, drop_when_data}
drop_when_plain :: proc(f: proc(payload: u64) -> bool) -> Prop {return drag_prop(in_events(EXTRA_DROP_WHEN), rawptr(call_payload_bool), rawptr(f))}
drop_when_data :: proc(f: proc(payload: u64, data: rawptr) -> bool, data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_DROP_WHEN), rawptr(call_payload_bool_data), rawptr(f), data)
}
// A drag it takes moves over it.
on_drag_over :: proc {on_drag_over_plain, on_drag_over_data}
on_drag_over_plain :: proc(f: proc(payload: u64, at: Drag)) -> Prop {return drag_prop(in_events(EXTRA_ON_DRAG_OVER), rawptr(call_payload_at), rawptr(f))}
on_drag_over_data :: proc(f: proc(payload: u64, at: Drag, data: rawptr), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_DRAG_OVER), rawptr(call_payload_at_data), rawptr(f), data)
}
// The drag left it.
on_drag_leave :: proc {on_drag_leave_plain, on_drag_leave_data}
on_drag_leave_plain :: proc(f: proc(payload: u64)) -> Prop {return drag_prop(in_events(EXTRA_ON_DRAG_LEAVE), rawptr(call_payload), rawptr(f))}
on_drag_leave_data :: proc(f: proc(payload: u64, data: rawptr), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_DRAG_LEAVE), rawptr(call_payload_data), rawptr(f), data)
}
// A drag it takes is released over it.
on_drop :: proc {on_drop_plain, on_drop_data}
on_drop_plain :: proc(f: proc(payload: u64, at: Drag)) -> Prop {return drag_prop(in_events(EXTRA_ON_DROP), rawptr(call_payload_at), rawptr(f))}
on_drop_data :: proc(f: proc(payload: u64, at: Drag, data: rawptr), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_DROP), rawptr(call_payload_at_data), rawptr(f), data)
}
// Spring-loading: a drag it takes rested on it (or Space was pressed):
// open what it stands for; false says it didn't.
on_drag_spring :: proc {on_drag_spring_plain, on_drag_spring_data}
on_drag_spring_plain :: proc(f: proc(payload: u64) -> bool) -> Prop {return drag_prop(in_events(EXTRA_ON_DRAG_SPRING), rawptr(call_payload_bool), rawptr(f))}
on_drag_spring_data :: proc(f: proc(payload: u64, data: rawptr) -> bool, data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_DRAG_SPRING), rawptr(call_payload_bool_data), rawptr(f), data)
}
// Files from another app dropped on it: their paths, lent for the call.
on_file_drop :: proc {on_file_drop_plain, on_file_drop_data}
on_file_drop_plain :: proc(f: proc(paths: []string, at: Drag)) -> Prop {return drag_prop(in_events(EXTRA_ON_FILE_DROP), rawptr(call_files), rawptr(f))}
on_file_drop_data :: proc(f: proc(paths: []string, at: Drag, data: rawptr), data: rawptr) -> Prop {
	return drag_prop(in_events(EXTRA_ON_FILE_DROP), rawptr(call_files_data), rawptr(f), data)
}
// Files from another app came over it (`.On` held) or left.
on_file_hover :: proc {on_file_hover_plain, on_file_hover_data}
on_file_hover_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(in_events(EXTRA_ON_FILE_HOVER), h)}
on_file_hover_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(in_events(EXTRA_ON_FILE_HOVER), h, data)}
