// Code: a code editor for files of any length. Lines are shaped and
// highlighted as they show (Rust, Luau and JSON), with line numbers, the
// current line, find and replace with every match marked, multi-line
// selection and copy, undo and redo, Tab indenting and soft wrap, all the
// editor's own. The Luau example (crates/zgx-script/examples/code_editor)
// written in Odin, part for part; its Rust twin is
// crates/zgx-script/examples/code_twin_bench.rs.
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/code \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
//
// With `BENCH` set it runs headless instead, on a sample of `LINES` lines
// (5,000), an interaction `REPS` times (20), each to its frame: `type` (a
// letter typed mid-file), `scroll` (the editor a page on, ten times, then
// back), `find` (a letter typed into the find field, then Backspace, every
// match marked), `find-new` (a letter more each time, a query never
// searched) or `select` (the selection a line longer, then shorter).
package code

import "core:fmt"
import "core:os"
import "core:strconv"
import "core:strings"
import ui "lib:zgx"

// The editor's state: the text, the file it came from and its language,
// the caret (as the editor tells it), soft wrap, and the search.
text: ui.Str
// The file the text came from ("" for none), and the text as last saved.
file: string
saved: ui.Str
language: ui.Int
wrap: ui.Bool
caret: ui.Caret
// Moves as the caret does: what the status bar reads.
caret_moved: ui.Int
status: ui.Str
// The search: open, what it looks for and replaces with, whether case
// counts, and which match is the current one (from 1; 0 for none).
find_open: ui.Bool
query, replacement: ui.Str
match_case: ui.Bool
current: ui.Int
// The editor, for its selection; the find field, to focus as it shows.
editor_ref, find_ref: ui.Ref

// At most this many matches: a query of one letter in a large file would
// match a million times.
LIMIT :: 10_000

make_state :: proc() {
	text, saved = ui.state(""), ui.state("")
	language = ui.state(int(Language.Text))
	wrap = ui.persist_bool("wrap", false)
	caret_moved = ui.state(0)
	status = ui.state("")
	find_open = ui.state(false)
	query, replacement = ui.state(""), ui.state("")
	match_case = ui.persist_bool("case", false)
	current = ui.state(0)
	editor_ref, find_ref = ui.ref(), ui.ref()
	searched = ui.computed(proc() -> string {return ui.get(query) if ui.get(find_open) else ""})
}

// The text shown with the caret at its start: a file just opened.
show_text :: proc(t: string, lang: Language, name: string) {
	ui.set(text, t)
	ui.set(saved, t)
	ui.set(language, int(lang))
	delete(file)
	file = strings.clone(name)
	ui.set(current, 0)
	ui.set_selection_bytes(editor_ref, 0)
}

new_file :: proc() {
	show_text("", .Text, "")
	ui.set(status, "")
}

open_file :: proc(path: string) {
	name := path[strings.last_index_any(path, "/\\") + 1:]
	data, err := os.read_entire_file(path, context.allocator)
	if err != nil {
		ui.set(status, fmt.tprintf("Couldn't open %s", name))
		return
	}
	defer delete(data)
	show_text(string(data), language_of(name), path)
	ui.set(status, fmt.tprintf("Opened %s", name))
}

open :: proc() {
	ui.open_files({title = "Open a File"}, proc(paths: []string, err: string) {
		if len(paths) > 0 {open_file(paths[0])}
	})
}

write :: proc(path: string) {
	name := path[strings.last_index_any(path, "/\\") + 1:]
	t := ui.get(text)
	if err := os.write_entire_file(path, transmute([]u8)t); err != nil {
		ui.set(status, fmt.tprintf("Couldn't save %s", name))
		return
	}
	if path != file {
		delete(file)
		file = strings.clone(path)
	}
	ui.set(saved, t)
	ui.set(status, fmt.tprintf("Saved %s", name))
}

save_as :: proc() {
	suggested := file[strings.last_index_any(file, "/\\") + 1:] if file != "" else "untitled.txt"
	ui.save_file({title = "Save", file_name = suggested}, proc(path: string, err: string) {
		if path == "" {return}
		write(path)
		ui.set(language, int(language_of(path)))
	})
}

save :: proc() {
	if file == "" {
		save_as()
	} else {
		write(file)
	}
}

// A Rust file of `lines` lines: something to try the editor on.
sample_text :: proc(lines: int, allocator := context.allocator) -> string {
	BODY :: [?]string {
		"/// A function, its docs and its body.",
		"pub fn compute_%d(input: &[u8], scale: f32) -> Result<Vec<u32>, Error> {",
		"    let name = \"item %d\"; // a comment",
		"    let total: u32 = input.iter().map(|b| *b as u32 * %d).sum();",
		"    /* a block comment",
		"       running on */",
		"    if total > 0x%x { return Err(Error::Overflow(total)); }",
		"    Ok(vec![total; scale as usize])",
		"}",
		"",
	}
	body := BODY
	b := strings.builder_make(allocator)
	for i in 1 ..= lines {
		if i > 1 {strings.write_byte(&b, '\n')}
		template := body[(i - 1) % len(body)]
		at := strings.index(template, "%")
		if at < 0 {
			strings.write_string(&b, template)
			continue
		}
		strings.write_string(&b, template[:at])
		if template[at + 1] == 'x' {
			strings.write_string(&b, fmt.tprintf("%x", i))
		} else {
			strings.write_int(&b, i)
		}
		strings.write_string(&b, template[at + 2:])
	}
	return strings.to_string(b)
}

sample :: proc(lines: int) {
	t := sample_text(lines)
	defer delete(t)
	show_text(t, .Rust, "")
	ui.set(status, fmt.tprintf("A sample of %d lines", lines))
}

// The search's matches, found where the text is held when Next, Previous
// and Replace need them: the editor marks them itself, and the find bar
// counts them (`match_count`), so typing a query makes no list of them.
matches :: proc() -> []ui.Match {
	q := ui.peek(query)
	if q == "" || !ui.peek(find_open) {return nil}
	found, _ := ui.find(text, q, ui.peek(match_case), LIMIT)
	return found
}

// The first match at or after byte `at`, else the first: its index (from 0).
after :: proc(list: []ui.Match, at: int) -> int {
	lo, hi := 0, len(list)
	for lo < hi {
		mid := (lo + hi) / 2
		if list[mid].from < at {lo = mid + 1} else {hi = mid}
	}
	return 0 if lo >= len(list) else lo
}

// Select match `index` (from 1, wrapping), showing it.
select_match :: proc(index: int) {
	list := matches()
	if len(list) == 0 {
		ui.set(current, 0)
		return
	}
	i := ((index - 1) % len(list) + len(list)) % len(list)
	ui.set(current, i + 1)
	ui.set_selection_bytes(editor_ref, list[i].from, list[i].to)
}

find :: proc() {ui.set(find_open, true)}
close_find :: proc() {
	ui.set(find_open, false)
	ui.set(current, 0)
	ui.focus(editor_ref)
}

// The next match after the caret (or the current match), or the one before.
find_next :: proc() {
	list := matches()
	at := ui.peek(current)
	if at > 0 && at <= len(list) {
		select_match(at + 1)
	} else {
		select_match(after(list, caret.focus) + 1)
	}
}
find_previous :: proc() {
	list := matches()
	at := ui.peek(current)
	if at > 0 && at <= len(list) {
		select_match(at - 1)
	} else {
		select_match(after(list, caret.focus))
	}
}

// Replace the current match (choosing the next one first if none is), as
// typing would: one undo step each.
replace :: proc() {
	list := matches()
	at := ui.peek(current)
	if at == 0 || at > len(list) {
		find_next()
		return
	}
	m := list[at - 1]
	with := ui.peek(replacement)
	ui.set_selection_bytes(editor_ref, m.from, m.to)
	ui.replace_selection(editor_ref, with)
	// The matches after it moved; the one now at its place is next.
	select_match(after(matches(), m.from + len(with)) + 1)
}

// Every match replaced, in one edit (one undo step).
replace_all :: proc() {
	list := matches()
	if len(list) == 0 {return}
	t, with := ui.peek(text), ui.peek(replacement)
	b := strings.builder_make(context.temp_allocator)
	at := 0
	for m in list {
		strings.write_string(&b, t[at:m.from])
		strings.write_string(&b, with)
		at = m.to
	}
	strings.write_string(&b, t[at:])
	ui.set_selection_bytes(editor_ref, 0, len(t))
	ui.replace_selection(editor_ref, strings.to_string(b))
	ui.set_selection_bytes(editor_ref, 0)
	ui.set(current, 0)
	ui.set(status, fmt.tprintf("Replaced %d matches", len(list)))
}

commands :: proc() {
	ui.command({id = "new", title = "New", menu = "File", key = "cmd+n", run = new_file})
	ui.command({id = "open", title = "Open…", menu = "File", key = "cmd+o", run = open})
	ui.command({id = "save", title = "Save", menu = "File", key = "cmd+s", run = save})
	ui.command({id = "save-as", title = "Save As…", menu = "File", key = "cmd+shift+s", run = save_as})
	ui.command({id = "sample", title = "Open a Sample of 100,000 Lines", menu = "File", run = proc() {sample(100_000)}})
	ui.command({id = "find", title = "Find…", menu = "Edit", key = "cmd+f", run = find})
	ui.command({id = "find-next", title = "Find Next", menu = "Edit", key = "cmd+g", run = find_next})
	ui.command({id = "find-previous", title = "Find Previous", menu = "Edit", key = "cmd+shift+g", run = find_previous})
	ui.command({id = "wrap", title = "Soft Wrap", menu = "View", key = "alt+z", run = proc() {ui.set(wrap, !ui.peek(wrap))}})
}

env :: proc(name: string, default: int) -> int {
	if v, ok := os.lookup_env(name, context.temp_allocator); ok {
		if n, ok := strconv.parse_int(v); ok {return n}
	}
	return default
}

main :: proc() {
	bench, benched := os.lookup_env("BENCH", context.allocator)
	if !benched {
		ui.on_open(proc(files, _: []string) {if len(files) > 0 {open_file(files[0])}})
		ui.run({title = "Code", width = 1100, height = 760, min_width = 480, min_height = 320}, proc() -> ui.Node {
			make_state()
			commands()
			return app()
		})
		return
	}
	h := ui.headless(1100, 760, ids = true)
	defer ui.destroy(h)
	make_state()
	commands()
	ui.mount(h, app())
	sample(env("LINES", 5000))
	for _ in 0 ..< 3 {ui.wait(h, 16)}
	assert(ui.focus(editor_ref))
	middle := len(ui.peek(text)) / 2
	assert(ui.set_selection_bytes(editor_ref, middle))
	for _ in 0 ..< 2 {ui.wait(h, 16)}
	if bench == "find" || bench == "find-new" {
		assert(ui.run_command("find"))
		ui.wait(h, 16)
		assert(ui.click_target(h, "find"))
		assert(ui.type_text(h, "Overflo"))
		for _ in 0 ..< 2 {ui.wait(h, 16)}
	}
	interact :: proc(h: ui.Headless, bench: string, k: int) {
		switch bench {
		case "type":
			assert(ui.type_text(h, "x" if k % 2 == 0 else "y"))
		case "scroll":
			assert(ui.wheel_target(h, "editor", 0, 600 if (k / 10) % 2 == 0 else -600))
		case "find":
			if k % 2 == 0 {
				assert(ui.type_text(h, "w"))
			} else {
				assert(ui.press_key(h, "Backspace"))
			}
		case "find-new":
			letter := [1]u8{'a' + u8(k % 26)}
			assert(ui.type_text(h, string(letter[:])))
		case "select":
			assert(ui.press_key(h, "ArrowDown" if k % 2 == 0 else "ArrowUp", {.Shift}))
		case:
			fmt.panicf("BENCH is type, scroll, find, find-new or select, not %s", bench)
		}
		ui.wait(h, 16)
	}
	reps := env("REPS", 20)
	start := instructions()
	for k in 0 ..< reps + 2 {interact(h, bench, k)}
	spent := instructions() - start
	// Each interaction did what it is there for.
	n := reps + 2
	switch bench {
	case "type":
		assert(len(ui.peek(text)) == middle * 2 + n || len(ui.peek(text)) == middle * 2 + 1 + n)
	case "scroll":
		info, ok := ui.scroll_info(editor_ref)
		assert(ok && info.offset > 0, "the editor scrolled")
	case "find", "find-new":
		assert(strings.has_prefix(ui.peek(query), "Overflo"))
		found, _ := ui.count_matches(text, "Overflo", ui.peek(match_case), LIMIT)
		assert(found > 0)
	case "select":
		assert(ui.peek(caret_moved) >= n, "the caret moved")
	}
	fmt.eprintf("code %s: %d interactions, %d bytes", bench, reps + 2, len(ui.peek(text)))
	if spent > 0 {fmt.eprintf(", %d instructions each", spent / u64(reps + 2))}
	fmt.eprintln()
}

// Instructions this process has retired (macOS; 0 elsewhere): what the
// interactions cost, apart from starting up.
when ODIN_OS == .Darwin {
	foreign import system "system:System"
	@(default_calling_convention = "c")
	foreign system {
		proc_pid_rusage :: proc(pid: i32, flavor: i32, buffer: rawptr) -> i32 ---
		getpid :: proc() -> i32 ---
	}
	instructions :: proc() -> u64 {
		// `rusage_info_v4` (flavor 4): `ri_instructions` is its 32nd word.
		info: [37]u64
		if proc_pid_rusage(getpid(), 4, &info) != 0 {return 0}
		return info[31]
	}
} else {
	instructions :: proc() -> u64 {return 0}
}
