// An app built from contributions alone: its tree is three empty regions,
// each named, and two owners fill them, add to each other's parts, wrap
// and filter them, as Luau scripts and Rust owners do
// (crates/zgx-script/examples/composed). Its test imports it
// (bindings/odin/tests/composed_test.odin).
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/composed \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
package composed

import ui "lib:zgx"

// The regions: what the owners agree on, and all the app makes.
shell :: proc() -> ui.Node {
	return ui.column({
		ui.id("app"), ui.w_full(), ui.h_full(),
		ui.row({ui.id("toolbar"), ui.px(16), ui.py(12), ui.gap(8)}),
		ui.column({ui.id("main"), ui.p(16), ui.gap(8)}),
		ui.row({ui.id("status"), ui.px(16), ui.py(6)}),
	})
}

count: ui.Int
// Whether the counter's clicks count: the guard's switch.
counting: ui.Bool

add_one :: proc(n: ui.Int) {ui.add(n, 1)}
flip :: proc() {ui.toggle(counting)}

title :: proc() -> ui.Node {return ui.text({ui.id("title"), "Composed"})}
more :: proc() -> ui.Node {return ui.button({ui.id("more"), ui.on_click(add_one, count), "More"})}
shown :: proc() -> ui.Node {return ui.text({ui.id("count"), "Clicked ", count, " times"})}

card :: proc(el: ui.Node) -> ui.Node {
	return ui.column({ui.id("card"), ui.m(16), ui.rounded(8), ui.border(1), ui.text({"Card"}), el})
}
switch_ :: proc() -> ui.Node {return ui.button({ui.id("switch"), ui.on_click(flip), "Counting"})}
counts :: proc() -> bool {return ui.get(counting)}
loud :: proc(s: string) -> string {return "Composed app"}
wide :: proc(_: f64) -> f64 {return 120}

// The counter's owner: a title, a button and what it counted.
counter_owner :: proc() -> ui.Owner {
	o := ui.owner("counter")
	ui.contribute(o, "#toolbar", .Prepend, title)
	ui.contribute(o, "#main", .Append, more)
	ui.contribute(o, "#main", .Append, shown)
	return o
}
// The guard's: the main region in a card, a switch in the toolbar, and,
// by the counter's ids, its title's text, its button's width, and its
// clicks counted only while the switch is on.
guard_owner :: proc() -> ui.Owner {
	o := ui.owner("guard")
	ui.contribute(o, "#main", .Wrap, card)
	ui.contribute(o, "#toolbar", .Append, switch_)
	ui.filter(o, "#title", "text", loud)
	ui.filter(o, "#more", "w", wide)
	ui.filter(o, "#more", "on_click", counts)
	return o
}

app :: proc() -> ui.Node {
	count = ui.state(0)
	counting = ui.state(true)
	counter_owner()
	guard_owner()
	return shell()
}

main :: proc() {
	ui.run({title = "Composed", width = 480, height = 320}, app)
}
