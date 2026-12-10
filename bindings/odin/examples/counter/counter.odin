// A counter: zgx's standard tokens beside the app's own, and a button
// recipe of two tones.
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/counter \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
package counter

import ui "lib:zgx"

// The app's own tokens, named once as it starts ("counter.card", …).
Token :: enum {
	Card,
	Accent,
	Accent_Hover,
}
tokens: [Token]ui.Token

// Its buttons: a solid tone and a quiet one, each with its hover and press.
Tone :: enum {
	Solid,
	Quiet,
}
button_style: ui.Recipe(Tone)

count: ui.Int

add_one :: proc(n: ui.Int) {ui.add(n, 1)}
reset :: proc() {ui.set(count, 0)}

app :: proc() -> ui.Node {
	ui.name_tokens(&tokens, "counter")
	ui.declare(tokens[.Card], "{surface.raised}")
	ui.declare(tokens[.Accent], "#3b82f6")
	ui.declare(tokens[.Accent_Hover], "#2563eb")
	button_style = ui.variants(Tone,
		base = {ui.px(12), ui.py(6), ui.rounded(.MD)},
		options = {
			.Solid = {
				ui.bg(tokens[.Accent]), ui.color(.Accent_Text),
				ui.hover({ui.bg(tokens[.Accent_Hover])}),
				ui.active({ui.opacity(0.85)}),
			},
			.Quiet = {
				ui.color(.Text_Secondary),
				ui.hover({ui.bg(.Surface_Overlay)}),
				ui.active({ui.opacity(0.7)}),
			},
		},
	)
	count = ui.state(0)

	return ui.column({
		ui.w_full(), ui.h_full(), ui.bg(.Background), ui.p(.Space_4), ui.gap(.Space_3),
		ui.text({ui.text_size(.XL), ui.color(.Text_Primary), "Welcome to zgx"}),
		ui.column({
			ui.bg(tokens[.Card]), ui.p(.Space_4), ui.gap(.Space_2), ui.rounded(.LG),
			ui.text({ui.color(.Text_Secondary), "Clicked ", count, " times"}),
			ui.row({
				ui.gap(.Space_2),
				ui.button({ui.on_click(add_one, count), ui.variant(button_style, Tone.Solid), "Add one"}),
				ui.button({ui.on_click(reset), ui.variant(button_style, Tone.Quiet), "Reset"}),
			}),
		}),
	})
}

main :: proc() {
	ui.run({title = "Counter", width = 480, height = 320}, app)
}
