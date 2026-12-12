// Notes: a live list with a text box under it. Enter adds what was typed
// and clears the box; a remote peer, stood in for by work off the app's
// thread (`ui.background`: a thread of its own on the desktop, the page's
// next turn in a browser), posts a note every few seconds (`ui.post`),
// which shows as it arrives.
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/notes \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
package notes

import "core:fmt"
import "core:strings"
import "core:sync"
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

// The remote peer: a note made off the app's thread, added on it.

Remote :: struct {
	text: string,
}
// Every few seconds; `-define:NOTES_EVERY_MS=500` sets how often.
EVERY_MS :: #config(NOTES_EVERY_MS, 3000)
made: int

remote_arrived :: proc(n: ^Remote) {
	add(n.text)
	fmt.println("notes: received", n.text)
}
// Called once, after `remote_arrived` or in its place (the app ended).
remote_free :: proc(n: ^Remote) {
	delete(n.text)
	free(n)
}

// Off the app's thread: a note made, posted to the app's.
feed :: proc() {
	n := new(Remote)
	n.text = fmt.aprintf("Remote note %d, from node-2", sync.atomic_add(&made, 1) + 1)
	ui.post(remote_arrived, n, remote_free)
}
peer :: proc() {ui.background(feed)}

// The app with its peer: the first note made at once, likely before the
// window is up (its post waits, and shows as the app starts), then one
// every few seconds.
live :: proc() -> ui.Node {
	peer()
	ui.every(EVERY_MS, peer)
	return app()
}

main :: proc() {
	ui.run({title = "Notes", width = 420, height = 560}, live)
}
