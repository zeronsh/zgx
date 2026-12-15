// The controls area: checkbox, slider, progress, radio, separator,
// segmented, stepper, disclosure, select, combobox, tabs.
package zgx_test

import "base:runtime"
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
a_segmented_control_chooses_by_text :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	role := ui.state("design")
	ui.mount(h, ui.column({
		ui.segmented({
			ui.label("Role"),
			ui.value(role),
			ui.option("eng"),
			ui.option_label("Engineer"),
			ui.option("design"),
			ui.option_label("Designer"),
			ui.option("pm"),
		}),
	}))
	testing.expect(t, ui.has_text(h, "Engineer") && ui.has_text(h, "Designer") && ui.has_text(h, "pm"))
	testing.expect_value(t, ui.get(role), "design")
	testing.expect(t, ui.click(h, "Engineer"))
	testing.expect_value(t, ui.get(role), "eng")
	testing.expect(t, ui.click(h, "pm"))
	testing.expect_value(t, ui.get(role), "pm")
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

@(test)
a_select_chooses_by_number :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	size := ui.state(12)
	ui.mount(h, ui.column({
		ui.select({
			ui.label("Size"),
			ui.value(size),
			ui.placeholder("Pick one"),
			ui.option(10),
			ui.option_label("Small"),
			ui.option(12),
			ui.option_label("Medium"),
			ui.option(16),
		}),
	}))
	testing.expect(t, ui.has_text(h, "Medium"))
	testing.expect(t, ui.click(h, "Medium"))
	testing.expect(t, ui.has_text(h, "Small") && ui.has_text(h, "16"))
	testing.expect(t, ui.click(h, "16"))
	testing.expect_value(t, ui.get(size), 16)
	ui.set(size, 10)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Small"))
	// None of its numbers: the placeholder.
	ui.set(size, 7)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Pick one"))
	testing.expect_value(t, ui.get(size), 7)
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

Changes :: struct {
	asked: [dynamic]bool,
	saved: ui.Bool,
	picked_pear: bool,
}

@(test)
a_controlled_control_tells_its_change_and_shows_the_apps_value :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	c := Changes{saved = ui.state(false), asked = make([dynamic]bool, runtime.heap_allocator())}
	defer delete(c.asked)
	fruit := ui.state("apple")
	ui.mount(h, ui.column({
		ui.checkbox({ui.label("Done"), ui.value(c.saved), ui.on_change(proc(on: bool, c: ^Changes) {append(&c.asked, on)}, &c)}),
		ui.select({ui.label("Fruit"), ui.value(fruit), ui.option("apple"), ui.option_label("Apple"), ui.option("pear"), ui.option_label("Pear"),
			ui.on_change(proc(s: string, c: ^Changes) {c.picked_pear = s == "pear"}, &c)}),
	}))
	// Asked, not set: the box still shows the app's value.
	testing.expect(t, ui.click(h, "Done"))
	ui.wait(h, 0)
	testing.expect_value(t, len(c.asked), 1)
	testing.expect(t, len(c.asked) == 1 && c.asked[0])
	testing.expect(t, !ui.get(c.saved))
	// Clicked again, it asks for the same: it shows what it did.
	testing.expect(t, ui.click(h, "Done"))
	ui.wait(h, 0)
	testing.expect(t, len(c.asked) == 2 && c.asked[1])
	// The app takes it: shown, and the next click asks to undo it.
	ui.set(c.saved, true)
	ui.wait(h, 0)
	testing.expect(t, ui.click(h, "Done"))
	ui.wait(h, 0)
	testing.expect(t, len(c.asked) == 3 && !c.asked[2])
	testing.expect(t, ui.get(c.saved))
	testing.expect(t, ui.click(h, "Apple"))
	testing.expect(t, ui.click(h, "Pear"))
	ui.wait(h, 0)
	testing.expect(t, c.picked_pear)
	testing.expect_value(t, ui.get(fruit), "apple")
}

Signup :: struct {
	email:     ui.Str,
	agreed:    ui.Bool,
	touched:   ui.Bool,
	error:     ui.Str,
	ref:       ui.Ref,
	submitted: int,
}

@(test)
a_field_binds_its_value_touches_on_leaving_and_submits_on_enter :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	s := Signup {
		email   = ui.state(""),
		agreed  = ui.state(false),
		touched = ui.state(false),
		error   = ui.state(""),
		ref     = ui.ref(),
	}
	defer ui.release_ref(s.ref)
	email := ui.Form_Field {
		value_tag = ui.TAG_STATE_STR,
		value     = rawptr(s.email),
		touched   = s.touched,
		error     = s.error,
		ref       = s.ref,
		submit    = proc "c" (data, _: rawptr) {(cast(^Signup)data).submitted += 1},
		data      = &s,
	}
	agreed := ui.Form_Field {
		value_tag = ui.TAG_STATE_BOOL,
		value     = rawptr(s.agreed),
		submit    = email.submit,
		data      = &s,
	}
	ui.mount(h, ui.column({
		ui.input({ui.label("Email"), ui.field(&email)}),
		ui.checkbox({ui.label("Agree"), ui.field(&agreed)}),
	}))
	testing.expect(t, ui.mounted(s.ref))
	testing.expect(t, ui.focus(s.ref))
	testing.expect(t, ui.type_text(h, "a@b.c\n"))
	testing.expect_value(t, ui.get(s.email), "a@b.c")
	testing.expect_value(t, s.submitted, 1)
	testing.expect(t, !ui.get(s.touched))
	ui.blur(s.ref)
	ui.wait(h, 0)
	testing.expect(t, ui.get(s.touched))
	// Its error, heard as the input's.
	ui.set(s.error, "Taken")
	ui.wait(h, 0)
	d, ok := ui.describe(h, s.ref)
	testing.expect(t, ok)
	testing.expect_value(t, d.error, "Taken")
	// A checkbox's Enter submits nothing; its click sets the field's value.
	testing.expect(t, ui.click(h, "Agree"))
	testing.expect(t, ui.get(s.agreed))
	testing.expect_value(t, s.submitted, 1)
}

@(test)
any_element_tells_assistive_technology_what_it_is :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(false)
	hint := ui.state("Opens the inbox")
	ui.mount(h, ui.column({
		ui.text({ui.heading(2), "Mail"}),
		ui.row({ui.aria_role("tab"), ui.aria_label("Inbox tab"), ui.selected(true), ui.expanded(open), ui.description(hint), ui.on_click(proc() {}), ui.text({"Inbox"})}),
		ui.row({ui.aria_role("button"), ui.pressed(true), ui.on_click(proc() {}), ui.text({"Bold"})}),
		ui.column({ui.live(.Polite), ui.text({"3 new"})}),
		ui.row({ui.aria_role("slider"), ui.aria_label("Level"), ui.numeric(ui.state(40.0)), ui.value_min(0), ui.value_max(100), ui.value_text("Forty"), ui.text({"knob"})}),
	}))
	d, ok := ui.describe(h, "Mail")
	testing.expect(t, ok)
	testing.expect_value(t, d.role, "Heading")
	testing.expect_value(t, d.level, 2)
	d, ok = ui.describe(h, "Inbox", 1)
	testing.expect(t, ok)
	testing.expect_value(t, d.role, "Tab")
	testing.expect_value(t, d.name, "Inbox tab")
	testing.expect_value(t, d.selected, true)
	testing.expect_value(t, d.expanded, false)
	testing.expect_value(t, d.description, "Opens the inbox")
	// Followed.
	ui.set(open, true)
	ui.set(hint, "Shows the inbox")
	ui.wait(h, 0)
	d, _ = ui.describe(h, "Inbox", 1)
	testing.expect_value(t, d.expanded, true)
	testing.expect_value(t, d.description, "Shows the inbox")
	d, _ = ui.describe(h, "Bold", 1)
	testing.expect_value(t, d.pressed, true)
	d, _ = ui.describe(h, "3 new", 1)
	testing.expect_value(t, d.live, ui.Live.Polite)
	d, _ = ui.describe(h, "knob", 1)
	testing.expect_value(t, d.role, "Slider")
	testing.expect_value(t, d.value, "Forty")
	testing.expect_value(t, d.numeric, 40)
}

shipping_section :: proc() -> ui.Node {return ui.text({"by sea"})}
payment_section :: proc() -> ui.Node {return ui.text({"by card"})}

@(test)
an_accordion_opens_one_section_at_a_time :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	open := ui.state(-1)
	ui.mount(h, ui.column({ui.accordion(open, {{"Shipping", shipping_section}, {"Payment", payment_section}})}))
	testing.expect(t, ui.has_text(h, "Shipping") && !ui.has_text(h, "by sea"))
	testing.expect(t, ui.click(h, "Payment"))
	testing.expect_value(t, ui.get(open), 1)
	testing.expect(t, ui.has_text(h, "by card"))
	ui.set(open, 0)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "by sea") && !ui.has_text(h, "by card"))
}

Locale :: struct {
	french: ui.Bool,
}

@(test)
a_selects_live_options_follow_what_they_read :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	l := Locale{french = ui.state(false)}
	fruit := ui.state("apple")
	ui.mount(h, ui.column({ui.select({ui.label("Fruit"), ui.value(fruit), ui.select_options(proc(list: ui.Select_List, l: ^Locale) {
			french := ui.get(l.french)
			ui.select_option(list, "apple", "Pomme" if french else "Apple")
			ui.select_option(list, "pear", "Poire" if french else "Pear", disabled = true)
		}, &l)})}))
	testing.expect(t, ui.has_text(h, "Apple"))
	ui.set(l.french, true)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Pomme") && !ui.has_text(h, "Apple"))
	testing.expect(t, ui.click(h, "Pomme"))
	testing.expect(t, ui.has_text(h, "Poire"))
}

Torn :: struct {
	words: [4]u64,
	at:    ui.Drag,
	n:     int,
	take:  bool,
}
torn: Torn

// A tab released outside every window is torn off: `on_tear_off` hears its
// word and where it was let go, with the grab point (to open it in a window
// under the pointer, `Window.under_pointer`); taken, it leaves the strip.
@(test)
a_tab_released_outside_the_window_is_torn_off :: proc(t: ^testing.T) {
	h := ui.headless(800, 600)
	defer ui.destroy(h)
	files := ui.items_of(1, 2, 3)
	defer ui.release_items(files)
	chosen := ui.state(1)
	torn = {take = true}
	ui.mount(h, ui.column({
		ui.tabs({
			items = files,
			chosen = chosen,
			reorderable = true,
			tab = proc(w: u64, _: rawptr) -> ui.Tab {return {tab_names[w], false}},
			panel = proc(r: ui.Row) -> ui.Node {return ui.text({"panel"})},
			on_tear_off = proc(word: u64, at: ui.Drag, _: rawptr) -> bool {
				if torn.n < len(torn.words) {torn.words[torn.n] = word}
				torn.n += 1
				torn.at = at
				return torn.take
			},
		}, {ui.label("Files")}),
	}))
	// Let go over the strip: moved, not torn off.
	testing.expect(t, ui.drag_out(h, "Two", 10, 10))
	testing.expect_value(t, torn.n, 0)
	testing.expect_value(t, ui.count_items(files), 3)
	// Let go below the window.
	tab, _ := ui.headless_bounds(h, "Two")
	testing.expect(t, ui.drag_out(h, "Two", 300, 700))
	testing.expect_value(t, torn.n, 1)
	testing.expect_value(t, torn.words[0], 2)
	testing.expect(t, torn.at.x == 300 && torn.at.y == 700)
	testing.expectf(t, torn.at.grab_x > 0 && torn.at.grab_y > 0 && torn.at.grab_x <= tab[2] + 32, "the grab point within the tab: %v", torn.at)
	testing.expect_value(t, ui.count_items(files), 2)
	testing.expect_value(t, ui.index_of(files, 2), -1)
	testing.expect(t, !ui.has_text(h, "Two"))
	// Not taken: it stays.
	torn.take = false
	testing.expect(t, ui.drag_out(h, "Three", 900, 300))
	testing.expect_value(t, torn.n, 2)
	testing.expect_value(t, torn.words[1], 3)
	testing.expect_value(t, ui.count_items(files), 2)
	testing.expect(t, ui.has_text(h, "Three"))
}
