// A hundred thousand messages of every length: a keyed list of measured
// rows, made only as they come into view, kept at its end as one is added.
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/messages \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
package messages

import "core:fmt"
import ui "lib:zgx"

words := "the quick brown fox jumps over the lazy dog and keeps running far away "

// Messages by id; the list shows them in order, each row keyed by its id.
ids: [dynamic]u64
count: ui.Int

message_key :: proc(r: ui.Row) -> u64 {return ids[r.index]}

message_row :: proc(r: ui.Row) -> ui.Node {
	// Lengths that differ: a message wraps to as many lines as it needs.
	// (unsigned, so `%` costs what Rust's does).
	shown := words[:uint(r.key) * 37 % uint(len(words)) + 1]
	return ui.column({
		ui.w_full(), ui.p(.Space_2), ui.gap(.Space_1),
		ui.text({ui.color(.Text_Secondary), fmt.tprintf("Message %d", r.key)}),
		ui.text({ui.w_full(), ui.wrap(), shown}),
	})
}

send :: proc() {
	append(&ids, u64(len(ids)))
	ui.set(count, len(ids))
}

app :: proc() -> ui.Node {
	for i in 0 ..< 100_000 {append(&ids, u64(i))}
	count = ui.state(len(ids))
	return ui.column({
		ui.w_full(), ui.h_full(), ui.bg(.Background),
		ui.list(
			{count = count, height = 48, measured = true, follow = true, key = message_key, row = message_row},
			{ui.w_full(), ui.grow(1)},
		),
		ui.row({ui.p(.Space_2), ui.button({ui.on_click(send), ui.p(.Space_2), "Send"})}),
	})
}

main :: proc() {
	ui.run({title = "Messages", width = 480, height = 640}, app)
}
