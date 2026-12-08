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
capture_keys :: proc(on := true) -> Prop {return area_flag(EXTRA_CAPTURE_KEYS, on)}
// It takes keyboard focus (and so `on_key`).
focusable :: proc(on := true) -> Prop {return area_flag(EXTRA_FOCUSABLE, on)}
// Pressing it moves focus to it (false: focus stays where it was).
focus_on_press :: proc(on := true) -> Prop {return area_flag(EXTRA_FOCUS_ON_PRESS, on)}
// Whether the pointer reaches it (false: it goes through to what is under).
pointer_events :: proc(on := true) -> Prop {return area_flag(EXTRA_POINTER_EVENTS, on)}
// Dragging it drags the window (a title bar of the app's own).
window_drag :: proc(on := true) -> Prop {return area_flag(EXTRA_WINDOW_DRAG, on)}

// A key pressed while it (or what it holds) has focus: `e.key` ("a", "Enter", "ArrowLeft"), `e.code`, `e.held`; true back takes it.
on_key :: proc {on_key_plain, on_key_data}
on_key_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_KEY, h)}
on_key_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_KEY, h, data)}
// A key let go: `e.key`.
on_key_up :: proc {on_key_up_plain, on_key_up_data}
on_key_up_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_KEY_UP, h)}
on_key_up_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_KEY_UP, h, data)}
// The primary button pressed on it (`e.clicks`: 2 for a double click's second). With `on_pointer_move` or `on_release` too, the pointer is its until released, wherever it goes.
on_press :: proc {on_press_plain, on_press_data}
on_press_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_PRESS, h)}
on_press_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_PRESS, h, data)}
// The primary button released.
on_release :: proc {on_release_plain, on_release_data}
on_release_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_RELEASE, h)}
on_release_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_RELEASE, h, data)}
// The pointer moved over it: `e.dx`, `e.dy` since the last move (`.Locked` held: the mouse's motion while the pointer is locked).
on_pointer_move :: proc {on_pointer_move_plain, on_pointer_move_data}
on_pointer_move_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_POINTER_MOVE, h)}
on_pointer_move_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_POINTER_MOVE, h, data)}
// The pointer came over it (`.On in e.held`) or left.
on_hover :: proc {on_hover_plain, on_hover_data}
on_hover_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_HOVER, h)}
on_hover_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_HOVER, h, data)}
// It took keyboard focus.
on_focus :: proc {on_focus_plain, on_focus_data}
on_focus_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_FOCUS, h)}
on_focus_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_FOCUS, h, data)}
// It lost keyboard focus.
on_blur :: proc {on_blur_plain, on_blur_data}
on_blur_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_BLUR, h)}
on_blur_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_BLUR, h, data)}
// A wheel or trackpad scroll over it: `e.dx`, `e.dy` in its own points; true back takes it from the scroll views around it.
on_wheel :: proc {on_wheel_plain, on_wheel_data}
on_wheel_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_WHEEL, h)}
on_wheel_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_WHEEL, h, data)}
// A pinch over it: `e.scale`; true back takes it.
on_pinch :: proc {on_pinch_plain, on_pinch_data}
on_pinch_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_PINCH, h)}
on_pinch_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_PINCH, h, data)}
// A double click on it.
on_double_click :: proc {on_double_click_plain, on_double_click_data}
on_double_click_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_DOUBLE_CLICK, h)}
on_double_click_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_DOUBLE_CLICK, h, data)}
// A click of a button past the primary: `e.button` (1 the middle, 2 the secondary, 3 and up others).
on_aux_click :: proc {on_aux_click_plain, on_aux_click_data}
on_aux_click_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_AUX_CLICK, h)}
on_aux_click_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_AUX_CLICK, h, data)}
// Its size changed (`e.width`, `e.height`), first as it is laid out; moving doesn't call it.
on_resize :: proc {on_resize_plain, on_resize_data}
on_resize_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_RESIZE, h)}
on_resize_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_RESIZE, h, data)}
// It was mounted.
on_mount :: proc {on_mount_plain, on_mount_data}
on_mount_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_MOUNT, h)}
on_mount_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_MOUNT, h, data)}
// Any of it came into view (`.On in e.held`), or all of it left (inside
// every clip and scroll viewport above it), and at its first layout: told
// after the frame, so what it builds lays out next. Build what only matters
// on screen.
on_visible :: proc {on_visible_plain, on_visible_data}
on_visible_plain :: proc(h: proc(e: Event) -> bool) -> Prop {return event_prop(EXTRA_ON_VISIBLE, h)}
on_visible_data :: proc(h: proc(e: Event, data: rawptr) -> bool, data: rawptr) -> Prop {return event_prop_data(EXTRA_ON_VISIBLE, h, data)}
// With `on_visible`: it counts as in view once any of it comes within
// `points` of showing (build what is about to scroll in before it does).
visible_margin :: proc(points: f32) -> Prop {return area_num(EXTRA_VISIBLE_MARGIN, points)}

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
