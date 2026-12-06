// The bindings against the library, headless:
//
//	bindings/odin/build.sh
//	odin test bindings/odin/tests -collection:lib=bindings/odin \
//	  -collection:native=bindings/odin/native
package zgx_test

import "core:testing"
import ui "lib:zgx"

add_one :: proc(n: ui.Int) {ui.add(n, 1)}

@(test)
a_click_sets_a_state_its_text_follows :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	count := ui.state(0)
	ui.mount(h, ui.column({
		ui.p(.Space_4), ui.gap(8),
		ui.text({"Clicked ", count, " times"}),
		ui.button({ui.on_click(add_one, count), "Add one"}),
	}))
	testing.expect(t, ui.has_text(h, "Clicked 0 times"))
	testing.expect(t, ui.click(h, "Add one"))
	testing.expect(t, ui.click(h, "Add one"))
	testing.expect_value(t, ui.get(count), 2)
	testing.expect(t, ui.has_text(h, "Clicked 2 times"))
	ui.set(count, 40)
	testing.expect(t, ui.has_text(h, "Clicked 40 times"))
}

clicked: int
on_plain :: proc() {clicked += 1}
on_data :: proc(data: rawptr) {(cast(^int)data)^ += 10}

@(test)
handlers_take_nothing_or_their_data :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	mine := 0
	clicked = 0
	ui.mount(h, ui.row({
		ui.button({ui.on_click(on_plain), "plain"}),
		ui.button({ui.on_click(on_data, &mine), "with data"}),
	}))
	testing.expect(t, ui.click(h, "plain"))
	testing.expect(t, ui.click(h, "with data"))
	testing.expect_value(t, clicked, 1)
	testing.expect_value(t, mine, 10)
}

Token :: enum {
	Card,
	Card_Text,
}

@(test)
app_tokens_are_named_from_an_enum :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	tokens: [Token]ui.Token
	ui.name_tokens(&tokens, "app")
	testing.expect_value(t, tokens[.Card], ui.token("app.card"))
	testing.expect_value(t, tokens[.Card_Text], ui.token("app.card_text"))
	testing.expect(t, tokens[.Card] != tokens[.Card_Text])
	testing.expect(t, ui.declare(tokens[.Card], "{surface.raised}"))
	testing.expect(t, !ui.declare(tokens[.Card_Text], "{}"))
	ui.mount(h, ui.column({
		ui.bg(tokens[.Card]), ui.w(ui.pct(50)), ui.rounded(.LG), ui.items(.Center),
		ui.text({ui.text_size(.XL), ui.color(.Text_Primary), ui.weight(.Bold), "styled"}),
	}))
	testing.expect(t, ui.has_text(h, "styled"))
}

@(test)
numbers_follow_in_a_text :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	level := ui.state(0.5)
	ui.mount(h, ui.text({"Level ", level}))
	testing.expect(t, ui.has_text(h, "Level 0.5"))
	ui.set(level, 2)
	testing.expect(t, ui.has_text(h, "Level 2"))
}
