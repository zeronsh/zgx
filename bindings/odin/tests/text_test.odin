// The text area: rich text and spans, selection, fonts and measuring.
package zgx_test

import "core:fmt"
import "core:os"
import "core:path/filepath"
import "core:strings"
import "core:testing"
import ui "lib:zgx"

Clicks :: struct {
	n: int,
}
clicked_link :: proc(c: ^Clicks) {c.n += 1}

@(test)
a_paragraph_shows_its_runs_in_order :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	count := ui.state(2)
	name := ui.state("ada")
	clicks: Clicks
	ui.mount(h, ui.column({
		ui.rich({
			ui.text_size(15),
			ui.wrap(),
			"Read the ",
			ui.span({"guide", ui.href("https://example.com/guide"), ui.color(.Accent), ui.link_hover(underline = true)}),
			" or run ",
			ui.span({"zgx check", ui.font(.Mono), ui.bg(.Surface_Raised), ui.px(4), ui.rounded(4), ui.inline_box()}),
			".",
		}),
		ui.rich({
			ui.span({count, " new", ui.bold(), ui.strike(), ui.underline_style(.Wavy), ui.underline_color(ui.rgb(0xff0000))}),
			ui.span({" for ", name, ui.italic(), ui.font_name("serif"), ui.lang("en-GB"), ui.fade_in(ui.fade_now(), 200)}),
			ui.span({" (click)", ui.on_click(clicked_link, &clicks), ui.label("a link")}),
		}),
		ui.rich({ui.span({"file", ui.span_icon(`<svg viewBox="0 0 4 4"><rect width="4" height="4"/></svg>`, code = true, tint_current = true)})}),
		ui.span({"alone", ui.weight(600), ui.underline_thickness(2)}),
		ui.text({"under"}),
	}))
	testing.expect(t, ui.has_text(h, "Read the guide or run zgx check."))
	testing.expect(t, ui.has_text(h, "2 new for ada (click)"))
	testing.expect(t, ui.has_text(h, "alone"))
	// Its states followed.
	ui.set(count, 5)
	ui.set(name, "bo")
	testing.expect(t, ui.has_text(h, "5 new for bo (click)"))
	testing.expect(t, !ui.has_text(h, "2 new for ada (click)"))
	// Laid out as a paragraph: the text after it below it.
	first, ok := ui.headless_bounds(h, "Read the guide or run zgx check.")
	under, under_ok := ui.headless_bounds(h, "under")
	testing.expect(t, ok && under_ok && under[1] > first[1] && first[2] > 100)
}

// A span's style by a proc: larger while `big` holds.
span_size_of :: proc(data: rawptr) -> ui.Prop {
	return ui.text_size(f32(24)) if ui.get((cast(^ui.Bool)data)^) else ui.text_size(f32(12))
}

@(test)
a_spans_styles_follow_their_states :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	size := ui.state(12.0)
	heavy := ui.state(false)
	big := ui.state(false)
	ui.mount(h, ui.column({
		ui.rich({ui.span({"grows", ui.text_size(size)})}),
		ui.rich({ui.span({"thickens", ui.bold(heavy)})}),
		ui.rich({ui.span({"by a proc", ui.reactive_style(span_size_of, &big)})}),
	}))
	width :: proc(h: ui.Headless, text: string) -> f32 {
		rect, ok := ui.headless_bounds(h, text)
		return rect[2] if ok else -1
	}
	grows, thickens, by_proc := width(h, "grows"), width(h, "thickens"), width(h, "by a proc")
	testing.expect(t, grows > 0 && thickens > 0 && by_proc > 0)
	// Each paragraph made again as its state changes: wider.
	ui.set(size, 24.0)
	ui.set(heavy, true)
	ui.set(big, true)
	testing.expectf(t, width(h, "grows") > grows * 1.5, "size: %v then %v", grows, width(h, "grows"))
	testing.expectf(t, width(h, "thickens") > thickens, "bold: %v then %v", thickens, width(h, "thickens"))
	testing.expectf(t, width(h, "by a proc") > by_proc * 1.5, "proc: %v then %v", by_proc, width(h, "by a proc"))
}

Rows :: struct {
	names: []string,
}
row_name :: proc(index: int, data: rawptr) -> (string, bool) {
	rows := cast(^Rows)data
	if index >= len(rows.names) {return "", false}
	return rows.names[index], true
}

named_row :: proc(r: ui.Row) -> ui.Node {return ui.text({(cast(^Rows)r.data).names[r.index]})}

@(test)
selection_props_mount :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	rows := Rows{{"one", "two"}}
	wash := ui.state(int(-1))
	defer ui.release_state(wash)
	ui.mount(h, ui.column({
		ui.selectable(),
		ui.selection_color(ui.rgba(0x3b82f640)),
		ui.selected_text_color(.Text_Primary),
		ui.selection_radius(3),
		ui.row_text(row_name, &rows),
		ui.text({"pick me"}),
		ui.column({ui.selectable(false), ui.selection_color(.Accent), ui.text({"not me"})}),
		// Followed: 0xRRGGBBAA, below 0 the theme's.
		ui.column({ui.selection_color(wash), ui.selected_text_color(wash), ui.text({"followed"})}),
		ui.list({count = 2, height = 20, offset = ui.scroll(0), row = named_row, data = &rows}, {ui.h(100), ui.row_text(row_name, &rows)}),
	}))
	testing.expect(t, ui.has_text(h, "pick me") && ui.has_text(h, "not me"))
	testing.expect(t, ui.has_text(h, "two"))
	ui.set(wash, 0x3b82f640)
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "followed"))
}

@(test)
measuring_and_fonts :: proc(t: ^testing.T) {
	w, h := ui.measure_text("Handgloves")
	n, _ := ui.measure_text("H")
	testing.expect(t, w > n && n > 0 && h > 10)
	big, _ := ui.measure_text("Handgloves", {size = 28})
	testing.expect(t, big > w)
	wrapped_w, wrapped_h := ui.measure_text("Handgloves Handgloves Handgloves", {size = 14, width = 90})
	testing.expect(t, wrapped_w <= 90 && wrapped_h > h)
	families, why := ui.load_font(transmute([]u8)string("not a font"))
	testing.expect(t, families == nil && why != "")
	testing.expect(t, ui.fade_now() > 1.7e12)
}

@(test)
numbers_and_shortcuts_read_as_luaus_do :: proc(t: ^testing.T) {
	cases := []struct {
		n:    f64,
		o:    ui.Number_Options,
		want: string,
	} {
		{1234567, {}, "1,234,567"},
		{-1234.5, {}, "-1,234.50"},
		{1234.5678, {decimals = 1}, "1,234.6"},
		{0.0123, {percent = true, sign = .Always}, "+1.23%"},
		{0, {sign = .Except_Zero}, "0"},
		{1500, {compact = true}, "1.5K"},
		{-2_500_000_000, {compact = true}, "-2.5B"},
		{1234.5, {no_grouping = true}, "1234.50"},
		{-1234.5, {currency = "$"}, "-$1,234.50"},
	}
	for c in cases {
		got := ui.number(c.n, c.o)
		defer delete(got)
		testing.expectf(t, got == c.want, "%v %v: %q, not %q", c.n, c.o, got, c.want)
	}
	keys := ui.shortcut_text("cmd+shift+s")
	defer delete(keys)
	when ODIN_OS == .Darwin {
		testing.expect_value(t, keys, "⇧⌘S")
	} else {
		testing.expect_value(t, keys, "Ctrl+Shift+S")
	}
}

@(test)
markdown_draws_its_blocks_and_follows_its_text :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	reply := ui.state("# Notes\n\nSome **bold** words.")
	ui.mount(h, ui.column({
		ui.markdown_view({reply, ui.w(400), ui.text_size(15)}),
		ui.markdown_view({"```odin\nx := 1\n```", ui.w(400), ui.code_copy(false)}),
		ui.markdown_view({"see https://example.com\nnext", ui.w(400), ui.autolinks(), ui.breaks(), ui.paths(), ui.html_marks()}),
	}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "Notes"))
	testing.expect(t, ui.has_text(h, "Some bold words."))
	testing.expect(t, ui.has_text(h, "x := 1"))
	// No Copy button where it was turned off.
	testing.expect(t, !ui.has_text(h, "Copy"))
	// The text followed: a new block, the rest kept.
	ui.set(reply, "# Notes\n\nSome **bold** words.\n\n- one\n- two")
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "two"))
	testing.expect(t, ui.has_text(h, "Notes"))
}

@(test)
messages_follow_their_locale_and_arguments :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	base, _ := os.temp_directory(context.allocator)
	defer delete(base)
	dir, _ := filepath.join({base, fmt.tprintf("zgx-i18n-test-%p", t)})
	defer delete(dir)
	testing.expect(t, os.make_directory(dir) == nil)
	defer os.remove(dir)
	files := [?][2]string {
		{"en.json", `{"inbox": {"count": "{n, plural, one {# message} other {# messages}}"}, "hi": "Hello {name}"}`},
		{"fr.json", `{"inbox": {"count": "{n, plural, one {# message} other {# messages}}"}, "hi": "Bonjour {name}"}`},
		{"ar.json", `{"hi": "مرحبا {name}"}`},
	}
	for f in files {
		path, _ := filepath.join({dir, f[0]}, context.temp_allocator)
		testing.expect(t, os.write_entire_file(path, transmute([]u8)f[1]) == nil)
	}
	defer for f in files {
		path, _ := filepath.join({dir, f[0]}, context.temp_allocator)
		os.remove(path)
	}
	ok, why := ui.i18n(dir)
	testing.expectf(t, ok, "loaded: %s", why)
	count := ui.state(1)
	name := ui.state("Ada")
	count_msg := ui.t("inbox.count", {"n", count})
	hi := ui.t("hi", {"name", name})
	ui.mount(h, ui.column({
		ui.text({count_msg}),
		ui.text({hi, "!"}),
		ui.input({ui.placeholder_state(ui.t("hi", {"name", "you"}))}),
	}))
	testing.expect(t, ui.has_text(h, "1 message"))
	testing.expect(t, ui.has_text(h, "Hello Ada!"))
	// Its arguments' states followed, its plural chosen again.
	ui.set(count, 3)
	testing.expect(t, ui.has_text(h, "3 messages"))
	// Another locale asked for: its text, the one asked for and shown.
	_, asked := ui.locale_peek()
	testing.expect(t, !asked)
	ui.set_locale("fr")
	testing.expect(t, ui.has_text(h, "Bonjour Ada!"))
	l, l_ok := ui.locale_get()
	testing.expect(t, l_ok && l == "fr")
	shown, shown_ok := ui.locale()
	testing.expect(t, shown_ok && shown == "fr")
	testing.expect_value(t, ui.get(hi), "Bonjour Ada")
	key, key_ok := ui.message_key(count_msg)
	defer delete(key)
	testing.expect(t, key_ok && key == "inbox.count")
	_, plain := ui.message_key(name)
	testing.expect(t, !plain)
	// Each locale it has, and the way the one shown runs.
	testing.expect_value(t, len(ui.locales(context.temp_allocator)), 3)
	testing.expect_value(t, ui.locale_direction(), ui.Locale_Direction.Ltr)
	ui.set_locale("ar")
	testing.expect_value(t, ui.locale_direction(), ui.Locale_Direction.Rtl)
	testing.expect(t, ui.has_text(h, "مرحبا Ada!"))
	// The system's languages again.
	ui.set_locale(nil)
	_, asked = ui.locale_peek()
	testing.expect(t, !asked)
	ui.release_message(hi)
}

@(test)
a_copy_hears_the_ids_its_text_is_in :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.selectable(),
		ui.on_selection_copy(proc(c: ui.Selection_Copy) -> (string, string, bool) {
			if !strings.contains(c.text, "three") || len(c.rows) != 0 {return "", "", false}
			return strings.join(c.leaves, ",", context.temp_allocator), "<i>cited</i>", true
		}),
		ui.text({ui.id("q1"), "one"}),
		ui.text({"two"}),
		ui.div({ui.id("box"), ui.text({"three"})}),
	}))
	copied, html, ok := ui.copy_selection(h, "two")
	testing.expect(t, ok)
	testing.expect_value(t, copied, "q1,,box")
	testing.expect_value(t, html, "<i>cited</i>")
	// A region with no handler copies its own text.
	ui.mount(h, ui.column({ui.selectable(), ui.text({"plain"})}))
	plain, _, plain_ok := ui.copy_selection(h, "plain")
	testing.expect(t, plain_ok && plain == "plain")
}

@(test)
markdown_parses_into_blocks_and_streams :: proc(t: ^testing.T) {
	src := "# Title\n\nSome **bold** and `code` [here](https://e.com).\n\n- one\n- two\n\n> quoted\n\n```odin\nx := 1\n```\n\n| a | b |\n|:-|-:|\n| 1 | 2 |\n\n---"
	blocks := ui.markdown(src, allocator = context.temp_allocator)
	kinds := make([dynamic]ui.Markdown_Block_Kind, context.temp_allocator)
	for b in blocks {append(&kinds, b.kind)}
	testing.expectf(t, len(kinds) == 7 && kinds[0] == .Heading && kinds[1] == .Paragraph && kinds[2] == .Bullets && kinds[3] == .Quote && kinds[4] == .Code && kinds[5] == .Table && kinds[6] == .Rule, "kinds %v", kinds)
	if len(blocks) < 7 {return}
	testing.expect_value(t, blocks[0].level, 1)
	runs := blocks[1].runs
	bold, code, link := false, false, false
	for r in runs {
		bold |= r.bold && r.text == "bold"
		code |= r.code && r.text == "code"
		link |= r.link == "https://e.com" && r.text == "here"
	}
	testing.expectf(t, bold && code && link, "runs %v", runs)
	testing.expect(t, len(blocks[2].items) == 2 && len(blocks[2].items[1]) == 1 && blocks[2].items[1][0].runs[0].text == "two")
	testing.expect(t, len(blocks[3].blocks) == 1 && blocks[3].blocks[0].kind == .Paragraph)
	testing.expect(t, blocks[4].lang == "odin" && strings.has_prefix(blocks[4].text, "x := 1"))
	testing.expect(t, len(blocks[5].head) == 2 && len(blocks[5].rows) == 1 && blocks[5].rows[0][1][0].text == "2")
	testing.expect(t, len(blocks[5].align) == 2 && blocks[5].align[0] == "start" && blocks[5].align[1] == "end")
	// Options: single newlines break lines; a bare URL links.
	linked := ui.markdown("see https://e.com", {autolinks = true}, context.temp_allocator)
	has_link := false
	for r in linked[0].runs {has_link |= r.link == "https://e.com"}
	testing.expect(t, has_link)
	// Streaming: an open marker shows closed, the closer changes nothing.
	p := ui.markdown_parser()
	defer ui.release_markdown_parser(p)
	grown := ui.markdown_parse(p, "A **bo", context.temp_allocator)
	testing.expect(t, len(grown) == 1 && len(grown[0].runs) == 2 && grown[0].runs[1].bold)
	grown = ui.markdown_parse(p, "A **bold** reply.\n\nNext", context.temp_allocator)
	testing.expect(t, len(grown) == 2 && grown[1].runs[0].text == "Next")
}

// A long text landing whole comes back at once, its blocks but the last
// pending, and parses over steps: the block asked for first, then the end
// back.
@(test)
markdown_landing_whole_parses_over_steps :: proc(t: ^testing.T) {
	b := strings.builder_make(context.temp_allocator)
	for i in 1 ..= 200 {
		if i > 1 {strings.write_string(&b, "\n\n")}
		strings.write_string(&b, "Paragraph number ")
		strings.write_int(&b, i)
		strings.write_string(&b, " with a few more words.")
	}
	src := strings.to_string(b)
	p := ui.markdown_parser()
	defer ui.release_markdown_parser(p)
	blocks := ui.markdown_parse_lazy(p, src, allocator = context.temp_allocator)
	testing.expect_value(t, len(blocks), 200)
	if len(blocks) < 200 {return}
	testing.expect_value(t, blocks[0].kind, ui.Markdown_Block_Kind.Pending)
	testing.expect_value(t, blocks[0].hint, "p")
	testing.expect_value(t, blocks[0].lines, 1)
	testing.expect_value(t, blocks[0].from, 1)
	testing.expect_value(t, blocks[199].kind, ui.Markdown_Block_Kind.Paragraph)

	// Block 3 first, with a budget of one block.
	more: bool
	blocks, more = ui.markdown_parse_pending(p, first = 3, budget = 1, allocator = context.temp_allocator)
	testing.expect(t, more)
	testing.expect_value(t, blocks[2].kind, ui.Markdown_Block_Kind.Paragraph)
	testing.expect_value(t, blocks[2].runs[0].text, "Paragraph number 3 with a few more words.")
	testing.expect_value(t, blocks[1].kind, ui.Markdown_Block_Kind.Pending)
	testing.expect_value(t, blocks[198].kind, ui.Markdown_Block_Kind.Pending)
	// Then from the end back.
	blocks, more = ui.markdown_parse_pending(p, budget = 1, allocator = context.temp_allocator)
	testing.expect_value(t, blocks[198].kind, ui.Markdown_Block_Kind.Paragraph)
	testing.expect_value(t, blocks[197].kind, ui.Markdown_Block_Kind.Pending)
	for more {blocks, more = ui.markdown_parse_pending(p, allocator = context.temp_allocator)}
	for blk in blocks {testing.expect_value(t, blk.kind, ui.Markdown_Block_Kind.Paragraph)}

	// A short text parses whole.
	q := ui.markdown_parser()
	defer ui.release_markdown_parser(q)
	short := ui.markdown_parse_lazy(q, "one\n\ntwo", allocator = context.temp_allocator)
	testing.expect(t, len(short) == 2 && short[0].kind == .Paragraph && short[1].kind == .Paragraph)
}

CITE_TYPES := []ui.Clipboard_Type{{"application/x-cite", "q1"}}
CASE_TYPES := []ui.Clipboard_Type{{"application/x-case", "upper"}}

// A copy handler answering with types of the app's own puts them beside
// the text and HTML.
@(test)
a_copy_answers_with_types_of_the_apps_own :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.selectable(),
		ui.on_selection_copy(proc(c: ui.Selection_Copy) -> (ui.Clipboard_Content, bool) {
			return {text = c.text, html = "<q>quoted</q>", types = CITE_TYPES}, true
		}),
		ui.text({ui.id("q1"), "quoted"}),
	}))
	copied, html, ok := ui.copy_selection(h, "quoted")
	testing.expect(t, ok)
	testing.expect_value(t, copied, "quoted")
	testing.expect_value(t, html, "<q>quoted</q>")
	cite, cited := ui.clipboard_read_type("application/x-cite", context.temp_allocator)
	testing.expect(t, cited)
	testing.expect_value(t, cite, "q1")
	// on_copy answers so too (headless drives no editor's copy: mounted).
	ui.mount(h, ui.column({
		ui.selectable(),
		ui.on_copy(proc(text, html: string) -> (ui.Clipboard_Content, bool) {
			return {text = "upper", types = CASE_TYPES}, true
		}),
		ui.text({"lower"}),
	}))
	testing.expect(t, ui.has_text(h, "lower"))
}

// Find in page and the window's text selection, as an app's own Find bar
// and Copy reach them.
@(test)
a_page_finds_its_words_and_selects_its_text :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.selectable(), ui.ref(r), ui.text({"apple pie"}), ui.text({"apple tart"}), ui.text({"plum"})}))
	ui.wait(h, 0)
	testing.expect(t, ui.find_open())
	ui.find_query("apple")
	ui.wait(h, 0)
	status, ok := ui.find_status()
	testing.expect(t, ok && status.open)
	testing.expect_value(t, status.query, "apple")
	testing.expect_value(t, status.count, 2)
	testing.expect_value(t, status.current, 0)
	ui.find_next()
	status, _ = ui.find_status()
	testing.expect_value(t, status.current, 1)
	ui.find_next()
	status, _ = ui.find_status()
	testing.expect_value(t, status.current, 0)
	ui.find_previous()
	status, _ = ui.find_status()
	testing.expect_value(t, status.current, 1)
	ui.find_close()
	status, _ = ui.find_status()
	testing.expect(t, !status.open)
	// Nothing selected, then all of it.
	ui.clear_text_selection()
	_, has := ui.selected_text()
	testing.expect(t, !has)
	testing.expect(t, ui.select_all_text(r))
	text, selected := ui.selected_text()
	testing.expect(t, selected)
	testing.expect(t, strings.contains(text, "apple pie") && strings.contains(text, "plum"))
	html, _ := ui.selected_html()
	testing.expect(t, strings.contains(html, "apple tart"))
	// Find what is selected, as ⌘E does.
	testing.expect(t, ui.find_use_selection())
	ui.clear_text_selection()
	_, has = ui.selected_text()
	testing.expect(t, !has)
	testing.expect(t, !ui.find_use_selection(), "nothing selected")
	// Off: ⌘F is the app's.
	ui.find_enabled(false)
	ui.find_enabled(true)
}

// An input's Copy and Cut, and the boxes its text runs on.
@(test)
an_input_copies_cuts_and_boxes_its_text :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	words := ui.state("one two three")
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({ui.input({ui.ref(r), ui.value(words)})}))
	ui.wait(h, 0)
	testing.expect(t, ui.set_selection(r, 4, 7))
	copied, ok := ui.copy_text(r)
	testing.expect(t, ok)
	testing.expect_value(t, copied, "two")
	testing.expect_value(t, ui.get(words), "one two three")
	cut, _ := ui.cut_text(r)
	testing.expect_value(t, cut, "two")
	ui.wait(h, 0)
	testing.expect_value(t, ui.get(words), "one  three")
	boxes := ui.range_boxes(r, 0, 3)
	testing.expect_value(t, len(boxes), 1)
	if len(boxes) == 1 {
		testing.expect(t, boxes[0][2] > 0 && boxes[0][3] > 0)
		wider := ui.range_boxes(r, 0, 10)
		testing.expect(t, len(wider) == 1 && wider[0][2] > boxes[0][2])
	}
	// A password field gives nothing to copy.
	secret := ui.state("hunter2")
	p := ui.ref()
	defer ui.release_ref(p)
	ui.mount(h, ui.column({ui.input({ui.ref(p), ui.value(secret), ui.secure()})}))
	ui.wait(h, 0)
	testing.expect(t, ui.select_all(p))
	hidden, _ := ui.copy_text(p)
	testing.expect_value(t, hidden, "")
	// Not an input.
	plain := ui.ref()
	defer ui.release_ref(plain)
	ui.mount(h, ui.column({ui.text({ui.ref(plain), "plain"})}))
	_, is_input := ui.copy_text(plain)
	testing.expect(t, !is_input)
	testing.expect(t, ui.range_boxes(plain, 0, 2) == nil)
}

links_asked: [dynamic]string
outer_guard :: proc(url: string) -> bool {
	append(&links_asked, strings.concatenate({"outer ", url}, context.temp_allocator))
	return !strings.contains(url, "blocked")
}
inner_guard :: proc(url: string) -> bool {
	append(&links_asked, strings.concatenate({"inner ", url}, context.temp_allocator))
	return false
}

// A link asks every guard over it before it opens, the nearest first.
@(test)
a_link_asks_the_guards_over_it :: proc(t: ^testing.T) {
	h := ui.headless(400, 300)
	defer ui.destroy(h)
	links_asked = make([dynamic]string, context.temp_allocator)
	ui.mount(h, ui.column({
		ui.on_link_open(outer_guard),
		ui.rich({ui.span({"Open", ui.href("https://example.com/open")})}),
		ui.column({ui.on_link_open(inner_guard), ui.rich({ui.span({"Inner", ui.href("https://example.com/inner")})})}),
	}))
	testing.expect(t, ui.click(h, "Open"))
	testing.expect(t, ui.click(h, "Inner"))
	testing.expect_value(t, len(links_asked), 2)
	if len(links_asked) == 2 {
		testing.expect_value(t, links_asked[0], "outer https://example.com/open")
		testing.expect_value(t, links_asked[1], "inner https://example.com/inner")
	}
}

@(test)
a_selections_look_and_language_follow_states :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	wash := ui.state(0x3b82f640)
	ink := ui.state(-1)
	corner := ui.state(f64(2))
	language := ui.state("zh-TW")
	ui.mount(h, ui.column({
		ui.selectable(),
		ui.selection_color(wash),
		ui.selected_text_color(ink),
		ui.selection_radius(corner),
		ui.lang(language),
		ui.text({"pick me"}),
		ui.text({"and me"}),
	}))
	look, ok := ui.text_look(h, "pick me")
	testing.expect(t, ok && look.lang == "zh-TW" && !look.highlighted)
	testing.expect(t, ui.drag_to(h, "pick me", "and me"))
	look, _ = ui.text_look(h, "pick me")
	testing.expect(t, look.highlighted)
	testing.expect_value(t, look.color, ui.rgba(0x3b82f640))
	testing.expect_value(t, look.text_color, ui.Rgba{})
	testing.expect_value(t, look.radius, 2)
	ui.set(wash, 0xfde68aff)
	ui.set(ink, 0x18181bff)
	ui.set(corner, 0)
	ui.set(language, "ja")
	look, _ = ui.text_look(h, "pick me")
	testing.expect_value(t, look.color, ui.rgba(0xfde68aff))
	testing.expect_value(t, look.text_color, ui.rgba(0x18181bff))
	testing.expect_value(t, look.radius, 0)
	testing.expect_value(t, look.lang, "ja")
}
