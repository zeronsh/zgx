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

@(test)
grid_tracks_areas_and_lines_place_cells :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	spanned, plain, named, lined, counted := ui.ref(), ui.ref(), ui.ref(), ui.ref(), ui.ref()
	defer for r in ([]ui.Ref{spanned, plain, named, lined, counted}) {ui.release_ref(r)}
	ui.mount(h, ui.column({
		ui.w(400),
		// Four 100-point columns: a cell spanning two is twice as wide.
		ui.grid({ui.cols("100 100 100 100"), ui.div({ui.ref(spanned), ui.col_span(2), ui.h(10)}), ui.div({ui.ref(plain), ui.h(10)})}),
		// Named areas: "side" is the right column.
		ui.grid({ui.cols("1fr 1fr"), ui.areas("'main side'"), ui.div({ui.ref(named), ui.area("side"), ui.h(10)})}),
		// Lines: from the third line.
		ui.grid({ui.cols("100 100 100 100"), ui.div({ui.ref(lined), ui.grid_column("3 / 5"), ui.h(10)})}),
		// A count of equal columns.
		ui.grid({ui.cols(4), ui.flow("row"), ui.div({ui.ref(counted), ui.h(10)})}),
	}))
	ui.wait(h, 0)
	s, _ := ui.bounds(spanned)
	p, _ := ui.bounds(plain)
	testing.expectf(t, s[2] >= 199 && p[2] >= 99 && p[2] <= 101 && p[0] >= s[0] + 199, "spanned %v, plain %v", s, p)
	n, _ := ui.bounds(named)
	testing.expectf(t, n[0] >= 199, "named %v", n)
	l, _ := ui.bounds(lined)
	testing.expectf(t, l[0] >= 199 && l[2] >= 199, "lined %v", l)
	c, _ := ui.bounds(counted)
	testing.expectf(t, c[2] >= 99 && c[2] <= 101, "counted %v", c)
}

@(test)
text_styles_reach_layout_and_build :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ltr, rtl, centred := ui.ref(), ui.ref(), ui.ref()
	defer for r in ([]ui.Ref{ltr, rtl, centred}) {ui.release_ref(r)}
	ui.mount(h, ui.column({
		ui.w(400),
		// Start padding: the left, or right to left the right.
		ui.row({ui.w(400), ui.ps(30), ui.div({ui.ref(ltr), ui.w(10), ui.h(10)})}),
		ui.row({ui.w(400), ui.dir("rtl"), ui.ps(30), ui.div({ui.ref(rtl), ui.w(10), ui.h(10)})}),
		ui.text({ui.ref(centred), ui.w(400), ui.align("center"), "mid"}),
		ui.div({
			ui.w(20), ui.h(20), ui.cursor("pointer"), ui.blend("multiply"), ui.border(1), ui.border_style("dashed"),
			ui.corner_curve("continuous"), ui.geometry("circle"), ui.bg_image("missing.png"), ui.bg_fit("cover"),
			ui.fit("contain"), ui.image_rendering("pixelated"), ui.decode("async"),
		}),
		ui.div({ui.display("contents"), ui.text({"inside contents"})}),
		ui.text({ui.font_features("tnum"), ui.lang("en"), "12 345"}),
	}))
	ui.wait(h, 0)
	a, _ := ui.bounds(ltr)
	b, _ := ui.bounds(rtl)
	testing.expectf(t, a[0] >= 29 && a[0] <= 31, "ltr %v", a)
	testing.expectf(t, b[0] >= 359 && b[0] <= 361, "rtl %v", b)
	testing.expect(t, ui.has_text(h, "inside contents"))
}

@(test)
pair_and_four_sided_styles_reach_the_element :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	inner, plain_inner := ui.ref(), ui.ref()
	defer ui.release_ref(inner)
	defer ui.release_ref(plain_inner)
	ui.mount(h, ui.column({
		// A left border 20 wide takes its room, as `border` does.
		ui.row({ui.border_sides(0, 0, 0, 20), ui.div({ui.ref(inner), ui.w(10), ui.h(10)})}),
		ui.row({ui.border(0), ui.div({ui.ref(plain_inner), ui.w(10), ui.h(10)})}),
		ui.div({
			ui.w(40), ui.h(40), ui.border(1), ui.border_dash(4, 2), ui.corners(1, 2, 3, 4),
			ui.clip_inset(1, 2, 3, 4), ui.overflow(.Hidden), ui.fade(4, 8), ui.fade_x(2, 2), ui.fade_sides(1, 0, 1, 0),
			ui.text({"faded"}),
		}),
	}))
	ui.wait(h, 0)
	a, _ := ui.bounds(inner)
	b, _ := ui.bounds(plain_inner)
	testing.expectf(t, a[0] >= b[0] + 19, "bordered %v, plain %v", a, b)
	testing.expect(t, ui.has_text(h, "faded"))
}

@(test)
sizes_rows_and_outline_styles_reach_the_element :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	sized, square, first, second := ui.ref(), ui.ref(), ui.ref(), ui.ref()
	defer for r in ([]ui.Ref{sized, square, first, second}) {ui.release_ref(r)}
	ui.mount(h, ui.column({
		// Width and height at once, or one number for both.
		ui.row({ui.div({ui.ref(sized), ui.size(40, 24)}), ui.div({ui.ref(square), ui.size(30)})}),
		// Row tracks as text: the second row starts 20 down.
		ui.grid({ui.cols(1), ui.rows("20 30"), ui.div({ui.ref(first), ui.h(5)}), ui.div({ui.ref(second), ui.h(5)})}),
		ui.grid({ui.cols(2), ui.rows(2), ui.text({"counted rows"})}),
		ui.div({
			ui.w(40), ui.h(40), ui.outline(2), ui.outline_style("dotted"), ui.outline_dash(4, 2),
			ui.origin(0, 0), ui.scale(1.5), ui.object_position(0.5, 0), ui.slice(1, 2, 3, 4),
			ui.text({"outlined"}),
		}),
	}))
	ui.wait(h, 0)
	s, _ := ui.bounds(sized)
	testing.expectf(t, s[2] >= 39.5 && s[2] <= 40.5 && s[3] >= 23.5 && s[3] <= 24.5, "sized %v", s)
	q, _ := ui.bounds(square)
	testing.expectf(t, q[2] >= 29.5 && q[2] <= 30.5 && q[3] >= 29.5 && q[3] <= 30.5, "square %v", q)
	r, _ := ui.bounds(second)
	f, _ := ui.bounds(first)
	testing.expectf(t, r[1] >= f[1] + 19.5 && r[1] <= f[1] + 20.5, "second row %v, first %v", r, f)
	testing.expect(t, ui.has_text(h, "counted rows"))
	testing.expect(t, ui.has_text(h, "outlined"))
}

@(test)
gradients_and_shadows_build_from_their_values :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	r := ui.ref()
	defer ui.release_ref(r)
	glow := ui.Shadow{y = 2, blur = 8, color = ui.rgba(0x00000060)}
	ui.mount(h, ui.column({
		ui.div({
			ui.ref(r), ui.w(40), ui.h(40),
			ui.gradient(90, {0, ui.rgb(0xff0000)}, {0.5, ui.rgb(0x00ff00)}, {1, ui.rgb(0x0000ff)}),
			ui.shadow(glow, {x = 1, color = ui.rgb(0xffffff)}),
			ui.inset_shadow(glow),
			ui.drop_shadow(glow),
		}),
		ui.div({ui.shadow(.LG), ui.text({"tokens still"})}),
	}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "tokens still"))
	b, ok := ui.bounds(r)
	testing.expect(t, ok && b[2] >= 39.5 && b[2] <= 40.5)
}

@(test)
text_and_mask_gradients_radials_and_text_shadows_build :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	r := ui.ref()
	defer ui.release_ref(r)
	stops := []ui.Gradient_Stop{{0, ui.rgb(0xffffff)}, {1, ui.rgba(0xffffff00)}}
	glow := ui.Radial_Gradient{cx = 0.5, cy = 0, radius = 0.8, stops = stops}
	ui.mount(h, ui.column({
		// `radial` the style, beside `radial` the brush (media's group).
		ui.div({ui.ref(r), ui.w(40), ui.h(40), ui.radial(glow), ui.mask_radial(glow), ui.mask_gradient(180, ..stops)}),
		ui.text({ui.text_shadow({x = 1, y = 1, blur = 2, color = ui.rgba(0x00000080)}), "shadowed"}),
		ui.text({ui.text_gradient(90, ..stops), "linear"}),
		ui.text({ui.text_radial(glow), "radial"}),
	}))
	ui.wait(h, 0)
	b, ok := ui.bounds(r)
	testing.expect(t, ok && b[2] >= 39.5 && b[2] <= 40.5)
	for s in ([]string{"shadowed", "linear", "radial"}) {testing.expectf(t, ui.has_text(h, s), "shows %s", s)}
}

@(test)
clip_paths_take_the_pointer_only_inside_their_shape :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	clicks: [11]int
	count :: proc(n: ^int) {n^ += 1}
	ui.mount(h, ui.column({
		// The middle of the box, inside its circle (the nearest side's).
		ui.div({ui.w(80), ui.h(40), ui.clip_path(ui.Clip_Circle{}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[0]), "inside"}),
		}),
		// A small circle at the top left, away from it.
		ui.div({ui.w(80), ui.h(40), ui.clip_path(ui.Clip_Circle{radius = 4, x = 2, y = ui.pct(0)}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[1]), "outside"}),
		}),
		// An ellipse across the box but for 2 points down: the middle out.
		ui.div({ui.w(80), ui.h(40), ui.clip_path(ui.Clip_Ellipse{ry = 2, y = 4}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[2]), "flat"}),
		}),
		// A triangle, its apex at the top's middle: the middle in.
		ui.div({ui.w(80), ui.h(40),
			ui.clip_path(ui.Clip_Polygon{points = {{x = ui.pct(50)}, {x = ui.pct(100), y = ui.pct(100)}, {y = 40}}}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[3]), "wedge"}),
		}),
		// The same triangle twice over, even-odd: the middle out.
		ui.div({ui.w(80), ui.h(40),
			ui.clip_path(ui.Clip_Polygon{
				points = {{x = 40}, {x = 80, y = 40}, {y = 40}, {x = 40}, {x = 80, y = 40}, {y = 40}},
				even_odd = true,
			}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[4]), "twice"}),
		}),
		// Paths: a funnel down to the bottom's middle holds the middle, a
		// lid along the top doesn't.
		ui.div({ui.w(80), ui.h(40), ui.clip_path(ui.Clip_Path{d = "M0 0 H80 L40 40 Z"}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[5]), "funnel"}),
		}),
		ui.div({ui.w(80), ui.h(40), ui.clip_path(ui.Clip_Path{d = "M0 0 h80 v10 h-80 z"}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[6]), "lid"}),
		}),
		// Insets: rounded 10 in holds the middle; one closed to its top
		// 5 points doesn't.
		ui.div({ui.w(80), ui.h(40), ui.clip_path(ui.Clip_Inset{sides = {10, 10, 10, 10}, radii = {4, 4, 4, 4}}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[7]), "framed"}),
		}),
		ui.div({ui.w(80), ui.h(40), ui.clip_path(ui.Clip_Inset{sides = {0, 0, ui.pct(87.5), 0}}),
			ui.button({ui.w(80), ui.h(40), ui.on_click(count, &clicks[8]), "shut"}),
		}),
		// A circle 45 round about the content box's corner, 30 points of
		// padding in, holds the button's middle (28 from it); about the
		// border box's corner it doesn't (71).
		ui.div({ui.w(100), ui.h(100), ui.p(30),
			ui.clip_path(ui.Clip_Circle{radius = 45, x = 0, y = 0, box = .Content_Box}),
			ui.button({ui.w(40), ui.h(40), ui.on_click(count, &clicks[9]), "in"}),
		}),
		ui.div({ui.w(100), ui.h(100), ui.p(30),
			ui.clip_path(ui.Clip_Circle{radius = 45, x = 0, y = 0}),
			ui.button({ui.w(40), ui.h(40), ui.on_click(count, &clicks[10]), "out"}),
		}),
	}))
	ui.wait(h, 0)
	testing.expect(t, ui.click(h, "inside"))
	ui.click(h, "outside")
	ui.click(h, "flat")
	testing.expect(t, ui.click(h, "wedge"))
	ui.click(h, "twice")
	testing.expect(t, ui.click(h, "funnel"))
	ui.click(h, "lid")
	testing.expect(t, ui.click(h, "framed"))
	ui.click(h, "shut")
	testing.expect(t, ui.click(h, "in"))
	ui.click(h, "out")
	ui.wait(h, 0)
	testing.expect_value(t, clicks, [11]int{1, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0})
}
