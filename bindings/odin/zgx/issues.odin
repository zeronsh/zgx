package zgx

// What went wrong that an app goes on through (zgx's `issues`), for whoever
// keeps its logs: a window's host shows an error in its banner, and every
// listener hears each one once, as it is reported (a router's link that
// matches no route, a script's failure).
//
//	ui.report_issue("sync: the server refused the token")
//	l := ui.on_issue(proc(kind: ui.Issue_Kind, message: string) {log.warn(message)})
Issue_Kind :: enum u32 {
	// Something the app should fix: a window shows it in its banner.
	Error,
	// The app went on with less than asked (a glyph left out, a frame
	// skipped): shown in its window's banner in debug builds only.
	Degraded,
}
// Tells every listener of `message`, of `kind`.
report_issue :: proc(message: string, kind := Issue_Kind.Error) {
	zgx_issue_report(current_runtime, u32(kind), raw_data(message), uint(len(message)))
}
// Keeps a function `on_issue` registered: it hears until
// `release_issue_listener`.
Issue_Listener :: distinct rawptr
on_issue_plain :: proc(f: proc(kind: Issue_Kind, message: string)) -> Issue_Listener {
	return Issue_Listener(zgx_issue_listen(current_runtime, call_issue, rawptr(f), nil))
}
on_issue_data :: proc(f: proc(kind: Issue_Kind, message: string, data: ^$T), data: ^T) -> Issue_Listener {
	return Issue_Listener(zgx_issue_listen(current_runtime, call_issue_data, rawptr(f), data))
}
// Calls `f` with each issue reported from now (its message lent for the
// call).
on_issue :: proc {
	on_issue_plain,
	on_issue_data,
}
release_issue_listener :: proc(l: Issue_Listener) {zgx_issue_listener_release(rawptr(l))}

@(private)
call_issue :: proc "c" (data, _: rawptr, kind: u32, at: [^]u8, len: uint) {
	context = handler_context
	(cast(proc(_: Issue_Kind, _: string))data)(Issue_Kind(kind), string(at[:len]))
}
@(private)
call_issue_data :: proc "c" (data, user: rawptr, kind: u32, at: [^]u8, len: uint) {
	context = handler_context
	(cast(proc(_: Issue_Kind, _: string, _: rawptr))data)(Issue_Kind(kind), string(at[:len]), user)
}
