// Styles by value kind: numbers, lengths and flags (styles.txt).
package zgx_test

import "core:testing"
import ui "lib:zgx"

@(test)
logical_spacing_and_letter_spacing_move_what_they_style :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	padded, margined, inset, spaced, tight := ui.ref(), ui.ref(), ui.ref(), ui.ref(), ui.ref()
	defer for r in ([]ui.Ref{padded, margined, inset, spaced, tight}) {ui.release_ref(r)}
	ui.mount(h, ui.column({
		ui.w(400),
		// Padding and margin at the start (left, left to right).
		ui.row({ui.ps(30), ui.div({ui.ref(padded), ui.w(10), ui.h(10)})}),
		ui.row({ui.div({ui.ref(margined), ui.ms(40), ui.w(10), ui.h(10)})}),
		ui.div({ui.relative(), ui.h(20), ui.div({ui.ref(inset), ui.absolute(), ui.inset_start(50), ui.w(10), ui.h(10)})}),
		ui.row({ui.text({ui.ref(spaced), ui.letter_spacing(4), "spacing"})}),
		ui.row({ui.text({ui.ref(tight), "spacing"})}),
	}))
	ui.wait(h, 0)
	b, ok := ui.bounds(padded)
	testing.expect(t, ok && b[0] >= 29.5 && b[0] <= 30.5)
	b, ok = ui.bounds(margined)
	testing.expect(t, ok && b[0] >= 39.5 && b[0] <= 40.5)
	b, ok = ui.bounds(inset)
	testing.expect(t, ok && b[0] >= 49.5 && b[0] <= 50.5)
	wide, _ := ui.bounds(spaced)
	narrow, _ := ui.bounds(tight)
	testing.expectf(t, wide[2] > narrow[2] + 20, "spaced %v, tight %v", wide, narrow)
}

@(test)
paint_filter_and_transform_styles_build :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({
		ui.div({
			ui.ref(r),
			ui.w(40), ui.h(40),
			ui.rounded_tl(4), ui.rounded_tr(.SM), ui.rounded_br(6), ui.rounded_bl(2),
			ui.outline(1), ui.outline_offset(2), ui.border(1), ui.border_over(),
			ui.brightness(1.1), ui.contrast(0.9), ui.saturate(1.2), ui.hue_rotate(30), ui.sepia(0.1),
			ui.invert(0), ui.blur(2), ui.backdrop_blur(4), ui.tint(ui.rgb(0xff0000)),
			ui.x(5), ui.y(5), ui.scale(1.1), ui.scale_x(1), ui.scale_y(1), ui.rotate(10),
			ui.skew(1), ui.skew_x(1), ui.skew_y(1), ui.rotate_x(5), ui.rotate_y(5), ui.perspective(400),
			ui.zoom(1), ui.zoom_fixed(), ui.clip_feather(2), ui.snap(), ui.fade_overflow(),
			ui.sticky_top(0), ui.pe(4), ui.me(4), ui.inset_end(0),
		}),
		ui.row({ui.flex_wrap(), ui.wrap_reverse(), ui.text({"wrapped"})}),
		ui.grid({ui.div({ui.col_start(2), ui.row_start(1), ui.col_span(2), ui.row_span(1), ui.text({"cell"})}), ui.div({ui.col_span_full(), ui.row_span_full()})}),
		ui.text({ui.lines(1), ui.tabular(), ui.underline(), ui.underline_offset(2), "12 345 678"}),
	}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "wrapped") && ui.has_text(h, "cell"))
	// The ref's blur, the other of `blur`'s group, still lets focus go.
	ui.blur(r)
	b, ok := ui.bounds(r)
	testing.expect(t, ok && b[2] > 0)
}
