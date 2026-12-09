// The text area: rich text and spans, selection, fonts and measuring.
package zgx_test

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
	ui.mount(h, ui.column({
		ui.selectable(),
		ui.selection_color(ui.rgba(0x3b82f640)),
		ui.selected_text_color(.Text_Primary),
		ui.selection_radius(3),
		ui.row_text(row_name, &rows),
		ui.text({"pick me"}),
		ui.column({ui.selectable(false), ui.selection_color(.Accent), ui.text({"not me"})}),
		ui.list({count = 2, height = 20, offset = ui.scroll(0), row = named_row, data = &rows}, {ui.h(100), ui.row_text(row_name, &rows)}),
	}))
	testing.expect(t, ui.has_text(h, "pick me") && ui.has_text(h, "not me"))
	testing.expect(t, ui.has_text(h, "two"))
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
