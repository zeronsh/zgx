// A form: fields by an enum bound to controls, checks shown once a field is
// left or a submit tried, the first wrong one focused, a submit pending
// until the app says it's done, cancels, resets and fills.
package zgx_test

import "core:strings"
import "core:testing"
import ui "lib:zgx"

@(private = "file")
Field :: enum {
	Name,
	Email,
	Agreed,
}

@(private = "file")
Saved :: struct {
	submits, successes: int,
	ticket:             ui.Form_Ticket,
}
@(private = "file")
saved: Saved

@(private = "file")
signup :: proc() -> ^ui.Form {
	saved = {}
	return ui.form(
		[Field]ui.Form_Value{.Name = "", .Email = "", .Agreed = false},
		#partial [Field]ui.Form_Check {
			.Name = proc(f: ^ui.Form) -> string {
				return "A name is required" if ui.get(ui.form_str(f, Field.Name)) == "" else ""
			},
			// Reads another field: runs again as it changes.
			.Email = proc(f: ^ui.Form) -> string {
				email := ui.get(ui.form_str(f, Field.Email))
				if !strings.contains(email, "@") {return "That is not an email address"}
				if strings.has_prefix(email, strings.to_lower(ui.get(ui.form_str(f, Field.Name)), context.temp_allocator)) {return "Not your name"}
				return ""
			},
		},
		{
			submit = proc(f: ^ui.Form, ticket: ui.Form_Ticket) {saved.submits += 1; saved.ticket = ticket},
			on_success = proc(f: ^ui.Form) {saved.successes += 1; ui.form_reset(f)},
		},
	)
}

@(test)
a_form_checks_its_fields_and_submits_once_they_pass :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	f := signup()
	defer ui.release_form(f)
	ui.mount(
		h,
		ui.column(
			{
				ui.input({ui.label("Name"), ui.field(ui.form_field(f, Field.Name))}),
				ui.input({ui.label("Email"), ui.field(ui.form_field(f, Field.Email))}),
				ui.checkbox({ui.label("Agree"), ui.field(ui.form_field(f, Field.Agreed))}),
				ui.button({"Save", ui.on_click(ui.form_submit, f)}),
			},
		),
	)
	name, email := ui.form_field(f, Field.Name), ui.form_field(f, Field.Email)
	testing.expect(t, !ui.get(f.valid))
	testing.expect_value(t, ui.get(ui.form_problem(f, Field.Name)), "A name is required")
	// Nothing shown until it is left.
	testing.expect_value(t, ui.get(ui.form_error(f, Field.Name)), "")
	testing.expect(t, ui.focus(name.ref))
	ui.blur(name.ref)
	ui.wait(h, 0)
	testing.expect(t, ui.get(ui.form_touched(f, Field.Name)))
	testing.expect_value(t, ui.get(ui.form_error(f, Field.Name)), "A name is required")
	testing.expect_value(t, ui.get(ui.form_error(f, Field.Email)), "")

	// A submit with a field wrong: every error shows, the first wrong takes
	// focus, and nothing is submitted.
	testing.expect(t, ui.focus(email.ref))
	testing.expect(t, ui.click(h, "Save"))
	testing.expect(t, ui.get(f.attempted))
	testing.expect_value(t, ui.get(ui.form_error(f, Field.Email)), "That is not an email address")
	testing.expect_value(t, saved.submits, 0)
	testing.expect(t, ui.type_text(h, "Ada"))
	testing.expect_value(t, ui.get(ui.form_str(f, Field.Name)), "Ada")
	testing.expect(t, ui.get(f.dirty))
	testing.expect(t, ui.get(ui.form_dirty(f, Field.Name)))
	testing.expect(t, !ui.get(ui.form_dirty(f, Field.Email)))

	// A check reading another field runs as it changes.
	testing.expect(t, ui.focus(email.ref))
	testing.expect(t, ui.type_text(h, "ada@example.com"))
	testing.expect_value(t, ui.get(ui.form_problem(f, Field.Email)), "Not your name")
	ui.set(ui.form_str(f, Field.Name), "Grace")
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(ui.form_problem(f, Field.Email)), "")
	testing.expect(t, ui.get(f.valid))

	// Enter in a one-line input submits; it's pending until done.
	testing.expect(t, ui.type_text(h, "\n"))
	testing.expect_value(t, saved.submits, 1)
	testing.expect(t, ui.get(f.pending))
	ui.form_submit(f) // under way: nothing
	testing.expect_value(t, saved.submits, 1)
	testing.expect(t, ui.form_done(f, saved.ticket, "The server answered 500"))
	testing.expect(t, !ui.get(f.pending))
	testing.expect_value(t, ui.get(f.failure), "The server answered 500")
	testing.expect_value(t, saved.successes, 0)

	// A cancelled submit's answer isn't heard.
	ui.form_submit(f)
	testing.expect_value(t, ui.get(f.failure), "")
	first := saved.ticket
	ui.form_cancel(f)
	testing.expect(t, !ui.get(f.pending))
	testing.expect(t, !ui.form_done(f, first))
	testing.expect_value(t, saved.successes, 0)

	// Done: on_success resets it to what it was filled with.
	ui.form_submit(f)
	testing.expect(t, ui.form_done(f, saved.ticket))
	testing.expect_value(t, saved.successes, 1)
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(ui.form_str(f, Field.Name)), "")
	testing.expect(t, !ui.get(f.attempted))
	testing.expect(t, !ui.get(f.dirty))
	testing.expect_value(t, ui.get(ui.form_error(f, Field.Name)), "")
}

@(private = "file")
Record :: struct {
	name: ui.Str,
	agreed: ui.Bool,
}
@(private = "file")
record: Record

@(test)
a_form_is_filled_from_a_record_without_overwriting_an_edit :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	record = {ui.state("Ada"), ui.state(true)}
	f := ui.form(
		[Field]ui.Form_Value{.Name = "", .Email = "", .Agreed = false},
		options = {values = proc(f: ^ui.Form) {
				ui.form_fill(f, Field.Name, ui.get(record.name))
				ui.form_fill(f, Field.Agreed, ui.get(record.agreed))
			}},
	)
	defer ui.release_form(f)
	testing.expect_value(t, ui.get(ui.form_str(f, Field.Name)), "Ada")
	testing.expect(t, ui.get(ui.form_bool(f, Field.Agreed)))
	testing.expect(t, !ui.get(f.dirty))

	// An edit stays as the record changes; a field not edited follows it.
	ui.set(ui.form_str(f, Field.Name), "Grace")
	testing.expect(t, ui.get(f.dirty))
	ui.set(record.name, "Ada L.")
	ui.set(record.agreed, false)
	testing.expect_value(t, ui.get(ui.form_str(f, Field.Name)), "Grace")
	testing.expect(t, !ui.get(ui.form_bool(f, Field.Agreed)))
	// Reset: back to the record's.
	ui.form_reset(f)
	testing.expect_value(t, ui.get(ui.form_str(f, Field.Name)), "Ada L.")
	testing.expect(t, !ui.get(f.dirty))
}

@(private = "file")
Setting :: enum {
	Level,
	Role,
}

@(test)
a_form_binds_a_slider_and_a_segmented_control :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	f := ui.form([Setting]ui.Form_Value{.Level = 0.5, .Role = "Engineer"})
	defer ui.release_form(f)
	ui.mount(
		h,
		ui.column(
			{
				ui.slider({ui.label("Level"), ui.field(ui.form_field(f, Setting.Level))}),
				ui.segmented({ui.label("Role"), ui.field(ui.form_field(f, Setting.Role)), ui.option("Engineer"), ui.option("Designer")}),
			},
		),
	)
	// The segmented control holds the chosen option's text.
	testing.expect(t, ui.click(h, "Designer"))
	testing.expect_value(t, ui.get(ui.form_str(f, Setting.Role)), "Designer")
	testing.expect(t, ui.get(f.dirty))
	// The slider moves the number field.
	level := ui.form_field(f, Setting.Level)
	testing.expect(t, ui.focus(level.ref))
	testing.expect(t, ui.press_key(h, "ArrowRight"))
	testing.expect(t, ui.get(ui.form_num(f, Setting.Level)) > 0.5)
	// Set by the app, to a text none of the options shows: kept, none chosen.
	ui.set(ui.form_str(f, Setting.Role), "Manager")
	testing.expect_value(t, ui.get(ui.form_str(f, Setting.Role)), "Manager")
}
