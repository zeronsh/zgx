// A router: routes by an enum, params read from the path, the history behind
// and ahead, and a view made again at every move.
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(private = "file")
Route :: enum {
	List,
	Thread,
	Settings,
}

@(test)
a_router_moves_between_routes_and_back :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	nav := ui.router([Route]string{.List = "/", .Thread = "/thread/:id", .Settings = "/settings"})
	defer ui.release_router(nav)
	ui.mount(
		h,
		ui.column(
			{
				ui.button({"Back", ui.on_click(ui.go_back, nav)}),
				ui.router_view(nav, proc(nav: ^ui.Router) -> ui.Node {
					#partial switch Route(ui.get(nav.route)) {
					case .Thread:
						return ui.text({"Thread ", ui.route_param(nav, "id")})
					case .Settings:
						return ui.text({"Settings"})
					}
					return ui.text({"All mail"})
				}),
			},
		),
	)
	testing.expect(t, ui.has_text(h, "All mail"))
	testing.expect(t, ui.route_is(nav, Route.List))
	testing.expect(t, !ui.get(nav.can_back))

	testing.expect(t, ui.navigate(nav, Route.Thread, {"id", 7}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Thread 7"))
	testing.expect_value(t, ui.get(nav.path), "/thread/7")
	testing.expect_value(t, ui.route_param(nav, "id"), "7")
	testing.expect(t, ui.get(nav.can_back))

	// The same route, new params: the view is made again.
	testing.expect(t, ui.navigate(nav, Route.Thread, {"id", "42"}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Thread 42"))

	// A missing param goes nowhere.
	testing.expect(t, !ui.navigate(nav, Route.Thread))
	testing.expect(t, ui.route_is(nav, Route.Thread))

	testing.expect(t, ui.click(h, "Back"))
	testing.expect(t, ui.has_text(h, "Thread 7"))
	// The mouse's forward and back buttons over the view.
	testing.expect(t, ui.click_button(h, "Thread 7", 5))
	testing.expect(t, ui.has_text(h, "Thread 42"))
	testing.expect(t, ui.click_button(h, "Thread 42", 4))
	testing.expect(t, ui.has_text(h, "Thread 7"))
	// A trackpad's swipe between pages.
	testing.expect(t, ui.swipe(h, "Thread 7", forward = true))
	testing.expect(t, ui.has_text(h, "Thread 42"))
	testing.expect(t, ui.swipe(h, "Thread 42"))
	testing.expect(t, ui.has_text(h, "Thread 7"))
	testing.expect(t, ui.get(nav.can_forward))
	testing.expect(t, ui.run_command("router.back"))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "All mail"))
	testing.expect(t, !ui.get(nav.can_back))
	ui.go_back(nav) // nothing behind: stays
	testing.expect(t, ui.route_is(nav, Route.List))
	testing.expect(t, ui.run_command("router.forward"))
	ui.go_forward(nav)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Thread 42"))
	testing.expect(t, !ui.get(nav.can_forward))

	// A path, as a deep link opens it; one no route matches goes nowhere.
	testing.expect(t, ui.open_route(nav, "/settings"))
	testing.expect(t, !ui.open_route(nav, "/nope"))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Settings"))
	// In place: back skips it.
	testing.expect(t, ui.replace_route(nav, Route.List))
	ui.go_back(nav)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Thread 42"))
}

@(test)
a_routers_history_keeps_the_last_places :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	nav := ui.router([Route]string{.List = "/", .Thread = "/thread/:id", .Settings = "/settings"}, {initial = "/thread/0", history = 3})
	defer ui.release_router(nav)
	testing.expect_value(t, ui.route_param(nav, "id"), "0")
	for i in 1 ..= 10 {ui.navigate(nav, Route.Thread, {"id", i})}
	back := 0
	for ui.get(nav.can_back) {
		ui.go_back(nav)
		back += 1
	}
	testing.expect_value(t, back, 3)
	testing.expect_value(t, ui.get(nav.path), "/thread/7")
}
