// The overlays area: modal, popover, menu, menu items, layer, tooltip.
package zgx_test

import "core:testing"
import ui "lib:zgx"

ran: int
run_new :: proc() {ran += 1}

@(test)
overlays_open_and_close_by_their_state :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	dialog, pop, menu_open, toast := ui.state(false), ui.state(false), ui.state(false), ui.state(true)
	ran = 0
	ui.mount(h, ui.column({
		ui.button({ui.tooltip("Opens the dialog"), "Show"}),
		ui.modal(dialog, {ui.label("Settings"), ui.dismiss_on_backdrop(), ui.text({"in the dialog"})}),
		ui.popover(pop, ui.text({"anchor"}), {ui.label("Info"), ui.placement(.Top, .Start), ui.text({"popped"})}),
		ui.menu(menu_open, ui.text({"File"}), {
			ui.label("File"),
			ui.menu_item("New", {ui.on_click(run_new), ui.shortcut("cmd+n"), ui.keep_open()}),
			ui.text({"in menu"}),
		}),
		ui.layer(toast, {ui.label("Toasts"), ui.text({"saved"})}),
	}))
	testing.expect(t, ui.has_text(h, "anchor") && ui.has_text(h, "File"))
	testing.expect(t, !ui.has_text(h, "in the dialog"))
	testing.expect(t, !ui.has_text(h, "popped"))
	testing.expect(t, ui.has_text(h, "saved"))
	ui.set(dialog, true)
	testing.expect(t, ui.has_text(h, "in the dialog"))
	ui.set(dialog, false)
	ui.set(pop, true)
	testing.expect(t, ui.has_text(h, "popped"))
	ui.set(pop, false)
	ui.set(menu_open, true)
	testing.expect(t, ui.has_text(h, "in menu"))
	testing.expect(t, ui.has_text(h, "New"))
	testing.expect(t, ui.click(h, "New"))
	testing.expect_value(t, ran, 1)
}
