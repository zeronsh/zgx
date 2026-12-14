// Records: a list of the app's structs, as a Luau state holding a list of
// tables (bindings/odin/zgx/records.odin).
package zgx_test

import "core:fmt"
import "core:slice"
import "core:strings"
import "core:testing"
import ui "lib:zgx"

Mail :: struct {
	subject: string,
	date:    int,
	unread:  bool,
	// How often its row's text asked for it.
	asked:   int,
}

@(private = "file")
mails: ^ui.Records(Mail)
@(private = "file")
freed: int

@(private = "file")
free_mail :: proc(m: ^Mail) {
	delete(m.subject)
	freed += 1
}
@(private = "file")
subject_of :: proc(rec: ^ui.Record(Mail)) -> string {
	m := ui.read_record(rec)
	m.asked += 1
	return fmt.tprintf("%s%s", m.subject, " *" if m.unread else "")
}
@(private = "file")
mail_row :: proc(r: ui.Row) -> ui.Node {
	return ui.text({ui.reactive_text(subject_of, ui.record(mails, r.key))})
}
@(private = "file")
add_mail :: proc(i: int) -> ^ui.Record(Mail) {
	return ui.add_record(mails, Mail{subject = fmt.aprintf("Mail %d", i), date = i})
}
@(private = "file")
asked_in_all :: proc() -> (n: int) {
	for rec in ui.record_list(mails) {n += ui.peek_record(rec).asked}
	return
}

@(test)
a_record_written_updates_the_rows_reading_it_and_no_other :: proc(t: ^testing.T) {
	h := ui.headless(400, 400)
	defer ui.destroy(h)
	freed = 0
	mails = ui.records(Mail, free_mail)
	for i in 0 ..< 10 {add_mail(i)}
	ui.mount(h, ui.column({ui.each({items = mails.ids, row = mail_row})}))
	testing.expect(t, ui.has_text(h, "Mail 0"))
	testing.expect(t, ui.has_text(h, "Mail 9"))
	testing.expect_value(t, asked_in_all(), 10)
	// One field of one record: its row's text asked again, no other's.
	third := ui.record_at(mails, 3)
	{
		m := ui.edit_record(third)
		m.unread = true
	}
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Mail 3 *"))
	testing.expect_value(t, ui.peek_record(third).asked, 2)
	testing.expect_value(t, asked_in_all(), 11)
	// A whole record in place of another, the old one let go of.
	ui.write_record(third, Mail{subject = strings.clone("Moved on"), date = 3})
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Moved on"))
	testing.expect(t, !ui.has_text(h, "Mail 3 *"))
	testing.expect_value(t, freed, 1)
	// Asked once more, by the new value (its count started over).
	testing.expect_value(t, ui.peek_record(third).asked, 1)
	testing.expect_value(t, asked_in_all(), 10)
	ui.release_records(mails)
	testing.expect_value(t, freed, 11)
}

@(private = "file")
board: ^ui.Records(Mail)
@(private = "file")
board_freed: int
@(private = "file")
board_row :: proc(r: ui.Row) -> ui.Node {
	return ui.text({ui.reactive_text(proc(rec: ^ui.Record(Mail)) -> string {return ui.read_record(rec).subject}, ui.record(board, r.key))})
}
@(private = "file")
y_of :: proc(h: ui.Headless, s: string) -> f32 {
	b, _ := ui.headless_bounds(h, s)
	return b[1]
}

@(test)
records_come_go_and_move_with_their_rows :: proc(t: ^testing.T) {
	h := ui.headless(400, 400)
	defer ui.destroy(h)
	board_freed = 0
	board = ui.records(Mail, proc(m: ^Mail) {board_freed += 1})
	a := ui.add_record(board, Mail{subject = "Alpha"})
	ui.add_record(board, Mail{subject = "Beta"})
	ui.insert_record(board, 0, Mail{subject = "First"})
	ui.mount(h, ui.column({ui.each({items = board.ids, row = board_row})}))
	testing.expect_value(t, ui.count_records(board), 3)
	testing.expect_value(t, ui.peek(board.count), 3)
	testing.expect(t, y_of(h, "First") < y_of(h, "Alpha"))
	testing.expect(t, y_of(h, "Alpha") < y_of(h, "Beta"))
	// Moved: Alpha last.
	ui.move_record(board, 1, 2)
	ui.wait(h, 0)
	testing.expect(t, y_of(h, "Beta") < y_of(h, "Alpha"))
	// Taken out: its row goes; the record is let go of at the next change,
	// its row surely gone.
	testing.expect(t, ui.remove_record(board, a.id))
	testing.expect(t, !ui.remove_record(board, a.id))
	ui.wait(h, 0)
	testing.expect(t, !ui.has_text(h, "Alpha"))
	testing.expect(t, ui.record(board, a.id) == nil)
	testing.expect_value(t, ui.peek(board.count), 2)
	testing.expect_value(t, board_freed, 0)
	ui.add_record(board, Mail{subject = "Gamma"})
	ui.wait(h, 0)
	testing.expect_value(t, board_freed, 1)
	testing.expect(t, ui.has_text(h, "Gamma"))
	ui.release_records(board)
	testing.expect_value(t, board_freed, 4)
}

@(private = "file")
inbox: ^ui.Records(Mail)
@(private = "file")
inbox_row :: proc(r: ui.Row) -> ui.Node {
	return ui.text({ui.reactive_text(proc(rec: ^ui.Record(Mail)) -> string {return ui.read_record(rec).subject}, ui.record(inbox, r.key))})
}
@(private = "file")
unread_count :: proc() -> (n: int) {
	for rec in ui.record_list(inbox) {if rec.value.unread {n += 1}}
	return
}

@(test)
a_virtual_list_of_records_follows_only_the_records_it_shows :: proc(t: ^testing.T) {
	h := ui.headless(400, 400)
	defer ui.destroy(h)
	inbox = ui.records(Mail)
	defer ui.release_records(inbox)
	for i in 0 ..< 200 {ui.add_record(inbox, Mail{subject = fmt.tprintf("Inbox %d", i), date = i, unread = i % 2 == 0})}
	unread := ui.computed(unread_count)
	defer ui.release_computed(unread)
	ui.mount(h, ui.column({ui.text({"Unread: ", unread}), ui.list({count = inbox.count, key = ui.record_key, row = inbox_row, data = inbox, height = 20}, {ui.h(200)})}))
	testing.expect(t, ui.has_text(h, "Inbox 0"))
	testing.expect(t, !ui.has_text(h, "Inbox 100"))
	testing.expect(t, ui.has_text(h, "Unread: 100"))
	// The rows shown follow their records; one never shown has made
	// nothing to follow it by.
	testing.expect(t, ui.record_at(inbox, 0).version != nil)
	testing.expect(t, ui.record_at(inbox, 150).version == nil)
	// A record far out of view written: what reads every record follows.
	{
		m := ui.edit_record(ui.record_at(inbox, 151))
		m.unread = true
	}
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Unread: 101"))
	testing.expect(t, ui.record_at(inbox, 151).version == nil)
	// One shown written: its row.
	ui.write_record(ui.record_at(inbox, 1), Mail{subject = "Changed", unread = true})
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Changed"))
	testing.expect(t, ui.has_text(h, "Unread: 102"))
	// Taken out at the top: the list's rows follow their records' keys.
	ui.remove_record(inbox, ui.record_at(inbox, 0).id)
	ui.wait(h, 0)
	testing.expect(t, !ui.has_text(h, "Inbox 0"))
	testing.expect(t, ui.has_text(h, "Changed"))
	testing.expect(t, ui.has_text(h, "Unread: 101"))
}

@(private = "file")
sorted_mails: ^ui.Records(Mail)
@(private = "file")
by_date: ^ui.Sorted_Records(Mail)
@(private = "file")
sorted_row :: proc(r: ui.Row) -> ui.Node {
	return ui.text({ui.reactive_text(proc(rec: ^ui.Record(Mail)) -> string {return ui.read_record(rec).subject}, ui.record(sorted_mails, r.key))})
}

@(test)
sorted_records_follow_what_they_are_sorted_by :: proc(t: ^testing.T) {
	h := ui.headless(400, 400)
	defer ui.destroy(h)
	sorted_mails = ui.records(Mail)
	defer ui.release_records(sorted_mails)
	ui.add_record(sorted_mails, Mail{subject = "Monday", date = 1})
	wed := ui.add_record(sorted_mails, Mail{subject = "Wednesday", date = 3})
	ui.add_record(sorted_mails, Mail{subject = "Tuesday", date = 2})
	ui.add_record(sorted_mails, Mail{subject = "Spam", date = 9, unread = true})
	// Newest first, the unread left out.
	by_date = ui.sorted_records(sorted_mails, proc(a, b: ^Mail) -> bool {return a.date < b.date}, proc(m: ^Mail) -> bool {return !m.unread}, descending = true)
	defer ui.release_sorted_records(by_date)
	ui.mount(h, ui.column({ui.list({count = by_date.count, key = ui.record_key, row = sorted_row, data = by_date, height = 20}, {ui.h(200)})}))
	testing.expect_value(t, ui.peek(by_date.count), 3)
	testing.expect(t, !ui.has_text(h, "Spam"))
	testing.expect(t, y_of(h, "Wednesday") < y_of(h, "Tuesday"))
	testing.expect(t, y_of(h, "Tuesday") < y_of(h, "Monday"))
	// Wednesday's date written: sorted again, its row moved.
	{
		m := ui.edit_record(wed)
		m.date = 0
	}
	ui.wait(h, 0)
	testing.expect(t, y_of(h, "Monday") < y_of(h, "Wednesday"))
	testing.expect(t, y_of(h, "Tuesday") < y_of(h, "Monday"))
	// A record added comes in its place.
	ui.add_record(sorted_mails, Mail{subject = "Sunday", date = 7})
	ui.wait(h, 0)
	testing.expect_value(t, ui.peek(by_date.count), 4)
	testing.expect(t, y_of(h, "Sunday") < y_of(h, "Tuesday"))
}

@(private = "file")
placed: ^ui.Records(Mail)
@(private = "file")
asked_less: int
@(private = "file")
date_less :: proc(a, b: ^Mail) -> bool {
	asked_less += 1
	return a.date < b.date
}
@(private = "file")
read_only :: proc(m: ^Mail) -> bool {return !m.unread}

// What a sorted view holds, worked out from scratch: the list's records
// (by its ids, as a list reads them) `keep` is true for, stably sorted
// (equal ones in the list's order); unsorted, reversed if `descending`.
@(private = "file")
sorted_from_scratch :: proc(r: ^ui.Records(Mail), keep: proc(m: ^Mail) -> bool, descending: bool, sorted := true) -> []u64 {
	out := make([dynamic]u64, context.temp_allocator)
	for id in ui.read_items(r.ids, context.temp_allocator) {
		rec := ui.record(r, id)
		if keep == nil || keep(&rec.value) {append(&out, rec.id)}
	}
	if !sorted {
		if descending {slice.reverse(out[:])}
		return out[:]
	}
	// Insertion sort: stable, and asks no `less` of the view's.
	for i in 1 ..< len(out) {
		for j := i; j > 0; j -= 1 {
			a, b := ui.record(r, out[j - 1]).value.date, ui.record(r, out[j]).value.date
			if !(b > a if descending else b < a) {break}
			out[j - 1], out[j] = out[j], out[j - 1]
		}
	}
	return out[:]
}

@(test)
a_record_written_is_re_placed_alone_in_its_sorted_views :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	placed = ui.records(Mail)
	defer ui.release_records(placed)
	for i in 0 ..< 1000 {ui.add_record(placed, Mail{date = (i * 7919) % 1000})}
	by_date := ui.sorted_records(placed, date_less)
	defer ui.release_sorted_records(by_date)
	// Sorted once as it is made.
	testing.expect(t, asked_less > 1000)
	// A write: re-placed by a binary search, not all sorted again (some
	// twenty asks, not the thousands a sort of all takes).
	asked_less = 0
	{
		m := ui.edit_record(ui.record_at(placed, 500))
		m.date = 333
	}
	testing.expect(t, asked_less > 0 && asked_less <= 24)
	testing.expect(t, slice.equal(ui.read_items(by_date.items, context.temp_allocator), sorted_from_scratch(placed, nil, false)))
	// So is a record added and one taken out.
	asked_less = 0
	ui.add_record(placed, Mail{date = 10})
	ui.remove_record(placed, ui.record_at(placed, 3).id)
	testing.expect(t, asked_less <= 48)
	testing.expect(t, slice.equal(ui.read_items(by_date.items, context.temp_allocator), sorted_from_scratch(placed, nil, false)))
	testing.expect_value(t, ui.peek(by_date.count), 1000)
}

@(private = "file")
churned: ^ui.Records(Mail)

@(test)
sorted_records_hold_what_a_sort_from_scratch_would_through_every_change :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	churned = ui.records(Mail)
	defer ui.release_records(churned)
	for i in 0 ..< 40 {ui.add_record(churned, Mail{date = i % 7, unread = i % 5 == 0})}
	up := ui.sorted_records(churned, proc(a, b: ^Mail) -> bool {return a.date < b.date}, read_only)
	defer ui.release_sorted_records(up)
	down := ui.sorted_records(churned, proc(a, b: ^Mail) -> bool {return a.date < b.date}, descending = true)
	defer ui.release_sorted_records(down)
	// A filter alone, last first: the list's order, as its records move.
	kept := ui.sorted_records(churned, keep = read_only, descending = true)
	defer ui.release_sorted_records(kept)
	seed: u64 = 0x2545F4914F6CDD1D
	next :: proc(seed: ^u64, n: int) -> int {
		seed^ = seed^ * 6364136223846793005 + 1442695040888963407
		return int((seed^ >> 33) % u64(n))
	}
	for step in 0 ..< 400 {
		n := ui.count_records(churned)
		switch next(&seed, 6) {
		case 0:
			// Dates in few values: many ties.
			m := ui.edit_record(ui.record_at(churned, next(&seed, n)))
			m.date = next(&seed, 7)
		case 1:
			m := ui.edit_record(ui.record_at(churned, next(&seed, n)))
			m.unread = !m.unread
		case 2:
			ui.add_record(churned, Mail{date = next(&seed, 7)})
		case 3:
			ui.insert_record(churned, next(&seed, n + 1), Mail{date = next(&seed, 7), unread = next(&seed, 3) == 0})
		case 4:
			if n > 1 {ui.remove_record(churned, ui.record_at(churned, next(&seed, n)).id)}
		case 5:
			// Now and then past the end: moved last, as the list moves it.
			ui.move_record(churned, next(&seed, n), next(&seed, n + 4))
		}
		// Every record, in the list's order, as its ids are.
		ids := ui.read_items(churned.ids, context.temp_allocator)
		in_order := ui.record_list(churned)
		testing.expect_value(t, len(in_order), len(ids))
		for rec, i in in_order {
			if i >= len(ids) || rec.id != ids[i] {
				testing.expectf(t, false, "step %d: the records' order differs from their ids'", step)
				return
			}
		}
		want_kept := sorted_from_scratch(churned, read_only, true, sorted = false)
		if !slice.equal(ui.read_items(kept.items, context.temp_allocator), want_kept) {
			testing.expectf(t, false, "step %d: a filter differs from one from scratch", step)
			return
		}
		want_up := sorted_from_scratch(churned, read_only, false)
		want_down := sorted_from_scratch(churned, nil, true)
		if !slice.equal(ui.read_items(up.items, context.temp_allocator), want_up) || !slice.equal(ui.read_items(down.items, context.temp_allocator), want_down) {
			testing.expectf(t, false, "step %d: a sorted view differs from a sort from scratch", step)
			return
		}
		testing.expect_value(t, ui.peek(up.count), len(want_up))
		testing.expect_value(t, ui.peek(down.count), len(want_down))
	}
}

@(private = "file")
filtered: ^ui.Records(Mail)
@(private = "file")
wanted: ui.Str
// What the filter compares with, read once a pass (`before`).
@(private = "file")
wanted_now: string
@(private = "file")
befores, keeps: int

@(test)
a_filter_alone_keeps_the_lists_order_reading_its_states_once_a_pass :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	filtered = ui.records(Mail)
	defer ui.release_records(filtered)
	for i in 0 ..< 100 {ui.add_record(filtered, Mail{subject = "even" if i % 2 == 0 else "odd", date = i})}
	wanted = ui.state("even")
	befores, keeps = 0, 0
	keep :: proc(m: ^Mail) -> bool {
		keeps += 1
		return m.subject == wanted_now
	}
	before :: proc() {
		befores += 1
		wanted_now = ui.get(wanted)
	}
	// In the list's order: what it keeps, as it is (reversed, descending).
	expected :: proc(descending: bool) -> []u64 {
		out := make([dynamic]u64, context.temp_allocator)
		for rec in ui.record_list(filtered) {
			if ui.peek_record(rec).subject == ui.peek(wanted) {append(&out, rec.id)}
		}
		if descending {slice.reverse(out[:])}
		return out[:]
	}
	shown := ui.sorted_records(filtered, keep = keep, before = before)
	defer ui.release_sorted_records(shown)
	down := ui.sorted_records(filtered, keep = keep, descending = true, before = before)
	defer ui.release_sorted_records(down)
	// Each read the state once, and asked of every record once.
	testing.expect_value(t, befores, 2)
	testing.expect_value(t, keeps, 200)
	testing.expect_value(t, ui.peek(shown.count), 50)
	testing.expect(t, slice.equal(shown.shown[:], expected(false)))
	testing.expect(t, slice.equal(down.shown[:], expected(true)))
	// The state it reads changes: each filtered again, reading it once.
	ui.set(wanted, "odd")
	ui.wait(h, 16)
	testing.expect_value(t, befores, 4)
	testing.expect_value(t, keeps, 400)
	testing.expect(t, slice.equal(shown.shown[:], expected(false)))
	testing.expect(t, slice.equal(down.shown[:], expected(true)))
	// A record written to be kept: placed alone where the list has it,
	// the state read once more for it, by each.
	{
		m := ui.edit_record(ui.record_at(filtered, 10))
		m.subject = "odd"
	}
	ui.wait(h, 16)
	testing.expect_value(t, befores, 6)
	testing.expect_value(t, keeps, 402)
	testing.expect_value(t, ui.peek(shown.count), 51)
	testing.expect(t, slice.equal(shown.shown[:], expected(false)))
	testing.expect(t, slice.equal(down.shown[:], expected(true)))
}
