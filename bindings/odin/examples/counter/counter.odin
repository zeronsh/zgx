// A counter: zgx's standard tokens beside two of the app's own.
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/counter \
//	  -collection:lib=bindings/odin -collection:native=bindings/odin/native
package counter

import ui "lib:zgx"

// The app's own tokens, named once as it starts ("counter.card", …).
Token :: enum {
	Card,
	Accent,
}
tokens: [Token]ui.Token

count: ui.Int

add_one :: proc(n: ui.Int) {ui.add(n, 1)}
reset :: proc() {ui.set(count, 0)}

app :: proc() -> ui.Node {
	ui.name_tokens(&tokens, "counter")
	ui.declare(tokens[.Card], "{surface.raised}")
	ui.declare(tokens[.Accent], "#3b82f6")
	count = ui.state(0)

	return ui.column({
		ui.w_full(), ui.h_full(), ui.bg(.Background), ui.p(.Space_4), ui.gap(.Space_3),
		ui.text({ui.text_size(.XL), ui.color(.Text_Primary), "Welcome to zgx"}),
		ui.column({
			ui.bg(tokens[.Card]), ui.p(.Space_4), ui.gap(.Space_2), ui.rounded(.LG),
			ui.text({ui.color(.Text_Secondary), "Clicked ", count, " times"}),
			ui.row({
				ui.gap(.Space_2),
				ui.button({ui.on_click(add_one, count), ui.bg(tokens[.Accent]), ui.px(12), ui.py(6), ui.rounded(.MD), "Add one"}),
				ui.button({ui.on_click(reset), ui.px(12), ui.py(6), "Reset"}),
			}),
		}),
	})
}

main :: proc() {
	ui.run({title = "Counter", width = 480, height = 320}, app)
}
