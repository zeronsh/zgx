// An Odin app loading a plugin, as an app does: the counter example built
// for wasm, loaded into a headless app, put in it with the composition API,
// clicked, taken back and ended. run.sh builds both and runs this with the
// plugin's path. It prints each check that failed and exits 1, or 0 when
// all passed.
package plugin_host_test

import "core:fmt"
import "core:os"
import ui "lib:zgx"

failures := 0
check :: proc(ok: bool, what: string, loc := #caller_location) {
	if !ok {
		failures += 1
		fmt.eprintfln("plugin_host_test: FAILED %v (line %v)", what, loc.line)
	}
}

main :: proc() {
	if len(os.args) != 2 {
		fmt.eprintln("usage: plugin_host_test <plugin.wasm>")
		os.exit(2)
	}
	wasm, err := os.read_entire_file(os.args[1], context.allocator)
	if err != nil {
		fmt.eprintln("plugin_host_test: can't read", os.args[1], err)
		os.exit(2)
	}

	h := ui.headless()
	ui.mount(h, ui.column({ui.text({"The host"}), ui.column({ui.id("side")})}))

	check(ui.plugin_load(transmute([]u8)string("not wasm")) == nil, "a module that isn't a plugin loads as nil")

	plugin := ui.plugin_load(wasm)
	check(plugin != nil, "the counter loads")
	delete(wasm)

	side := ui.owner("side")
	check(ui.contribute(side, "#side", .Append, plugin) == .None, "its view is contributed")
	check(ui.has_text(h, "The host"), "the host's own tree stays")
	check(ui.has_text(h, "Clicked 0 times"), "the plugin shows")

	check(ui.click(h, "Add one"), "its button is clicked")
	check(ui.click(h, "Add one"), "its button is clicked again")
	check(ui.has_text(h, "Clicked 2 times"), "its handler changed its state")
	check(ui.click(h, "Reset"), "its other button is clicked")
	check(ui.has_text(h, "Clicked 0 times"), "and that one's handler ran")

	check(ui.retract(side) == .None, "its view is taken back")
	check(!ui.has_text(h, "Welcome to zgx"), "it's gone")
	check(ui.has_text(h, "The host"), "the host stays")
	ui.plugin_free(plugin)

	ui.destroy(h)
	if failures > 0 {
		os.exit(1)
	}
	fmt.println("plugin_host_test: all passed")
}
