package zgx_test

import "core:testing"
import ui "lib:zgx"
import tasks "../examples/tasks"

// The tasks example, headless, as a person uses it: tasks typed in and
// added, one ticked, what's left and the share done followed in the
// plugin's status bar, the modal asked and answered, the app read in
// French, its help shown, and the limit plugin's guard on Add.
@(test)
the_tasks_app_adds_ticks_clears_and_speaks_french :: proc(t: ^testing.T) {
	h := ui.headless(480, 640)
	defer ui.destroy(h)
	defer {
		for task in tasks.tasks {delete(task.title)}
		delete(tasks.tasks)
		tasks.tasks = nil
	}
	ui.set_locale("en")
	defer ui.set_locale(nil)
	ui.mount(h, tasks.app())
	testing.expect(t, ui.has_text(h, "Tasks"))
	testing.expect(t, ui.has_text(h, "0 tasks left"))

	// Typed in: Enter adds, as Add does; blank adds nothing.
	testing.expect(t, ui.type_text(h, "Buy milk\n"))
	testing.expect(t, ui.type_text(h, "   \n"))
	testing.expect(t, ui.type_text(h, "Call Ada"))
	testing.expect(t, ui.click(h, "Add"))
	testing.expect_value(t, len(tasks.tasks), 2)
	testing.expect_value(t, ui.get(tasks.draft), "")
	testing.expect(t, ui.has_text(h, "Buy milk") && ui.has_text(h, "Call Ada"))
	testing.expect(t, ui.has_text(h, "2 tasks left"))
	testing.expect(t, ui.has_text(h, "0% done"))

	// Ticked: what's left and the share follow the box.
	testing.expect(t, ui.click(h, "Buy milk"))
	ui.wait(h, 0)
	testing.expect(t, ui.get(tasks.tasks[0].done))
	testing.expect(t, ui.has_text(h, "1 task left"))
	testing.expect(t, ui.has_text(h, "50% done"))

	// Clearing asks first; kept, nothing goes.
	testing.expect(t, ui.click(h, "Clear done"))
	testing.expect(t, ui.has_text(h, "Clear what's done?"))
	testing.expect(t, ui.has_text(h, "1 task goes for good."))
	// Closed (a closed overlay keeps what it made, so has_text still finds
	// its words: its state says).
	testing.expect(t, ui.click(h, "Keep"))
	testing.expect(t, !ui.get(tasks.confirm_open))
	testing.expect_value(t, len(tasks.tasks), 2)
	testing.expect(t, ui.click(h, "Clear done"))
	testing.expect(t, ui.click(h, "Clear"))
	testing.expect(t, !ui.get(tasks.confirm_open))
	testing.expect_value(t, len(tasks.tasks), 1)
	testing.expect(t, !ui.has_text(h, "Buy milk") && ui.has_text(h, "Call Ada"))
	testing.expect(t, ui.has_text(h, "1 task left"))
	testing.expect(t, ui.has_text(h, "0% done"))

	// In French, from the language menu: every message, the plugin's too.
	testing.expect(t, ui.click(h, "Aa"))
	testing.expect(t, ui.click(h, "Français"))
	// The menu closes as an item is picked, given its time to.
	ui.wait(h, 500)
	testing.expect(t, !ui.get(tasks.language_open))
	testing.expect(t, ui.has_text(h, "Tâches"))
	testing.expect(t, ui.has_text(h, "1 tâche restante"))
	testing.expect(t, ui.has_text(h, "Effacer les faites"))
	testing.expect(t, ui.has_text(h, "Ajouter"))

	// Its help, markdown in the language shown.
	testing.expect(t, !ui.has_text(h, "Entrée ajoute une tâche ; cochez-la une fois faite."))
	testing.expect(t, ui.click(h, "Aide"))
	testing.expect(t, ui.get(tasks.help_open))
	testing.expect(t, ui.has_text(h, "Entrée ajoute une tâche ; cochez-la une fois faite."))

	// The limit plugin: no room, and Add adds nothing.
	for len(tasks.tasks) < tasks.MAX_TASKS {tasks.add_task("more")}
	testing.expect(t, ui.type_text(h, "one too many"))
	testing.expect(t, ui.click(h, "Ajouter"))
	testing.expect_value(t, len(tasks.tasks), tasks.MAX_TASKS)
	// Taken back, it lets them in.
	testing.expect_value(t, ui.retract(tasks.limit), ui.Compose_Error.None)
	testing.expect(t, ui.click(h, "Ajouter"))
	testing.expect_value(t, len(tasks.tasks), tasks.MAX_TASKS + 1)
	testing.expect(t, ui.has_text(h, "101 tâches restantes"))
	testing.expect_value(t, ui.retract(tasks.stats), ui.Compose_Error.None)
	testing.expect(t, !ui.has_text(h, "101 tâches restantes"))
}
