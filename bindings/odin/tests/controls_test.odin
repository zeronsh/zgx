// The controls area: checkbox, slider, progress, radio, separator,
// segmented, stepper, disclosure.
package zgx_test

import "core:testing"
import ui "lib:zgx"

the_details :: proc() -> ui.Node {return ui.text({"the details"})}

@(test)
controls_set_their_states :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	on := ui.state(false)
	volume := ui.state_f32(0.25)
	loaded := ui.state_f32(0.5)
	size := ui.state(0)
	view := ui.state(0)
	count := ui.state(3.0)
	open := ui.state(false)
	ui.mount(h, ui.column({
		ui.checkbox({ui.label("Remember me"), ui.value(on)}),
		ui.slider({ui.label("Volume"), ui.value(volume), ui.step(0.25)}),
		ui.progress({ui.label("Loading"), ui.value(loaded)}),
		ui.radio_group({
			ui.label("Size"),
			ui.radio({ui.label("Small"), ui.value(size), ui.option(0)}),
			ui.radio({ui.label("Large"), ui.value(size), ui.option(1)}),
		}),
		ui.separator(),
		ui.segmented({ui.label("View"), ui.value(view), ui.option("Day"), ui.option("Week")}),
		ui.stepper({ui.label("Count"), ui.value(count), ui.value_min(0), ui.value_max(10)}),
		ui.disclosure(open, ui.text({"More"}), the_details),
	}))
	testing.expect(t, ui.click(h, "Remember me"))
	testing.expect(t, ui.get(on))
	testing.expect(t, ui.click(h, "Large"))
	testing.expect_value(t, ui.get(size), 1)
	testing.expect(t, ui.click(h, "Week"))
	testing.expect_value(t, ui.get(view), 1)
	ui.set(view, 0)
	testing.expect(t, ui.has_text(h, "3"))
	testing.expect(t, !ui.has_text(h, "the details"))
	testing.expect(t, ui.click(h, "More"))
	testing.expect(t, ui.get(open))
	testing.expect(t, ui.has_text(h, "the details"))
}
