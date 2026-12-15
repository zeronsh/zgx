// Finding elements as a Luau test does: by id, by target, by a list's row.
package zgx_test

import "core:fmt"
import "core:strings"
import "core:testing"
import ui "lib:zgx"

@(private = "file")
clicked: [dynamic]string
@(private = "file")
flipped: ui.Bool
@(private = "file")
opened: ui.Int

@(private = "file")
pressed :: proc(name: ^string) {append(&clicked, name^)}
@(private = "file")
names := [3]string{"first", "second", "third"}
@(private = "file")
named_row :: proc(r: ui.Row) -> ui.Node {
	return ui.row({ui.h(30), ui.on_click(pressed, &names[r.index]), ui.text({names[r.index]})})
}

@(test)
a_test_clicks_an_element_by_its_id_and_a_lists_row_by_place :: proc(t: ^testing.T) {
	h := ui.headless(ids = true)
	defer ui.destroy(h)
	defer delete(clicked)
	flipped = ui.state(false)
	opened = ui.state(0)
	ui.mount(h, ui.column({
		ui.button({ui.id("go"), ui.on_click(proc() {append(&clicked, "go")}), "Go"}),
		ui.button({ui.id("tipped"), ui.tooltip("Says what it does"), ui.on_click(proc() {append(&clicked, "tipped")}), "Tipped"}),
		ui.show(proc() -> bool {return ui.get(flipped)}, proc() -> ui.Node {return ui.text({"on"})}, proc() -> ui.Node {return ui.text({"off"})}),
		ui.list({count = 3, row = named_row, height = 30}, {ui.id("rows"), ui.h(200)}),
		ui.presence({value = opened, content = proc(v: int) -> ui.Node {return ui.text({ui.id("shown"), fmt.tprintf("opened %d", v)})}}),
	}))
	testing.expect(t, ui.click_target(h, "go"))
	testing.expect(t, ui.click_row(h, "rows", 2))
	testing.expect(t, ui.click_row(h, "rows", 3))
	testing.expect(t, !ui.click_row(h, "rows", 4), "no fourth row")
	testing.expect(t, !ui.click_target(h, "nothing"))
	testing.expect(t, ui.click_target(h, "tipped"), "an element with a tooltip keeps its id")
	// What a branch shown in another's place takes out leaves the others'
	// names as they were.
	ui.set(flipped, true)
	testing.expect(t, ui.has_text(h, "on"))
	testing.expect(t, ui.click_target(h, "go"), "found after a branch changed")
	testing.expect(t, ui.click_row(h, "rows", 1))
	// And what a presence shows in place of what it showed.
	ui.set(opened, 1)
	testing.expect(t, ui.has_text(h, "opened 1"))
	testing.expect(t, ui.click_target(h, "shown"), "the presence's own")
	testing.expect(t, ui.click_target(h, "go"), "found after a presence changed")
	testing.expect_value(t, fmt.tprint(clicked[:]), `["go", "second", "third", "tipped", "go", "first", "go"]`)
}

@(private = "file")
numbered: [dynamic]string

@(test)
an_id_written_of_a_prefix_and_a_number_finds_its_element :: proc(t: ^testing.T) {
	h := ui.headless(ids = true)
	defer ui.destroy(h)
	defer delete(numbered)
	ui.mount(h, ui.column({
		ui.button({ui.id("message-", 42), ui.on_click(proc() {append(&numbered, "42")}), "Forty-two"}),
		ui.button({ui.id("at", -7), ui.on_click(proc() {append(&numbered, "-7")}), "Minus seven"}),
		ui.button({ui.id("n", 0), ui.on_click(proc() {append(&numbered, "0")}), "Zero"}),
	}))
	testing.expect(t, ui.click_target(h, "message-42"))
	testing.expect(t, ui.click_target(h, "at-7"))
	testing.expect(t, ui.click_target(h, "n0"))
	testing.expect(t, !ui.click_target(h, "message-4"))
	testing.expect_value(t, fmt.tprint(numbered[:]), `["42", "-7", "0"]`)
}

// The text area the test below wheels: this test's alone.
wheeled_ref: ui.Ref

@(test)
the_wheel_turns_over_a_target_with_no_one_text :: proc(t: ^testing.T) {
	h := ui.headless(ids = true)
	defer ui.destroy(h)
	wheeled_ref = ui.ref()
	defer ui.release_ref(wheeled_ref)
	b := strings.builder_make(context.temp_allocator)
	for i in 0 ..< 200 {fmt.sbprintf(&b, "line %d\n", i)}
	ui.mount(h, ui.column({
		ui.textarea({ui.id("notes"), ui.ref(wheeled_ref), ui.value(ui.state(strings.to_string(b))), ui.h(200), ui.w(300)}),
	}))
	ui.wait(h, 16)
	info, ok := ui.scroll_info(wheeled_ref)
	testing.expect(t, ok && info.at_start && info.range > 1000, "a text area says how far it scrolls")
	testing.expect(t, ui.wheel_target(h, "notes", 0, 300))
	info, ok = ui.scroll_info(wheeled_ref)
	testing.expect(t, ok && info.offset == 300, fmt.tprint(info))
	testing.expect(t, ui.wheel_target(h, "notes", 0, -1000))
	info, _ = ui.scroll_info(wheeled_ref)
	testing.expect(t, info.at_start, "and back")
	testing.expect(t, !ui.wheel_target(h, "nothing", 0, 300))
}
