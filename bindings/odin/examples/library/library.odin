// A library of 2,000 papers, scrolled 600 points at a time, headless: the
// Luau `library_scroll_bench` (crates/zgx-script/examples) written in
// Odin, row for row. A list of fixed-height rows, each of eight cells: an
// icon, a title that a rename turns into an input, a retry button shown
// for a failed import alone, the venue, year, date added, a note count
// shown only when there are notes, two chips and an icon button. Each step
// mounts the rows that come into view. Its papers are the Luau bench's,
// word for word (the same seed).
//
//	ROWS=2000 STEPS=10 ./library
//
//	bindings/odin/build.sh
//	odin run bindings/odin/examples/library \
//	  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
package library

import "core:fmt"
import "core:os"
import "core:strconv"
import "core:strings"
import ui "lib:zgx"

Paper :: struct {
	id, kind:                     string,
	title, authors, venue, added: string,
	tag:                          string,
	year, notes:                  int,
	failed:                       bool,
}
papers: [dynamic]Paper
// The paper being renamed (its id), or "".
renaming: ui.Str

ICON :: `<svg viewBox="0 0 16 16"><path d="M2 3h5l2 2h5v8H2z" fill="currentColor"/></svg>`
CHIP :: 0x2a2a2a

icon :: proc() -> ui.Node {
	return ui.svg({ui.svg_code(ICON), ui.w(14), ui.h(14), ui.shrink(0)})
}
// A cell holding `kids`: its own styles and the caller's children in one
// list (Luau's `...`).
cell :: proc(w: f32, kids: ..ui.Arg) -> ui.Node {
	args := make([dynamic]ui.Arg, 0, 6 + len(kids), context.temp_allocator)
	append(&args, ui.w(w), ui.h_full(), ui.align("center"), ui.gap(6), ui.px(8), ui.shrink(0))
	append(&args, ..kids)
	return ui.row(args[:])
}
chip :: proc(label: string) -> ui.Node {
	return ui.row({ui.px(6), ui.py(2), ui.gap(4), ui.rounded(8), ui.bg(ui.rgb(CHIP)), icon(), ui.text({label, ui.text_size(11)})})
}
nothing :: proc() {}

// The title, or an input holding it while the paper is renamed.
is_renamed :: proc(p: ^Paper) -> bool {return ui.get(renaming) == p.id}
title_shown :: proc() -> ui.Node {
	p := (^Paper)(context.user_ptr)
	return ui.text({p.title, ui.text_size(13), ui.lines(1)})
}
title_input :: proc() -> ui.Node {
	p := (^Paper)(context.user_ptr)
	return ui.input({ui.use_state(p.title), ui.w(220)})
}
title :: proc(p: ^Paper) -> ui.Node {
	return ui.column({
		ui.grow(1), ui.gap(2),
		ui.row({
			ui.gap(4), ui.align("center"),
			ui.show(is_renamed, title_input, title_shown, p),
			ui.Arg(ui.button({ui.text({"Retry import", ui.text_size(11)}), ui.on_click(nothing)})) if p.failed else nil,
		}),
		ui.text({p.authors, ui.text_size(11), ui.lines(1), ui.color(ui.rgb(0x999999))}),
	})
}
paper :: proc(p: ^Paper) -> ui.Node {
	return ui.row({
		ui.w_full(), ui.h(36),
		ui.hover({ui.bg(ui.rgba(0xffffff10))}),
		cell(28, icon()),
		cell(320, title(p)),
		cell(140, ui.text({p.venue, ui.text_size(12), ui.lines(1)})),
		cell(60, ui.text({fmt.tprint(p.year), ui.text_size(12)})),
		cell(100, ui.text({p.added, ui.text_size(12)})),
		cell(80, ui.Arg(ui.row({ui.gap(3), icon(), ui.text({fmt.tprint(p.notes), ui.text_size(11)})})) if p.notes > 0 else nil),
		cell(180, chip(p.tag), chip("pdf")),
		cell(28, ui.button({icon(), ui.on_click(nothing)})),
	})
}
loading_more :: proc() -> ui.Node {
	return ui.row({ui.w_full(), ui.h(36), ui.align("center"), ui.px(12), ui.text({"Loading more…", ui.text_size(12)})})
}
placeholder :: proc() -> ui.Node {
	bar :: proc(w, h: f32) -> ui.Node {return ui.div({ui.w(w), ui.h(h), ui.rounded(3), ui.bg(ui.rgb(CHIP))})}
	return ui.row({ui.w_full(), ui.h(36), ui.gap(12), ui.px(12), ui.align("center"), bar(14, 14), bar(220, 10), bar(120, 10), bar(60, 10)})
}
paper_row :: proc(r: ui.Row) -> ui.Node {
	p := &papers[r.index]
	switch p.kind {
	case "more":
		return loading_more()
	case "placeholder":
		return placeholder()
	}
	return paper(p)
}
paper_key :: proc(r: ui.Row) -> u64 {return u64(r.index)}

// The Luau bench's generator, number for number.
next :: proc(seed: ^u64, of: u64) -> u64 {
	seed^ = seed^ * 6364136223846793005 + 1442695040888963407
	return (seed^ >> 33) % of
}
words :: proc(seed: ^u64, count: u64) -> string {
	b := strings.builder_make()
	for w in 0 ..< count {
		if w > 0 {strings.write_byte(&b, ' ')}
		for _ in 0 ..< 2 + next(seed, 9) {strings.write_byte(&b, 'a' + u8(next(seed, 26)))}
	}
	return strings.to_string(b)
}

env :: proc(name: string, default: int) -> int {
	if v, ok := os.lookup_env(name, context.temp_allocator); ok {
		if n, ok := strconv.parse_int(v); ok {return n}
	}
	return default
}

main :: proc() {
	count, steps := env("ROWS", 2000), env("STEPS", 10)
	seed: u64 = 7
	for i in 0 ..< count {
		p := Paper{id = fmt.aprintf("p%d", i), kind = "row"}
		p.title = words(&seed, 6)
		p.authors = words(&seed, 4)
		p.venue = words(&seed, 2)
		p.year = 1990 + int(next(&seed, 35))
		p.added = "12 Nov 2026"
		p.notes = int(next(&seed, 3))
		p.tag = words(&seed, 1)
		// One failed import, near the top.
		p.failed = i == 3
		append(&papers, p)
	}
	h := ui.headless(1000, 700)
	defer ui.destroy(h)
	renaming = ui.state("")
	offset := ui.scroll()
	ui.mount(h, ui.list({count = count, row = paper_row, key = paper_key, height = 36, offset = offset}, {ui.id("library"), ui.w_full(), ui.h_full()}))
	for _ in 0 ..< 5 {ui.wait(h, 16)}
	assert(ui.has_text(h, papers[0].title))
	for _ in 0 ..< steps {
		ui.set(offset, ui.get(offset) + 600)
		ui.wait(h, 16)
	}
	assert(steps == 0 || !ui.has_text(h, papers[0].title))
	fmt.eprintf("library: %d rows, %d scrolls of 600 pt\n", count, steps)
}
