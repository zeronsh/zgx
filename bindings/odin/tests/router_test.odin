// A router: routes by an enum, params read from the path, the history behind
// and ahead, and a view made again at every move.
package zgx_test

import "core:strings"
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

@(test)
a_routers_scheme_opens_its_links :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	Heard :: struct {
		issues: [dynamic]string,
	}
	heard := Heard{make([dynamic]string)}
	defer {
		for m in heard.issues {delete(m)}
		delete(heard.issues)
	}
	l := ui.on_issue(proc(kind: ui.Issue_Kind, message: string, heard: ^Heard) {
		if kind == .Error {append(&heard.issues, strings.clone(message, heard.issues.allocator))}
	}, &heard)
	defer ui.release_issue_listener(l)
	// The app's own, beside the router's: no link waits for a handler
	// after the test.
	own := ui.on_open(proc(_, _: []string) {})
	defer ui.release_opener(own)
	nav := ui.router([Route]string{.List = "/", .Thread = "/thread/:id", .Settings = "/settings"}, {scheme = "mail"})
	defer ui.release_router(nav)

	ui.open_urls("mail://thread/42")
	testing.expect(t, ui.route_is(nav, Route.Thread))
	testing.expect_value(t, ui.route_param(nav, "id"), "42")
	// Slashes after the scheme's are one; another scheme's link isn't the
	// router's.
	ui.open_urls("mail:///settings", "news://thread/1")
	testing.expect(t, ui.route_is(nav, Route.Settings))
	testing.expect(t, ui.get(nav.can_back))
	testing.expect_value(t, len(heard.issues), 0)

	// A link that matches none goes nowhere, reported once.
	ui.open_urls("mail://nowhere/at/all")
	ui.open_urls("mail://nowhere/at/all")
	testing.expect(t, ui.route_is(nav, Route.Settings))
	testing.expect_value(t, len(heard.issues), 1)
	if len(heard.issues) == 1 {
		testing.expect_value(t, heard.issues[0], "router: the link `mail://nowhere/at/all` matches no route")
	}

	// Let go, the router hears no more links.
	ui.release_router(nav)
	nav = ui.router([Route]string{.List = "/", .Thread = "/thread/:id", .Settings = "/settings"})
	ui.open_urls("mail://thread/7")
	testing.expect(t, ui.route_is(nav, Route.List))
	testing.expect_value(t, len(heard.issues), 1)
}
