// zgx for Odin: zgx's retained interface, built from Odin with no Rust.
//
//	import ui "lib:zgx"
//
//	app :: proc() -> ui.Node {
//		count := ui.state(0)
//		return ui.column({
//			ui.bg(.Background), ui.p(.Space_4), ui.gap(.Space_3),
//			ui.text({ ui.text_size(.XL), "Clicked ", count, " times" }),
//			ui.button({ ui.on_click(add_one, count), "Add" }),
//		})
//	}
//
// An element is a call taking its properties and its children, in any
// order: a style (`ui.p(.Space_4)`), a handler, another element, or a
// string (a text child; a text's own words in `ui.text`). Each call writes
// its node into arrays this package keeps, after its children's; rendering
// hands the whole tree to zgx in one call, and zgx builds its views from it
// once. Nothing is rebuilt as state changes: a text showing a state updates
// itself, in zgx, when the state is set.
//
// In hot loops, divide and take remainders by unsigned integers (`uint`,
// `u32`): Odin guards a signed `/` and `%` against zero and -1, which made a
// trial-division loop a third slower than Rust's; unsigned, it costs what
// Rust's does (measured: zgx-c's `compute_bench`).
package zgx

import "base:runtime"

// An element written into the tree being built: its place in it.
Node :: distinct u32

// A style, a handler or another property: what an element is given.
Prop :: distinct Raw_Prop

// What an element takes: properties, children and words.
Arg :: union {
	Prop,
	Group,
	Node,
	string,
	Int,
	Num,
	Str,
}

// The tree being written: nodes after their children, their properties,
// their children's places. Kept between trees, so writing one allocates
// nothing once they have grown.
@(private)
Builder :: struct {
	nodes:  [dynamic]Raw_Node,
	props:  [dynamic]Raw_Prop,
	kids:   [dynamic]u32,
	// Properties written before the element they're for (`ui.hover`,
	// `ui.variant`): copied into it as it is written.
	staged: [dynamic]Raw_Prop,
	// How long the arrays were as the last row's tree was handed over: zgx
	// reads it after the row returns, so it is cleared by the next row,
	// where nothing has been written since.
	left:   [3]int,
}

// Properties given together (`ui.hover({...})`, `ui.variant(...)`): where
// they wait for their element.
Group :: struct {
	start, len: u32,
}
@(private, thread_local)
building: Builder

// The builder, its arrays on the heap: kept for the thread's next tree, not
// the caller's allocator's to track.
@(private)
builder :: #force_inline proc() -> ^Builder {
	b := &building
	if b.nodes.allocator.procedure == nil {
		heap := runtime.heap_allocator()
		b.nodes = make([dynamic]Raw_Node, heap)
		b.props = make([dynamic]Raw_Prop, heap)
		b.kids = make([dynamic]u32, heap)
		b.staged = make([dynamic]Raw_Prop, heap)
	}
	return b
}

@(private)
release_builder :: proc() {
	delete(building.nodes)
	delete(building.props)
	delete(building.kids)
	delete(building.staged)
	building = {}
	delete(text_lent)
	text_lent = nil
}

// The context handlers run in: the one the app or the headless interface
// was made in.
@(private, thread_local)
handler_context: runtime.Context

@(private)
string_prop :: #force_inline proc(prop: u16, s: string) -> Raw_Prop {
	return {prop = prop, tag = TAG_STR, a = u64(uintptr(raw_data(s))), b = u64(len(s))}
}

@(private)
node :: proc(kind: u16, args: []Arg, own: []Raw_Prop = nil) -> Node {
	b := builder()
	// A string given to a container is a text child: written first, so
	// this node's properties stay together. An input takes none. The
	// same pass counts the room the rest takes, made once: each written in
	// place, not appended.
	words: [16]Node
	words_len := 0
	room, kid_room := len(own), 0
	worded := kind != KIND_TEXT && kind != KIND_INPUT
	for arg in args {
		switch v in arg {
		case Prop, Int, Num, Str:
			room += 1
		case Group:
			room += int(v.len)
		case Node:
			kid_room += 1
		case string:
			if !worded {
				room += 1
			} else if words_len < len(words) {
				append(&b.props, string_prop(EXTRA_TEXT, v))
				append(&b.nodes, Raw_Node{kind = KIND_TEXT, props = u32(len(b.props) - 1), props_len = 1})
				words[words_len] = Node(len(b.nodes) - 1)
				words_len += 1
				kid_room += 1
			}
		}
	}
	props, kids := len(b.props), len(b.kids)
	non_zero_resize(&b.props, props + room)
	non_zero_resize(&b.kids, kids + kid_room)
	out, kids_out := raw_data(b.props), raw_data(b.kids)
	at, kid := props, kids
	flags: u16
	// An area's own properties (`controls.odin`'s, say): read by its area.
	for p in own {
		out[at] = p
		at += 1
		if p.prop >= EXTRA_AREA {flags |= NODE_AREA}
	}
	next_word := 0
	for arg in args {
		switch v in arg {
		case Prop:
			out[at] = Raw_Prop(v)
			at += 1
			// What selectors match: a mount point.
			if v.prop >= EXTRA_ID && v.prop <= EXTRA_LABEL {flags |= NODE_NAMED}
			// An area's (`events.odin`'s handlers, say): read by its area.
			if v.prop >= EXTRA_AREA {flags |= NODE_AREA}
		case Group:
			// Interaction styles or a variant: styled apart.
			flags |= NODE_STYLED
			for p in b.staged[v.start:v.start + v.len] {
				out[at] = p
				at += 1
				// A container query's bounds: read by its area.
				if p.prop >= EXTRA_AREA {flags |= NODE_AREA}
			}
		case Node:
			kids_out[kid] = u32(v)
			kid += 1
		case string:
			if kind == KIND_TEXT {
				out[at] = string_prop(EXTRA_TEXT, v)
				at += 1
			} else if next_word < words_len {
				kids_out[kid] = u32(words[next_word])
				kid += 1
				next_word += 1
			}
		case Int:
			out[at] = Raw_Prop{prop = EXTRA_TEXT, tag = TAG_STATE_INT, a = u64(uintptr(v))}
			at += 1
		case Num:
			out[at] = Raw_Prop{prop = EXTRA_TEXT, tag = TAG_STATE_NUM, a = u64(uintptr(v))}
			at += 1
		case Str:
			// An input's text; a text's part.
			prop := EXTRA_INPUT_VALUE if kind == KIND_INPUT else EXTRA_TEXT
			out[at] = Raw_Prop{prop = prop, tag = TAG_STATE_STR, a = u64(uintptr(v))}
			at += 1
		}
	}
	// What was counted and not written (an input's strings) given back.
	(^runtime.Raw_Dynamic_Array)(&b.props).len = at
	(^runtime.Raw_Dynamic_Array)(&b.kids).len = kid
	append(
		&b.nodes,
		Raw_Node {
			kind = kind,
			flags = flags,
			props = u32(props),
			props_len = u32(at - props),
			kids = u32(kids),
			kids_len = u32(kid - kids),
		},
	)
	return Node(len(b.nodes) - 1)
}

// Values a style takes past numbers, tokens and words.

// A share of the containing block: `ui.w(ui.pct(50))`.
Percent :: struct {
	fraction: f32,
}
pct :: #force_inline proc(percent: f32) -> Percent {return {percent / 100}}

// A colour as 0xRRGGBBAA: `ui.rgb(0x1a2230)`, `ui.rgba(0x1a223080)`.
Rgba :: struct {
	rgba: u32,
}
rgb :: #force_inline proc(hex: u32) -> Rgba {return {hex << 8 | 0xff}}
rgba :: #force_inline proc(hex: u32) -> Rgba {return {hex}}

// Any style with any value, for those `styles.odin` has no proc for:
// `ui.style(.Letter_Spacing, 0.5)`.
style :: proc {
	num,
	flag,
	token_prop_of,
	percent_prop,
	rgba_prop,
	word_prop,
}

// A style following a state (`ui.w(width)` of a `ui.Num`, `ui.bg(shade)` of
// an `ui.Int` holding 0xRRGGBBAA, below 0 for none): restyled in place as
// it changes, never built again. Its element is styled apart, as one with
// a hover style is, so a style given a value pays nothing for it.
@(private)
followed :: proc(s: Style, tag: u8, state: rawptr) -> Group {
	b := builder()
	start := u32(len(b.staged))
	append(&b.staged, Raw_Prop{prop = u16(s), tag = tag, a = u64(uintptr(state))})
	return {start, 1}
}
// Gives a style and its value (any style proc's result, `ui.fade(a, b)`),
// reading what states it likes.
Style_Fn :: proc(data: rawptr) -> Prop
@(private)
call_follow :: proc "c" (data, user: rawptr, out: ^Raw_Prop) {
	context = handler_context
	out^ = Raw_Prop((cast(Style_Fn)data)(user))
}
// Any style as `f` gives it, asked again as the states it reads change, as
// Luau's `w = function() return n:get() end` is: what a state alone can't
// carry (a pair, sides, corners, a token, a word), or a value made from
// several. Restyled in place, never built again.
//
//	ui.column({ui.reactive_style(proc(_: rawptr) -> ui.Prop {return ui.fade(ui.get(edge), 8)}), ...})
reactive_style :: proc(f: Style_Fn, data: rawptr = nil) -> Group {
	b := builder()
	start := u32(len(b.staged))
	append(&b.staged, Raw_Prop{prop = EXTRA_FOLLOW, tag = TAG_FN, a = u64(uintptr(rawptr(call_follow))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))})
	return {start, 1}
}

// A text's part worked out by a proc, asked again as the states it reads
// change, as Luau's `ui.text { function() return … end }` and Rust's
// `text(move || …)` are: what one state can't carry (a record's field, a
// number written as the app writes it, several states joined). It lives
// with its text: a row's goes as the row does, nothing to release.
//
//	ui.text({ui.reactive_text(proc() -> string {return fmt.tprintf("%d left", ui.get(left))})})
//	ui.text({ui.reactive_text(subject_of, mail)}) // subject_of :: proc(m: ^Mail) -> string
//
// What it returns is copied as it returns: a string in
// `context.temp_allocator` is let go then, with all else the proc put
// there, or one it keeps itself.
reactive_text :: proc {
	reactive_text_plain,
	reactive_text_data,
}
reactive_text_plain :: proc(f: proc() -> string) -> Prop {
	return {prop = EXTRA_TEXT, tag = TAG_FN, a = u64(uintptr(rawptr(call_text_plain))), b = u64(uintptr(rawptr(f)))}
}
// `data` lives as long as the text: in a row, what the row's item keeps.
reactive_text_data :: proc(f: proc(data: ^$T) -> string, data: ^T) -> Prop {
	return {prop = EXTRA_TEXT, tag = TAG_FN, a = u64(uintptr(rawptr(call_text_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// The text a text proc returned last, lent to zgx until one is asked again:
// its own, so what the proc put in the temporary allocator goes at once.
@(private, thread_local)
text_lent: [dynamic]u8
@(private)
lend_text :: proc(s: string, temp: runtime.Arena_Temp, out: ^Raw_Prop) {
	if text_lent.allocator.procedure == nil {text_lent = make([dynamic]u8, runtime.heap_allocator())}
	clear(&text_lent)
	append(&text_lent, s)
	runtime.default_temp_allocator_temp_end(temp)
	out^ = string_prop(EXTRA_TEXT, string(text_lent[:]))
}
@(private)
call_text_plain :: proc "c" (data, _: rawptr, out: ^Raw_Prop) {
	context = handler_context
	temp := runtime.default_temp_allocator_temp_begin()
	lend_text((cast(proc() -> string)data)(), temp, out)
}
@(private)
call_text_with :: proc "c" (data, user: rawptr, out: ^Raw_Prop) {
	context = handler_context
	temp := runtime.default_temp_allocator_temp_begin()
	lend_text((cast(proc(_: rawptr) -> string)data)(user), temp, out)
}

num :: #force_inline proc(s: Style, v: f32) -> Prop {
	return {prop = u16(s), tag = TAG_NUM, a = transmute(u64)f64(v)}
}
flag :: #force_inline proc(s: Style, on: bool) -> Prop {
	return {prop = u16(s), tag = TAG_BOOL, word = u32(on)}
}
@(private)
token_prop :: #force_inline proc(s: Style, id: u32) -> Prop {
	return {prop = u16(s), tag = TAG_TOKEN, word = id}
}
@(private)
token_prop_of :: #force_inline proc(s: Style, t: Token) -> Prop {return token_prop(s, t.id)}
@(private)
percent_prop :: #force_inline proc(s: Style, v: Percent) -> Prop {
	return {prop = u16(s), tag = TAG_PERCENT, a = transmute(u64)f64(v.fraction)}
}
@(private)
rgba_prop :: #force_inline proc(s: Style, c: Rgba) -> Prop {
	return {prop = u16(s), tag = TAG_COLOR, word = c.rgba}
}
@(private)
word_prop :: #force_inline proc(s: Style, w: Word) -> Prop {
	return {prop = u16(s), tag = TAG_WORD, word = u32(w)}
}
// A style's two numbers (`fade`, `border_dash`).
@(private)
two_prop :: #force_inline proc(s: Style, x, y: f32) -> Prop {
	return {prop = u16(s), tag = TAG_PAIR, a = transmute(u64)f64(x), b = transmute(u64)f64(y)}
}
// A style's four (`corners`, `border_sides`), in the order a script lists
// them.
@(private)
four_prop :: #force_inline proc(s: Style, p, q, r, t: f32) -> Prop {
	return {
		prop = u16(s),
		tag = TAG_CORNERS,
		a = u64(transmute(u32)p) | u64(transmute(u32)q) << 32,
		b = u64(transmute(u32)r) | u64(transmute(u32)t) << 32,
	}
}
// A style's text (`cursor`, `cols`), live until the tree is mounted.
@(private)
text_prop :: #force_inline proc(s: Style, v: string) -> Prop {
	return {prop = u16(s), tag = TAG_STR, a = u64(uintptr(raw_data(v))), b = u64(len(v))}
}

// A gradient's stop: where along it (0 to 1), and its colour.
Gradient_Stop :: struct {
	offset: f32,
	color:  Rgba,
}
// A shadow as CSS gives one: its offset, blur and spread in points.
Shadow :: struct {
	x, y, blur, spread: f32,
	color:              Rgba,
}
// A radial gradient: its centre in fractions of the box, its radius (1
// reaches the farthest corner), and two or three stops, centre to edge.
Radial_Gradient :: struct {
	cx, cy, radius: f32,
	stops:          []Gradient_Stop,
}
// A linear gradient at a CSS angle (0 up, 90 right, clockwise); its stops
// are copied to the temp allocator, live until the tree is mounted.
@(private)
gradient_prop :: proc(s: Style, angle: f32, stops: []Gradient_Stop) -> Prop {
	copied := make([]Gradient_Stop, len(stops), context.temp_allocator)
	copy(copied, stops)
	return {
		prop = u16(s),
		tag = TAG_GRADIENT,
		word = transmute(u32)angle,
		a = u64(uintptr(raw_data(copied))),
		b = u64(len(copied)),
	}
}
@(private)
radial_prop :: proc(s: Style, r: Radial_Gradient) -> Prop {
	copied := make([]Gradient_Stop, len(r.stops), context.temp_allocator)
	copy(copied, r.stops)
	shape := new([3]f32, context.temp_allocator)
	shape^ = {r.cx, r.cy, r.radius}
	return {
		prop = u16(s),
		tag = TAG_RADIAL,
		a = u64(uintptr(raw_data(copied))),
		b = u64(len(copied)),
		c = u64(uintptr(shape)),
	}
}
// A background layer (`bg_layers`), the first on top: a linear gradient
// at a CSS angle through `stops`, or else the image at the path
// `bg_image`; and the box's other background styles for it in CSS's
// syntax ("40px auto", "right 10px bottom", "no-repeat", "padding-box",
// "fixed"), each left empty for the box's own (`bg_size`...) or CSS's
// default.
Background_Layer :: struct {
	angle:                                                f32,
	stops:                                                []Gradient_Stop,
	bg_image:                                             string,
	bg_size, bg_position, bg_repeat, bg_clip, bg_origin: string,
	bg_attachment:                                        string,
}
// Layers and their stops copied to the temp allocator, live until the
// tree is mounted (their texts must live as long).
@(private)
layers_prop :: proc(s: Style, layers: []Background_Layer) -> Prop {
	copied := make([]Background_Layer, len(layers), context.temp_allocator)
	for layer, i in layers {
		copied[i] = layer
		stops := make([]Gradient_Stop, len(layer.stops), context.temp_allocator)
		copy(stops, layer.stops)
		copied[i].stops = stops
	}
	return {prop = u16(s), tag = TAG_LAYERS, a = u64(uintptr(raw_data(copied))), b = u64(len(copied))}
}
@(private)
shadows_prop :: proc(s: Style, shadows: []Shadow) -> Prop {
	copied := make([]Shadow, len(shadows), context.temp_allocator)
	copy(copied, shadows)
	return {prop = u16(s), tag = TAG_SHADOWS, a = u64(uintptr(raw_data(copied))), b = u64(len(copied))}
}

// Selectors, for what targets elements: carried with the element.
id :: proc {id_text, id_numbered}
id_text :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_ID, name))}
// `prefix` and `n` written out (`ui.id("message-", 42)`: "message-42"):
// a row's id, in the build's scratch with no formatting.
id_numbered :: proc(prefix: string, n: int) -> Prop {
	digits: [20]u8
	at := len(digits)
	v := u64(n)
	if n < 0 {v = ~v + 1}
	for {
		at -= 1
		digits[at] = u8('0' + v % 10)
		v /= 10
		if v == 0 {break}
	}
	if n < 0 {
		at -= 1
		digits[at] = '-'
	}
	out := make([]u8, len(prefix) + len(digits) - at, context.temp_allocator)
	copy(out, prefix)
	copy(out[len(prefix):], digits[at:])
	return Prop(string_prop(EXTRA_ID, string(out)))
}
class :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_CLASS, name))}
hook :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_HOOK, name))}
role :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_ROLE, name))}
label :: proc {
	label_text,
	label_state,
	label_proc,
	label_proc_with,
}
label_text :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_LABEL, name))}
// Followed: what assistive technology names it changes with the state.
label_state :: proc(name: Str) -> Prop {return {prop = EXTRA_LABEL_FOLLOWED, tag = TAG_STATE_STR, a = u64(uintptr(name))}}
// Worked out by a proc, asked again as the states it reads change (Luau's
// `label = function() … end`): a row read as one name ("Unread, Ada,
// Lunch on Thursday?"). What it returns is copied, as `reactive_text`'s is.
label_proc :: proc(f: proc() -> string) -> Prop {
	return {prop = EXTRA_LABEL_FOLLOWED, tag = TAG_FN, a = u64(uintptr(rawptr(call_text_plain))), b = u64(uintptr(rawptr(f)))}
}
// `data` lives as long as the element: in a row, what the row's item keeps.
label_proc_with :: proc(f: proc(data: ^$T) -> string, data: ^T) -> Prop {
	return {prop = EXTRA_LABEL_FOLLOWED, tag = TAG_FN, a = u64(uintptr(rawptr(call_text_with))), b = u64(uintptr(rawptr(f))), c = u64(uintptr(data))}
}

// Interaction styles: what an element's styles become while the pointer
// is over it, while it is pressed, focused or disabled.
//
//	ui.button({ ui.bg(.Accent), ui.hover({ui.bg(.Accent_Hover)}), "Save" })

@(private)
staged :: proc(args: []Arg, slot: u8) -> Group {
	b := builder()
	start := u32(len(b.staged))
	for arg in args {
		#partial switch v in arg {
		case Prop:
			p := Raw_Prop(v)
			p.slot = slot
			append(&b.staged, p)
		}
	}
	return {start, u32(len(b.staged)) - start}
}
hover :: proc(args: []Arg) -> Group {return staged(args, SLOT_HOVER)}
active :: proc(args: []Arg) -> Group {return staged(args, SLOT_ACTIVE)}
focus_style :: proc(args: []Arg) -> Group {return staged(args, SLOT_FOCUS)}
// `disabled`: its styles while disabled (`ui.disabled({ui.opacity(0.5)})`),
// or it disabled, taking no clicks or focus and reported disabled to
// assistive technology: now, or as a state says (`ui.disabled(f.pending)`).
disabled :: proc {
	disabled_styles,
	disabled_bool,
	disabled_state,
}
disabled_styles :: proc(args: []Arg) -> Group {return staged(args, SLOT_DISABLED)}
disabled_bool :: proc(on: bool) -> Prop {return area_flag(in_events(EXTRA_DISABLED), on)}
disabled_state :: proc(on: Bool) -> Prop {return {prop = in_events(EXTRA_DISABLED), tag = TAG_STATE_BOOL, a = u64(uintptr(on))}}

// A button's look (Luau's `variant`): its background, text and hover from
// the theme. Put it before the button's own styles, which go over it.
//
//	ui.button({ui.button_variant(.Primary), "Save"})
Button_Variant :: enum {
	Default,
	// The accent.
	Primary,
	// No background until hovered.
	Ghost,
	Danger,
}
button_variant :: proc(v: Button_Variant) -> Group {
	b := builder()
	start := u32(len(b.staged))
	add :: proc(b: ^Builder, p: Prop, slot: u8) {
		r := Raw_Prop(p)
		r.slot = slot
		append(&b.staged, r)
	}
	switch v {
	case .Default:
	case .Primary:
		add(b, bg(Color_Token.Accent), 0)
		add(b, color(Color_Token.Accent_Text), 0)
		add(b, bg(Color_Token.Accent_Hover), SLOT_HOVER)
	case .Danger:
		add(b, bg(Color_Token.Danger), 0)
		add(b, color(Color_Token.Accent_Text), 0)
		add(b, num(.Brightness, 1.1), SLOT_HOVER)
	case .Ghost:
		add(b, bg(rgba(0)), 0)
		add(b, bg(Color_Token.Hover), SLOT_HOVER)
	}
	return {start, u32(len(b.staged)) - start}
}

// Recipes: a component's styles by variant, as Luau's `ui.variants`. Made
// once; an element picks its options, its own styles over the recipe's.
//
//	Tone :: enum { Primary, Ghost }
//	Size :: enum { Small, Medium }
//	button_style := ui.variants2(Tone, Size,
//		base = {ui.px(12), ui.rounded(.MD)},
//		a = {.Primary = {ui.bg(.Accent), ui.hover({ui.bg(.Accent_Hover)})},
//		     .Ghost = {ui.hover({ui.bg(.Surface_Raised)})}},
//		b = {.Small = {ui.h(28)}, .Medium = {ui.h(36)}},
//		compound = {ui.when2(bit_set[Tone]{.Ghost}, bit_set[Size]{.Small}, {ui.px(8)})},
//	)
//	ui.button({ui.variant(button_style, .Ghost, .Small), "Cancel"})
//
// A pick may be an `Int` state holding the option's place: the element is
// restyled as it changes.
Recipe :: struct($A: typeid) {
	handle: rawptr,
}
Recipe2 :: struct($A, $B: typeid) {
	handle: rawptr,
}
// A compound rule: styles where each axis's option is among those given.
Compound :: struct {
	matches: [4]u32,
	styles:  Group,
}

@(private)
Recipe_Builder :: struct {
	layers: [dynamic]Raw_Layer,
	props:  [dynamic]Raw_Prop,
}

@(private)
recipe_layer :: proc(r: ^Recipe_Builder, axis, option: u16, args: []Arg, matches: [4]u32 = {}) {
	start := u32(len(r.props))
	b := builder()
	for arg in args {
		#partial switch v in arg {
		case Prop:
			append(&r.props, Raw_Prop(v))
		case Group:
			append(&r.props, ..b.staged[v.start:v.start + v.len])
		}
	}
	append(&r.layers, Raw_Layer{axis, option, start, u32(len(r.props)) - start, matches})
}

@(private)
options_of :: proc(r: ^Recipe_Builder, axis: u16, options: [$E][]Arg) {
	for e in E {
		recipe_layer(r, axis, u16(int(e) - int(min(E))), options[e])
	}
}

@(private)
made_recipe :: proc(r: ^Recipe_Builder, counts: [4]u16) -> rawptr {
	raw := Raw_Recipe {
		layers     = raw_data(r.layers),
		layers_len = uint(len(r.layers)),
		props      = raw_data(r.props),
		props_len  = uint(len(r.props)),
		options    = counts,
	}
	handle := zgx_recipe_new(&raw)
	delete(r.layers)
	delete(r.props)
	return handle
}

@(private)
mask :: proc(set: bit_set[$E]) -> u32 {
	m: u32
	for e in E {
		if e in set {m |= 1 << u32(int(e) - int(min(E)))}
	}
	return m
}

// A recipe of one axis, `A`'s members its options.
variants :: proc($A: typeid, base: []Arg, options: [A][]Arg) -> Recipe(A) {
	r := Recipe_Builder {
		layers = make([dynamic]Raw_Layer, context.temp_allocator),
		props  = make([dynamic]Raw_Prop, context.temp_allocator),
	}
	recipe_layer(&r, LAYER_BASE, 0, base)
	options_of(&r, 0, options)
	return {made_recipe(&r, {u16(len(A)), 0, 0, 0})}
}

// A recipe of two axes, and the rules where both decide.
variants2 :: proc($A, $B: typeid, base: []Arg, a: [A][]Arg, b: [B][]Arg, compound: []Compound = nil) -> Recipe2(A, B) {
	r := Recipe_Builder {
		layers = make([dynamic]Raw_Layer, context.temp_allocator),
		props  = make([dynamic]Raw_Prop, context.temp_allocator),
	}
	recipe_layer(&r, LAYER_BASE, 0, base)
	options_of(&r, 0, a)
	options_of(&r, 1, b)
	waiting := builder().staged[:]
	for rule in compound {
		start := u32(len(r.props))
		append(&r.props, ..waiting[rule.styles.start:rule.styles.start + rule.styles.len])
		append(&r.layers, Raw_Layer{LAYER_COMPOUND, 0, start, u32(len(r.props)) - start, rule.matches})
	}
	return {made_recipe(&r, {u16(len(A)), u16(len(B)), 0, 0})}
}

// A compound rule of a two-axis recipe.
when2 :: proc(a: bit_set[$A], b: bit_set[$B], styles: []Arg) -> Compound {
	return {{mask(a), mask(b), 0, 0}, staged(styles, 0)}
}

release_recipe :: proc {
	release_recipe1,
	release_recipe2,
}
release_recipe1 :: proc(r: Recipe($A)) {zgx_recipe_release(r.handle)}
release_recipe2 :: proc(r: Recipe2($A, $B)) {zgx_recipe_release(r.handle)}

@(private)
picked :: proc(handle: rawptr, picks: ..Raw_Prop) -> Group {
	b := builder()
	start := u32(len(b.staged))
	append(&b.staged, Raw_Prop{prop = EXTRA_VARIANT, a = u64(uintptr(handle))})
	append(&b.staged, ..picks)
	return {start, u32(len(b.staged)) - start}
}
@(private)
pick_fixed :: #force_inline proc(axis: u32, option: int) -> Raw_Prop {
	return {prop = EXTRA_PICK, tag = TAG_INDEX, word = axis, a = u64(option)}
}
@(private)
pick_state :: #force_inline proc(axis: u32, s: Int) -> Raw_Prop {
	return {prop = EXTRA_PICK, tag = TAG_STATE_INT, word = axis, a = u64(uintptr(s))}
}
@(private)
place :: #force_inline proc(e: $E) -> int {return int(e) - int(min(E))}

variant_1 :: proc(r: Recipe($A), a: A) -> Group {return picked(r.handle, pick_fixed(0, place(a)))}
variant_1s :: proc(r: Recipe($A), a: Int) -> Group {return picked(r.handle, pick_state(0, a))}
variant_2 :: proc(r: Recipe2($A, $B), a: A, b: B) -> Group {
	return picked(r.handle, pick_fixed(0, place(a)), pick_fixed(1, place(b)))
}
variant_2sa :: proc(r: Recipe2($A, $B), a: Int, b: B) -> Group {
	return picked(r.handle, pick_state(0, a), pick_fixed(1, place(b)))
}
variant_2sb :: proc(r: Recipe2($A, $B), a: A, b: Int) -> Group {
	return picked(r.handle, pick_fixed(0, place(a)), pick_state(1, b))
}
variant_2ss :: proc(r: Recipe2($A, $B), a: Int, b: Int) -> Group {
	return picked(r.handle, pick_state(0, a), pick_state(1, b))
}
// The recipe's styles for these options (each an option of its axis, or
// an `Int` state holding one's place), under the element's own.
variant :: proc {
	variant_1,
	variant_1s,
	variant_2,
	variant_2sa,
	variant_2sb,
	variant_2ss,
}

// Elements.

column :: proc(args: []Arg) -> Node {return node(KIND_COLUMN, args)}
row :: proc(args: []Arg) -> Node {return node(KIND_ROW, args)}
div :: proc(args: []Arg) -> Node {return node(KIND_DIV, args)}
button :: proc(args: []Arg) -> Node {return node(KIND_BUTTON, args)}
// A text: its words and states in order (`ui.text({ "Count: ", count })`),
// a state's part following it as it is set.
text :: proc(args: []Arg) -> Node {return node(KIND_TEXT, args)}

// Inputs: a text editor bound to a text state, both ways, as Luau's
// `ui.input` and `ui.textarea` (selection, undo, the clipboard and input
// methods are zgx's editor's). Given a `Str`, it edits that state; a
// `ui.label` is its accessible name.
//
//	draft := ui.state("")
//	ui.input({draft, ui.placeholder("Write a note"), ui.on_submit(add_note), ui.w_full()})
//
// One line; `ui.textarea` (or `ui.multiline()`) several.
input :: proc(args: []Arg) -> Node {return node(KIND_INPUT, args)}
// An input of several lines: Enter inserts a line break, and ⌘Enter
// (Ctrl+Enter off macOS) submits.
textarea :: proc(args: []Arg) -> Node {
	return node(KIND_INPUT, args, {{prop = EXTRA_MULTILINE, tag = TAG_BOOL, word = 1}})
}
// An input's text, both ways (a `Str` given to it says the same).
value_str :: proc(s: Str) -> Prop {return {prop = EXTRA_INPUT_VALUE, tag = TAG_STATE_STR, a = u64(uintptr(s))}}
multiline :: proc(on := true) -> Prop {return {prop = EXTRA_MULTILINE, tag = TAG_BOOL, word = u32(on)}}
placeholder_text :: proc(text: string) -> Prop {return Prop(string_prop(EXTRA_PLACEHOLDER, text))}
placeholder_state :: proc(s: Str) -> Prop {return {prop = EXTRA_PLACEHOLDER, tag = TAG_STATE_STR, a = u64(uintptr(s))}}
// What an empty input shows, never part of its text: a text, or a state's.
placeholder :: proc {
	placeholder_text,
	placeholder_state,
}

@(private)
call_submit :: proc "c" (data, _: rawptr, text: [^]u8, text_len: uint) {
	context = handler_context
	(cast(proc(_: string))data)(string(text[:text_len]))
}
@(private)
call_submit_with :: proc "c" (data, user: rawptr, text: [^]u8, text_len: uint) {
	context = handler_context
	(cast(proc(_: rawptr, _: string))data)(user, string(text[:text_len]))
}
on_submit_plain :: proc(handler: proc(text: string)) -> Arg {
	return Prop{prop = EXTRA_ON_SUBMIT, tag = TAG_FN, a = u64(uintptr(rawptr(call_submit))), b = u64(uintptr(rawptr(handler)))}
}
// A handler given a pointer of its own type, and the text.
on_submit_typed :: proc(handler: proc(data: ^$T, text: string), data: ^T) -> Arg {
	return Prop {
		prop = EXTRA_ON_SUBMIT,
		tag = TAG_FN,
		a = u64(uintptr(rawptr(call_submit_with))),
		b = u64(uintptr(rawptr(handler))),
		c = u64(uintptr(data)),
	}
}
// Called with the input's text as it is submitted: Enter in a one-line
// input (Shift+Enter is the input's), ⌘Enter (Ctrl+Enter off macOS) in a
// textarea. The text lives for the call: clone what is kept. Setting the
// input's state to "" clears it (a composer's send).
on_submit :: proc {
	on_submit_plain,
	on_submit_typed,
}

// The tree written so far, as one view, its root `root` (the last element
// written). The arrays are kept for the next tree.
@(private)
take :: proc(root: Node) -> Raw_View {
	b := builder()
	assert(int(root) == len(b.nodes) - 1, "zgx: render the last element written (the root)")
	tree := Raw_Tree {
		nodes     = raw_data(b.nodes),
		nodes_len = uint(len(b.nodes)),
		props     = raw_data(b.props),
		props_len = uint(len(b.props)),
		kids      = raw_data(b.kids),
		kids_len  = uint(len(b.kids)),
	}
	view := zgx_view_build(&tree)
	clear(&b.nodes)
	clear(&b.props)
	clear(&b.kids)
	clear(&b.staged)
	return view
}

// Lists: rows made as they come into view, however many there are.

// A row's item: its place, and in a keyed list its key and its place as a
// state (`at`), which follows the item as it moves. `index` is where the
// row was when made; `at` lives as long as the row: its elements and
// handlers may take it.
Row :: struct {
	index: int,
	key:   u64,
	at:    Int,
	// The list's `data`.
	data:  rawptr,
}

// A list (`ui.list({count = items, row = item_row})`).
List :: struct {
	// How many rows: a number, or a state as items come and go.
	count:    union {
		int,
		Int,
	},
	// What a row shows: called as it comes into view.
	row:      proc(r: Row) -> Node,
	// Keyed rows: each row's item's key (unique among the rows in view).
	// A row keeps its elements as its item moves; asked for every row at
	// once, as the count (or a state it reads) changes, never as the list
	// scrolls.
	// It is given the row's `index` and the list's `data`.
	key:      proc(r: Row) -> u64,
	// A row's height in points (20 if not given); measured, the estimate
	// of rows not yet shown.
	height:   f32,
	// Rows of their own height, measured as they are shown (wrapped text).
	measured: bool,
	// Measured: kept at the end as rows are added (a chat).
	follow:   bool,
	// Rows made past each edge of the view (2 if not given).
	overscan: int,
	// Where it is scrolled to (`ui.scroll()`): one made if not given.
	offset:   Scroll,
	// What its procs are given: `Row.data`, and `key`'s second argument.
	data:     rawptr,
	// Rows of the heights it gives, by place (headers shorter than their
	// section's rows): asked for every row at once, again as the count or
	// a state it reads changes.
	heights:  proc(r: Row) -> f32,
	// With `heights`: rows that stick at the top while their section
	// shows (section headers), pushed up by the next; asked as heights are.
	sticky:   proc(r: Row) -> bool,
	// How far below the top sticky rows stick.
	sticky_top: f32,
	// Rows measured as they are shown, until then the height this gives at
	// the list's width (0 until it is laid out): asked again for the rows
	// not shown as the width changes, so the scrollbar is right before
	// rows are seen.
	estimate: proc(r: Row, width: f32) -> f32,
}

list :: proc(l: List, args: []Arg = nil) -> Node {
	own: [13]Raw_Prop
	n := 0
	put :: proc(own: ^[13]Raw_Prop, n: ^int, p: Raw_Prop) {own[n^] = p; n^ += 1}
	switch c in l.count {
	case int:
		put(&own, &n, {prop = EXTRA_LIST_COUNT, tag = TAG_NUM, a = transmute(u64)f64(c)})
	case Int:
		put(&own, &n, {prop = EXTRA_LIST_COUNT, tag = TAG_STATE_INT, a = u64(uintptr(c))})
	}
	if l.height > 0 {
		put(&own, &n, {prop = EXTRA_LIST_ROW_HEIGHT, tag = TAG_NUM, a = transmute(u64)f64(l.height)})
	}
	if l.overscan > 0 {
		put(&own, &n, {prop = EXTRA_LIST_OVERSCAN, tag = TAG_NUM, a = transmute(u64)f64(l.overscan)})
	}
	offset := l.offset if l.offset != nil else scroll()
	put(&own, &n, {prop = EXTRA_LIST_OFFSET, tag = TAG_STATE_F32, a = u64(uintptr(offset))})
	if l.measured {put(&own, &n, {prop = EXTRA_LIST_MEASURED, tag = TAG_BOOL, word = 1})}
	if l.follow {put(&own, &n, {prop = EXTRA_LIST_FOLLOW, tag = TAG_BOOL, word = 1})}
	row, data := u64(uintptr(rawptr(l.row))), u64(uintptr(l.data))
	if l.key != nil {
		put(&own, &n, {prop = EXTRA_LIST_KEYS, tag = TAG_FN, a = u64(uintptr(rawptr(call_keys))), b = u64(uintptr(rawptr(l.key))), c = data})
		put(&own, &n, {prop = EXTRA_LIST_KEYED_ROW, tag = TAG_FN, a = u64(uintptr(rawptr(call_keyed_row))), b = row, c = data})
	} else {
		put(&own, &n, {prop = EXTRA_LIST_ROW, tag = TAG_FN, a = u64(uintptr(rawptr(call_row))), b = row, c = data})
	}
	if l.heights == nil && l.estimate == nil {
		return node(KIND_LIST, args, own[:n])
	}
	// Heights given or estimated: the containers area's list.
	if l.heights != nil {
		put(&own, &n, {prop = in_containers(EXTRA_LIST_HEIGHTS), tag = TAG_FN, a = u64(uintptr(rawptr(call_heights))), b = u64(uintptr(rawptr(l.heights))), c = data})
	}
	if l.heights != nil && l.sticky != nil {
		put(&own, &n, {prop = in_containers(EXTRA_LIST_STICKY), tag = TAG_FN, a = u64(uintptr(rawptr(call_sticky))), b = u64(uintptr(rawptr(l.sticky))), c = data})
		put(&own, &n, {prop = in_containers(EXTRA_LIST_STICKY_TOP), tag = TAG_NUM, a = transmute(u64)f64(l.sticky_top)})
	}
	if l.estimate != nil {
		put(&own, &n, {prop = in_containers(EXTRA_LIST_ESTIMATE), tag = TAG_FN, a = u64(uintptr(rawptr(call_estimate))), b = u64(uintptr(rawptr(l.estimate))), c = data})
	}
	return node(in_containers(KIND_SIZED_LIST), args, own[:n])
}

// A row's tree, handed to zgx in `out`: the arrays as they are (the row's
// root the last node), read as the row returns.
@(private)
row_tree :: proc(row: proc(r: Row) -> Node, r: Row, out: ^Raw_Tree) {
	b := builder()
	if b.left == {len(b.nodes), len(b.props), len(b.kids)} {
		clear(&b.nodes)
		clear(&b.props)
		clear(&b.kids)
		clear(&b.staged)
	}
	// What `use_state` and the rest make in it, its root's to let go of.
	mark := len(owned)
	builds += 1
	root := row(r)
	builds -= 1
	assert(int(root) == len(b.nodes) - 1, "zgx: a row returns the last element it wrote")
	if len(owned) > mark {
		hold_owned(mark)
	}
	out^ = {
		nodes     = raw_data(b.nodes),
		nodes_len = uint(len(b.nodes)),
		props     = raw_data(b.props),
		props_len = uint(len(b.props)),
		kids      = raw_data(b.kids),
		kids_len  = uint(len(b.kids)),
	}
	b.left = {len(b.nodes), len(b.props), len(b.kids)}
}
@(private)
call_row :: proc "c" (data: rawptr, user: rawptr, index: u64, out: ^Raw_Tree) {
	context = handler_context
	row_tree(cast(proc(r: Row) -> Node)data, {index = int(index), data = user}, out)
}
@(private)
call_keyed_row :: proc "c" (data: rawptr, user: rawptr, key: u64, index: u64, at: rawptr, out: ^Raw_Tree) {
	context = handler_context
	row_tree(cast(proc(r: Row) -> Node)data, {index = int(index), key = key, at = Int(at), data = user}, out)
}
@(private)
call_heights :: proc "c" (data: rawptr, user: rawptr, count: u64, out: [^]f32) {
	context = handler_context
	height := cast(proc(r: Row) -> f32)data
	for i in 0 ..< int(count) {
		out[i] = height({index = i, data = user})
	}
}
@(private)
call_sticky :: proc "c" (data: rawptr, user: rawptr, count: u64, out: [^]bool) {
	context = handler_context
	sticky := cast(proc(r: Row) -> bool)data
	for i in 0 ..< int(count) {
		out[i] = sticky({index = i, data = user})
	}
}
@(private)
call_estimate :: proc "c" (data: rawptr, user: rawptr, index: u64, key: u64, width: f32) -> f32 {
	context = handler_context
	return (cast(proc(r: Row, width: f32) -> f32)data)({index = int(index), key = key, data = user}, width)
}
@(private)
call_keys :: proc "c" (data: rawptr, user: rawptr, count: u64, out: [^]u64) {
	context = handler_context
	key := cast(proc(r: Row) -> u64)data
	// A list of records' keys (`record_key`): its ids, read in one copy
	// rather than one call an item.
	if key == record_key {
		held := min(int(zgx_list_read(rawptr((^Items)(user)^), out, count)), int(count))
		for i in held ..< int(count) {out[i] = 0}
		return
	}
	for i in 0 ..< int(count) {
		out[i] = key({index = i, data = user})
	}
}

// Computed values: a state holding what a proc returns, the proc called
// again as a state it reads changes (and only then). Shown, picked by and
// counted as any state is; it lives until `release_computed`, or the app.
//
//	doubled := ui.computed(proc() -> int {return ui.get(count) * 2})
//	ui.text({"Twice: ", doubled})

@(private)
call_compute_int :: proc "c" (data, _: rawptr) -> i64 {
	context = handler_context
	return i64((cast(proc() -> int)data)())
}
@(private)
call_compute_int_with :: proc "c" (data, user: rawptr) -> i64 {
	context = handler_context
	return i64((cast(proc(_: rawptr) -> int)data)(user))
}
@(private)
call_compute_num :: proc "c" (data, _: rawptr) -> f64 {
	context = handler_context
	return (cast(proc() -> f64)data)()
}
@(private)
call_compute_num_with :: proc "c" (data, user: rawptr) -> f64 {
	context = handler_context
	return (cast(proc(_: rawptr) -> f64)data)(user)
}
@(private)
call_compute_bool :: proc "c" (data, _: rawptr) -> bool {
	context = handler_context
	return (cast(proc() -> bool)data)()
}
@(private)
call_compute_bool_with :: proc "c" (data, user: rawptr) -> bool {
	context = handler_context
	return (cast(proc(_: rawptr) -> bool)data)(user)
}

computed_int :: proc(f: proc() -> int) -> Int {
	return Int(zgx_computed_int_new(current_runtime, call_compute_int, rawptr(f), nil))
}
computed_int_with :: proc(f: proc(data: ^$T) -> int, data: ^T) -> Int {
	return Int(zgx_computed_int_new(current_runtime, call_compute_int_with, rawptr(f), data))
}
computed_num :: proc(f: proc() -> f64) -> Num {
	return Num(zgx_computed_num_new(current_runtime, call_compute_num, rawptr(f), nil))
}
computed_num_with :: proc(f: proc(data: ^$T) -> f64, data: ^T) -> Num {
	return Num(zgx_computed_num_new(current_runtime, call_compute_num_with, rawptr(f), data))
}
computed_bool :: proc(f: proc() -> bool) -> Bool {
	return Bool(zgx_computed_bool_new(current_runtime, call_compute_bool, rawptr(f), nil))
}
computed_bool_with :: proc(f: proc(data: ^$T) -> bool, data: ^T) -> Bool {
	return Bool(zgx_computed_bool_new(current_runtime, call_compute_bool_with, rawptr(f), data))
}
// A text: what `f` returns, copied as it returns (see `reactive_text`).
computed_str :: proc(f: proc() -> string) -> Str {
	return Str(zgx_computed_str_new(current_runtime, call_text_plain, rawptr(f), nil))
}
computed_str_with :: proc(f: proc(data: ^$T) -> string, data: ^T) -> Str {
	return Str(zgx_computed_str_new(current_runtime, call_text_with, rawptr(f), data))
}
computed :: proc {
	computed_int,
	computed_int_with,
	computed_num,
	computed_num_with,
	computed_bool,
	computed_bool_with,
	computed_str,
	computed_str_with,
}
// Stops a computed value: what shows it keeps its last value.
release_computed :: proc(s: $S) where S == Int || S == Num || S == Bool || S == Str {zgx_computed_release(rawptr(s))}

// A state following `s` once it has stayed unchanged for `ms` milliseconds
// (Luau's `ui.debounced(state, ms, { every })`): a search box's query, so
// what loads by it waits for the typing to stop. Each change begins one
// timer again (no frames meanwhile); with `every`, what reads it is told at
// each rest, even at the value it already held (a view scrolled away and
// back to where it last rested). `release_computed` stops it.
debounced_int :: proc(s: Int, ms: f64, every := false) -> Int {return Int(zgx_debounced_int(current_runtime, rawptr(s), ms, every))}
debounced_num :: proc(s: Num, ms: f64, every := false) -> Num {return Num(zgx_debounced_num(current_runtime, rawptr(s), ms, every))}
debounced_bool :: proc(s: Bool, ms: f64, every := false) -> Bool {return Bool(zgx_debounced_bool(current_runtime, rawptr(s), ms, every))}
debounced_str :: proc(s: Str, ms: f64, every := false) -> Str {return Str(zgx_debounced_str(current_runtime, rawptr(s), ms, every))}
debounced :: proc {
	debounced_int,
	debounced_num,
	debounced_bool,
	debounced_str,
}

// States: one pointer each, read and set by one call.

Int :: distinct rawptr
Num :: distinct rawptr
Bool :: distinct rawptr
// A text state: an input's text, a text's part.
Str :: distinct rawptr
// A list's scroll position, in points from its top.
Scroll :: distinct rawptr

@(private, thread_local)
current_runtime: Raw_Runtime

state_int :: proc(value: int) -> Int {return Int(zgx_state_int_new(current_runtime, i64(value)))}
state_num :: proc(value: f64) -> Num {return Num(zgx_state_num_new(current_runtime, value))}
state_bool :: proc(value: bool) -> Bool {return Bool(zgx_state_bool_new(current_runtime, value))}
state_str :: proc(value: string) -> Str {return Str(zgx_state_str_new(current_runtime, raw_data(value), uint(len(value))))}
// A list's scroll position, at `y` points.
scroll_state :: proc(y: f32 = 0) -> Scroll {return Scroll(zgx_state_f32_new(current_runtime, y))}
// A state holding `value`, on the app's (or the headless interface's) runtime.
state :: proc {
	state_int,
	state_num,
	state_bool,
	state_str,
}

get_int :: #force_inline proc(s: Int) -> int {return int(zgx_state_int_get(rawptr(s)))}
get_num :: #force_inline proc(s: Num) -> f64 {return zgx_state_num_get(rawptr(s))}
get_bool :: #force_inline proc(s: Bool) -> bool {return zgx_state_bool_get(rawptr(s))}
get_scroll :: #force_inline proc(s: Scroll) -> f32 {return zgx_state_f32_get(rawptr(s))}
// A text state's text, copied (into the temporary allocator unless given one).
get_str :: proc(s: Str, allocator := context.temp_allocator) -> string {
	room: Text_Room = ---
	n := int(zgx_state_str_get(rawptr(s), &room[0], len(room)))
	out, whole := text_out(&room, n, allocator)
	if !whole {zgx_state_str_get(rawptr(s), raw_data(out), uint(n))}
	return string(out)
}
// Where a text read copies first: most texts fit, read in one call. Not
// zeroed: only what a read writes is read.
@(private)
Text_Room :: [256]u8
// A text of `n` bytes read into `room`, made with `allocator`: no
// allocation for none, and whether it was all there (else the caller reads
// it again into what this made).
@(private)
text_out :: #force_inline proc(room: ^Text_Room, n: int, allocator: runtime.Allocator) -> (out: []u8, whole: bool) {
	if n == 0 {return nil, true}
	out, _ = runtime.mem_alloc_non_zeroed(n, 1, allocator)
	if n > len(room) {return out, false}
	copy(out, room[:n])
	return out, true
}
get :: proc {
	get_int,
	get_num,
	get_bool,
	get_scroll,
	get_str,
	get_text,
}

set_int :: #force_inline proc(s: Int, v: int) {zgx_state_int_set(rawptr(s), i64(v))}
set_num :: #force_inline proc(s: Num, v: f64) {zgx_state_num_set(rawptr(s), v)}
set_bool :: #force_inline proc(s: Bool, v: bool) {zgx_state_bool_set(rawptr(s), v)}
set_scroll :: #force_inline proc(s: Scroll, v: f32) {zgx_state_f32_set(rawptr(s), v)}
set_str :: #force_inline proc(s: Str, v: string) {zgx_state_str_set(rawptr(s), raw_data(v), uint(len(v)))}
set :: proc {
	set_int,
	set_num,
	set_bool,
	set_scroll,
	set_str,
	set_text,
}

add_int :: proc(s: Int, n: int) {set_int(s, get_int(s) + n)}
add_num :: proc(s: Num, n: f64) {set_num(s, get_num(s) + n)}
add :: proc {
	add_int,
	add_num,
}
toggle :: proc(s: Bool) {set_bool(s, !get_bool(s))}

// Handlers: an Odin proc, called directly in the context the app was made in.

@(private)
call_plain :: proc "c" (data: rawptr, _: rawptr) {
	context = handler_context
	(cast(proc())data)()
}
@(private)
call_with :: proc "c" (data: rawptr, user: rawptr) {
	context = handler_context
	(cast(proc(_: rawptr))data)(user)
}
@(private)
call_int :: proc "c" (data: rawptr, user: rawptr) {
	context = handler_context
	(cast(proc(_: Int))data)(Int(user))
}

on_click_plain :: proc(handler: proc()) -> Arg {
	return Prop{prop = EXTRA_ON_CLICK, tag = TAG_FN, a = u64(uintptr(rawptr(call_plain))), b = u64(uintptr(rawptr(handler)))}
}
on_click_data :: proc(handler: proc(data: rawptr), data: rawptr) -> Arg {
	return Prop {
		prop = EXTRA_ON_CLICK,
		tag = TAG_FN,
		a = u64(uintptr(rawptr(call_with))),
		b = u64(uintptr(rawptr(handler))),
		c = u64(uintptr(data)),
	}
}
// A handler given a pointer of its own type.
on_click_typed :: proc(handler: proc(data: ^$T), data: ^T) -> Arg {
	return on_click_data(cast(proc(_: rawptr))handler, data)
}
on_click_int :: proc(handler: proc(s: Int), s: Int) -> Arg {
	return Prop {
		prop = EXTRA_ON_CLICK,
		tag = TAG_FN,
		a = u64(uintptr(rawptr(call_int))),
		b = u64(uintptr(rawptr(handler))),
		c = u64(uintptr(s)),
	}
}
// Called as the element is clicked, or activated from the keyboard or by
// assistive technology.
on_click :: proc {
	on_click_plain,
	on_click_data,
	on_click_typed,
	on_click_int,
}

// Posting: a proc to run on the app's thread, from any thread (a network
// reader's, a worker's), at the loop's next turn, posts in the order made.
// It wakes the loop for them; nothing runs or wakes while nothing is
// posted. Posts made before the app runs wait, and run as it starts. Once
// it has ended a post runs nothing; its `free`, if given, is called once
// either way: after the proc, or in its place.
//
//	thread.create_and_start_with_poly_data(note, proc(n: ^Note) {
//		ui.post(add_remote, n, free_note)   // on the app's thread: add_remote(n), then free_note(n)
//	})

@(private)
Post_Pack :: struct {
	run:  proc(data: rawptr),
	free: proc(data: rawptr),
	data: rawptr,
}
@(private)
call_post :: proc "c" (data, _: rawptr) {
	context = handler_context
	pack := cast(^Post_Pack)data
	pack.run(pack.data)
}
// Called on the app's thread, or on the posting one if no app runs: there,
// in a context of its own.
@(private)
call_post_free :: proc "c" (data, _: rawptr) {
	context = handler_context if handler_context.allocator.procedure != nil else runtime.default_context()
	pack := cast(^Post_Pack)data
	if pack.free != nil {pack.free(pack.data)}
	free(pack, runtime.heap_allocator())
}
post_plain :: proc(f: proc()) {zgx_post(call_plain, rawptr(f), nil, nil)}
post_typed :: proc(f: proc(data: ^$T), data: ^T) {zgx_post(call_with, rawptr(f), data, nil)}
// `free` is called with `data` once, after `f` or in its place.
post_freed :: proc(f: proc(data: ^$T), data: ^T, free: proc(data: ^T)) {
	pack := new(Post_Pack, runtime.heap_allocator())
	pack^ = {cast(proc(_: rawptr))f, cast(proc(_: rawptr))free, data}
	zgx_post(call_post, pack, nil, call_post_free)
}
post :: proc {
	post_plain,
	post_typed,
	post_freed,
}

// Composition: an owner adds at the elements a selector names (`#id`,
// `.class`, `hook:name`, `role:button "Save"`: what `ui.id`, `ui.class`,
// `ui.hook`, `ui.role` and `ui.label` give), at once wherever they are
// mounted, here and in every script host on the runtime, until
// `retract` takes all it added back.
//
//	tools := ui.owner("tools")
//	ui.contribute(tools, "#save", .After, proc() -> ui.Node {return ui.text({"Saved?"})})
//	ui.contribute(tools, "#card", .Wrap, proc(el: ui.Node) -> ui.Node {return ui.column({ui.text({"New"}), el})})
//	ui.filter(tools, "#title", "text", proc(s: string) -> string {return "Draft: title"})
//	ui.retract(tools)

Owner :: distinct u64
Place :: enum u32 {
	Before,
	After,
	Replace,
	// Its first child, and its last.
	Prepend,
	Append,
	// Hidden as if it weren't there (no room, accessible node, focus, hits
	// or paint): `build` is never called. Shows again, its state kept, as
	// the owner is taken back.
	Remove,
	// Inside what a `proc(el: Node) -> Node` makes of it, `el` standing for
	// the element: wraps stack by priority, the lowest innermost, and the
	// element moves between them as they come and go, its state kept.
	Wrap,
}
Compose_Error :: enum i32 {
	None        = 0,
	// Taken back, or no owner.
	Stale_Owner = -1,
	// The target is no selector.
	Bad_Target  = -2,
	// The prop is none this filter takes.
	Bad_Prop    = -3,
	Failed      = -4,
}

// A new owner, named `name`: owners of one priority apply in their names'
// order.
owner :: proc(name: string) -> Owner {
	return Owner(zgx_owner_new(current_runtime, raw_data(name), uint(len(name))))
}

// A contribution's tree, made as an element it goes at mounts.
@(private)
contributed :: proc(build: proc(data: rawptr) -> Node, data: rawptr) -> Raw_View {
	b := builder()
	if b.left == {len(b.nodes), len(b.props), len(b.kids)} {
		clear(&b.nodes)
		clear(&b.props)
		clear(&b.kids)
		clear(&b.staged)
	}
	b.left = {}
	return take(build(data))
}
@(private)
call_build :: proc "c" (data, _: rawptr) -> Raw_View {
	context = handler_context
	return contributed(proc(f: rawptr) -> Node {return (cast(proc() -> Node)f)()}, data)
}
@(private)
Pack :: struct {
	build: proc(data: rawptr) -> Node,
	free:  proc(data: rawptr),
	data:  rawptr,
}
@(private)
call_build_with :: proc "c" (data, _: rawptr) -> Raw_View {
	context = handler_context
	pack := cast(^Pack)data
	return contributed(pack.build, pack.data)
}
@(private)
call_free_pack :: proc "c" (data, _: rawptr) {
	context = handler_context
	pack := cast(^Pack)data
	if pack.free != nil {pack.free(pack.data)}
	free(pack, runtime.heap_allocator())
}

// What `build` makes, put `place` each element `target` names, among other
// owners' by `priority` (lower first).
contribute_plain :: proc(o: Owner, target: string, place: Place, build: proc() -> Node, priority := 0) -> Compose_Error {
	return Compose_Error(
		zgx_contribute(current_runtime, u64(o), raw_data(target), uint(len(target)), u32(place), i32(priority), call_build, rawptr(build), nil, nil),
	)
}
// The same, `build` given `data`; `free`, if given, is called with it once,
// as the owner is taken back or the app ends (or at once, if refused).
contribute_with :: proc(
	o: Owner,
	target: string,
	place: Place,
	build: proc(data: ^$T) -> Node,
	data: ^T,
	free: proc(data: ^T) = nil,
	priority := 0,
) -> Compose_Error {
	pack := new(Pack, runtime.heap_allocator())
	pack^ = {cast(proc(_: rawptr) -> Node)build, cast(proc(_: rawptr))free, data}
	return Compose_Error(
		zgx_contribute(current_runtime, u64(o), raw_data(target), uint(len(target)), u32(place), i32(priority), call_build_with, pack, nil, call_free_pack),
	)
}
@(private)
call_wrap :: proc "c" (data, _: rawptr) -> Raw_View {
	context = handler_context
	return contributed(proc(f: rawptr) -> Node {
		return (cast(proc(el: Node) -> Node)f)(node(KIND_ORIGINAL, nil))
	}, data)
}
// Each element `target` names inside what `wrap` makes of `el`, the
// element (`place` is `.Wrap`; another is `.Bad_Prop`, nothing added).
contribute_wrap :: proc(o: Owner, target: string, place: Place, wrap: proc(el: Node) -> Node, priority := 0) -> Compose_Error {
	if place != .Wrap {return .Bad_Prop}
	return Compose_Error(
		zgx_contribute(current_runtime, u64(o), raw_data(target), uint(len(target)), u32(place), i32(priority), call_wrap, rawptr(wrap), nil, nil),
	)
}
contribute :: proc {
	contribute_plain,
	contribute_with,
	contribute_wrap,
}

@(private)
call_filter_text :: proc "c" (data, _: rawptr, text: [^]u8, text_len: uint, out: Raw_Text_Out) {
	context = handler_context
	got := (cast(proc(_: string) -> string)data)(string(text[:text_len]))
	zgx_text_out_set(out, raw_data(got), uint(len(got)))
}
@(private)
call_filter_bool :: proc "c" (data, _: rawptr, value: bool) -> bool {
	context = handler_context
	return (cast(proc(_: bool) -> bool)data)(value)
}
@(private)
call_filter_number :: proc "c" (data, _: rawptr, value: f64) -> f64 {
	context = handler_context
	return (cast(proc(_: f64) -> f64)data)(value)
}
@(private)
call_filter_handler :: proc "c" (data, _: rawptr) -> bool {
	context = handler_context
	return (cast(proc() -> bool)data)()
}

// Text prop `prop` ("text", "label", "tooltip", "class", a style written as
// text: a colour's "#rrggbbaa", "50%", or "order": the children's keys, each
// its id or else its place from 1, apart by spaces, given back in the order
// they go) of each element `target` names, as `f` gives it, after the filters
// before it by `priority`; where it has none, `f` is given "". Every element
// takes them, an Odin tree's too, its own value read back.
filter_text :: proc(o: Owner, target, prop: string, f: proc(text: string) -> string, priority := 0) -> Compose_Error {
	return Compose_Error(
		zgx_filter_text(
			current_runtime, u64(o), raw_data(target), uint(len(target)), raw_data(prop), uint(len(prop)),
			i32(priority), call_filter_text, rawptr(f), nil, nil,
		),
	)
}
// Yes-or-no prop `prop` ("hidden" or "disabled"), as `f` gives it.
filter_bool :: proc(o: Owner, target, prop: string, f: proc(value: bool) -> bool, priority := 0) -> Compose_Error {
	return Compose_Error(
		zgx_filter_bool(
			current_runtime, u64(o), raw_data(target), uint(len(target)), raw_data(prop), uint(len(prop)),
			i32(priority), call_filter_bool, rawptr(f), nil, nil,
		),
	)
}
// A style's number `prop` ("w", "opacity", "p"…), as `f` gives it: given the
// element's own, an Odin tree's read back (NaN where it sets none).
filter_number :: proc(o: Owner, target, prop: string, f: proc(value: f64) -> f64, priority := 0) -> Compose_Error {
	return Compose_Error(
		zgx_filter_number(
			current_runtime, u64(o), raw_data(target), uint(len(target)), raw_data(prop), uint(len(prop)),
			i32(priority), call_filter_number, rawptr(f), nil, nil,
		),
	)
}
// Handler `prop`, any of the 17 ("on_click", "on_press", "on_key", "on_hover"…):
// as it is called, the element's runs if `f` says so.
filter_handler :: proc(o: Owner, target, prop: string, f: proc() -> bool, priority := 0) -> Compose_Error {
	return Compose_Error(
		zgx_filter_handler(
			current_runtime, u64(o), raw_data(target), uint(len(target)), raw_data(prop), uint(len(prop)),
			i32(priority), call_filter_handler, rawptr(f), nil, nil,
		),
	)
}
// What a list (`each`, named by `id` or a class) shows of its items, as
// `f` gives it: its words (`items`' words, `key`'s keys, or places from 0;
// a script's list's numbers, or else its items' places from 0), returned
// in the order they show, after the filters before it by `priority`.
filter_items :: proc(o: Owner, target: string, f: proc(words: []u64) -> []u64, priority := 0) -> Compose_Error {
	return Compose_Error(
		zgx_filter_items(current_runtime, u64(o), raw_data(target), uint(len(target)), i32(priority), call_filter_items, rawptr(f), nil, nil),
	)
}
@(private)
call_filter_items :: proc "c" (data, _: rawptr, words: [^]u64, n: uint, out: Raw_Items_Out) {
	context = handler_context
	got := (cast(proc(_: []u64) -> []u64)data)(words[:n])
	zgx_items_out_set(out, raw_data(got), uint(len(got)))
}
filter :: proc {
	filter_text,
	filter_bool,
	filter_number,
	filter_handler,
	filter_items,
}

// Takes back all `o` added, at once wherever it shows; `o` is stale after.
retract :: proc(o: Owner) -> Compose_Error {return Compose_Error(zgx_retract(current_runtime, u64(o)))}

// Tokens: the standard ones are the generated enums; an app's own are named
// once, as it starts, from an enum of its own.
//
//	App_Token :: enum { Card, Card_Text }
//	tokens: [App_Token]ui.Token
//	ui.name_tokens(&tokens, "app")      // "app.card", "app.card_text"
//	ui.declare(tokens[.Card], "{surface.raised}")
//	ui.bg(tokens[.Card])
Token :: struct {
	id: u32,
}

// The token named `name` (`"app.card"`): named the first time it is asked for.
token :: proc(name: string) -> Token {return {zgx_token(raw_data(name), uint(len(name)))}}

// Names each of `E`'s members `<prefix>.<member>` in lower case
// (`Card_Text` → `app.card_text`), into `tokens`.
name_tokens :: proc(tokens: ^[$E]Token, prefix: string) {
	buf: [256]u8
	for member in E {
		name := enum_name(member)
		n := copy(buf[:], prefix)
		if n < len(buf) {buf[n] = '.'; n += 1}
		for c in transmute([]u8)name {
			if n >= len(buf) {break}
			buf[n] = c >= 'A' && c <= 'Z' ? c + ('a' - 'A') : c
			n += 1
		}
		tokens[member] = {zgx_token(&buf[0], uint(n))}
	}
}

@(private)
enum_name :: proc(value: $E) -> string {
	ti := runtime.type_info_base(type_info_of(E))
	if e, ok := ti.variant.(runtime.Type_Info_Enum); ok {
		for v, i in e.values {
			if i64(v) == i64(value) {return e.names[i]}
		}
	}
	return ""
}

// Declares `token`'s default as a theme expression (`"#1a2230"`,
// `"{surface.raised}"`, `"alpha({text.primary}, 0.6)"`), for every theme
// that doesn't set it.
declare :: proc(token: Token, expr: string) -> bool {
	return zgx_theme_declare(current_runtime, token.id, raw_data(expr), uint(len(expr)))
}
// Loads a theme file (JSON) and switches to it.
load_theme :: proc(path: string) -> bool {
	return zgx_theme_load(current_runtime, raw_data(path), uint(len(path)))
}
// Switches to the theme named `name` (`"zgx-light"`, or one loaded).
set_theme :: proc(name: string) -> bool {
	return zgx_theme_set(current_runtime, raw_data(name), uint(len(name)))
}

// An app: a window (`windows.odin`'s `Window`), run until it closes.

@(private, thread_local)
current_app: Raw_App

@(private)
Running :: struct {
	build: proc() -> Node,
}

@(private)
setup :: proc "c" (data: rawptr, app: Raw_App) {
	context = handler_context
	running := cast(^Running)data
	current_app = app
	current_runtime = zgx_app_runtime(app)
	zgx_app_render(app, take(running.build()))
}

// Opens a window and runs until the app quits (as its last window closes,
// unless `app.keep_running`), `build` making its interface (once: what
// changes, changes through states). 0 when it ran; 1 when it couldn't
// start; `RUN_BAD_APPLICATION_ID`.
run :: proc(window: Window, build: proc() -> Node, app: App_Options = {}) -> int {
	assert(zgx_abi() == ABI, "zgx: the library and these bindings are of different versions")
	handler_context = context
	running := Running{build}
	if app.application_id != "" {persist_storage(app_id = app.application_id)}
	raw := raw_app(window, app)
	ran := int(zgx_app_run_with(&raw, setup, &running))
	release_builder()
	return ran
}

// Headless: an interface with no window, for tests.

Headless :: distinct Raw_Headless

// With `ids`, elements are found by their `id` from now on (`click_target`,
// as a Luau test's): each named element built after is registered, as a
// script's and a Rust view's are.
headless :: proc(width: f32 = 800, height: f32 = 600, ids := false) -> Headless {
	assert(zgx_abi() == ABI, "zgx: the library and these bindings are of different versions")
	if ids {zgx_ids_on()}
	handler_context = context
	h := zgx_headless_new(width, height)
	current_runtime = zgx_headless_runtime(h)
	return Headless(h)
}
// Mounts the tree written so far, its root `root`, and lays it out.
mount :: proc(h: Headless, root: Node) {zgx_headless_mount(Raw_Headless(h), take(root))}
// Whether a text (or a paragraph, all its runs) shows exactly `s`.
has_text :: proc(h: Headless, s: string) -> bool {
	return zgx_headless_has_text(Raw_Headless(h), raw_data(s), uint(len(s)))
}
// Clicks the text showing exactly `s` (a button's label clicks its button).
click :: proc(h: Headless, s: string) -> bool {
	return zgx_headless_click_text(Raw_Headless(h), raw_data(s), uint(len(s)))
}
// Clicks what `target` names (Luau's test `click`): an element's `id`
// (found with `headless(ids = true)`), or a target as a Luau test's
// (`role=button "Archive"`, `text=Ada`). False if it names nothing
// mounted, or several.
click_target :: proc(h: Headless, target: string) -> bool {
	return zgx_headless_click_target(Raw_Headless(h), raw_data(target), uint(len(target)))
}
// Clicks row `n` (from 1, top to bottom) of those the list `list` (a
// target) has mounted, whatever it holds (Luau's test `click_row`).
click_row :: proc(h: Headless, list: string, n: int) -> bool {
	return zgx_headless_click_row(Raw_Headless(h), raw_data(list), uint(len(list)), u32(max(n, 0)))
}
// Clicks it with mouse button `button`, numbered as `Event.button` (4 back,
// 5 forward).
click_button :: proc(h: Headless, s: string, button: int) -> bool {
	return zgx_headless_click_button(Raw_Headless(h), raw_data(s), uint(len(s)), u32(button))
}
// Moves the pointer over the text showing exactly `s`.
hover_over :: proc(h: Headless, s: string) -> bool {
	return zgx_headless_hover_text(Raw_Headless(h), raw_data(s), uint(len(s)))
}
// Turns the wheel over the text showing exactly `s` by `dx`, `dy` points
// (positive `dy` scrolls content up, as a trackpad moving down does).
wheel_over :: proc(h: Headless, s: string, dx, dy: f32) -> bool {
	return zgx_headless_wheel_text(Raw_Headless(h), raw_data(s), uint(len(s)), dx, dy)
}
// Turns the wheel over what `target` names (as `click_target`'s: a code
// editor, a list, which have no one text to aim at) by `dx`, `dy` points,
// as Luau's test `scroll` does.
wheel_target :: proc(h: Headless, target: string, dx, dy: f32) -> bool {
	return zgx_headless_wheel_target(Raw_Headless(h), raw_data(target), uint(len(target)), dx, dy)
}
// Reports the system's display settings and the modifier keys held, as a
// desktop host does: what `prefers()` and `modifiers()` read.
report_system :: proc(h: Headless, prefers: bit_set[Preference;u32] = {}, held: bit_set[Held;u32] = {}) {
	zgx_headless_system(Raw_Headless(h), transmute(u32)prefers, transmute(u32)held)
}
// Pastes the clipboard (`clipboard_write`'s) into the focused input (else
// the first, clicked), as a person's paste does: its `on_paste` hears it
// first. False if there is no input.
paste :: proc(h: Headless) -> bool {return zgx_headless_paste(Raw_Headless(h))}
// Sockets opened from now on reach a peer answering each message with
// itself ("end" ends the connection, "fail" fails it), not the network;
// false: the network again.
echo_sockets :: proc(h: Headless, on := true) {zgx_headless_sockets(Raw_Headless(h), on)}
// Save dialogs answer as if the person took the suggested name in folder
// `dir` ("": none again, each saying there are no dialogs).
answer_saves_in :: proc(h: Headless, dir: string) {zgx_headless_save_into(Raw_Headless(h), raw_str(dir))}
@(private)
call_saved :: proc "c" (data: rawptr, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	(cast(proc(path: string))data)(string(at[:len]))
}
// A download as a page starts one (`url`, `name`, `mime`), for a test of
// what answers it: `saved` hears where it was saved ("" cancelled), the
// path lent for the call; one saved finishes at once.
test_download :: proc(url, name, mime: string, saved: proc(path: string)) -> Download {
	return {zgx_headless_download(call_saved, rawptr(saved), nil), url, name, mime}
}
// Presses and lets go the key named `name` ("Tab", "ArrowDown", "Escape",
// "F5", a character) where the focus is, `held` (of Shift, Ctrl, Alt,
// Meta, and Cmd: Meta on macOS, Ctrl elsewhere) held; false if no key
// has that name.
press_key :: proc(h: Headless, name: string, held: bit_set[Held;u32] = {}) -> bool {
	return zgx_headless_key(Raw_Headless(h), raw_data(name), uint(len(name)), transmute(u32)held)
}
// Steps back (or forward) over the text showing exactly `s`, as a
// trackpad's swipe between pages there does; whether something took it.
swipe :: proc(h: Headless, s: string, forward := false) -> bool {
	return zgx_headless_swipe_text(Raw_Headless(h), raw_data(s), uint(len(s)), forward)
}
// Drags from the text showing exactly `from` to the one showing `to`, and
// lets go there.
drag_to :: proc(h: Headless, from, to: string) -> bool {
	return zgx_headless_drag_text(Raw_Headless(h), raw_data(from), uint(len(from)), raw_data(to), uint(len(to)))
}
// Drags from the text showing exactly `from` to (`x`, `y`) and lets go
// there: outside the interface, over none of the app's windows, as a tab
// is torn off.
drag_out :: proc(h: Headless, from: string, x, y: f32) -> bool {
	return zgx_headless_drag_out(Raw_Headless(h), raw_data(from), uint(len(from)), x, y)
}
// Where the text showing exactly `s` is laid out (`up` levels above it: 1,
// the button a label is in), as x, y, width and height.
headless_bounds :: proc(h: Headless, s: string, up := 0) -> (rect: [4]f32, ok: bool) {
	ok = zgx_headless_bounds(Raw_Headless(h), raw_data(s), uint(len(s)), u32(up), &rect)
	return
}
// The first scrollbar shown: its track's box and its thumb's as drawn (0
// tall while hidden), each x, y, width, height.
headless_scrollbar :: proc(h: Headless) -> (track, thumb: [4]f32, ok: bool) {
	out: [8]f32
	ok = zgx_headless_scrollbar(Raw_Headless(h), &out)
	return {out[0], out[1], out[2], out[3]}, {out[4], out[5], out[6], out[7]}, ok
}
// What assistive technology hears of a node: `describe(h, "Save", 1)`,
// the button whose label is "Save". Its texts are lent until the next call.
Semantics :: struct {
	role, name, value, description, error: string,
	checked, selected, expanded, pressed:  Maybe(bool),
	hidden, modal, radio_item:             bool,
	// 0 for none.
	level:                                 int,
	live:                                  Live,
	numeric:                               Maybe(f64),
}
@(private)
Raw_Semantics :: struct {
	role, name, value, description, error: Raw_Str,
	states, level, live:                   u32,
	numeric:                               f64,
}
// What the node holding the text showing exactly `s` (`up` levels above
// it) tells assistive technology; not ok if no text shows it.
describe :: proc {
	describe_text,
	describe_ref,
}
describe_text :: proc(h: Headless, s: string, up := 0) -> (out: Semantics, ok: bool) {
	raw: Raw_Semantics
	ok = zgx_headless_semantics(Raw_Headless(h), raw_data(s), uint(len(s)), u32(up), &raw)
	return semantics_of(raw), ok
}
// The same of the first element holding `r` (an input, whose text no text
// shows); not ok while none is mounted.
describe_ref :: proc(h: Headless, r: Ref) -> (out: Semantics, ok: bool) {
	raw: Raw_Semantics
	ok = zgx_headless_semantics_ref(Raw_Headless(h), rawptr(r), &raw)
	return semantics_of(raw), ok
}
@(private)
semantics_of :: proc(raw: Raw_Semantics) -> (out: Semantics) {
	str :: proc(r: Raw_Str) -> string {return string(r.at[:r.len])}
	known :: proc(states, on, set: u32) -> Maybe(bool) {
		if states & set == 0 {return nil}
		return states & on != 0
	}
	out = {
		role        = str(raw.role),
		name        = str(raw.name),
		value       = str(raw.value),
		description = str(raw.description),
		error       = str(raw.error),
		checked     = known(raw.states, 1, 2),
		selected    = known(raw.states, 4, 8),
		expanded    = known(raw.states, 16, 32),
		pressed     = known(raw.states, 64, 128),
		hidden      = raw.states & 256 != 0,
		modal       = raw.states & 512 != 0,
		radio_item  = raw.states & 1024 != 0,
		level       = int(raw.level),
		live        = Live(raw.live),
	}
	if raw.states & 2048 != 0 {out.numeric = raw.numeric}
	return
}
// Moves the headless interface's time on by `ms` milliseconds: each timer
// due by then fires, in order, and what it changed is laid out.
wait :: proc(h: Headless, ms: f64) {zgx_headless_wait(Raw_Headless(h), ms)}
// The headless display's refreshes a second, `hz` (0: 60, as by default):
// what waits for frames (an animation, a frame measure) is given one each
// refresh `wait` passes.
headless_frames :: proc(h: Headless, hz: f64) {zgx_headless_frames(Raw_Headless(h), hz)}
// Types `s` into the focused input (else the first, clicked), each "\n"
// pressing Enter.
type_text :: proc(h: Headless, s: string) -> bool {
	return zgx_headless_type(Raw_Headless(h), raw_data(s), uint(len(s)))
}
destroy :: proc(h: Headless) {
	zgx_headless_free(Raw_Headless(h))
	current_runtime = nil
	release_builder()
}
