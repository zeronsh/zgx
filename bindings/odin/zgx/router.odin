package zgx

import "base:intrinsics"
import "base:runtime"
import "core:strings"

// Where an app is, as React Router keeps it (Luau's `ui.router`): routes
// named by an enum's values, each a path with `:params`, the route now as
// states, the history behind and ahead, and the platform's back and forward
// input over its view.
//
//	Route :: enum {List, Thread, Settings}
//	nav := ui.router([Route]string{.List = "/", .Thread = "/thread/:id", .Settings = "/settings"})
//	ui.navigate(nav, Route.Thread, {"id", 7})
//	ui.router_view(nav, proc(nav: ^ui.Router) -> ui.Node {
//		#partial switch Route(ui.get(nav.route)) {
//		case .Thread: return ui.text({"Thread ", ui.route_param(nav, "id")})
//		}
//		return ui.text({"All mail"})
//	})
//
// A route's name is its enum value, so a misspelled one is a compile error.
// The history keeps the last 100 places behind, as a browser keeps a tab's
// (`Router_Options.history`).
Router :: struct {
	// The route now, its enum value (tracked).
	route:                 Int,
	// Its path ("/thread/42", tracked): `route_param` reads its params.
	path:                  Str,
	// Whether there is a place behind, or ahead (tracked).
	can_back, can_forward: Bool,
	// One more at every move: what `router_view` follows, so a view is made
	// again for new params on the same route.
	moves:                 Int,
	patterns:              [][]string,
	behind, ahead:         [dynamic]Route_Place,
	most:                  int,
	// The enum's first value: where `patterns` start.
	first:                 int,
	// With a scheme: its prefix ("mail://"), the handler of the links the
	// system opens the app with, and the links reported matching none.
	prefix:                string,
	opener:                Opener,
	unmatched:             [dynamic]string,
	allocator:             runtime.Allocator,
}
// A place in the history: a route and its path.
Route_Place :: struct {
	route: int,
	path:  string,
}
Router_Options :: struct {
	// The path it starts at: "/" unless given.
	initial: string,
	// How many places behind it keeps: 100 unless given, below 0 every one
	// (an app that moves all day then holds every place it has been).
	history: int,
	// The app's URL scheme ("mail"), if links open it (its
	// `application_id`'s, on macOS its Info.plist's): a link the system opens
	// the app with (`mail://thread/42`) goes to the route its path matches,
	// and one that matches none is reported once (`report_issue`).
	scheme:  string,
}
// A route's param, by its name in the path (`{"id", 7}`).
Route_Param :: struct {
	name:  string,
	value: union {
		string,
		int,
	},
}

// A router over `routes`, each a path starting with "/". Its first route
// is the one `initial` matches; one that matches none, or a path without
// its "/", panics, as a mistake in the app's own routes.
router :: proc(routes: [$R]string, options := Router_Options{}, allocator := context.allocator) -> ^Router where intrinsics.type_is_enum(R) {
	context.allocator = allocator
	r := new(Router)
	r.allocator = allocator
	r.first = int(min(R))
	r.patterns = make([][]string, len(R))
	for path, name in routes {
		if !strings.has_prefix(path, "/") {
			panic("zgx: a route's path starts with /")
		}
		r.patterns[int(name) - r.first] = segments(path)
	}
	r.most = options.history if options.history != 0 else 100
	r.behind = make([dynamic]Route_Place)
	r.ahead = make([dynamic]Route_Place)
	initial := options.initial if options.initial != "" else "/"
	at, ok := route_matching(r, initial)
	if !ok {
		panic("zgx: no route matches the router's initial path")
	}
	r.route = state(at + r.first)
	r.path = state(initial)
	r.can_back = state(false)
	r.can_forward = state(false)
	r.moves = state(0)
	if options.scheme != "" {
		r.prefix = strings.concatenate({options.scheme, "://"})
		r.unmatched = make([dynamic]string)
		r.opener = on_open(open_link, r)
	}
	commanded = r
	command({id = "router.back", title = "Back", key = "cmd+[" when ODIN_OS == .Darwin else "alt+ArrowLeft", run = proc() {if commanded != nil {go_back(commanded)}}})
	command({id = "router.forward", title = "Forward", key = "cmd+]" when ODIN_OS == .Darwin else "alt+ArrowRight", run = proc() {if commanded != nil {go_forward(commanded)}}})
	return r
}
// The router the commands `router.back` and `router.forward` move: the last
// one made, as a script's.
@(private, thread_local)
commanded: ^Router

release_router :: proc(r: ^Router) {
	if commanded == r {commanded = nil}
	context.allocator = r.allocator
	if r.prefix != "" {
		release_opener(r.opener)
		delete(r.prefix)
		for link in r.unmatched {delete(link)}
		delete(r.unmatched)
	}
	for p in r.patterns {
		for s in p {delete(s)}
		delete(p)
	}
	delete(r.patterns)
	for p in r.behind {delete(p.path)}
	for p in r.ahead {delete(p.path)}
	delete(r.behind)
	delete(r.ahead)
	free(r)
}

// To route `to` with its params (`navigate(nav, Route.Thread, {"id", 7})`);
// not ok, and nowhere, when one of its path's params isn't given.
navigate :: proc(r: ^Router, to: $R, params: ..Route_Param) -> bool where intrinsics.type_is_enum(R) {
	path, ok := route_path_of(r, int(to) - r.first, params)
	if ok {go_to(r, int(to), path, false)}
	return ok
}
// The same, in place of the route now (the history keeps no place for it).
replace_route :: proc(r: ^Router, to: $R, params: ..Route_Param) -> bool where intrinsics.type_is_enum(R) {
	path, ok := route_path_of(r, int(to) - r.first, params)
	if ok {go_to(r, int(to), path, true)}
	return ok
}
// To the route `path` matches ("/thread/7"), as a deep link goes; not ok,
// and nowhere, when it matches none.
open_route :: proc(r: ^Router, path: string, replace := false) -> bool {
	at, ok := route_matching(r, path)
	if ok {go_to(r, at + r.first, strings.clone(path, r.allocator), replace)}
	return ok
}
// Back a place in the history, if there is one (a handler as it is:
// `ui.on_click(ui.go_back, nav)`).
go_back :: proc(r: ^Router) {
	if len(r.behind) == 0 {return}
	batch(proc(r: ^Router) {
		append(&r.ahead, here(r))
		arrive(r, pop(&r.behind))
	}, r)
}
// Forward a place, if there is one.
go_forward :: proc(r: ^Router) {
	if len(r.ahead) == 0 {return}
	batch(proc(r: ^Router) {
		leave(r, here(r))
		arrive(r, pop(&r.ahead))
	}, r)
}
// Whether the route is `name` now (tracked).
route_is :: proc(r: ^Router, name: $R) -> bool where intrinsics.type_is_enum(R) {return get(r.route) == int(name)}
// The route's param `name` ("" with none), tracked: the path it's read from
// is a state.
route_param :: proc(r: ^Router, name: string, allocator := context.temp_allocator) -> string {
	path := get(r.path)
	pattern := r.patterns[route_index(r)]
	at := 0
	for part in strings.split_iterator(&path, "/") {
		if part == "" {continue}
		if at < len(pattern) && pattern[at][0] == ':' && pattern[at][1:] == name {return strings.clone(part, allocator)}
		at += 1
	}
	return ""
}

// What the route shows: `case_of`'s node, made again at every move (to a
// new route, or new params). The mouse's back and forward buttons over it,
// and a trackpad's swipe between pages, go back and forward. It grows
// (`grow = 1`) unless `args` size it.
router_view :: proc(r: ^Router, case_of: proc(r: ^Router) -> Node, args: []Arg = nil) -> Node {
	sized := false
	for arg in args {
		if p, ok := arg.(Prop); ok && (p.prop == u16(Style.Grow) || p.prop == u16(Style.W) || p.prop == u16(Style.H)) {sized = true}
	}
	all := make([dynamic]Arg, 0, len(args) + 4, context.temp_allocator)
	append(&all, ..args)
	if !sized {append(&all, grow(1))}
	append(&all, on_aux_click(proc(e: Event, data: rawptr) -> bool {
			r := (^Router)(data)
			switch e.button {
			case 4: go_back(r)
			case 5: go_forward(r)
			case: return false
			}
			return true
		}, rawptr(r)))
	// A trackpad's swipe between pages over it (macOS).
	append(&all, on_navigate(proc(forward: bool, r: ^Router) {if forward {go_forward(r)} else {go_back(r)}}, r))
	own := [2]Raw_Prop {
		{prop = in_containers(EXTRA_SWITCH_VALUE), tag = TAG_STATE_INT, a = u64(uintptr(r.moves))},
		{prop = in_containers(EXTRA_SWITCH_CASE), tag = TAG_FN, a = u64(uintptr(rawptr(call_route_case))), b = u64(uintptr(rawptr(case_of))), c = u64(uintptr(r))},
	}
	append(&all, node(in_containers(KIND_SWITCH), nil, own[:]))
	return column(all[:])
}

// The links of the router's scheme, each to the route its path matches.
@(private = "file")
open_link :: proc(_, urls: []string, r: ^Router) {
	for link in urls {
		if !strings.has_prefix(link, r.prefix) {continue}
		path := strings.concatenate({"/", strings.trim_left(link[len(r.prefix):], "/")}, context.temp_allocator)
		if open_route(r, path) {continue}
		seen := false
		for u in r.unmatched {seen ||= u == link}
		if seen {continue}
		append(&r.unmatched, strings.clone(link, r.allocator))
		report_issue(strings.concatenate({"router: the link `", link, "` matches no route"}, context.temp_allocator))
	}
}

@(private)
call_route_case :: proc "c" (data, user: rawptr, _: u64, out: ^Raw_Tree) {
	context = handler_context
	Made :: struct {
		f: proc(r: ^Router) -> Node,
		r: ^Router,
	}
	made := Made{(proc(r: ^Router) -> Node)(data), (^Router)(user)}
	row_tree(proc(row: Row) -> Node {m := (^Made)(row.data); return m.f(m.r)}, {data = &made}, out)
}

@(private = "file")
segments :: proc(path: string) -> []string {
	out := make([dynamic]string)
	rest := path
	for part in strings.split_iterator(&rest, "/") {
		if part != "" {append(&out, strings.clone(part))}
	}
	return out[:]
}
// The route (its place in the patterns) `path` matches: the first, in the
// enum's order.
@(private = "file")
route_matching :: proc(r: ^Router, path: string) -> (int, bool) {
	outer: for pattern, at in r.patterns {
		rest := path
		i := 0
		for part in strings.split_iterator(&rest, "/") {
			if part == "" {continue}
			if i >= len(pattern) || (pattern[i][0] != ':' && pattern[i] != part) {continue outer}
			i += 1
		}
		if i == len(pattern) {return at, true}
	}
	return 0, false
}
@(private = "file")
route_index :: proc(r: ^Router) -> int {
	return get(r.route) - r.first
}
@(private = "file")
route_path_of :: proc(r: ^Router, at: int, params: []Route_Param) -> (string, bool) {
	b := strings.builder_make(r.allocator)
	for part in r.patterns[at] {
		strings.write_byte(&b, '/')
		if part[0] != ':' {
			strings.write_string(&b, part)
			continue
		}
		found := false
		for p in params {
			if p.name != part[1:] {continue}
			switch v in p.value {
			case string: strings.write_string(&b, v)
			case int: strings.write_int(&b, v)
			}
			found = true
			break
		}
		if !found {
			strings.builder_destroy(&b)
			return "", false
		}
	}
	if len(r.patterns[at]) == 0 {strings.write_byte(&b, '/')}
	return strings.to_string(b), true
}
@(private = "file")
here :: proc(r: ^Router) -> Route_Place {return {peek(r.route), peek(r.path, r.allocator)}}
@(private = "file")
leave :: proc(r: ^Router, p: Route_Place) {
	append(&r.behind, p)
	if r.most > 0 && len(r.behind) > r.most {
		delete(r.behind[0].path, r.allocator)
		ordered_remove(&r.behind, 0)
	}
}
@(private = "file")
arrive :: proc(r: ^Router, p: Route_Place) {
	set(r.route, p.route)
	set(r.path, p.path)
	delete(p.path, r.allocator)
	set(r.can_back, len(r.behind) > 0)
	set(r.can_forward, len(r.ahead) > 0)
	set(r.moves, peek(r.moves) + 1)
}
@(private = "file")
go_to :: proc(r: ^Router, route: int, path: string, replace: bool) {
	Move :: struct {
		r:       ^Router,
		to:      Route_Place,
		replace: bool,
	}
	move := Move{r, {route, path}, replace}
	batch(proc(m: ^Move) {
		if !m.replace {
			leave(m.r, here(m.r))
			for p in m.r.ahead {delete(p.path, m.r.allocator)}
			clear(&m.r.ahead)
		}
		arrive(m.r, m.to)
	}, &move)
}
