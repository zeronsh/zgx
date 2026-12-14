package zgx

import "core:fmt"

// `each` with motion (Luau's `ui.each` options `animate`, `enter`, `exit`,
// `initial`, `reorder` and `item_label`): rows keyed by `key` or `items`
// slide, come, go and move by drag or keyboard. Each row is a column of
// its own around what `row` makes, holding its place: rows that stay slide
// on the compositor (`layout(.Position)`), new rows play `enter`, and a
// row whose item went leaves the flow where it stood (what follows closes
// up) and plays `exit` before it unmounts.
//
//	ui.each({items = ids, row = todo_row, animate = true,
//		enter = {{"opacity", ui.Tween{from = 0, to = 1}}},
//		exit = {{"opacity", ui.Tween{to = 0}}},
//		reorder = proc(from, to: int, _: rawptr) {ui.move_item(ids, from, to)}})

@(private)
Each_Entry :: struct {
	s:        ^Each_Motion,
	gen:      u64,
	key:      u64,
	// Where its item is in the list (rows that leave keep their last).
	index:    int,
	at:       Int,
	r:        Ref,
	leaving:  bool,
	// The drop line over its top or bottom edge, hidden while true; what
	// a keyboard move said, heard and not seen.
	no_above: Bool,
	no_below: Bool,
	heard:    Str,
}
@(private)
Each_Motion :: struct {
	e:           Each,
	// Every row shown, leaving ones in the place they had.
	entries:     [dynamic]^Each_Entry,
	count:       Int,
	// How many of them stay (the list's length).
	live:        int,
	watch:       Effect,
	started:     bool,
	// Where a drag would drop.
	target:      ^Each_Entry,
	// Entries whose rows went: let go of at the next change, once their
	// rows are surely gone (a row's own cleanup runs too as a kept tree is
	// built again, its entry still shown).
	dead:        [dynamic]^Each_Entry,
	// Rows to play `enter` on once mounted, and the timer that does.
	entering:    [dynamic]u64,
	enter_timer: Timer,
}
// Live entries (a drag's payload is one): a payload that is not, or a row
// freed, is not taken.
@(private, thread_local)
each_entries: map[^Each_Entry]struct{}
@(private, thread_local)
each_leaving: map[Animation]^Each_Entry
// Every row's number, its id's: unique on the thread, as what anime's
// selectors find is.
@(private, thread_local)
each_rows: u64

@(private)
moves :: proc(e: Each) -> bool {
	return (e.key != nil || e.items != nil) && (e.animate || len(e.enter) > 0 || len(e.exit) > 0 || e.reorder != nil)
}

@(private)
each_motion :: proc(e: Each, args: []Arg) -> Node {
	s := new(Each_Motion)
	s.e = e
	s.e.enter = clone_props(e.enter)
	s.e.exit = clone_props(e.exit)
	s.count = state(0)
	s.watch = effect(proc(s: ^Each_Motion) {
		keys := make([dynamic]u64, context.temp_allocator)
		if s.e.items != nil {
			n := count_items(s.e.items)
			for i in 0 ..< n {
				k, _ := item_at(s.e.items, i)
				append(&keys, k)
			}
		} else {
			n: int
			switch c in s.e.count {
			case int:
				n = c
			case Int:
				n = get(c)
			}
			for i in 0 ..< n {append(&keys, s.e.key(Row{index = i, data = s.e.data}))}
		}
		// Nothing past here reads a state: the keys alone are followed.
		each_change(s, keys[:])
	}, s)
	return each_with({count = s.count, data = s, key = proc(r: Row) -> u64 {
			return (cast(^Each_Motion)r.data).entries[r.index].gen
		}, row = each_motion_row}, own_args(args, on_cleanup(proc(data: rawptr) {each_motion_free(cast(^Each_Motion)data)}, s)))
}

// `args` and `own` after them, in the temporary allocator.
@(private)
own_args :: proc(args: []Arg, own: Arg) -> []Arg {
	out := make([]Arg, len(args) + 1, context.temp_allocator)
	copy(out, args)
	out[len(args)] = own
	return out
}
@(private)
clone_props :: proc(props: []Anime_Prop) -> []Anime_Prop {
	if len(props) == 0 {return nil}
	out := make([]Anime_Prop, len(props))
	copy(out, props)
	return out
}

// The list's keys now: rows that stay take their places, new ones are
// made, and rows whose keys went leave (playing `exit`) or just go.
@(private)
each_change :: proc(s: ^Each_Motion, keys: []u64) {
	for en in s.dead {each_entry_free(en)}
	clear(&s.dead)
	live := make(map[u64]^Each_Entry, len(s.entries), context.temp_allocator)
	for en in s.entries {
		if !en.leaving {live[en.key] = en}
	}
	staying := make(map[^Each_Entry]struct{}, len(keys), context.temp_allocator)
	order := make([dynamic]^Each_Entry, 0, len(keys), context.temp_allocator)
	for k, i in keys {
		en, ok := live[k]
		if ok {
			delete_key(&live, k)
			if en.index != i {
				en.index = i
				set(en.at, i)
			}
		} else {
			each_rows += 1
			en = new(Each_Entry)
			en^ = {
				s        = s,
				gen      = each_rows,
				key      = k,
				index    = i,
				at       = state(i),
				r        = make_ref(),
				no_above = state(true),
				no_below = state(true),
				heard    = state(""),
			}
			on_heap(&each_entries)
			each_entries[en] = {}
			if len(s.e.enter) > 0 && (s.started || s.e.initial) {append(&s.entering, en.gen)}
		}
		staying[en] = {}
		append(&order, en)
	}
	// What is left of the old rows goes: out of the flow where it stood,
	// playing its exit, or at once.
	for _, en in live {
		if s.target == en {each_target(s, nil, false)}
		if len(s.e.exit) > 0 && zgx_ref_hold_out(rawptr(en.r)) {
			en.leaving = true
			a := animate(fmt.tprintf("#zgx-each-%d", en.gen), s.e.exit, s.e.opts)
			on_heap(&each_leaving)
			each_leaving[a] = en
			animation_then(a, proc(a: Animation) {
				en, ok := each_leaving[a]
				if !ok {return}
				delete_key(&each_leaving, a)
				release_animation(a)
				each_gone(en)
			})
		} else {
			append(&s.dead, en)
		}
	}
	// Leaving rows keep their place in the order (it decides what paints
	// over what), after the row they followed.
	shown := make([dynamic]^Each_Entry, 0, len(order) + len(s.entries))
	behind := make(map[^Each_Entry][dynamic]^Each_Entry, 8, context.temp_allocator)
	anchor: ^Each_Entry
	for en in s.entries {
		if en.leaving {
			if anchor == nil {
				append(&shown, en)
			} else {
				list := behind[anchor] or_else make([dynamic]^Each_Entry, context.temp_allocator)
				append(&list, en)
				behind[anchor] = list
			}
		} else if en in staying {
			anchor = en
		}
	}
	for en in order {
		append(&shown, en)
		if followers, ok := behind[en]; ok {append(&shown, ..followers[:])}
	}
	delete(s.entries)
	s.entries = shown
	s.live = len(keys)
	s.started = true
	set(s.count, len(s.entries))
	if len(s.entering) > 0 {
		if s.enter_timer != nil {stop(s.enter_timer)}
		// Once mounted: before the next frame.
		s.enter_timer = after(0, proc(s: ^Each_Motion) {
			s.enter_timer = nil
			for gen in s.entering {
				release_animation(animate(fmt.tprintf("#zgx-each-%d", gen), s.e.enter, s.e.opts))
			}
			clear(&s.entering)
		}, s)
	}
}

// A leaving row's exit ended: it goes.
@(private)
each_gone :: proc(en: ^Each_Entry) {
	s := en.s
	for other, i in s.entries {
		if other == en {
			ordered_remove(&s.entries, i)
			break
		}
	}
	append(&s.dead, en)
	set(s.count, len(s.entries))
}

@(private)
each_motion_row :: proc(r: Row) -> Node {
	s := cast(^Each_Motion)r.data
	// Rows that enter and leave are found by id: the engine made before the
	// first row is, its elements anime's from the start.
	if len(s.e.enter) > 0 || len(s.e.exit) > 0 {zgx_anime_ready()}
	en := s.entries[r.index]
	item := Row{index = en.index, key = en.key, at = en.at, data = s.e.data}
	args := make([dynamic]Arg, context.temp_allocator)
	append(&args, ref(en.r))
	if s.e.animate {
		append(&args, layout(.Position))
		if s.e.move_ms > 0 {append(&args, layout_duration(s.e.move_ms))}
		if s.e.move_ease != "" {append(&args, layout_ease(s.e.move_ease))}
	}
	if s.e.reorder != nil {
		name := s.e.item_label(item) if s.e.item_label != nil else fmt.tprint(en.key)
		// A Tab stop a reader names, works and is told how to move, as
		// dnd-kit's sortable items are.
		append(
			&args,
			relative(),
			focusable(),
			role("button"),
			label(name),
			description("Alt+Up and Alt+Down move it"),
			on_drag(proc(data: rawptr) -> (u64, bool) {
				en := cast(^Each_Entry)data
				return u64(uintptr(en)), !en.leaving
			}, en),
			drop_when(proc(payload: u64) -> bool {
				from := cast(^Each_Entry)uintptr(payload)
				return from in each_entries && !from.leaving
			}),
			on_drag_over(proc(payload: u64, at: Drag, data: rawptr) {
				en := cast(^Each_Entry)data
				if from := cast(^Each_Entry)uintptr(payload); from.s == en.s {
					each_target(en.s, en, at.local_y > at.height / 2)
				}
			}, en),
			on_drag_leave(proc(_: u64, data: rawptr) {
				en := cast(^Each_Entry)data
				if en.s.target == en {each_target(en.s, nil, false)}
			}, en),
			on_drop(proc(payload: u64, at: Drag, data: rawptr) {
				en := cast(^Each_Entry)data
				s := en.s
				each_target(s, nil, false)
				from := cast(^Each_Entry)uintptr(payload)
				if from.s != s || from.leaving || en.leaving {return}
				to := en.index + 1 if at.local_y > at.height / 2 else en.index
				if from.index < to {to -= 1}
				if from.index != to {s.e.reorder(from.index, to, s.e.data)}
			}, en),
			on_key(proc(e: Event, data: rawptr) -> bool {
				if .Alt not_in e.held || (e.key != "ArrowUp" && e.key != "ArrowDown") {return false}
				en := cast(^Each_Entry)data
				s := en.s
				if en.leaving {return true}
				from := en.index
				to := from - 1 if e.key == "ArrowUp" else from + 1
				if to >= 0 && to < s.live {
					name := fmt.tprint(en.key)
					if s.e.item_label != nil {
						name = s.e.item_label(Row{index = en.index, key = en.key, at = en.at, data = s.e.data})
					}
					s.e.reorder(from, to, s.e.data)
					set(en.heard, fmt.tprintf("Moved %s to position %d of %d", name, to + 1, s.live))
				}
				return true
			}, en),
		)
	}
	// What enters and leaves: inside the row, apart from what slides it
	// (anime's id and a layout move on one node would end the exit as it
	// starts).
	append(&args, column({id(fmt.tprintf("zgx-each-%d", en.gen)), s.e.row(item)}))
	if s.e.reorder != nil {
		// Where a drag would drop, over the row's edge.
		append(&args, div({absolute(), left(0), right(0), top(0), h(2), bg(.Accent), aria_hidden(), hidden(en.no_above)}))
		append(&args, div({absolute(), left(0), right(0), bottom(0), h(2), bg(.Accent), aria_hidden(), hidden(en.no_below)}))
		append(&args, text({absolute(), w(0), h(0), overflow(.Hidden), live(.Polite), en.heard}))
	}
	return column(args[:])
}

// Where a drag would drop: over `en`'s top edge, or its bottom one
// (`after`); nil shows none.
@(private)
each_target :: proc(s: ^Each_Motion, en: ^Each_Entry, after: bool) {
	if old := s.target; old != nil && old != en {
		set(old.no_above, true)
		set(old.no_below, true)
	}
	s.target = en
	if en != nil {
		set(en.no_above, after)
		set(en.no_below, !after)
	}
}

// An entry whose row went, or the list's as it goes.
@(private)
each_entry_free :: proc(en: ^Each_Entry) {
	if en not_in each_entries {return}
	delete_key(&each_entries, en)
	s := en.s
	if s.target == en {s.target = nil}
	for a, owner in each_leaving {
		if owner == en {
			delete_key(&each_leaving, a)
			release_animation(a)
			break
		}
	}
	release_ref(en.r)
	zgx_state_int_release(rawptr(en.at))
	zgx_state_bool_release(rawptr(en.no_above))
	zgx_state_bool_release(rawptr(en.no_below))
	zgx_state_str_release(rawptr(en.heard))
	free(en)
	if len(each_entries) == 0 {
		delete(each_entries)
		each_entries = nil
	}
	if len(each_leaving) == 0 {
		delete(each_leaving)
		each_leaving = nil
	}
}

// The list unmounted: its rows' entries and its own state go.
@(private)
each_motion_free :: proc(s: ^Each_Motion) {
	release_effect(s.watch)
	if s.enter_timer != nil {stop(s.enter_timer)}
	for en in s.entries {each_entry_free(en)}
	for en in s.dead {each_entry_free(en)}
	delete(s.entries)
	delete(s.dead)
	delete(s.entering)
	delete(s.e.enter)
	delete(s.e.exit)
	zgx_state_int_release(rawptr(s.count))
	free(s)
}
