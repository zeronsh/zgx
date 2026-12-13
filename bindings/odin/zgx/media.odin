// Pictures and painting: `ui.image`, `ui.svg`, `ui.canvas` and paths,
// gradients, bitmaps, shaders and glass.
//
//	photo := ui.image({ui.src("photo.png"), ui.label("The bay"), ui.w(240), ui.fallback(initials)})
//	icon := ui.svg({ui.src("icons/save.svg"), ui.tint(.Accent)})
//	chart := ui.canvas({ui.h(120), ui.w_full(), ui.draw(draw_chart, &prices)})
//
//	draw_chart :: proc(prices: ^Prices, c: ui.Canvas, w, h: f32) {
//		ui.canvas_rect(c, 0, 0, w, h, ui.Color_Token.Surface, 8)
//		line := ui.path()
//		defer ui.release_path(line)
//		…
//		ui.canvas_stroke(c, line, ui.rgb(0x3b82f6), 2)
//	}
//
// A bitmap, a shader and a layer shader are handles: the app's until it
// releases them, every element showing one keeping its own hold, so one
// may be released as soon as the elements taking it are written. A path
// and a brush are the app's alone, drawn by copy.
//
// This area's numbers are `generated_media.odin`'s, its C functions
// `crates/zgx-c/src/media.rs`'s (declared in foreign.odin, whose
// `foreign import` is its file's alone), its
// views `zgx_script::native::areas::media`'s; what it still lacks of Luau's
// API is `bindings/odin/parity/media.txt`'s.
package zgx

import "base:runtime"
import "core:strings"

// Pixels in zgx: `ui.bitmap`'s white with alpha (a mask), a decoded
// picture file, or straight RGBA.
Bitmap :: distinct rawptr
// A WGSL fill (`ui.shader`), for `ui.bg_shader`.
Shader :: distinct rawptr
// A WGSL layer function (`ui.layer_shader(source)`), for `ui.layer_shader(s)`.
Layer_Shader :: distinct rawptr
// A path (`ui.path()`), built by `path_*` until first drawn.
Path :: distinct rawptr
// A gradient (`ui.linear`, `ui.radial`, `ui.conic`) a canvas paints with.
Brush :: distinct rawptr
// The drawing a canvas's draw proc records into, during the call.
Canvas :: distinct rawptr
// What a canvas paints with: a colour, a theme's colour, or a gradient.
Paint :: union {
	Rgba,
	Color_Token,
	Token,
	Brush,
}

@(private)
Raw_Paint :: struct {
	tag:   u32,
	word:  u32,
	brush: rawptr,
}
@(private)
Raw_Stroke :: struct {
	width:       f32,
	cap:         u32,
	join:        u32,
	draw:        u32,
	dash:        [^]f32,
	dash_len:    uint,
	dash_offset: f32,
	draw_from:   f32,
	draw_to:     f32,
}
@(private)
Raw_Text_Style :: struct {
	size, weight, line_height, letter_spacing, width: f32,
	align, baseline, flags:                          u32,
	font:                                            [^]u8,
	font_len:                                        uint,
	color:                                           Raw_Paint,
	transform:                                       ^[6]f32,
}
@(private)
Raw_Render :: struct {
	width, height, scale, x, y: f32,
	format, quality:            u32,
	background:                 Raw_Paint,
}
@(private)
Raw_Alpha :: #type proc "c" (data, user: rawptr, x, y: u32) -> f32
@(private)
Raw_Draw :: #type proc "c" (data, user: rawptr, drawing: rawptr, w, h: f32)

@(private)
raw_paint :: proc(p: Paint) -> Raw_Paint {
	switch v in p {
	case Rgba:
		return {tag = u32(TAG_COLOR), word = v.rgba}
	case Color_Token:
		return {tag = u32(TAG_TOKEN), word = u32(v)}
	case Token:
		return {tag = u32(TAG_TOKEN), word = v.id}
	case Brush:
		return {brush = rawptr(v)}
	}
	return {tag = u32(TAG_COLOR), word = 0x000000ff}
}
// Two `f32`s in one word, the first low.
@(private)
pack :: #force_inline proc(a, b: f32) -> u64 {return u64(transmute(u32)a) | u64(transmute(u32)b) << 32}
@(private)
handle_prop :: #force_inline proc(prop: u16, h: rawptr) -> Prop {return {prop = prop, a = u64(uintptr(h))}}

// Why a call failed, cloned into the temporary allocator.
@(private)
keep_why :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	(cast(^string)data)^ = strings.clone(string(at[:len]), context.temp_allocator)
}

// Images.

// A picture (`ui.src`: a file, a bitmap, a text state of a path, or a proc
// returning a bitmap), fitted to its box (`ui.fit`), named by `ui.label`.
// A file's pixels are decoded as it is drawn. Remote pictures: fetch the
// bytes and give `ui.decode_image`'s bitmap.
image :: proc(args: []Arg) -> Node {return node(KIND_IMAGE, args)}

@(private)
call_bitmap :: proc "c" (data, _: rawptr) -> rawptr {
	context = handler_context
	return rawptr((cast(proc() -> Bitmap)data)())
}
src_path :: proc(path: string) -> Prop {return Prop(string_prop(EXTRA_SRC, path))}
src_state :: proc(path: Str) -> Prop {return {prop = EXTRA_SRC, tag = TAG_STATE_STR, a = u64(uintptr(path))}}
src_bitmap :: proc(b: Bitmap) -> Prop {return handle_prop(EXTRA_SRC, rawptr(b))}
// Read again as the states it reads change; the bitmap it returns is lent.
src_fn :: proc(f: proc() -> Bitmap) -> Prop {
	return {prop = EXTRA_SRC, tag = TAG_FN, a = u64(uintptr(rawptr(call_bitmap))), b = u64(uintptr(rawptr(f)))}
}
// What an image or an SVG shows.
src :: proc {
	src_path,
	src_state,
	src_bitmap,
	src_fn,
}
// What shows in an image's place while its picture can't be (a file gone or
// not a picture): made as it shows.
fallback :: proc(build: proc() -> Node) -> Prop {
	return {prop = EXTRA_FALLBACK, tag = TAG_FN, a = u64(uintptr(rawptr(call_branch))), b = u64(uintptr(rawptr(build)))}
}
@(private)
call_size :: proc "c" (data, _: rawptr, w, h: f32) {
	context = handler_context
	(cast(proc(w, h: f32))data)(w, h)
}
@(private)
call_size_with :: proc "c" (data, user: rawptr, w, h: f32) {
	context = handler_context
	(cast(proc(_: rawptr, w, h: f32))data)(user, w, h)
}
on_load_plain :: proc(handler: proc(w, h: f32)) -> Prop {
	return {prop = EXTRA_ON_LOAD, tag = TAG_FN, a = u64(uintptr(rawptr(call_size))), b = u64(uintptr(rawptr(handler)))}
}
on_load_typed :: proc(handler: proc(data: ^$T, w, h: f32), data: ^T) -> Prop {
	return {prop = EXTRA_ON_LOAD, tag = TAG_FN, a = u64(uintptr(rawptr(call_size_with))), b = u64(uintptr(rawptr(handler))), c = u64(uintptr(data))}
}
// An image's picture size in pixels, once known: once each `src`, after
// the frame showing it.
on_load :: proc {
	on_load_plain,
	on_load_typed,
}
on_error_plain :: proc(handler: proc(why: string)) -> Prop {
	return {prop = EXTRA_ON_ERROR, tag = TAG_FN, a = u64(uintptr(rawptr(call_submit))), b = u64(uintptr(rawptr(handler)))}
}
on_error_typed :: proc(handler: proc(data: ^$T, why: string), data: ^T) -> Prop {
	return {prop = EXTRA_ON_ERROR, tag = TAG_FN, a = u64(uintptr(rawptr(call_submit_with))), b = u64(uintptr(rawptr(handler))), c = u64(uintptr(data))}
}
// Why an image's picture can't be shown (a file gone or not a picture):
// once each `src`. Without it, zgx prints it.
on_error :: proc {
	on_error_plain,
	on_error_typed,
}
// The picture dithered in dots `dot` points square.
dither :: proc(dot: f32) -> Prop {return area_num(EXTRA_DITHER, dot)}
// The picture drawn as characters in font pixels `pixel` points square,
// revealed by its shader parameters (`ui.shader_param`).
characters :: proc(pixel: f32) -> Prop {return area_num(EXTRA_CHARACTERS, pixel)}
// A picture's or an SVG's painting mapped about its centre by `{a, b, c, d,
// e, f}` (x' = a x + c y + e), its layout as it was.
transformation :: proc(m: [6]f32) -> Prop {
	return {prop = EXTRA_TRANSFORM, a = pack(m[0], m[1]), b = pack(m[2], m[3]), c = pack(m[4], m[5])}
}
// An animated picture (a GIF's, an animated WebP's, a file's or
// `ui.decode_image`'s) playing while `s` is true; without it, one plays.
playing :: proc(s: Bool) -> Prop {return {prop = EXTRA_PLAYING, tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}

// The size in pixels of the picture file at `path`, from its header.
image_size :: proc(path: string) -> (w, h: f32, ok: bool) {
	out: [2]f32
	ok = zgx_image_size(raw_data(path), uint(len(path)), &out[0], nil, nil, nil)
	return out[0], out[1], ok
}

// Bitmaps.

@(private)
call_alpha :: proc "c" (data, _: rawptr, x, y: u32) -> f32 {
	context = handler_context
	return (cast(proc(x, y: int) -> f32)data)(int(x), int(y))
}
// White pixels `w` by `h` (1 to 4096 each) with the alpha `alpha` gives
// each (0 to 1): a mask's. Nil for a size out of range.
bitmap :: proc(w, h: int, alpha: proc(x, y: int) -> f32) -> Bitmap {
	return Bitmap(zgx_bitmap_alpha(u32(w), u32(h), call_alpha, rawptr(alpha), nil))
}
// `w` by `h` pixels of straight RGBA (`w * h * 4` bytes, copied).
bitmap_rgba :: proc(w, h: int, pixels: []u8) -> Bitmap {
	return Bitmap(zgx_bitmap_rgba(u32(w), u32(h), raw_data(pixels), uint(len(pixels))))
}
// A picture file's bitmap from its bytes (a PNG, JPEG, GIF or WebP a server
// handed over), decoded on the calling thread: any, so a worker decodes and
// posts it. Nil, and why, if it isn't one.
decode_image :: proc(bytes: []u8) -> (b: Bitmap, why: string) {
	b = Bitmap(zgx_decode_image(raw_data(bytes), uint(len(bytes)), keep_why, &why, nil))
	return
}
// A bitmap's size in pixels.
bitmap_size :: proc(b: Bitmap) -> (w, h: int) {
	out: [2]u32
	zgx_bitmap_size(rawptr(b), &out[0])
	return int(out[0]), int(out[1])
}
// Lets go of the app's hold; what shows it keeps its own.
// Its straight RGBA, four bytes a pixel, row by row: the caller's.
bitmap_pixels :: proc(b: Bitmap, allocator := context.allocator) -> []u8 {
	w, h := bitmap_size(b)
	out := make([]u8, w * h * 4, allocator)
	zgx_bitmap_pixels(rawptr(b), raw_data(out), uint(len(out)))
	return out
}
release_bitmap :: proc(b: Bitmap) {zgx_bitmap_release(rawptr(b))}

// SVGs.

// An SVG, a file (`ui.src`) or its markup (`ui.svg_code`), drawn at the
// size it's given (24 points square if none).
svg :: proc(args: []Arg) -> Node {return node(KIND_SVG, args)}
// An SVG's markup.
svg_code :: proc(markup: string) -> Prop {return Prop(string_prop(EXTRA_CODE, markup))}
tint_rgba :: proc(c: Rgba) -> Prop {return {prop = EXTRA_TINT, tag = TAG_COLOR, word = c.rgba}}
tint_color :: proc(t: Color_Token) -> Prop {return {prop = EXTRA_TINT, tag = TAG_TOKEN, word = u32(t)}}
tint_token :: proc(t: Token) -> Prop {return {prop = EXTRA_TINT, tag = TAG_TOKEN, word = t.id}}
tint_state :: proc(s: Int) -> Prop {return {prop = EXTRA_TINT, tag = TAG_STATE_INT, a = u64(uintptr(s))}}
// An SVG painted in one colour (or a glass taking one on): an `Int`
// state's (`0xRRGGBBAA`, below 0 none) is followed.
tint :: proc {
	tint_rgba,
	tint_color,
	tint_token,
	tint_state,
}
// An SVG painted in its text's colour (CSS's `currentColor`).
tint_current :: proc() -> Prop {return {prop = EXTRA_TINT, tag = TAG_BOOL, word = 1}}

// Canvases.

// What its draw proc (`ui.draw`) records, again as its size or the states
// the proc read change; equal drawings keep their pixels.
canvas :: proc(args: []Arg) -> Node {return node(KIND_CANVAS, args)}

@(private)
call_draw :: proc "c" (data, _: rawptr, drawing: rawptr, w, h: f32) {
	context = handler_context
	(cast(proc(c: Canvas, w, h: f32))data)(Canvas(drawing), w, h)
}
@(private)
call_draw_with :: proc "c" (data, user: rawptr, drawing: rawptr, w, h: f32) {
	context = handler_context
	(cast(proc(_: rawptr, c: Canvas, w, h: f32))data)(user, Canvas(drawing), w, h)
}
draw_plain :: proc(f: proc(c: Canvas, w, h: f32)) -> Prop {
	return {prop = EXTRA_DRAW, tag = TAG_FN, a = u64(uintptr(rawptr(call_draw))), b = u64(uintptr(rawptr(f)))}
}
draw_typed :: proc(f: proc(data: ^$T, c: Canvas, w, h: f32), data: ^T) -> Prop {
	return {prop = EXTRA_DRAW, tag = TAG_FN, a = u64(uintptr(rawptr(call_draw_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}
// A canvas's drawing, `w` by `h` points.
draw :: proc {
	draw_plain,
	draw_typed,
}

@(private)
call_canvas_view :: proc "c" (data, _: rawptr, out: ^[3]f32) {
	context = handler_context
	out^ = (cast(proc() -> [3]f32)data)()
}
// The drawing's pan and zoom, `{x, y, zoom}`: drawn `zoom` times its size,
// then moved by `x`, `y`. Followed with no draw: a pan places what it drew.
canvas_view :: proc(f: proc() -> [3]f32) -> Prop {
	return {prop = EXTRA_VIEW, tag = TAG_FN, a = u64(uintptr(rawptr(call_canvas_view))), b = u64(uintptr(rawptr(f)))}
}
// A grid under the drawing, following `ui.canvas_view`: a mark every `step`
// points (doubled while closer than `min_step`), a dot `mark` wide, or
// lines.
bg_grid :: proc(color: Paint, step: f32 = 16, min_step: f32 = 0, mark: f32 = 1, lines := false) -> Prop {
	p := raw_paint(color)
	return {prop = EXTRA_GRID, tag = u8(p.tag), word = p.word, a = pack(step, min_step), b = pack(mark, 1 if lines else 0)}
}

@(private)
call_item_draw :: proc "c" (data, user: rawptr, drawing: rawptr, key, index: u64, w, h: f32) {
	context = handler_context
	(cast(proc(c: Canvas, item: Row, w, h: f32))data)(Canvas(drawing), {index = int(index), key = key, data = user}, w, h)
}
// Items drawn after the canvas's draw proc, each by `draw_item` from the
// item alone (it reads no state): `count` of them, each keyed by `key`
// (its place if nil). An item's drawing is kept while its key is: give an
// item that changes a new key, and a drag draws only what it moves.
each_item :: proc(count: union {
		int,
		Int,
	}, draw_item: proc(c: Canvas, item: Row, w, h: f32), key: proc(r: Row) -> u64 = nil, data: rawptr = nil) -> Group {
	b := builder()
	start := u32(len(b.staged))
	switch c in count {
	case int:
		append(&b.staged, Raw_Prop{prop = EXTRA_ITEM_COUNT, tag = TAG_NUM, a = transmute(u64)f64(c)})
	case Int:
		append(&b.staged, Raw_Prop{prop = EXTRA_ITEM_COUNT, tag = TAG_STATE_INT, a = u64(uintptr(c))})
	}
	append(&b.staged, Raw_Prop{prop = EXTRA_DRAW_ITEM, tag = TAG_FN, a = u64(uintptr(rawptr(call_item_draw))), b = u64(uintptr(rawptr(draw_item))), c = u64(uintptr(data))})
	if key != nil {
		append(&b.staged, Raw_Prop{prop = EXTRA_ITEM_KEYS, tag = TAG_FN, a = u64(uintptr(rawptr(call_keys))), b = u64(uintptr(rawptr(key))), c = u64(uintptr(data))})
	}
	return {start, u32(len(b.staged)) - start}
}

// Paths.

// A new path, the app's until `release_path`: built by `path_*` until first
// drawn, then kept as it is (drawn again as often as wanted).
path :: proc() -> Path {return Path(zgx_path_new())}
release_path :: proc(p: Path) {zgx_path_release(rawptr(p))}
path_move :: proc(p: Path, x, y: f32) {zgx_path_move(rawptr(p), x, y)}
path_line :: proc(p: Path, x, y: f32) {zgx_path_line(rawptr(p), x, y)}
path_quad :: proc(p: Path, cx, cy, x, y: f32) {zgx_path_quad(rawptr(p), cx, cy, x, y)}
path_cubic :: proc(p: Path, ax, ay, bx, by, x, y: f32) {zgx_path_cubic(rawptr(p), ax, ay, bx, by, x, y)}
// An arc round (`cx`, `cy`), angles in degrees clockwise from +x.
path_arc :: proc(p: Path, cx, cy, r, start, sweep: f32) {zgx_path_arc(rawptr(p), cx, cy, r, start, sweep)}
// A rectangle, its corners rounded by `r`, as a closed subpath.
path_rect :: proc(p: Path, x, y, w, h: f32, r: f32 = 0) {zgx_path_rect(rawptr(p), x, y, w, h, r)}
path_ellipse :: proc(p: Path, x, y, w, h: f32) {zgx_path_ellipse(rawptr(p), x, y, w, h)}
path_close :: proc(p: Path) {zgx_path_close(rawptr(p))}
// `other`'s segments after these (`other` is built, as drawing builds it).
path_append :: proc(p, other: Path) {zgx_path_append(rawptr(p), rawptr(other))}
// Every point, those added before too, mapped by `m` (x' = a x + c y + e,
// y' = b x + d y + f) as it's built, after any transform already given.
path_transform :: proc(p: Path, m: [6]f32) {
	m := m
	zgx_path_transform(rawptr(p), &m)
}

// Gradients, the app's until `release_brush`: colours spread evenly.

// `offsets` (each brush's) place the colours, 0 to 1 in order, one a
// colour: nil spreads them evenly.
linear :: proc(x1, y1, x2, y2: f32, colors: []Rgba, offsets: []f32 = nil) -> Brush {
	return brush_at(zgx_brush_linear(x1, y1, x2, y2, cast([^]u32)raw_data(colors), uint(len(colors))), offsets)
}
@(private)
brush_at :: proc(b: rawptr, offsets: []f32) -> Brush {
	if b != nil && offsets != nil {zgx_brush_at(b, raw_data(offsets), uint(len(offsets)))}
	return Brush(b)
}
// `ui.radial(cx, cy, r, colors)`: a brush out from (`cx`, `cy`) to radius
// `r` (`ry` down, for an ellipse), the last colour past it; `transform`
// maps it after. `ui.radial(ui.Radial_Gradient{…})`: the style, a box's
// radial gradient.
radial :: proc {
	radial_brush,
	radial_style,
}
@(private)
radial_brush :: proc(cx, cy, r: f32, colors: []Rgba, ry: f32 = -1, transform: Maybe([6]f32) = nil, offsets: []f32 = nil) -> Brush {
	m, has := transform.?
	return brush_at(zgx_brush_radial(cx, cy, r, ry if ry >= 0 else r, cast([^]u32)raw_data(colors), uint(len(colors)), &m if has else nil), offsets)
}
// Round (`cx`, `cy`) clockwise, from `angle` degrees clockwise of +x.
conic :: proc(cx, cy: f32, colors: []Rgba, angle: f32 = 0, transform: Maybe([6]f32) = nil, offsets: []f32 = nil) -> Brush {
	m, has := transform.?
	return brush_at(zgx_brush_conic(cx, cy, angle, cast([^]u32)raw_data(colors), uint(len(colors)), &m if has else nil), offsets)
}
release_brush :: proc(b: Brush) {zgx_brush_release(rawptr(b))}

// Drawing, in a canvas's draw proc.

Line_Cap :: enum u32 {
	Butt,
	Round,
	Square,
}
Line_Join :: enum u32 {
	Miter,
	Round,
	Bevel,
}
// How a line is drawn; `draw` shows only `draw.x` to `draw.y` of its length
// (0 to 1), as anime.js draws SVG lines.
Line_Options :: struct {
	cap:         Line_Cap,
	join:        Line_Join,
	dash:        []f32,
	dash_offset: f32,
	draw:        Maybe([2]f32),
}
@(private)
raw_stroke :: proc(width: f32, o: Line_Options) -> Raw_Stroke {
	s := Raw_Stroke {
		width       = width,
		cap         = u32(o.cap),
		join        = u32(o.join),
		dash        = raw_data(o.dash),
		dash_len    = uint(len(o.dash)),
		dash_offset = o.dash_offset,
	}
	if d, ok := o.draw.?; ok {
		s.draw, s.draw_from, s.draw_to = 1, d.x, d.y
	}
	return s
}

canvas_rect :: proc(c: Canvas, x, y, w, h: f32, paint: Paint, radius: f32 = 0) {
	p := raw_paint(paint)
	zgx_canvas_rect(rawptr(c), x, y, w, h, &p, radius)
}
canvas_circle :: proc(c: Canvas, cx, cy, r: f32, paint: Paint) {
	p := raw_paint(paint)
	zgx_canvas_circle(rawptr(c), cx, cy, r, &p)
}
canvas_line :: proc(c: Canvas, x1, y1, x2, y2: f32, paint: Paint, width: f32 = 1, opts := Line_Options{}) {
	p, s := raw_paint(paint), raw_stroke(width, opts)
	zgx_canvas_line(rawptr(c), x1, y1, x2, y2, &p, &s)
}
// A path filled, by the nonzero rule (or the even-odd).
canvas_fill :: proc(c: Canvas, path: Path, paint: Paint, even_odd := false) {
	p := raw_paint(paint)
	zgx_canvas_fill(rawptr(c), rawptr(path), &p, even_odd)
}
canvas_stroke :: proc(c: Canvas, path: Path, paint: Paint, width: f32 = 1, opts := Line_Options{}) {
	p, s := raw_paint(paint), raw_stroke(width, opts)
	zgx_canvas_stroke(rawptr(c), rawptr(path), &p, &s)
}
// How a picture fills its box.
Fit :: enum u32 {
	Fill,
	Contain,
	Cover,
	None,
	Scale_Down,
}
// A picture (a file's path, or a bitmap) in a box, as `ui.image` fits one;
// a file that can't be read draws nothing.
canvas_image :: proc(c: Canvas, src: union {
		string,
		Bitmap,
	}, x, y, w, h: f32, fit := Fit.Fill, radius: f32 = 0, opacity: f32 = 1) {
	switch s in src {
	case string:
		zgx_canvas_image(rawptr(c), nil, raw_data(s), uint(len(s)), x, y, w, h, u32(fit), radius, opacity)
	case Bitmap:
		zgx_canvas_image(rawptr(c), rawptr(s), nil, 0, x, y, w, h, u32(fit), radius, opacity)
	}
}
// The shadow a path casts, under what is drawn after it (written as a
// `shadow` property is: CSS's blur); `color` nil, a shadow's.
canvas_shadow :: proc(c: Canvas, path: Path, x: f32 = 0, y: f32 = 0, blur: f32 = 0, spread: f32 = 0, color: Paint = nil) {
	if color == nil {
		zgx_canvas_shadow(rawptr(c), rawptr(path), x, y, blur, spread, nil)
		return
	}
	p := raw_paint(color)
	zgx_canvas_shadow(rawptr(c), rawptr(path), x, y, blur, spread, &p)
}
// What follows drawn only inside the path, until `canvas_restore`.
canvas_clip :: proc(c: Canvas, path: Path) {zgx_canvas_clip(rawptr(c), rawptr(path))}
canvas_restore :: proc(c: Canvas) {zgx_canvas_restore(rawptr(c))}

Text_Align :: enum u32 {
	Start,
	Center,
	End,
}
Text_Baseline :: enum u32 {
	Top,
	Middle,
	Bottom,
}
// A text's look on a canvas (and `ui.measure_text`'s): its size (12 on a
// canvas if 0), weight, line height and letter spacing in points, the
// width it wraps to (0: one line), its font ("mono", "sans", "serif" or a
// family), its colour (nil: the theme's text), and a matrix mapping it.
Text_Style :: struct {
	size, weight, line_height, letter_spacing, width: f32,
	align:                                           Text_Align,
	baseline:                                        Text_Baseline,
	italic, tabular:                                 bool,
	font:                                            string,
	color:                                           Paint,
	transform:                                       Maybe([6]f32),
}
@(private)
raw_text_style :: proc(s: ^Text_Style, m: ^[6]f32) -> Raw_Text_Style {
	r := Raw_Text_Style {
		size           = s.size,
		weight         = s.weight,
		line_height    = s.line_height,
		letter_spacing = s.letter_spacing,
		width          = s.width,
		align          = u32(s.align),
		baseline       = u32(s.baseline),
		flags          = (1 if s.italic else 0) | (2 if s.tabular else 0),
		font           = raw_data(s.font),
		font_len       = uint(len(s.font)),
	}
	if s.color != nil {r.color = raw_paint(s.color)}
	if t, ok := s.transform.?; ok {
		m^ = t
		r.transform = m
	}
	return r
}
// A line of text at (`x`, `y`), or a paragraph wrapped to `style.width`.
canvas_text :: proc(c: Canvas, text: string, x, y: f32, style := Text_Style{}) {
	style, m := style, [6]f32{}
	r := raw_text_style(&style, &m)
	zgx_canvas_text(rawptr(c), raw_data(text), uint(len(text)), x, y, &r)
}
// A canvas text's width and height, for placing what goes around it.
canvas_measure_text :: proc(text: string, style := Text_Style{}) -> (w, h: f32) {
	style, m := style, [6]f32{}
	r := raw_text_style(&style, &m)
	out: [2]f32
	zgx_canvas_measure_text(raw_data(text), uint(len(text)), &r, &out[0])
	return out[0], out[1]
}

// A drawing made into a picture file with no window (`ui.render_canvas`).
Image_Format :: enum u32 {
	Png,
	// Laid over white, at `quality` 1 to 100 (90 if 0).
	Jpeg,
	// Lossless.
	Webp,
}
// Its size in points, pixels a point, the drawing's point at its top left,
// what is under it (nil: transparent) and its file's kind.
Render_Options :: struct {
	width, height: f32,
	scale:         f32,
	x, y:          f32,
	background:    Paint,
	format:        Image_Format,
	quality:       int,
}
@(private)
Rendering :: struct {
	draw:      proc(c: Canvas, w, h: f32),
	bytes:     []u8,
	why:       string,
	allocator: runtime.Allocator,
}
@(private)
call_render_draw :: proc "c" (data, _: rawptr, drawing: rawptr, w, h: f32) {
	context = handler_context
	(cast(^Rendering)data).draw(Canvas(drawing), w, h)
}
@(private)
call_rendered :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	r := cast(^Rendering)data
	r.bytes = make([]u8, int(len), r.allocator)
	copy(r.bytes, at[:len])
}
@(private)
call_render_why :: proc "c" (data, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	(cast(^Rendering)data).why = strings.clone(string(at[:len]), context.temp_allocator)
}
// `draw`'s drawing as a picture file's bytes (made with `allocator`), drawn
// and encoded on this thread; nil, and why, if it couldn't be made.
render_canvas :: proc(draw: proc(c: Canvas, w, h: f32), opts: Render_Options, allocator := context.allocator) -> (bytes: []u8, why: string) {
	r := Rendering{draw = draw, allocator = allocator}
	raw := raw_render(opts)
	zgx_render_canvas(current_runtime, &raw, call_render_draw, call_rendered, call_render_why, &r, nil)
	return r.bytes, r.why
}
// `draw`'s drawing as `render_canvas` makes it, kept as a bitmap (`format`
// and `quality` unread) to show in an image or draw again; nil, and why,
// if it couldn't be made.
render_canvas_bitmap :: proc(draw: proc(c: Canvas, w, h: f32), opts: Render_Options) -> (b: Bitmap, why: string) {
	r := Rendering{draw = draw}
	raw := raw_render(opts)
	b = Bitmap(zgx_render_canvas_bitmap(current_runtime, &raw, call_render_draw, call_render_why, &r, nil))
	return b, r.why
}
@(private)
raw_render :: proc(opts: Render_Options) -> Raw_Render {
	raw := Raw_Render {
		width   = opts.width,
		height  = opts.height,
		scale   = opts.scale,
		x       = opts.x,
		y       = opts.y,
		format  = u32(opts.format),
		quality = u32(opts.quality),
	}
	if opts.background != nil {raw.background = raw_paint(opts.background)}
	return raw
}

// Glass.

// A box of glass: macOS 26's own where it can be, drawn elsewhere; its
// children over it. `ui.glass_clear`, `ui.tint`, `ui.glass_radius`,
// `ui.glass_corners`.
glass :: proc(args: []Arg) -> Node {return node(KIND_GLASS, args)}
glass_clear_plain :: proc(on := true) -> Prop {return area_flag(EXTRA_CLEAR, on)}
glass_clear_state :: proc(s: Bool) -> Prop {return {prop = EXTRA_CLEAR, tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
// The more see-through of the system's glasses.
glass_clear :: proc {
	glass_clear_plain,
	glass_clear_state,
}
glass_radius_num :: proc(r: f32) -> Prop {return area_num(EXTRA_RADIUS, r)}
glass_radius_state :: proc(r: F32) -> Prop {return {prop = EXTRA_RADIUS, tag = TAG_STATE_F32, a = u64(uintptr(r))}}
// Its corners' radius in points.
glass_radius :: proc {
	glass_radius_num,
	glass_radius_state,
}
// Each corner's own radius, over `glass_radius` (the drawn glass; macOS's
// system glass takes one), or as `f` gives them (`ui.glass_corners(…)`),
// asked again as the states it reads change.
glass_corners :: proc {
	glass_corners_fixed,
	glass_corners_followed,
}
glass_corners_fixed :: proc(top_left, top_right, bottom_right, bottom_left: f32) -> Prop {
	return {prop = EXTRA_CORNERS, a = pack(top_left, top_right), b = pack(bottom_right, bottom_left)}
}
glass_corners_followed :: proc(f: Style_Fn, data: rawptr = nil) -> Prop {
	return {prop = EXTRA_CORNERS, tag = TAG_FN, a = u64(uintptr(rawptr(call_follow))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// Shaders: any element.

// A WGSL fill, `fn fill(input: FillInput) -> vec4<f32>` (input.p, size,
// time, scale and params, four vec4s), at most `fps` frames a second (0:
// the display's); nil, and why, if it doesn't compile. Made once a source.
shader :: proc(source: string, fps: f32 = 0) -> (s: Shader, why: string) {
	s = Shader(zgx_shader_new(raw_data(source), uint(len(source)), fps, false, keep_why, &why, nil))
	return
}
layer_shader_new :: proc(source: string, fps: f32 = 0) -> (s: Layer_Shader, why: string) {
	s = Layer_Shader(zgx_shader_new(raw_data(source), uint(len(source)), fps, true, keep_why, &why, nil))
	return
}
// A pass `ui.layer_shader_with`'s shader samples by `name`
// (`zgx_<name>(uv)`): `shader` drawn into a texture each frame, `size`
// pixels or (0) `scale` (0: 1) of its box, `steps` (0: 1) times a frame;
// `feedback` keeps its last result readable, `once` draws it once.
Shader_Pass :: struct {
	name, shader: string,
	size:         [2]u32,
	scale:        f32,
	format:       Pass_Format,
	steps:        u32,
	feedback:     bool,
	once:         bool,
}
Pass_Format :: enum u32 {
	Rgba8,
	Rgba16_Float,
}
// A picture a layer shader samples by `name`, as it does a pass.
Shader_Image :: struct {
	name:   string,
	bitmap: Bitmap,
}
// A GPU view a layer shader samples by `name`, drawn into a texture of its
// box's size before each frame (`gpu_view_new`; the caller keeps it).
Shader_View :: struct {
	name: string,
	view: ^Gpu_View,
}
// What a layer shader reads besides its layer: passes, pictures and GPU
// views by name, and the rounded boxes of the elements styled
// `geometry(name)` with this name.
Layer_Inputs :: struct {
	passes:   []Shader_Pass,
	images:   []Shader_Image,
	views:    []Shader_View,
	geometry: string,
}
@(private)
Raw_Shader_View :: struct {
	name: string,
	view: rawptr,
}
// `ui.layer_shader(source, { passes, images, geometry })`: a layer shader
// of its own (its textures aren't shared), reading `inputs`; nil, and why,
// if it doesn't compile.
layer_shader_with :: proc(source: string, inputs: Layer_Inputs, fps: f32 = 0) -> (s: Layer_Shader, why: string) {
	views := make([]Raw_Shader_View, len(inputs.views), context.temp_allocator)
	for v, i in inputs.views {
		views[i] = {v.name, v.view.raw if v.view != nil else nil}
	}
	s = Layer_Shader(
		zgx_layer_shader_with(
			raw_data(source),
			uint(len(source)),
			fps,
			raw_data(inputs.passes),
			uint(len(inputs.passes)),
			raw_data(inputs.images),
			uint(len(inputs.images)),
			raw_data(views),
			uint(len(views)),
			raw_data(inputs.geometry),
			uint(len(inputs.geometry)),
			keep_why,
			&why,
			nil,
		),
	)
	return
}
layer_shader_prop :: proc(s: Layer_Shader) -> Prop {return handle_prop(EXTRA_LAYER_SHADER, rawptr(s))}
// `ui.layer_shader(source)`: a WGSL `fn layer(input: LayerInput) -> vec4<f32>`
// (input.color, the layer's pixel, `zgx_sample(p)` and `zgx_backdrop(p)`);
// `ui.layer_shader(s)`: the element's subtree, cached as a layer,
// composited through it.
layer_shader :: proc {
	layer_shader_new,
	layer_shader_prop,
}
release_shader :: proc {
	release_fill_shader,
	release_layer_shader,
}
release_fill_shader :: proc(s: Shader) {zgx_shader_release(rawptr(s))}
release_layer_shader :: proc(s: Layer_Shader) {zgx_shader_release(rawptr(s))}

// The element's background drawn by `s`.
bg_shader :: proc(s: Shader) -> Prop {return handle_prop(EXTRA_BG_SHADER, rawptr(s))}
@(private)
param_prop :: proc(prop: u16, row: int, v: union {
		[4]f32,
		Rgba,
		Color_Token,
		Token,
	}) -> Prop {
	switch c in v {
	case [4]f32:
		return {prop = prop, word = u32(row), a = pack(c.x, c.y), b = pack(c.z, c.w)}
	case Rgba:
		f := [4]f32{f32(c.rgba >> 24) / 255, f32(c.rgba >> 16 & 0xff) / 255, f32(c.rgba >> 8 & 0xff) / 255, f32(c.rgba & 0xff) / 255}
		return {prop = prop, word = u32(row), a = pack(f.x, f.y), b = pack(f.z, f.w)}
	case Color_Token:
		return {prop = prop, tag = TAG_TOKEN, word = u32(row), c = u64(c)}
	case Token:
		return {prop = prop, tag = TAG_TOKEN, word = u32(row), c = u64(c.id)}
	}
	return {prop = prop, word = u32(row)}
}
// A shader fill's parameter row `row` (0 to 3): four numbers, or a colour
// (0 to 1; a theme's follows it).
shader_param :: proc(row: int, v: union {
		[4]f32,
		Rgba,
		Color_Token,
		Token,
	}) -> Prop {return param_prop(EXTRA_SHADER_PARAM, row, v)}
// The fill's time steps on the frame clock while it shows (no Odin runs).
shader_clock :: proc(on := true) -> Prop {return area_flag(EXTRA_SHADER_CLOCK, on)}
// A layer shader's parameter row, as `shader_param`.
layer_param :: proc(row: int, v: union {
		[4]f32,
		Rgba,
		Color_Token,
		Token,
	}) -> Prop {return param_prop(EXTRA_LAYER_PARAM, row, v)}
@(private)
call_params :: proc "c" (data, _: rawptr, out: ^[16]f32) {
	context = handler_context
	out^ = (cast(proc() -> [16]f32)data)()
}
// A layer shader's sixteen parameters, read again as the states `f` reads
// change.
layer_params :: proc(f: proc() -> [16]f32) -> Prop {
	return {prop = EXTRA_LAYER_PARAMS_FN, tag = TAG_FN, a = u64(uintptr(rawptr(call_params))), b = u64(uintptr(rawptr(f)))}
}
// How many points past the box the layer shader paints (a glow).
layer_bleed :: proc(points: f32) -> Prop {return area_num(EXTRA_LAYER_BLEED, points)}
// How many points past the box and bleed its `zgx_backdrop` reads.
layer_reach :: proc(points: f32) -> Prop {return area_num(EXTRA_LAYER_REACH, points)}
// The layer shader's time steps on the frame clock while it shows.
layer_clock :: proc(on := true) -> Prop {return area_flag(EXTRA_LAYER_CLOCK, on)}
layer_on_plain :: proc(on: bool) -> Prop {return area_flag(EXTRA_LAYER_ON, on)}
layer_on_state :: proc(s: Bool) -> Prop {return {prop = EXTRA_LAYER_ON, tag = TAG_STATE_BOOL, a = u64(uintptr(s))}}
// While false: no layer shader, no layer, no clock.
layer_on :: proc {
	layer_on_plain,
	layer_on_state,
}

// The element's content shown through `b`'s alpha, drawn `w` by `h` points
// (0: its pixels') at `x`, `y`.
mask_by :: proc(b: Bitmap, w: f32 = 0, h: f32 = 0, x: f32 = 0, y: f32 = 0) -> Prop {
	return {prop = EXTRA_MASK, a = u64(uintptr(rawptr(b))), b = pack(w, h), c = pack(x, y)}
}
// The mask moving `x`, `y` points every `duration` ms, over and over, at
// most `fps` steps a second, on the engine's clock (a shimmer).
mask_sweep :: proc(x, y: f32, duration: f64, fps: f64 = 60) -> Prop {
	return {prop = EXTRA_MASK_SWEEP, a = pack(x, y), b = transmute(u64)duration, c = transmute(u64)fps}
}
// The pointer passes through it while nothing it holds shows.
hollow :: proc(on := true) -> Prop {return area_flag(EXTRA_HOLLOW, on)}
// Its translation shows on whole device pixels.
pixel_snap :: proc(on := true) -> Prop {return area_flag(EXTRA_PIXEL_SNAP, on)}

// GPU views: the app's own Metal, Vulkan or Direct3D 12 commands into a
// texture zgx composites as an image (clipped, rounded, faded,
// transformed), as Rust's `zgx::compose::gpu_view`.
//
// `paint` runs on the UI thread as a frame showing the view is prepared
// (shown, resized, invalidated, or each refresh while it animates), once a
// box, before the frame's own commands. It records into `frame.texture`
// (in its render-target state, and left so) and submits on `frame.queue`
// before returning; zgx samples it after, on the same queue, so no fence
// is the app's. It draws every pixel, premultiplied alpha, and calls no
// zgx (to keep painting, `gpu_view_animate`). The device, queue and
// texture are zgx's, lent for the call; what the app makes with the device
// is its own until `retire`, which runs, never during a `paint`, while the
// device lives: before a frame on another device, when the view is
// released and no box shows it, and when the renderer that last painted it
// goes (its window closed, the app ended). `free` runs once after the last
// of them. Under GL nothing is painted (`gpu_view_backend` says so).
//
//	v := ui.gpu_view_new(proc(f: ^ui.Gpu_Frame, data: rawptr) {
//		// f.backend .Metal: f.queue an id<MTLCommandQueue>, f.texture an id<MTLTexture>
//	})
//	ui.gpu_view(v, {ui.w(320), ui.h(200), ui.label("Model")})

Gpu_Backend :: enum u32 {
	None,
	Metal,       // id<MTLDevice>, id<MTLCommandQueue>, id<MTLTexture>
	Vulkan,      // VkDevice, VkQueue, VkImage, and the instance's below
	D3D12,       // ID3D12Device, ID3D12CommandQueue, ID3D12Resource
	Unsupported, // GL: nothing is painted
}
// What a frame is painted with (`texture` nil in `retire`), lent for the call.
Gpu_Frame :: struct {
	backend:                Gpu_Backend,
	queue_family:           u32, // Vulkan
	device:                 rawptr,
	queue:                  rawptr,
	texture:                rawptr,
	// Vulkan: VkInstance, VkPhysicalDevice and vkGetInstanceProcAddr.
	instance:               rawptr,
	physical_device:        rawptr,
	get_instance_proc_addr: rawptr,
	// MTLPixelFormat, VkFormat or DXGI_FORMAT; and the sRGB one to view it
	// as to shade in linear light (0 where it can't be).
	format:                 u32,
	srgb_format:            u32,
	// In device pixels.
	width:                  u32,
	height:                 u32,
	// Device pixels a point.
	scale:                  f32,
	// Seconds since the view was made, on the interface's clock.
	time:                   f64,
}
Gpu_Paint :: proc(frame: ^Gpu_Frame, data: rawptr)
@(private)
Raw_Gpu_Frame_Fn :: proc "c" (data, user: rawptr, frame: ^Gpu_Frame)
@(private)
Raw_Gpu_Free_Fn :: proc "c" (data, user: rawptr)
Gpu_View :: struct {
	raw:       rawptr,
	paint:     Gpu_Paint,
	retire:    Gpu_Paint,
	free:      proc(data: rawptr),
	data:      rawptr,
	allocator: runtime.Allocator,
}
@(private)
gpu_painted :: proc "c" (data, _: rawptr, frame: ^Gpu_Frame) {
	context = handler_context
	v := (^Gpu_View)(data)
	v.paint(frame, v.data)
}
@(private)
gpu_retired :: proc "c" (data, _: rawptr, frame: ^Gpu_Frame) {
	context = handler_context
	v := (^Gpu_View)(data)
	if v.retire != nil {v.retire(frame, v.data)}
}
@(private)
gpu_freed :: proc "c" (data, _: rawptr) {
	context = handler_context
	v := (^Gpu_View)(data)
	if v.free != nil {v.free(v.data)}
	free(v, v.allocator)
}
// A GPU view `paint` draws; `retire` frees what it made with the device,
// `free` its `data`. Yours until `release_gpu_view`.
gpu_view_new :: proc(paint: Gpu_Paint, retire: Gpu_Paint = nil, free: proc(data: rawptr) = nil, data: rawptr = nil, allocator := context.allocator) -> ^Gpu_View {
	v := new_clone(Gpu_View{paint = paint, retire = retire, free = free, data = data, allocator = allocator}, allocator)
	v.raw = zgx_gpu_view_new(gpu_painted, gpu_retired, gpu_freed, v, nil)
	return v
}
// Let go of it: retired and freed once no box shows it (not used after).
release_gpu_view :: proc(v: ^Gpu_View) {zgx_gpu_view_release(v.raw)}
// The element showing it, sized by its styles, named by `ui.label`.
gpu_view :: proc(v: ^Gpu_View, args: []Arg = nil) -> Node {
	own := [1]Raw_Prop{{prop = EXTRA_GPU_VIEW, tag = TAG_INDEX, a = u64(uintptr(zgx_gpu_view_of(v.raw)))}}
	return node(KIND_GPU_VIEW, args, own[:])
}
// Paint a new frame for every box showing it, before they're next drawn.
gpu_view_invalidate :: proc(v: ^Gpu_View) {zgx_gpu_view_invalidate(v.raw)}
// Paint it each display refresh while shown (a game, a spinning model), or
// only when invalidated or resized.
gpu_view_animate :: proc(v: ^Gpu_View, on := true) {zgx_gpu_view_animate(v.raw, on)}
// Its frames cover every pixel opaquely: shown whole, it may go on a plane
// of its own.
gpu_view_set_opaque :: proc(v: ^Gpu_View, on := true) {zgx_gpu_view_set_opaque(v.raw, on)}
// What it's painted with: .None before a frame; .Unsupported where one was
// asked on GL (nothing shows).
gpu_view_backend :: proc(v: ^Gpu_View) -> Gpu_Backend {return Gpu_Backend(zgx_gpu_view_backend(v.raw))}
