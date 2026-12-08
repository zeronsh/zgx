// The controls area: checkbox, slider, progress, radio, separator,
// segmented, stepper, disclosure, select, combobox, tabs.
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

@(test)
a_select_shows_its_choice_and_picks_from_its_menu :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	fruit := ui.state("")
	ui.mount(h, ui.column({
		ui.select({
			ui.label("Fruit"),
			ui.value(fruit),
			ui.placeholder("Pick one"),
			ui.option("apple"),
			ui.option_label("Apple"),
			ui.option("pear"),
			ui.option_label("Pear", disabled = true),
			ui.option("plum"),
		}),
	}))
	testing.expect(t, ui.has_text(h, "Pick one"))
	testing.expect(t, ui.click(h, "Pick one"))
	testing.expect(t, ui.has_text(h, "Apple") && ui.has_text(h, "Pear") && ui.has_text(h, "plum"))
	testing.expect(t, ui.click(h, "Apple"))
	testing.expect_value(t, ui.get(fruit), "apple")
	testing.expect(t, !ui.has_text(h, "Pick one"))
	// None chosen: the placeholder again.
	ui.set(fruit, "")
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Pick one"))
}

Cities :: struct {
	typed: ui.Str,
	runs:  int,
}

@(test)
a_combobox_lists_what_matches_its_text_and_picks_one :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	city := ui.state("")
	cities := Cities{typed = ui.state("")}
	ui.mount(h, ui.column({
		ui.combobox({
			ui.label("City"),
			ui.value(city),
			ui.combo_text(cities.typed),
			ui.combo_empty("Nowhere"),
			ui.combo_items(proc(l: ui.Combo_List, c: ^Cities) {
				c.runs += 1
				typed := ui.get(c.typed)
				names := [?]string{"Paris", "Perth", "Lima"}
				for name, i in names {
					if len(typed) > 0 && name[0] == typed[0] {
						ui.combo_item(l, names[i], detail = "city")
					}
				}
			}, &cities),
		}),
	}))
	testing.expect_value(t, cities.runs, 1)
	testing.expect(t, ui.type_text(h, "P"))
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(cities.typed), "P")
	testing.expect_value(t, cities.runs, 2)
	testing.expect(t, ui.has_text(h, "Paris") && ui.has_text(h, "Perth") && !ui.has_text(h, "Lima"))
	testing.expect(t, ui.click(h, "Perth"))
	testing.expect_value(t, ui.get(city), "Perth")
	testing.expect_value(t, ui.get(cities.typed), "Perth")
}

tab_names := [?]string{"Zero", "One", "Two", "Three"}
tab_panels_made: int

@(test)
tabs_show_the_chosen_tabs_panel_and_follow_their_words :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	files := ui.items_of(1, 2)
	defer ui.release_items(files)
	chosen := ui.state(1)
	tab_panels_made = 0
	ui.mount(h, ui.column({
		ui.tabs({
			items = files,
			chosen = chosen,
			tab = proc(w: u64, _: rawptr) -> ui.Tab {return {tab_names[w], true}},
			panel = proc(r: ui.Row) -> ui.Node {
				tab_panels_made += 1
				return ui.text({tab_names[r.key] == "One" ? "first panel" : "second panel"})
			},
		}, {ui.label("Files")}),
	}))
	testing.expect(t, ui.has_text(h, "One") && ui.has_text(h, "Two"))
	testing.expect(t, ui.has_text(h, "first panel") && !ui.has_text(h, "second panel"))
	testing.expect(t, ui.click(h, "Two"))
	testing.expect_value(t, ui.get(chosen), 2)
	testing.expect(t, ui.has_text(h, "second panel") && !ui.has_text(h, "first panel"))
	ui.push(files, 3)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Three"))
	ui.set(chosen, 1)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "first panel"))
	testing.expect_value(t, tab_panels_made, 3)
}
