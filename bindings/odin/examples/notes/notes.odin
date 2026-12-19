// Notes: a live list with a text box under it. Enter adds what was typed
// and clears the box; a thread of its own, standing in for a remote peer,
// posts a note every few seconds (`ui.post`), which shows as it arrives
// (where there are threads: not in a plugin, wasm having none).
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/notes \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
package notes

import "core:fmt"
import "core:strings"
import "core:sync"
import "core:thread"
import "core:time"
import ui "lib:zgx"

// The notes, in order; the list shows `count` of them.
notes: [dynamic]string
count: ui.Int
draft: ui.Str

add :: proc(text: string) {
	append(&notes, strings.clone(text))
	ui.set(count, len(notes))
}

// Enter in the box: the note added, the box cleared.
submit :: proc(text: string) {
	if len(strings.trim_space(text)) == 0 {return}
	add(text)
	ui.set(draft, "")
}

note_row :: proc(r: ui.Row) -> ui.Node {
	return ui.text({ui.w_full(), ui.px(.Space_3), ui.py(.Space_2), ui.wrap(), notes[r.index]})
}

app :: proc() -> ui.Node {
	count = ui.state(len(notes))
	draft = ui.state("")
	return ui.column({
		ui.w_full(), ui.h_full(), ui.bg(.Background),
		ui.list({count = count, height = 32, measured = true, follow = true, row = note_row}, {ui.w_full(), ui.grow(1)}),
		ui.row({
			ui.w_full(), ui.p(.Space_2),
			ui.input({draft, ui.label("New note"), ui.placeholder("Write a note, then Enter"), ui.on_submit(submit), ui.grow(1)}),
		}),
	})
}

// The remote peer: a note made on its thread, added on the app's.

Remote :: struct {
	text: string,
}
// Every few seconds; `-define:NOTES_EVERY_MS=500` sets how often.
EVERY_MS :: #config(NOTES_EVERY_MS, 3000)
every :: EVERY_MS * time.Millisecond
feeding: bool

remote_arrived :: proc(n: ^Remote) {
	add(n.text)
	fmt.println("notes: received", n.text)
}
// Called once, after `remote_arrived` or in its place (the app ended).
remote_free :: proc(n: ^Remote) {
	delete(n.text)
	free(n)
}

// The first note is posted at once, most likely before the window is up:
// it waits, and shows as the app starts.
feed :: proc() {
	next := time.now()
	for i := 1; ; i += 1 {
		n := new(Remote)
		n.text = fmt.aprintf("Remote note %d, from node-2", i)
		ui.post(remote_arrived, n, remote_free)
		next = time.time_add(next, every)
		for time.diff(time.now(), next) > 0 {
			if !sync.atomic_load(&feeding) {return}
			time.sleep(min(time.diff(time.now(), next), 50 * time.Millisecond))
		}
	}
}

main :: proc() {
	when !thread.IS_SUPPORTED {
		ui.run({title = "Notes", width = 420, height = 560}, app)
		return
	}
	sync.atomic_store(&feeding, true)
	peer := thread.create_and_start(feed)
	ui.run({title = "Notes", width = 420, height = 560}, app)
	sync.atomic_store(&feeding, false)
	thread.join(peer)
	thread.destroy(peer)
}
