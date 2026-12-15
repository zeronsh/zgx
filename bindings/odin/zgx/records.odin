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
	// How many it holds: a virtual list's `count`.
	count:   Int,
	// Bumped by every write: what follows every record (`record_list`).
	written: Int,
	// Lets go of what a record holds (its strings) as it goes; nil, nothing.
	free:    proc(value: ^T),
	at:      map[u64]^Record(T),
	made:    u64,
	dead:    [dynamic]^Record(T),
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
	set(r.count, len(r.at))
	return rec
}
// Puts `value` at `index` (its end, past it); its record.
insert_record :: proc(r: ^Records($T), index: int, value: T) -> ^Record(T) {
	rec := made_record(r, value)
	insert_at(r.ids, index, rec.id)
	set(r.count, len(r.at))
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
	set(r.count, len(r.at))
	set(r.written, peek(r.written) + 1)
	return true
}
// Moves the record at `from` to `to`: its row moves with it, keeping its
// view.
move_record :: proc(r: ^Records($T), from, to: int) {move_item(r.ids, from, to)}

// Every record in order, made with `allocator`; followed: what reads it
// is asked again as any record comes, goes, moves or is written (a count
// of the unread, a total).
record_list :: proc(r: ^Records($T), allocator := context.temp_allocator) -> []^Record(T) {
	_ = get(r.written)
	ids := read_items(r.ids, context.temp_allocator)
	out := make([]^Record(T), len(ids), allocator)
	for id, i in ids {out[i] = r.at[id]}
	return out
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

// Stops it: every record let go of.
release_records :: proc(r: ^Records($T)) {
	let_go_dead(r)
	for _, rec in r.at {let_go_record(r, rec)}
	delete(r.at)
	delete(r.dead)
	release_items(r.ids)
	release_state(r.count)
	release_state(r.written)
	free(r)
}

// Records kept in order (Luau's `ui.sorted(rows, { by, descending, filter
// })` over a list of tables): `items` holds the ids of the records `keep`
// is true for (all, without one), ordered by `less` (`descending`: last
// first), equal ones in the list's order. Sorted again, in compiled code,
// as records come, go or are written, or a state `less` or `keep` reads
// changes; an `each` over it moves rows with their records.
// `release_sorted_records` stops it.
//
//	by_date := ui.sorted_records(mails, proc(a, b: ^Mail) -> bool {return a.date > b.date})
//	ui.list({count = by_date.count, key = ui.record_key, row = mail_row, data = by_date})
//	// The row: ui.record(by_date.records, row.key)
Sorted_Records :: struct($T: typeid) {
	// (First: `record_key` reads it.)
	items:      Items,
	count:      Int,
	records:    ^Records(T),
	less:       proc(a, b: ^T) -> bool,
	keep:       proc(value: ^T) -> bool,
	descending: bool,
	effect:     Effect,
	shown:      [dynamic]u64,
}
sorted_records :: proc(r: ^Records($T), less: proc(a, b: ^T) -> bool, keep: proc(value: ^T) -> bool = nil, descending := false) -> ^Sorted_Records(T) {
	s := new(Sorted_Records(T))
	s^ = {items = items_of(), count = state(0), records = r, less = less, keep = keep, descending = descending}
	again: proc(s: ^Sorted_Records(T)) = sort_records_again
	s.effect = effect(again, s)
	return s
}
@(private)
sort_records_again :: proc(s: ^Sorted_Records($T)) {
	all := record_list(s.records)
	n := 0
	for rec in all {
		if s.keep == nil || s.keep(&rec.value) {
			all[n] = rec
			n += 1
		}
	}
	kept := all[:n]
	// Last first, equal ones still in the list's order: sorted reversed,
	// and turned back.
	if s.descending {slice.reverse(kept)}
	context.user_ptr = s
	slice.stable_sort_by(kept, proc(a, b: ^Record(T)) -> bool {
		return (^Sorted_Records(T))(context.user_ptr).less(&a.value, &b.value)
	})
	if s.descending {slice.reverse(kept)}
	ids := make([]u64, n, context.temp_allocator)
	for rec, i in kept {ids[i] = rec.id}
	if slice.equal(ids, s.shown[:]) {return}
	clear(&s.shown)
	append(&s.shown, ..ids)
	replace_items(s.items, ids)
	set(s.count, n)
}
release_sorted_records :: proc(s: ^Sorted_Records($T)) {
	release_effect(s.effect)
	release_items(s.items)
	release_state(s.count)
	delete(s.shown)
	free(s)
}
