// HTTP requests, answered by a server on this machine's loopback.
package zgx_test

import "base:runtime"
import "core:fmt"
import "core:net"
import "core:os"
import "core:strings"
import "core:testing"
import "core:thread"
import "core:time"
import ui "lib:zgx"

// A server answering one request with `replies`, sent apart, then
// holding the connection until `hold` ends (a request never answered).
Served :: struct {
	socket:  net.TCP_Socket,
	port:    int,
	replies: []string,
	hold:    bool,
	asked:   string,
}

serve :: proc(s: ^Served) -> ^thread.Thread {
	socket, err := net.listen_tcp({net.IP4_Loopback, 0})
	assert(err == nil)
	at, _ := net.bound_endpoint(socket)
	s.socket, s.port = socket, at.port
	return thread.create_and_start_with_poly_data(s, proc(s: ^Served) {
		client, _, err := net.accept_tcp(s.socket)
		if err != nil {return}
		defer net.close(client)
		buf: [65536]u8
		got := 0
		for !strings.contains(string(buf[:got]), "\r\n\r\n") {
			n, e := net.recv_tcp(client, buf[got:])
			if e != nil || n == 0 {return}
			got += n
		}
		// And its body, as long as it says.
		head_end := strings.index(string(buf[:got]), "\r\n\r\n") + 4
		want := head_end
		lower := strings.to_lower(string(buf[:head_end]), context.temp_allocator)
		if at := strings.index(lower, "content-length: "); at >= 0 {
			rest := lower[at + len("content-length: "):]
			n := 0
			for c in rest {
				if c < '0' || c > '9' {break}
				n = n * 10 + int(c - '0')
			}
			want = head_end + n
		}
		for got < want && got < len(buf) {
			n, e := net.recv_tcp(client, buf[got:])
			if e != nil || n == 0 {break}
			got += n
		}
		s.asked = keep(string(buf[:got]))
		for reply in s.replies {
			net.send_tcp(client, transmute([]u8)reply)
			time.sleep(20 * time.Millisecond)
		}
		// Until the client closes it.
		for s.hold {
			n, e := net.recv_tcp(client, buf[:])
			if e != nil || n == 0 {return}
		}
	})
}

url_of :: proc(s: ^Served, path: string) -> string {
	b := strings.builder_make(context.temp_allocator)
	strings.write_string(&b, "http://127.0.0.1:")
	strings.write_int(&b, s.port)
	strings.write_string(&b, path)
	return strings.to_string(b)
}

Fetch_Heard :: struct {
	done:     bool,
	status:   int,
	ok:       bool,
	body:     string,
	kind:     string,
	error:    string,
	chunks:   strings.Builder,
	events:   [dynamic]string,
	ids:      [dynamic]string,
	sent:     u64,
	shown:    ui.Str,
}

// Kept past a handler, which runs on the interface's context: on the heap.
keep :: proc(s: string) -> string {return strings.clone(s, runtime.heap_allocator())}
drop :: proc(s: string) {delete(s, runtime.heap_allocator())}

// Waits for `done`, the interface ticking as a window's does.
// A deadline, not a count of ticks: on a busy machine a request can take
// seconds to start, and the interface must keep ticking until it ends.
until_done :: proc(h: ui.Headless, heard: ^Fetch_Heard) {
	start := time.tick_now()
	for !heard.done && time.tick_since(start) < 20 * time.Second {
		ui.wait(h, 0)
		time.sleep(4 * time.Millisecond)
	}
}

// Ends `s`'s server and closes its socket. A request that never came (a
// fetch that failed before it connected) is stood in for by a connection
// closed at once, so the test fails on what it heard instead of waiting in
// `accept` for ever; one that came is served whole first, the stand-in
// left unread.
stop :: proc(server: ^thread.Thread, s: ^Served) {
	if wake, err := net.dial_tcp_from_endpoint({net.IP4_Loopback, s.port}); err == nil {
		net.close(wake)
	}
	thread.join(server)
	thread.destroy(server)
	net.close(s.socket)
}

// A server no request reached (its fetch failed first) still stops: a
// test fails on what it heard rather than hanging in `accept`.
@(test)
a_server_no_request_reached_stops :: proc(t: ^testing.T) {
	s := Served{replies = {"HTTP/1.1 200 OK\r\n\r\n"}}
	server := serve(&s)
	stop(server, &s)
	testing.expect_value(t, s.asked, "")
}

@(test)
a_fetch_answers_with_its_status_headers_and_body :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	s := Served{replies = {"HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: 14\r\nConnection: close\r\n\r\n" + `{"name":"Ada"}`}}
	server := serve(&s)
	defer {stop(server, &s); drop(s.asked)}
	heard := Fetch_Heard{shown = ui.state("waiting")}
	ui.mount(h, ui.text({heard.shown}))
	ui.fetch(url_of(&s, "/people"), proc(r: ui.Response, data: rawptr) {
		heard := cast(^Fetch_Heard)data
		heard.done, heard.status, heard.ok = true, r.status, r.ok
		heard.body = keep(r.body)
		heard.error = keep(r.error)
		for h in r.headers {
			if h.name == "content-type" {heard.kind = keep(h.value)}
		}
		ui.set(heard.shown, r.body)
	}, {method = "post", headers = {{"X-Token", "t1"}}, body = "hello", on_progress = proc(sent, total: u64, data: rawptr) {
		(cast(^Fetch_Heard)data).sent = sent
	}, data = &heard})
	until_done(h, &heard)
	defer {drop(heard.body); drop(heard.error); drop(heard.kind)}
	testing.expect(t, heard.done)
	testing.expect_value(t, heard.error, "")
	testing.expect_value(t, heard.status, 201)
	testing.expect(t, heard.ok)
	testing.expect_value(t, heard.kind, "application/json")
	testing.expect_value(t, heard.body, `{"name":"Ada"}`)
	testing.expect_value(t, heard.sent, 5)
	testing.expect(t, ui.has_text(h, `{"name":"Ada"}`))
	testing.expect(t, strings.has_prefix(s.asked, "POST /people HTTP/1.1\r\n"))
	testing.expect(t, strings.contains(strings.to_lower(s.asked, context.temp_allocator), "x-token: t1\r\n"))
}

@(test)
a_streamed_fetch_is_told_its_text_and_events_as_they_arrive :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	head := "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
	// "é" split between two sends: told whole.
	s := Served{replies = {head, "data: caf\xc3", "\xa9\n\n", "event: done\nid: 7\ndata: a\ndata: b\n\n"}}
	server := serve(&s)
	defer {stop(server, &s); drop(s.asked)}
	heard := Fetch_Heard{chunks = strings.builder_make(runtime.heap_allocator()), events = make([dynamic]string, runtime.heap_allocator()), ids = make([dynamic]string, runtime.heap_allocator())}
	defer {strings.builder_destroy(&heard.chunks); for e in heard.events {drop(e)}; delete(heard.events); for i in heard.ids {drop(i)}; delete(heard.ids)}
	ui.mount(h, ui.text({"x"}))
	ui.fetch(url_of(&s, "/stream"), proc(r: ui.Response, data: rawptr) {
		heard := cast(^Fetch_Heard)data
		heard.done, heard.status, heard.body = true, r.status, keep(r.body)
	}, {on_chunk = proc(text: string, data: rawptr) {
		strings.write_string(&(cast(^Fetch_Heard)data).chunks, text)
	}, on_event = proc(e: ui.Server_Event, data: rawptr) {
		heard := cast(^Fetch_Heard)data
		append(&heard.events, strings.concatenate({e.event, ":", e.data}, runtime.heap_allocator()))
		append(&heard.ids, keep(e.id if e.has_id else "-"))
	}, data = &heard})
	until_done(h, &heard)
	defer drop(heard.body)
	testing.expect_value(t, heard.status, 200)
	testing.expect_value(t, heard.body, "")
	testing.expect_value(t, strings.to_string(heard.chunks), "data: café\n\nevent: done\nid: 7\ndata: a\ndata: b\n\n")
	testing.expect_value(t, len(heard.events), 2)
	if len(heard.events) == 2 {
		testing.expect_value(t, heard.events[0], "message:café")
		testing.expect_value(t, heard.events[1], "done:a\nb")
		testing.expect_value(t, heard.ids[0], "-")
		testing.expect_value(t, heard.ids[1], "7")
	}
}

@(test)
a_cancelled_fetch_closes_its_connection_and_says_so :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	s := Served{replies = {"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\npart"}, hold = true}
	server := serve(&s)
	defer drop(s.asked)
	heard := Fetch_Heard{chunks = strings.builder_make(runtime.heap_allocator())}
	defer strings.builder_destroy(&heard.chunks)
	ui.mount(h, ui.text({"x"}))
	f := ui.fetch(url_of(&s, "/slow"), proc(r: ui.Response, data: rawptr) {
		heard := cast(^Fetch_Heard)data
		heard.done, heard.status, heard.error = true, r.status, keep(r.error)
	}, {on_chunk = proc(text: string, data: rawptr) {
		strings.write_string(&(cast(^Fetch_Heard)data).chunks, text)
	}, data = &heard})
	start := time.tick_now()
	for strings.builder_len(heard.chunks) == 0 && time.tick_since(start) < 20 * time.Second {
		ui.wait(h, 0)
		time.sleep(4 * time.Millisecond)
	}
	testing.expect_value(t, strings.to_string(heard.chunks), "part")
	ui.cancel_fetch(f)
	until_done(h, &heard)
	defer drop(heard.error)
	testing.expect_value(t, heard.status, 0)
	testing.expect_value(t, heard.error, "cancelled")
	// The server's read ends as the connection closes.
	stop(server, &s)
}

// A form's fields and a file sent as multipart/form-data, and a file as
// the body, each read off the interface's thread: a POST.
@(test)
a_fetch_sends_a_form_and_a_file :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.text({"x"}))
	// In a folder of this run's: another run at once (two checkouts' tests)
	// would remove a shared file between this test's two requests.
	temp, _ := os.temp_directory(context.temp_allocator)
	dir := fmt.tprintf("%s/zgx-odin-fetch-%d", strings.trim_right(temp, "/"), os.get_pid())
	testing.expect(t, os.make_directory(dir) == nil)
	defer os.remove_all(dir)
	path := fmt.tprintf("%s/zgx-odin-fetch-upload.txt", dir)
	testing.expect(t, os.write_entire_file(path, transmute([]u8)string("file text")) == nil)
	ok_reply := "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"

	s := Served{replies = {ok_reply}}
	server := serve(&s)
	heard := Fetch_Heard{}
	ui.fetch(url_of(&s, "/form"), proc(r: ui.Response, data: rawptr) {
		heard := cast(^Fetch_Heard)data
		heard.done, heard.status, heard.error = true, r.status, keep(r.error)
	}, {multipart = {{name = "name", value = "Ada"}, {name = "doc", value = path, file = true}}, data = &heard})
	until_done(h, &heard)
	stop(server, &s)
	testing.expect_value(t, heard.error, "")
	testing.expect_value(t, heard.status, 200)
	asked := s.asked
	lower := strings.to_lower(asked, context.temp_allocator)
	testing.expect(t, strings.has_prefix(asked, "POST /form HTTP/1.1\r\n"))
	testing.expect(t, strings.contains(lower, "content-type: multipart/form-data; boundary="))
	testing.expect(t, strings.contains(asked, "Content-Disposition: form-data; name=\"name\"\r\n\r\nAda\r\n"))
	testing.expectf(t, strings.contains(asked, "Content-Disposition: form-data; name=\"doc\"; filename=\"zgx-odin-fetch-upload.txt\"\r\nContent-Type: text/plain\r\n\r\nfile text\r\n"), "asked %q", asked)
	// The name before the file, as given.
	testing.expect(t, strings.index(asked, "name=\"name\"") < strings.index(asked, "name=\"doc\""))
	drop(s.asked)
	drop(heard.error)

	// A file as the body, its type the file's.
	f := Served{replies = {ok_reply}}
	server = serve(&f)
	heard = {}
	ui.fetch(url_of(&f, "/file"), proc(r: ui.Response, data: rawptr) {
		heard := cast(^Fetch_Heard)data
		heard.done, heard.status, heard.error = true, r.status, keep(r.error)
	}, {file = path, data = &heard})
	until_done(h, &heard)
	stop(server, &f)
	testing.expect_value(t, heard.status, 200)
	lower = strings.to_lower(f.asked, context.temp_allocator)
	testing.expect(t, strings.has_prefix(f.asked, "POST /file HTTP/1.1\r\n"))
	testing.expect(t, strings.contains(lower, "content-type: text/plain"))
	testing.expect(t, strings.has_suffix(f.asked, "\r\n\r\nfile text"))
	drop(f.asked)
	drop(heard.error)

	// One body only: no request goes.
	heard = {}
	ui.fetch("http://127.0.0.1:9/never", proc(r: ui.Response, data: rawptr) {
		heard := cast(^Fetch_Heard)data
		heard.done, heard.status, heard.error = true, r.status, keep(r.error)
	}, {body = "x", file = path, data = &heard})
	until_done(h, &heard)
	testing.expect_value(t, heard.error, "a body is one of `body`, `file` and `multipart`")
	drop(heard.error)
}
