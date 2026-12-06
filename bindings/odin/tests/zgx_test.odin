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

@(test)
hover_styles_apply_while_the_pointer_is_over :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.items(.Start),
		ui.button({ui.px(10), ui.hover({ui.px(40)}), "grows"}),
	}))
	before, _ := ui.bounds(h, "grows", 1)
	testing.expect(t, ui.hover_over(h, "grows"))
	after, _ := ui.bounds(h, "grows", 1)
	testing.expect_value(t, after[2] - before[2], 60)
}

Tone :: enum {
	Primary,
	Ghost,
}
Size :: enum {
	Small,
	Large,
}

@(test)
a_recipe_styles_an_element_by_its_options :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	style := ui.recipe2(Tone, Size,
		base = {ui.px(4)},
		a = {.Primary = {ui.bg(.Accent)}, .Ghost = {ui.hover({ui.px(20)})}},
		b = {.Small = {ui.h(20)}, .Large = {ui.h(40)}},
		compound = {ui.when2(bit_set[Tone]{.Ghost}, bit_set[Size]{.Large}, {ui.px(8)})},
	)
	defer ui.release_recipe(style)
	ui.mount(h, ui.column({
		ui.items(.Start),
		ui.button({ui.variant(style, Tone.Primary, Size.Small), "primary small"}),
		ui.button({ui.variant(style, Tone.Ghost, Size.Large), "ghost large"}),
		// The element's own over the recipe's.
		ui.button({ui.variant(style, Tone.Primary, Size.Large), ui.h(50), "own height"}),
	}))
	small, _ := ui.bounds(h, "primary small", 1)
	large, _ := ui.bounds(h, "ghost large", 1)
	own, _ := ui.bounds(h, "own height", 1)
	label, _ := ui.bounds(h, "ghost large")
	testing.expect_value(t, small[3], 20)
	testing.expect_value(t, large[3], 40)
	testing.expect_value(t, own[3], 50)
	// The compound rule's padding over the base's.
	testing.expect_value(t, large[2] - label[2], 16)
	// The ghost option's hover style.
	testing.expect(t, ui.hover_over(h, "ghost large"))
	hovered, _ := ui.bounds(h, "ghost large", 1)
	testing.expect_value(t, hovered[2] - label[2], 40)
}

@(test)
a_state_picks_an_option_and_the_element_follows :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	style := ui.recipe(Size, base = {}, options = {.Small = {ui.h(20)}, .Large = {ui.h(40)}})
	defer ui.release_recipe(style)
	size := ui.state(int(Size.Small))
	ui.mount(h, ui.column({ui.items(.Start), ui.button({ui.variant(style, size), "sized"})}))
	before, _ := ui.bounds(h, "sized", 1)
	testing.expect_value(t, before[3], 20)
	ui.set(size, int(Size.Large))
	after, _ := ui.bounds(h, "sized", 1)
	testing.expect_value(t, after[3], 40)
}
