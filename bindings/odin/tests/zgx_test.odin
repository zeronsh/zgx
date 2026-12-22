// The bindings against the library, headless:
//
//	bindings/odin/build.sh
//	odin test bindings/odin/tests -collection:lib=bindings/odin \
//	  -collection:foreign=bindings/odin/zgx/foreign
package zgx_test

import "core:fmt"
import "core:strings"
import "core:testing"
import ui "lib:zgx"
import notes "../examples/notes"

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
	style := ui.variants2(Tone, Size,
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

Shape :: enum {
	Square,
	Round,
}

@(test)
a_recipe_of_three_axes_mixes_fixed_and_followed_options :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	style := ui.variants3(Tone, Size, Shape,
		base = {ui.px(4)},
		a = {.Primary = {}, .Ghost = {}},
		b = {.Small = {ui.h(20)}, .Large = {ui.h(40)}},
		c = {.Square = {}, .Round = {ui.px(10)}},
		// Any tone (an empty set), large and round.
		compound = {ui.when3(bit_set[Tone]{}, bit_set[Size]{.Large}, bit_set[Shape]{.Round}, {ui.px(30)})},
	)
	defer ui.release_recipe(style)
	size := ui.state(int(Size.Small))
	ui.mount(h, ui.column({
		ui.items(.Start),
		ui.button({ui.variant(style, Tone.Ghost, size, Shape.Round), "followed"}),
		ui.button({ui.variant(style, Tone.Primary, Size.Large, Shape.Square), "fixed"}),
	}))
	label, _ := ui.bounds(h, "followed")
	before, _ := ui.bounds(h, "followed", 1)
	fixed, _ := ui.bounds(h, "fixed", 1)
	fixed_label, _ := ui.bounds(h, "fixed")
	testing.expect_value(t, before[3], 20)
	testing.expect_value(t, before[2] - label[2], 20)
	testing.expect_value(t, fixed[3], 40)
	testing.expect_value(t, fixed[2] - fixed_label[2], 8)
	ui.set(size, int(Size.Large))
	after, _ := ui.bounds(h, "followed", 1)
	testing.expect_value(t, after[3], 40)
	// The compound rule now matches: its padding over the shape's.
	testing.expect_value(t, after[2] - label[2], 60)
}

@(test)
a_recipe_of_four_axes_picks_each :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	style := ui.variants4(Tone, Size, Shape, Shape,
		base = {},
		a = {.Primary = {}, .Ghost = {}},
		b = {.Small = {ui.h(20)}, .Large = {ui.h(40)}},
		c = {.Square = {}, .Round = {ui.px(10)}},
		d = {.Square = {}, .Round = {ui.h(70)}},
	)
	defer ui.release_recipe(style)
	last := ui.state(int(Shape.Square))
	ui.mount(h, ui.column({ui.items(.Start), ui.button({ui.variant(style, Tone.Primary, Size.Large, Shape.Square, last), "four"})}))
	before, _ := ui.bounds(h, "four", 1)
	testing.expect_value(t, before[3], 40)
	ui.set(last, int(Shape.Round))
	after, _ := ui.bounds(h, "four", 1)
	testing.expect_value(t, after[3], 70)
}

@(test)
a_state_picks_an_option_and_the_element_follows :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	style := ui.variants(Size, base = {}, options = {.Small = {ui.h(20)}, .Large = {ui.h(40)}})
	defer ui.release_recipe(style)
	size := ui.state(int(Size.Small))
	ui.mount(h, ui.column({ui.items(.Start), ui.button({ui.variant(style, size), "sized"})}))
	before, _ := ui.bounds(h, "sized", 1)
	testing.expect_value(t, before[3], 20)
	ui.set(size, int(Size.Large))
	after, _ := ui.bounds(h, "sized", 1)
	testing.expect_value(t, after[3], 40)
}

numbered :: proc(r: ui.Row) -> ui.Node {return ui.text({fmt.tprintf("row %d", r.index)})}

@(test)
a_list_makes_the_rows_in_view_as_it_scrolls :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	offset := ui.scroll()
	ui.mount(h, ui.column({
		ui.w_full(), ui.h_full(),
		ui.list({count = 10_000, height = 20, offset = offset, row = numbered}, {ui.w_full(), ui.h_full()}),
	}))
	testing.expect(t, ui.has_text(h, "row 0"))
	testing.expect(t, !ui.has_text(h, "row 500"))
	ui.set(offset, 500 * 20)
	testing.expect(t, ui.has_text(h, "row 500"))
	testing.expect(t, !ui.has_text(h, "row 0"))
}

tall :: proc(r: ui.Row) -> ui.Node {
	return ui.row({ui.h(f32(20 + 20 * (r.index % 2))), fmt.tprintf("tall %d", r.index)})
}

@(test)
measured_rows_take_their_own_heights :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.w_full(), ui.h_full(),
		ui.list({count = 1000, height = 30, measured = true, row = tall}, {ui.w_full(), ui.h_full()}),
	}))
	first, _ := ui.bounds(h, "tall 0", 1)
	second, _ := ui.bounds(h, "tall 1", 1)
	third, _ := ui.bounds(h, "tall 2", 1)
	testing.expect_value(t, second[3], 40)
	testing.expect_value(t, second[1] - first[1], 20)
	testing.expect_value(t, third[1] - second[1], 40)
}

items := [4]u64{70, 80, 90, 100}
version: ui.Int
rows_made: int

item_key :: proc(r: ui.Row) -> u64 {
	ui.get(version) // read: the keys follow it
	return (cast(^[4]u64)r.data)[r.index]
}
item_row :: proc(r: ui.Row) -> ui.Node {
	rows_made += 1
	return ui.text({fmt.tprintf("item %d at ", r.key), r.at})
}

@(test)
a_keyed_row_follows_its_item :: proc(t: ^testing.T) {
	for measured in ([]bool{false, true}) {
		h := ui.headless(400, 300)
		items = {70, 80, 90, 100}
		version = ui.state(0)
		count := ui.state(3)
		rows_made = 0
		ui.mount(h, ui.column({
			ui.w_full(), ui.h_full(),
			ui.list(
				{count = count, height = 20, measured = measured, key = item_key, row = item_row, data = &items},
				{ui.w_full(), ui.h_full()},
			),
		}))
		testing.expect(t, ui.has_text(h, "item 70 at 0") && ui.has_text(h, "item 90 at 2"))
		made := rows_made
		items = {90, 70, 80, 100}
		ui.set(version, 1)
		testing.expect(t, ui.has_text(h, "item 90 at 0") && ui.has_text(h, "item 70 at 1"))
		testing.expect_value(t, rows_made, made)
		ui.set(count, 4)
		testing.expect(t, ui.has_text(h, "item 100 at 3"))
		testing.expect_value(t, rows_made, made + 1)
		ui.destroy(h)
	}
}

twice :: proc() -> int {return ui.get(count_for_twice) * 2}
count_for_twice: ui.Int
Cart :: struct {
	price, quantity: ui.Int,
}
total :: proc(c: ^Cart) -> int {return ui.get(c.price) * ui.get(c.quantity)}
more :: proc(c: ^Cart) {ui.add(c.quantity, 1)}

@(test)
computed_values_follow_what_they_read :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	count_for_twice = ui.state(1)
	doubled := ui.computed(twice)
	cart := Cart{ui.state(3), ui.state(2)}
	cost := ui.computed(total, &cart)
	cheap := ui.computed(proc() -> bool {return ui.get(count_for_twice) < 10})
	ui.mount(h, ui.column({
		ui.text({"Twice: ", doubled}),
		ui.text({"Total: ", cost}),
		ui.button({ui.on_click(more, &cart), "More"}),
	}))
	testing.expect(t, ui.has_text(h, "Twice: 2") && ui.has_text(h, "Total: 6"))
	ui.set(count_for_twice, 21)
	testing.expect_value(t, ui.get(doubled), 42)
	testing.expect(t, ui.has_text(h, "Twice: 42"))
	testing.expect(t, !ui.get(cheap))
	testing.expect(t, ui.click(h, "More"))
	testing.expect(t, ui.has_text(h, "Total: 9"))
	ui.release_computed(doubled)
	ui.set(count_for_twice, 5)
	testing.expect(t, ui.has_text(h, "Twice: 42"))
}

saved_note :: proc() -> ui.Node {return ui.text({"Saved?"})}
shout :: proc(s: string) -> string {return "Loud title"}
hide :: proc(_: bool) -> bool {return true}
let_go: int
counted_note :: proc(n: ^int) -> ui.Node {return ui.text({"Counted"})}
count_free :: proc(n: ^int) {n^ += 1}

@(test)
an_owner_adds_filters_and_takes_it_all_back :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.text({ui.id("title"), "Title"}),
		ui.text({ui.class("note"), "A note"}),
		ui.button({ui.id("save"), "Save"}),
	}))
	// Made after the tree mounted: what it adds applies at once.
	tools := ui.owner("tools")
	testing.expect_value(t, ui.contribute(tools, "#save", .After, saved_note), ui.Compose_Error.None)
	testing.expect_value(t, ui.contribute(tools, "#title", .Before, counted_note, &let_go, count_free), ui.Compose_Error.None)
	testing.expect_value(t, ui.filter(tools, "#title", "text", shout), ui.Compose_Error.None)
	testing.expect_value(t, ui.filter(tools, ".note", "hidden", hide), ui.Compose_Error.None)
	testing.expect(t, ui.has_text(h, "Saved?"))
	testing.expect(t, ui.has_text(h, "Counted"))
	testing.expect(t, ui.has_text(h, "Loud title"))
	note, _ := ui.bounds(h, "A note")
	testing.expect_value(t, note[2], 0)

	testing.expect_value(t, ui.filter(tools, "#title", "colour", shout), ui.Compose_Error.Bad_Prop)
	testing.expect_value(t, ui.contribute(tools, "", .After, saved_note), ui.Compose_Error.Bad_Target)

	testing.expect_value(t, ui.retract(tools), ui.Compose_Error.None)
	testing.expect_value(t, let_go, 1)
	testing.expect(t, !ui.has_text(h, "Saved?"))
	testing.expect(t, ui.has_text(h, "Title"))
	note, _ = ui.bounds(h, "A note")
	testing.expect(t, note[2] > 0)
	testing.expect_value(t, ui.retract(tools), ui.Compose_Error.Stale_Owner)
}

first_note :: proc() -> ui.Node {return ui.text({"First"})}
last_note :: proc() -> ui.Node {return ui.text({"Last"})}

@(test)
an_owner_adds_first_and_last_children_and_removes_an_element :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.row({ui.id("bar"), ui.text({"Middle"})}),
		ui.text({ui.class("note"), "A note"}),
	}))
	tools := ui.owner("inside")
	testing.expect_value(t, ui.contribute(tools, "#bar", .Prepend, first_note), ui.Compose_Error.None)
	testing.expect_value(t, ui.contribute(tools, "#bar", .Append, last_note), ui.Compose_Error.None)
	testing.expect_value(t, ui.contribute(tools, ".note", .Remove, saved_note), ui.Compose_Error.None)
	first, _ := ui.bounds(h, "First")
	middle, _ := ui.bounds(h, "Middle")
	last, _ := ui.bounds(h, "Last")
	testing.expect(t, first[0] < middle[0] && middle[0] < last[0])
	note, _ := ui.bounds(h, "A note")
	testing.expect_value(t, note[2], 0)
	testing.expect(t, !ui.has_text(h, "Saved?"))

	testing.expect_value(t, ui.retract(tools), ui.Compose_Error.None)
	testing.expect(t, !ui.has_text(h, "First"))
	note, _ = ui.bounds(h, "A note")
	testing.expect(t, note[2] > 0)
}

card :: proc(el: ui.Node) -> ui.Node {return ui.column({ui.text({"Card"}), el})}
outer :: proc(el: ui.Node) -> ui.Node {return ui.column({ui.text({"Outer"}), el})}

@(test)
owners_wrap_an_element_and_stack_by_priority :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.text({ui.id("title"), "Title"}),
		ui.text({"Below"}),
	}))
	inner, out := ui.owner("card"), ui.owner("outer")
	testing.expect_value(t, ui.contribute(out, "#title", .Wrap, outer, priority = 1), ui.Compose_Error.None)
	testing.expect_value(t, ui.contribute(inner, "#title", .Wrap, card), ui.Compose_Error.None)
	testing.expect_value(t, ui.contribute(inner, "#title", .After, card), ui.Compose_Error.Bad_Prop)
	o, _ := ui.bounds(h, "Outer")
	c, _ := ui.bounds(h, "Card")
	title, _ := ui.bounds(h, "Title")
	below, _ := ui.bounds(h, "Below")
	testing.expect(t, o[1] < c[1] && c[1] < title[1] && title[1] < below[1])

	testing.expect_value(t, ui.retract(inner), ui.Compose_Error.None)
	testing.expect(t, !ui.has_text(h, "Card") && ui.has_text(h, "Outer"))
	testing.expect_value(t, ui.retract(out), ui.Compose_Error.None)
	testing.expect(t, !ui.has_text(h, "Outer"))
	title, _ = ui.bounds(h, "Title")
	testing.expect(t, title[2] > 0)
}

wide :: proc(w: f64) -> f64 {return 0 if w != w else w * 2} // given the element's own (NaN: none)
let_clicks_through: bool
gate :: proc() -> bool {return let_clicks_through}

@(test)
an_owner_filters_a_style_and_a_click :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	clicks := ui.state(0)
	ui.mount(h, ui.column({ui.button({ui.id("go"), ui.w(60), ui.on_click(add_one, clicks), "Go"})}))
	gatekeeper := ui.owner("gatekeeper")
	testing.expect_value(t, ui.filter(gatekeeper, "#go", "w", wide), ui.Compose_Error.None)
	testing.expect_value(t, ui.filter(gatekeeper, "#go", "on_click", gate), ui.Compose_Error.None)
	testing.expect_value(t, ui.filter(gatekeeper, "#go", "w", gate), ui.Compose_Error.Bad_Prop)
	go, _ := ui.bounds(h, "Go", 1)
	testing.expect_value(t, go[2], 120)
	testing.expect(t, ui.click(h, "Go"))
	testing.expect_value(t, ui.get(clicks), 0)
	let_clicks_through = true
	testing.expect(t, ui.click(h, "Go"))
	testing.expect_value(t, ui.get(clicks), 1)
	testing.expect_value(t, ui.retract(gatekeeper), ui.Compose_Error.None)
	go, _ = ui.bounds(h, "Go", 1)
	testing.expect_value(t, go[2], 60)
}

// Tests run on threads of their own: each its own list.
on_submitted :: proc(into: ^[dynamic]string, text: string) {append(into, strings.clone(text))}

@(test)
an_input_types_into_its_state_and_submits_on_enter :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	submitted: [dynamic]string
	defer {for s in submitted {delete(s)}; delete(submitted)}
	typed := ui.state("")
	ui.mount(h, ui.column({
		ui.input({typed, ui.label("Name"), ui.placeholder("Your name"), ui.on_submit(on_submitted, &submitted)}),
		ui.text({"Typed: ", typed}),
	}))
	testing.expect(t, ui.type_text(h, "Ada"))
	testing.expect_value(t, ui.get(typed), "Ada")
	testing.expect(t, ui.has_text(h, "Typed: Ada"))
	testing.expect_value(t, len(submitted), 0)
	testing.expect(t, ui.type_text(h, " L\n"))
	testing.expect_value(t, len(submitted), 1)
	if len(submitted) == 1 {testing.expect_value(t, submitted[0], "Ada L")}
	// Set from the app: the input shows it.
	ui.set(typed, "Grace")
	testing.expect(t, ui.has_text(h, "Typed: Grace"))
	testing.expect(t, ui.type_text(h, "\n"))
	if len(submitted) == 2 {testing.expect_value(t, submitted[1], "Grace")}
}

@(test)
a_textarea_keeps_enter_and_submits_on_command_enter_only :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	submitted: [dynamic]string
	defer {for s in submitted {delete(s)}; delete(submitted)}
	typed := ui.state("")
	ui.mount(h, ui.column({ui.textarea({typed, ui.on_submit(on_submitted, &submitted)})}))
	testing.expect(t, ui.type_text(h, "one\ntwo"))
	testing.expect_value(t, ui.get(typed), "one\ntwo")
	testing.expect_value(t, len(submitted), 0)
}

@(test)
the_notes_example_adds_a_note_on_enter_and_clears_its_box :: proc(t: ^testing.T) {
	h := ui.headless(420, 560)
	defer ui.destroy(h)
	ui.mount(h, notes.app())
	testing.expect(t, ui.type_text(h, "Buy milk\n"))
	testing.expect_value(t, len(notes.notes), 1)
	testing.expect(t, ui.has_text(h, "Buy milk"))
	testing.expect_value(t, ui.get(notes.draft), "")
	// Whitespace adds nothing.
	testing.expect(t, ui.type_text(h, "  \n"))
	testing.expect_value(t, len(notes.notes), 1)
	for n in notes.notes {delete(n)}
	delete(notes.notes)
	notes.notes = nil
}

// Every word but 2, last first.
without_two_reversed :: proc(words: []u64) -> []u64 {
	out := make([dynamic]u64, 0, len(words), context.temp_allocator)
	#reverse for w in words {
		if w != 2 {append(&out, w)}
	}
	return out[:]
}

@(test)
an_owner_filters_what_a_list_shows :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ids := ui.items_of(1, 2, 3)
	defer ui.release_items(ids)
	ui.mount(h, ui.column({ui.each({items = ids, row = proc(r: ui.Row) -> ui.Node {
				return ui.text({fmt.tprintf("word %d", r.key)})
			}}, {ui.id("words")})}))
	testing.expect(t, ui.has_text(h, "word 2"))
	lists := ui.owner("lists")
	testing.expect_value(t, ui.filter(lists, "#words", without_two_reversed), ui.Compose_Error.None)
	ui.wait(h, 0)
	testing.expect(t, !ui.has_text(h, "word 2"))
	one, _ := ui.bounds(h, "word 1")
	three, _ := ui.bounds(h, "word 3")
	testing.expect(t, three[1] < one[1])
	// The list changes: what shows follows, through the filter.
	ui.push(ids, 4)
	ui.wait(h, 0)
	four, _ := ui.bounds(h, "word 4")
	three, _ = ui.bounds(h, "word 3")
	testing.expect(t, four[1] < three[1])
	testing.expect_value(t, ui.retract(lists), ui.Compose_Error.None)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "word 2"))
	one, _ = ui.bounds(h, "word 1")
	four, _ = ui.bounds(h, "word 4")
	testing.expect(t, one[1] < four[1])
}

resolved_clicks: int
@(private = "file")
resolved_click :: proc "c" (data, user: rawptr) {(cast(^int)user)^ += int(uintptr(data))}
@(private = "file")
resolve_kind :: proc "c" (kind: cstring) -> rawptr {
	return rawptr(resolved_click) if kind == "native_Callback" else nil
}
@(private = "file")
resolved_build :: proc() -> ui.Node {
	return ui.button({
		ui.Prop{prop = ui.EXTRA_ON_CLICK, tag = ui.TAG_FN, a = ui.FN_RESOLVED, b = 3, c = u64(uintptr(&resolved_clicks))},
		"Resolved",
	})
}

// A host's view, made for its runtime, whose handler is a function the
// resolver gives by kind: called with the property's b and c.
@(test)
a_hosts_view_calls_the_resolvers_function :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	testing.expect(t, ui.zgx_fn_resolver(resolve_kind))
	testing.expect(t, !ui.zgx_fn_resolver(resolve_kind))
	testing.expect_value(t, ui.raw_runtime(), ui.zgx_headless_runtime(ui.Raw_Headless(h)))
	resolved_clicks = 0
	ui.zgx_headless_mount(ui.Raw_Headless(h), ui.view_for(ui.raw_runtime(), resolved_build))
	testing.expect(t, ui.click(h, "Resolved"))
	testing.expect(t, ui.click(h, "Resolved"))
	testing.expect_value(t, resolved_clicks, 6)
}
