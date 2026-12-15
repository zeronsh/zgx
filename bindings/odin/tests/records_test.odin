// Records: a list of the app's structs, as a Luau state holding a list of
// tables (bindings/odin/zgx/records.odin).
package zgx_test

import "core:fmt"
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
