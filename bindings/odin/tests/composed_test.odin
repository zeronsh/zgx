package zgx_tests

import "core:testing"
import ui "lib:zgx"
import composed "../examples/composed"

// The composed example, headless: a tree of three empty regions shows what
// its owners add, each reaching the regions and the other's parts; taken
// back, the regions are empty again.
@(test)
an_app_of_contributions_alone_shows_its_owners_parts :: proc(t: ^testing.T) {
	h := ui.headless(480, 320)
	defer ui.destroy(h)
	composed.count = ui.state(0)
	composed.counting = ui.state(true)
	counter, guard := composed.counter_owner(), composed.guard_owner()
	ui.mount(h, composed.shell())
	testing.expect(t, ui.has_text(h, "Composed app"))
	testing.expect(t, ui.has_text(h, "Card") && ui.has_text(h, "Counting"))
	title, _ := ui.bounds(h, "Composed app")
	toggle, _ := ui.bounds(h, "Counting", 1)
	testing.expect(t, title[0] < toggle[0])
	more, _ := ui.bounds(h, "More", 1)
	testing.expect_value(t, more[2], 120)
	card, _ := ui.bounds(h, "Card")
	testing.expect(t, card[1] < more[1])

	testing.expect(t, ui.click(h, "More"))
	testing.expect(t, ui.has_text(h, "Clicked 1 times"))
	testing.expect(t, ui.click(h, "Counting"))
	testing.expect(t, ui.click(h, "More"))
	testing.expect(t, ui.has_text(h, "Clicked 1 times"))

	testing.expect_value(t, ui.retract(guard), ui.Compose_Error.None)
	testing.expect(t, ui.has_text(h, "Composed") && !ui.has_text(h, "Card"))
	testing.expect(t, ui.click(h, "More"))
	testing.expect(t, ui.has_text(h, "Clicked 2 times"))
	testing.expect_value(t, ui.retract(counter), ui.Compose_Error.None)
	testing.expect(t, !ui.has_text(h, "Composed") && !ui.has_text(h, "More"))
}
