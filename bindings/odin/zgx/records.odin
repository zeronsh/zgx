package zgx

import "core:slice"

// Records: a list of the app's own structs, as a Luau state holding a list
// of tables is (`items:push(v)`, `:set_key({ 3, "title" }, v)`, `:patch`):
// a mailbox's mails, a board's cards. Each record is an id in `ids`, so
// `each({items = r.ids, row = …})` and `list` make a row per record, keyed
// by it, a row keeping its view as records come, go and move; a virtual
// `list` takes `count` and `record_key`:
//
//	ui.list({count = mails.count, key = ui.record_key, row = mail_row, data = mails})
//
// A row reads its record with `read_record` in what follows it
// (`reactive_text`, a computed value, an effect); a write (`edit_record`,
// `write_record`) updates what read that record, and nothing else: no
// state per field, none per record until something follows it.
//
//	mails := ui.records(Mail)
//	ui.add_record(mails, Mail{subject = "Hello"})
//	// A row: its record, and a text following one field.
//	m := ui.record(mails, row.key)
//	ui.text({ui.reactive_text(proc(m: ^ui.Record(Mail)) -> string {return ui.read_record(m).subject}, m)})
//	// A click: the field written, the rows reading it updated.
//	m := ui.edit_record(rec)
//	m.starred = true
//
// A record stays where it is in memory while it's held: a row may keep its
// pointer, and its handlers may take it. One taken out is let go of at the
// next change after, its rows surely gone (`free` it, given, lets go of
// what it holds), or with the list (`release_records`).
Records :: struct($T: typeid) {
	// The records' ids in order: what a list makes its rows by. (First:
	// `record_key` reads it.)
	ids:     Items,
	// The records in `ids`'s order: what a pass over them all reads (a
	// sorted view's, `record_list`), with no copy of the list and no
	// lookup an id. Written as `ids` is, by these procs alone.
	order:   [dynamic]^Record(T),
	// How many it holds: a virtual list's `count`.
	count:   Int,
	// Bumped by every write: what follows every record (`record_list`).
	written: Int,
	// Lets go of what a record holds (its strings) as it goes; nil, nothing.
	free:    proc(value: ^T),
	at:      map[u64]^Record(T),
	made:    u64,
	dead:    [dynamic]^Record(T),
	// Its sorted views: each re-places a record as it comes, goes or is
	// written (`place_record`).
	views:   [dynamic]^Sorted_Records(T),
}
// One record: its `value`, read with `read_record`, written with
// `edit_record` or `write_record`.
Record :: struct($T: typeid) {
	value:   T,
	id:      u64,
	records: ^Records(T),
	// Made as something first follows the record (`read_record`).
	version: Int,
}

records :: proc($T: typeid, free: proc(value: ^T) = nil) -> ^Records(T) {
	r := new(Records(T))
	r^ = {ids = items_of(), count = state(0), written = state(0), free = free}
	return r
}

// Adds `value` at its end; its record.
add_record :: proc(r: ^Records($T), value: T) -> ^Record(T) {
	rec := made_record(r, value)
	push(r.ids, rec.id)
	append(&r.order, rec)
	set(r.count, len(r.at))
	for s in r.views {place_record(s, rec)}
	return rec
}
// Puts `value` at `index` (its end, past it); its record.
insert_record :: proc(r: ^Records($T), index: int, value: T) -> ^Record(T) {
	rec := made_record(r, value)
	insert_at(r.ids, index, rec.id)
	inject_at(&r.order, clamp(index, 0, len(r.order)), rec)
	set(r.count, len(r.at))
	for s in r.views {place_record(s, rec)}
	return rec
}
@(private)
made_record :: proc(r: ^Records($T), value: T) -> ^Record(T) {
	let_go_dead(r)
	r.made += 1
	rec := new(Record(T))
	rec^ = {value = value, id = r.made, records = r}
	r.at[rec.id] = rec
	set(r.written, peek(r.written) + 1)
	return rec
}

// The record `id` names (a row's `key`), or nil once taken out.
record :: proc(r: ^Records($T), id: u64) -> ^Record(T) {return r.at[id]}
// The record at `index`, or nil past its end.
record_at :: proc(r: ^Records($T), index: int) -> ^Record(T) {
	id, ok := item_at(r.ids, index)
	return r.at[id] if ok else nil
}
// How many it holds (followed, as `count_items` is).
count_records :: proc(r: ^Records($T)) -> int {return count_items(r.ids)}

// A virtual list's `key` over records, or sorted records, given as its
// `data`: the id at the row's place, which its `Row.key` then is.
record_key :: proc(r: Row) -> u64 {
	id, _ := item_at((^Items)(r.data)^, r.index)
	return id
}

// Its value, followed: what reads it here (a text's proc, a computed value,
// an effect) is asked again as the record is written, and only then.
read_record :: proc(rec: ^Record($T)) -> ^T {
	if rec.version == nil {rec.version = state(0)}
	_ = get(rec.version)
	return &rec.value
}
// Its value, not followed.
peek_record :: proc(rec: ^Record($T)) -> ^T {return &rec.value}

// Its value, to change in place: what read it is updated as the calling
// scope ends (`changed_record`), once, however many fields it wrote.
//
//	m := ui.edit_record(rec)
//	m.starred = true
//	m.read = true
@(deferred_in = changed_record)
edit_record :: proc(rec: ^Record($T)) -> ^T {return &rec.value}
// `value` in place of what it held (let go of, with `free`).
write_record :: proc(rec: ^Record($T), value: T) {
	if rec.records.free != nil {rec.records.free(&rec.value)}
	rec.value = value
	changed_record(rec)
}
// Updates what read the record: after writing its value through
// `peek_record` (`edit_record` calls it itself).
changed_record :: proc(rec: ^Record($T)) {
	if rec.version != nil {set(rec.version, peek(rec.version) + 1)}
	set(rec.records.written, peek(rec.records.written) + 1)
	for s in rec.records.views {place_record(s, rec)}
}

// Takes the record `id` names out: its row goes. False if it isn't there.
remove_record :: proc(r: ^Records($T), id: u64) -> bool {
	at := index_of(r.ids, id)
	if at < 0 {return false}
	let_go_dead(r)
	rec := r.at[id]
	delete_key(&r.at, id)
	append(&r.dead, rec)
	remove_at(r.ids, at)
	ordered_remove(&r.order, at)
	set(r.count, len(r.at))
	set(r.written, peek(r.written) + 1)
	for s in r.views {place_record(s, rec, gone = true)}
	return true
}
// Moves the record at `from` to `to`: its row moves with it, keeping its
// view. (Sorted views sort again: equal records follow the list's order.)
move_record :: proc(r: ^Records($T), from, to: int) {
	move_item(r.ids, from, to)
	// As the list moves it (`zgx_list_move`): `to` past the end, last.
	to := len(r.order) - 1 if to < 0 || to >= len(r.order) else to
	if from < 0 || from >= len(r.order) || from == to {return}
	rec := r.order[from]
	ordered_remove(&r.order, from)
	inject_at(&r.order, to, rec)
	for s in r.views {sort_records_again(s)}
}

// Every record in order, made with `allocator`; followed: what reads it
// is asked again as any record comes, goes, moves or is written (a count
// of the unread, a total).
record_list :: proc(r: ^Records($T), allocator := context.temp_allocator) -> []^Record(T) {
	_ = get(r.written)
	_ = count_items(r.ids)
	return slice.clone(r.order[:], allocator)
}

@(private)
let_go_dead :: proc(r: ^Records($T)) {
	for rec in r.dead {let_go_record(r, rec)}
	clear(&r.dead)
}
@(private)
let_go_record :: proc(r: ^Records($T), rec: ^Record(T)) {
	if r.free != nil {r.free(&rec.value)}
	if rec.version != nil {release_state(rec.version)}
	free(rec)
}

// Stops it: every record let go of. (Its sorted views are released first.)
release_records :: proc(r: ^Records($T)) {
	assert(len(r.views) == 0, "zgx: a list of records released before its sorted views")
	let_go_dead(r)
	for _, rec in r.at {let_go_record(r, rec)}
	delete(r.at)
	delete(r.order)
	delete(r.dead)
	delete(r.views)
	release_items(r.ids)
	release_state(r.count)
	release_state(r.written)
	free(r)
}

// Records kept in order (Luau's `ui.sorted(rows, { by, descending, filter
// })` over a list of tables): `items` holds the ids of the records `keep`
// is true for (all, without one), ordered by `less` (`descending`: last
// first), equal ones in the list's order. A record added, taken out or
// written is re-placed alone, `less` asked of a few others (a binary
// search), as Luau's re-places only the rows written; it is all sorted
// again, in compiled code, as a state `less` or `keep` reads changes, or a
// record moves. With no `less` they stay in the list's order: a filter
// alone (a mailbox's mails, a search's). An `each` or a list over it moves rows with their records.
// `less` and `keep` read the values they are given as they are (not
// `read_record`). `before`, if given, is called once ahead of each pass of
// them, sorting all or re-placing one: where the states they compare with
// are read (followed while sorting all), once rather than per record, as
// a Rust or Luau closure captures them. `release_sorted_records` stops it,
// before its records' `release_records`.
//
//	by_date := ui.sorted_records(mails, proc(a, b: ^Mail) -> bool {return a.date > b.date})
//	ui.list({count = by_date.count, key = ui.record_key, row = mail_row, data = by_date})
//	// The row: ui.record(by_date.records, row.key)
//
//	// A search: the query read once a pass, not once a mail.
//	needle: string
//	found := ui.sorted_records(mails, keep = proc(m: ^Mail) -> bool {
//		return strings.contains(m.subject, needle)
//	}, before = proc() {needle = ui.get(query)})
Sorted_Records :: struct($T: typeid) {
	// (First: `record_key` reads it.)
	items:      Items,
	count:      Int,
	records:    ^Records(T),
	less:       proc(a, b: ^T) -> bool,
	keep:       proc(value: ^T) -> bool,
	before:     proc(),
	descending: bool,
	effect:     Effect,
	// What `items` holds.
	shown:      [dynamic]u64,
}
sorted_records :: proc(r: ^Records($T), less: proc(a, b: ^T) -> bool = nil, keep: proc(value: ^T) -> bool = nil, descending := false, before: proc() = nil) -> ^Sorted_Records(T) {
	s := new(Sorted_Records(T))
	s^ = {items = items_of(), count = state(0), records = r, less = less, keep = keep, before = before, descending = descending}
	append(&r.views, s)
	again: proc(s: ^Sorted_Records(T)) = sort_records_again
	s.effect = effect(again, s)
	return s
}
// Sorts it all: as it is made, and again as a state `less` or `keep` reads
// changes (what it follows: not the records, which `place_record` follows
// one at a time).
@(private)
sort_records_again :: proc(s: ^Sorted_Records($T)) {
	if s.before != nil {s.before()}
	order := s.records.order[:]
	sorted := make([]u64, len(order), context.temp_allocator)
	n := 0
	if s.less == nil {
		// A filter alone: the ids kept, in the list's order (last first,
		// descending), with nothing to sort.
		if keep := s.keep; keep != nil {
			for rec in order {
				if keep(&rec.value) {
					sorted[n] = rec.id
					n += 1
				}
			}
		} else {
			for rec, i in order {sorted[i] = rec.id}
			n = len(order)
		}
		if s.descending {slice.reverse(sorted[:n])}
	} else {
		kept := make([]^Record(T), len(order), context.temp_allocator)
		for rec in order {
			if s.keep == nil || s.keep(&rec.value) {
				kept[n] = rec
				n += 1
			}
		}
		kept = kept[:n]
		// Last first, equal ones still in the list's order: sorted
		// reversed, and turned back.
		if s.descending {slice.reverse(kept)}
		context.user_ptr = s
		slice.stable_sort_by(kept, proc(a, b: ^Record(T)) -> bool {
			return (^Sorted_Records(T))(context.user_ptr).less(&a.value, &b.value)
		})
		if s.descending {slice.reverse(kept)}
		for rec, i in kept {sorted[i] = rec.id}
	}
	sorted = sorted[:n]
	if slice.equal(sorted, s.shown[:]) {return}
	clear(&s.shown)
	append(&s.shown, ..sorted)
	replace_items(s.items, sorted)
	set(s.count, n)
}
// `rec` added, written or (`gone`) taken out: re-placed alone, the rows
// between moving one place with its row.
@(private)
place_record :: proc(s: ^Sorted_Records($T), rec: ^Record(T), gone := false) {
	was := -1
	for id, i in s.shown {
		if id == rec.id {
			was = i
			break
		}
	}
	if was >= 0 {ordered_remove(&s.shown, was)}
	// Read, not followed: whatever is running now doesn't follow them.
	if !gone && s.before != nil {untracked(s.before)}
	now := -1
	if !gone && (s.keep == nil || s.keep(&rec.value)) && s.less == nil {
		// In the list's order: after those shown before it there (the
		// shown are in that order), last first descending.
		now = 0
		order := s.records.order[:]
		for k in 0 ..< len(order) {
			id := order[len(order) - 1 - k].id if s.descending else order[k].id
			if id == rec.id {break}
			if now < len(s.shown) && s.shown[now] == id {now += 1}
		}
		inject_at(&s.shown, now, rec.id)
	} else if !gone && (s.keep == nil || s.keep(&rec.value)) {
		// Where it goes: after every record it doesn't go before.
		order: []u64 // The list's order, read once a tie asks it.
		lo, hi := 0, len(s.shown)
		for lo < hi {
			mid := (lo + hi) / 2
			if goes_before(s, s.records.at[s.shown[mid]], rec, &order) {lo = mid + 1} else {hi = mid}
		}
		now = lo
		inject_at(&s.shown, now, rec.id)
	}
	switch {
	case was >= 0 && now >= 0:
		move_item(s.items, was, now)
	case was >= 0:
		remove_at(s.items, was)
		set(s.count, len(s.shown))
	case now >= 0:
		insert_at(s.items, now, rec.id)
		set(s.count, len(s.shown))
	}
}
// Whether `a` goes before `b`: by `less` (the other way, descending), and
// equal ones in the list's order.
@(private)
goes_before :: proc(s: ^Sorted_Records($T), a, b: ^Record(T), order: ^[]u64) -> bool {
	x, y := &a.value, &b.value
	if s.descending {x, y = y, x}
	if s.less(x, y) {return true}
	if s.less(y, x) {return false}
	if order^ == nil {order^ = ids_now(s.records.ids)}
	at_a, _ := slice.linear_search(order^, a.id)
	at_b, _ := slice.linear_search(order^, b.id)
	return at_a < at_b
}
// A list's words, not followed, in the temporary allocator.
@(private)
Ids_Now :: struct {
	l:   Items,
	out: []u64,
}
@(private)
ids_now :: proc(l: Items) -> []u64 {
	at := Ids_Now{l = l}
	untracked(proc(at: ^Ids_Now) {at.out = read_items(at.l, context.temp_allocator)}, &at)
	return at.out
}
release_sorted_records :: proc(s: ^Sorted_Records($T)) {
	for v, i in s.records.views {
		if v == s {
			unordered_remove(&s.records.views, i)
			break
		}
	}
	release_effect(s.effect)
	release_items(s.items)
	release_state(s.count)
	delete(s.shown)
	free(s)
}
