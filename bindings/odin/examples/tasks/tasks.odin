// Tasks: a to-do list as an app is written, everything together. States
// and computed states (what's left, the share done), a keyed virtual list
// of checkboxes, a language menu, a modal asking before it clears, a
// tooltip, markdown help, every word a message in English or French
// (`locales/`), and two plugins of the app's own: one adds the status bar
// into the region the app names for it, one keeps the Add button from
// adding past a hundred tasks. Its test drives it headless
// (bindings/odin/tests/tasks_test.odin).
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/tasks \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
package tasks

import "core:fmt"
import "core:strings"
import ui "lib:zgx"

// Its messages, beside this file.
LOCALES :: #directory + "/locales"
// The most tasks the `limit` plugin lets Add make.
MAX_TASKS :: 100

Task :: struct {
	title: string,
	done:  ui.Bool,
	// What the list keeps the task's row by as tasks come and go.
	key:   u64,
}
tasks: [dynamic]Task
next_key: u64

// The list's count, set as tasks come and go; the rest follow it.
count: ui.Int
draft: ui.Str
// What isn't done, what is, and whether anything is: computed, so they
// follow each task's box and the list's count.
left, done_count: ui.Int
nothing_done: ui.Bool
// The share done, as the locale writes a percent ("40%", "40 %").
share: ui.Str
help_open, language_open, confirm_open: ui.Bool
// The plugins, there while the app runs.
stats, limit: ui.Owner

add_task :: proc(title: string) {
	next_key += 1
	append(&tasks, Task{title = strings.clone(title), done = ui.state(false), key = next_key})
	ui.set(count, len(tasks))
}

// Enter in the box, or Add: the task added, the box emptied. A message
// labels a button as its text (`ui.text`): a state given to the button
// itself would be its value, as an input's is.
submit :: proc(text: string) {
	// Blank adds nothing, and empties the box.
	if title := strings.trim_space(text); len(title) > 0 {add_task(title)}
	ui.set(draft, "")
}
add_draft :: proc() {submit(ui.get(draft))}

// What the confirming modal clears: the tasks ticked, their rows gone.
clear_done :: proc() {
	kept := 0
	for task in tasks {
		if ui.get(task.done) {delete(task.title); continue}
		tasks[kept] = task
		kept += 1
	}
	resize(&tasks, kept)
	ui.set(count, len(tasks))
	ui.set(confirm_open, false)
}
ask_to_clear :: proc() {ui.set(confirm_open, true)}
keep :: proc() {ui.set(confirm_open, false)}
open_languages :: proc() {ui.toggle(language_open)}
toggle_help :: proc() {ui.toggle(help_open)}
english :: proc() {ui.set_locale("en")}
french :: proc() {ui.set_locale("fr")}

left_now :: proc() -> int {
	_ = ui.get(count)
	n := 0
	for task in tasks {if !ui.get(task.done) {n += 1}}
	return n
}
// Set from what's left and the count, as either changes.
write_share :: proc() {
	total, rest := ui.get(count), ui.get(left)
	text := ui.number(f64(total - rest) / f64(max(total, 1)), {percent = true}, context.temp_allocator)
	ui.set(share, text)
}

task_row :: proc(r: ui.Row) -> ui.Node {
	task := tasks[r.index]
	return ui.row({
		ui.w_full(), ui.px(.Space_4), ui.py(.Space_2), ui.items(.Center),
		ui.checkbox({ui.label(task.title), ui.value(task.done)}),
	})
}
task_key :: proc(r: ui.Row) -> u64 {return tasks[r.index].key}

help :: proc() -> ui.Node {
	return ui.markdown_view({ui.t("help_text"), ui.px(.Space_4), ui.py(.Space_2), ui.text_size(.SM)})
}

// The `stats` plugin's status bar: what's left and the share done.
status_bar :: proc() -> ui.Node {
	return ui.row({
		ui.gap(.Space_3), ui.color(.Text_Secondary), ui.text_size(.SM),
		ui.text({ui.id("left"), ui.t("left", {"n", left})}),
		ui.text({ui.id("share"), ui.t("share", {"pct", share})}),
	})
}
// The `limit` plugin's guard on Add: a task goes in while there's room.
has_room :: proc() -> bool {return len(tasks) < MAX_TASKS}

plugins :: proc() {
	stats = ui.owner("stats")
	ui.contribute(stats, "#status", .Append, status_bar)
	limit = ui.owner("limit")
	ui.filter(limit, "#add", "on_click", has_room)
}

app :: proc() -> ui.Node {
	if ok, why := ui.i18n(LOCALES, allocator = context.temp_allocator); !ok {
		fmt.eprintln("tasks: no messages:", why)
	}
	count = ui.state(len(tasks))
	draft = ui.state("")
	share = ui.state("")
	help_open, language_open, confirm_open = ui.state(false), ui.state(false), ui.state(false)
	left = ui.computed(left_now)
	done_count = ui.computed(proc() -> int {return ui.get(count) - ui.get(left)})
	nothing_done = ui.computed(proc() -> bool {return ui.get(done_count) == 0})
	ui.effect(write_share)
	// Before the tree, so they reach its elements as they mount.
	plugins()

	return ui.column({
		ui.w_full(), ui.h_full(), ui.bg(.Background),
		ui.row({
			ui.w_full(), ui.p(.Space_4), ui.gap(.Space_2), ui.items(.Center),
			ui.text({ui.id("title"), ui.text_size(.XL), ui.color(.Text_Primary), ui.grow(1), ui.t("title")}),
			ui.button({ui.on_click(toggle_help), ui.tooltip("?"), ui.text({ui.t("help")})}),
			ui.menu(language_open, ui.button({ui.id("language"), ui.on_click(open_languages), ui.tooltip("Language · Langue"), "Aa"}), {
				ui.label("Language"),
				ui.menu_item("English", {ui.on_click(english)}),
				ui.menu_item("Français", {ui.on_click(french)}),
			}),
		}),
		ui.show(help_open, help),
		ui.row({
			ui.w_full(), ui.px(.Space_4), ui.gap(.Space_2),
			ui.input({ui.id("new"), draft, ui.label("New task"), ui.placeholder_state(ui.t("placeholder")), ui.on_submit(submit), ui.grow(1)}),
			ui.button({ui.id("add"), ui.on_click(add_draft), ui.text({ui.t("add")})}),
		}),
		ui.list({count = count, row = task_row, key = task_key, height = 36}, {ui.id("board"), ui.w_full(), ui.grow(1)}),
		ui.row({
			ui.id("status"), ui.w_full(), ui.px(.Space_4), ui.py(.Space_2), ui.gap(.Space_3), ui.items(.Center),
			ui.button({ui.id("clear"), ui.on_click(ask_to_clear), ui.disabled(nothing_done), ui.text({ui.t("clear")})}),
		}),
		ui.modal(confirm_open, {
			ui.label("Confirm"), ui.dismiss_on_backdrop(), ui.p(.Space_4), ui.gap(.Space_3),
			ui.text({ui.text_size(.LG), ui.t("confirm.title")}),
			ui.text({ui.t("confirm.body", {"n", done_count})}),
			ui.row({
				ui.gap(.Space_2),
				ui.button({ui.on_click(clear_done), ui.text({ui.t("confirm.yes")})}),
				ui.button({ui.on_click(keep), ui.text({ui.t("confirm.no")})}),
			}),
		}),
	})
}
main :: proc() {
	ui.run({title = "Tasks", width = 480, height = 640}, app)
	for task in tasks {delete(task.title)}
	delete(tasks)
}
