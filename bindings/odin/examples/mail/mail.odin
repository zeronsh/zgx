// Mail: a sidebar of mailboxes, a virtualized message list, the open
// message's selectable body, a compose sheet and a settings window. The
// Luau example (crates/zgx-script/examples/mail) written in Odin, part for
// part, and its Rust twin is crates/zgx-script/examples/mail_twin_bench.rs.
// Narrower windows fold it up as a web mail client does: the mailboxes
// become a drawer, then one pane shows at a time.
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/mail \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
//
// With `BENCH` set it runs headless instead, an interaction `REPS` times
// (20), each to its frame: `open` (a message, rows 1 and 2 in turn),
// `search` (a keystroke into the search field, then Backspace) or `read`
// (the open message marked read, then unread) or `scroll` (the list ten
// rows on).
package mail

import "core:fmt"
import "core:os"
import "core:strconv"
import "core:strings"
import ui "lib:zgx"

Message :: struct {
	id:                                          int,
	mailbox, from, email, subject, preview, body: string,
	date:                                        string,
	unread, starred:                             bool,
}

// The app's state: what every pane reads.
messages: ^ui.Records(Message)
// The messages the list shows now: the mailbox's, a search's among them,
// in the messages' order; a message written is re-placed alone.
shown: ^ui.Sorted_Records(Message)
// Unread messages by mailbox: counted once, then kept by what changes them.
unread_counts: map[string]ui.Int
mailbox: ui.Str
// The open message (its record's id), 0 for none.
selected: ui.Int
query: ui.Str
composing: ui.Bool
draft_to, draft_subject, draft_body: ui.Str
// Settings, kept across launches; their window.
appearance, density: ui.Str
spellcheck: ui.Bool
settings_open: ui.Bool
// The window's root, and the layout its width calls for (a container
// query: `layout` follows the root's width).
root: ui.Ref
// The message list's mounted rows, to give one focus.
rows: ui.Ref
Layout :: enum {
	Wide,
	Medium,
	Narrow,
}
layout: ui.Int
// What the last action did ("Message sent"): the list's status line, which
// screen readers announce as it changes.
status: ui.Str
// The mailboxes drawer, while the window is too narrow for the sidebar.
drawer: ui.Bool

BOXES :: [?]string{"Inbox", "Starred", "Sent", "Drafts", "Archive", "Trash"}

laid_out :: proc() -> Layout {return Layout(ui.get(layout))}

make_state :: proc(count: int) {
	messages = ui.records(Message)
	for m in sample(count) {ui.add_record(messages, m)}
	for box in BOXES {unread_counts[box] = ui.state(0)}
	for rec in ui.record_list(messages) {
		m := ui.peek_record(rec)
		if m.unread {ui.add(unread_counts[m.mailbox], 1)}
	}
	mailbox = ui.persist_str("mailbox", "Inbox")
	selected = ui.state(0)
	query = ui.state("")
	composing = ui.state(false)
	draft_to, draft_subject, draft_body = ui.state(""), ui.state(""), ui.state("")
	appearance = ui.persist_str("appearance", "system")
	density = ui.persist_str("density", "comfortable")
	spellcheck = ui.persist_bool("spellcheck", true)
	settings_open = ui.state(false)
	root, rows = ui.ref(), ui.ref()
	layout = ui.computed(proc() -> int {
		width, _, ok := ui.ref_size(root)
		if !ok {width = 1180}
		return int(Layout.Wide if width >= 1000 else Layout.Medium if width >= 680 else Layout.Narrow)
	})
	status = ui.state("")
	drawer = ui.state(false)
	shown = ui.sorted_records(messages, keep = in_view, before = read_view)
}

// The mailbox and the search the list shows: read once a pass of
// `in_view`, not once a message.
view_box, view_needle: string
read_view :: proc() {view_box, view_needle = ui.get(mailbox), ui.get(query)}
// Whether the list shows `m`: in the mailbox shown, and holding what is
// searched for in its subject or sender (as Luau's, any case).
in_view :: proc(m: ^Message) -> bool {
	here := m.starred if view_box == "Starred" else m.mailbox == view_box
	return here && (view_needle == "" || holds(m.subject, " ", m.from, view_needle))
}
// Whether `a`, `b` and `c` joined hold `needle`, in any case (ASCII), with
// nothing joined or lowered.
holds :: proc(a, b, c, needle: string) -> bool {
	at :: proc(a, b, c: string, i: int) -> u8 {
		if i < len(a) {return a[i]}
		if i < len(a) + len(b) {return b[i - len(a)]}
		return c[i - len(a) - len(b)]
	}
	lower :: proc(x: u8) -> u8 {return x + 32 if x >= 'A' && x <= 'Z' else x}
	n := len(a) + len(b) + len(c)
	outer: for start in 0 ..= n - len(needle) {
		for j in 0 ..< len(needle) {
			if lower(at(a, b, c, start + j)) != lower(needle[j]) {continue outer}
		}
		return true
	}
	return false
}

// What the app does to its state: buttons, menus and keys call these.

// `rec` read or unread now, its mailbox's count with it: one record
// written, the rows reading it alone updated.
set_read :: proc(rec: ^ui.Record(Message), read: bool) {
	m := ui.peek_record(rec)
	if m.unread != read {return}
	ui.batch(proc(r: ^Set_Read) {
		ui.edit_record(r.rec).unread = !r.read
		ui.add(unread_counts[ui.peek_record(r.rec).mailbox], -1 if r.read else 1)
	}, &Set_Read{rec, read})
}
Set_Read :: struct {
	rec:  ^ui.Record(Message),
	read: bool,
}

open :: proc(rec: ^ui.Record(Message)) {
	ui.batch(proc(rec: ^ui.Record(Message)) {
		ui.set(selected, int(rec.id))
		set_read(rec, true)
	}, rec)
}
// The open message, or nil (followed: what reads it follows the selection).
open_record :: proc() -> ^ui.Record(Message) {
	id := ui.get(selected)
	return ui.record(messages, u64(id)) if id > 0 else nil
}
open_now :: proc() -> ^ui.Record(Message) {
	id := ui.peek(selected)
	return ui.record(messages, u64(id)) if id > 0 else nil
}
toggle_star :: proc(rec: ^ui.Record(Message)) {
	m := ui.edit_record(rec)
	m.starred = !m.starred
}
toggle_read :: proc(rec: ^ui.Record(Message)) {set_read(rec, ui.peek_record(rec).unread)}
mark_unread :: proc(rec: ^ui.Record(Message)) {set_read(rec, false)}

move :: proc(rec: ^ui.Record(Message), to: string) {
	// Where it was in the list: the message after it takes its place, and
	// is the one open next, as a mail app moves on.
	at := -1
	for id, i in shown.shown {if id == rec.id {at = i;break}}
	Move :: struct {
		rec:   ^ui.Record(Message),
		to:    string,
		at:    int,
		focus: u64,
	}
	mv := Move{rec, to, at, 0}
	ui.batch(proc(mv: ^Move) {
		// Its unread count moves with it.
		m := ui.peek_record(mv.rec)
		if m.unread {
			ui.add(unread_counts[m.mailbox], -1)
			ui.add(unread_counts[mv.to], 1)
		}
		ui.edit_record(mv.rec).mailbox = mv.to
		if ui.peek(selected) == int(mv.rec.id) {
			if mv.at >= 0 && len(shown.shown) > 0 {
				next := ui.record(messages, shown.shown[min(mv.at, len(shown.shown) - 1)])
				open(next)
				mv.focus = next.id
			} else {
				ui.set(selected, 0)
			}
		}
		ui.set(status, fmt.tprintf("Moved to %s", mv.to))
	}, &mv)
	// Focus goes with it, to its row in the list, as a mail app's does.
	if mv.focus != 0 {ui.focus(rows)}
}

compose :: proc(to := "", subject := "") {
	ui.set(draft_to, to)
	ui.set(draft_subject, subject)
	ui.set(draft_body, "")
	ui.set(composing, true)
}
reply :: proc(rec: ^ui.Record(Message)) {
	m := ui.peek_record(rec)
	compose(m.email, fmt.tprintf("Re: %s", m.subject))
}
send :: proc() {
	body := strings.clone(ui.peek(draft_body))
	ui.insert_record(messages, 0, Message {
		id = ui.count_records(messages) + 1,
		mailbox = "Sent",
		from = "Me",
		email = strings.clone(ui.peek(draft_to)),
		subject = strings.clone(ui.peek(draft_subject)),
		preview = body[:min(len(body), 90)],
		body = body,
		date = "Now",
	})
	ui.set(composing, false)
	ui.set(status, "Message sent")
}
// New mail: a message arriving in the inbox, announced.
receive :: proc() {
	ui.insert_record(messages, 0, Message {
		id = ui.count_records(messages) + 1,
		mailbox = "Inbox",
		from = "Grace Hopper",
		email = "grace@navy.mil",
		subject = "The nanosecond, again",
		preview = "Here is the length of wire I promised, for the demo on Friday.",
		body = "Here is the length of wire I promised, for the demo on Friday.",
		date = "Now",
		unread = true,
	})
	ui.add(unread_counts["Inbox"], 1)
	ui.set(status, "New message from Grace Hopper: The nanosecond, again")
}

// Sample mail: the same few thousand messages every launch, made from the
// Luau example's seeded generator, message for message.
sample :: proc(count: int) -> []Message {
	PEOPLE :: [?][2]string {
		{"Ada Lovelace", "ada@analytical.engine"},
		{"Grace Hopper", "grace@navy.mil"},
		{"Alan Turing", "alan@bletchley.uk"},
		{"Katherine Johnson", "katherine@nasa.gov"},
		{"Edsger Dijkstra", "ewd@utexas.edu"},
		{"Barbara Liskov", "liskov@mit.edu"},
		{"Donald Knuth", "knuth@stanford.edu"},
		{"Margaret Hamilton", "margaret@apollo.org"},
	}
	TOPICS :: [?]string {
		"Quarterly review notes",
		"Lunch on Thursday?",
		"Draft of the compiler paper",
		"Re: flaky test in CI",
		"Trip itinerary",
		"Your invoice is ready",
		"Design review: the sidebar",
		"Weekend hike photos",
		"Benchmarks from last night",
		"Question about the API",
	}
	SENTENCES :: [?]string {
		"I went through the numbers again and they hold up.",
		"Let me know if Thursday works for you, or suggest another day.",
		"The second section still reads a little dense; maybe split it?",
		"We should talk about the release before the end of the week.",
		"Attached are the photos from the trail, the view was worth it.",
		"The flaky test turned out to be a race in the setup code.",
		"Thanks for the quick turnaround on the review.",
		"I think the sidebar should collapse below 800 points.",
	}
	MAILBOXES :: [?]string{"Inbox", "Inbox", "Inbox", "Inbox", "Sent", "Archive", "Archive", "Drafts", "Trash"}
	people, topics, sentences, boxes := PEOPLE, TOPICS, SENTENCES, MAILBOXES
	// Park and Miller's generator, from 1 to `n`.
	state: u64 = 42
	pick :: proc(state: ^u64, n: int) -> int {
		state^ = state^ * 48271 % 2147483647
		return int(state^ % u64(n)) + 1
	}
	out := make([]Message, count)
	for i in 1 ..= count {
		person := people[pick(&state, len(people)) - 1]
		body := strings.builder_make()
		first := 0
		// Each count picked once, as Luau's `for` does (Odin's range asks
		// its end again each time round).
		paragraphs := pick(&state, 3) + 1
		for p in 0 ..< paragraphs {
			if p > 0 {strings.write_string(&body, "\n\n")}
			lines := pick(&state, 3) + 1
			for l in 0 ..< lines {
				if l > 0 {strings.write_byte(&body, ' ')}
				strings.write_string(&body, sentences[pick(&state, len(sentences)) - 1])
			}
			if p == 0 {first = strings.builder_len(body)}
		}
		text := strings.to_string(body)
		m := &out[i - 1]
		m^ = {
			id      = i,
			from    = person[0],
			email   = person[1],
			preview = text[:min(first, 90)],
			body    = text,
			date    = fmt.aprintf("Oct %d", 28 - (i / 40) % 28),
		}
		m.mailbox = boxes[pick(&state, len(boxes)) - 1]
		m.subject = topics[pick(&state, len(topics)) - 1]
		m.unread = pick(&state, 4) == 1
		m.starred = pick(&state, 9) == 1
	}
	return out
}

env :: proc(name: string, default: int) -> int {
	if v, ok := os.lookup_env(name, context.temp_allocator); ok {
		if n, ok := strconv.parse_int(v); ok {return n}
	}
	return default
}

main :: proc() {
	bench, benched := os.lookup_env("BENCH", context.allocator)
	if !benched {
		ui.run({title = "Mail", width = 1180, height = 760, min_width = 380, min_height = 480}, proc() -> ui.Node {
			make_state(4000)
			commands()
			return app()
		})
		return
	}
	h := ui.headless(1180, 760, ids = true)
	defer ui.destroy(h)
	make_state(env("MESSAGES", 4000))
	commands()
	ui.mount(h, app())
	for _ in 0 ..< 3 {ui.wait(h, 16)}
	interact :: proc(h: ui.Headless, bench: string, k: int) {
		switch bench {
		case "open":
			assert(ui.click_row(h, "messages", k % 2 + 1))
		case "search":
			if k % 2 == 0 {
				assert(ui.click_target(h, "search"))
				assert(ui.type_text(h, "r"))
			} else {
				assert(ui.press_key(h, "Backspace"))
			}
		case "read":
			assert(ui.click_target(h, "read"))
		case "scroll":
			// Ten rows on: what a row costs to come into view.
			ui.set(list_offset, ui.peek(list_offset) + 720)
		case:
			fmt.panicf("BENCH is open, search, read or scroll, not %s", bench)
		}
		ui.wait(h, 16)
	}
	if bench == "read" {
		assert(ui.click_row(h, "messages", 1))
		ui.wait(h, 16)
	}
	reps := env("REPS", 20)
	start := instructions()
	for k in 0 ..< reps + 2 {interact(h, bench, k)}
	spent := instructions() - start
	fmt.eprintf("mail %s: %d interactions, %d messages shown", bench, reps + 2, ui.get(shown.count))
	if spent > 0 {fmt.eprintf(", %d instructions each", spent / u64(reps + 2))}
	fmt.eprintln()
}

// Instructions this process has retired (macOS; 0 elsewhere): what the
// interactions cost, apart from starting up.
when ODIN_OS == .Darwin {
	foreign import system "system:System"
	@(default_calling_convention = "c")
	foreign system {
		proc_pid_rusage :: proc(pid: i32, flavor: i32, buffer: rawptr) -> i32 ---
		getpid :: proc() -> i32 ---
	}
	instructions :: proc() -> u64 {
		// `rusage_info_v4` (flavor 4): `ri_instructions` is its 32nd word.
		info: [37]u64
		if proc_pid_rusage(getpid(), 4, &info) != 0 {return 0}
		return info[31]
	}
} else {
	instructions :: proc() -> u64 {return 0}
}
