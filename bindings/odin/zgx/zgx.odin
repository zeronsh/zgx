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
package zgx

import "base:runtime"

// An element written into the tree being built: its place in it.
Node :: distinct u32

// A style, a handler or another property: what an element is given.
Prop :: distinct Raw_Prop

// What an element takes: properties, children and words.
Arg :: union {
	Prop,
	Node,
	string,
	Int,
	Num,
}

// The tree being written: nodes after their children, their properties,
// their children's places. Kept between trees, so writing one allocates
// nothing once they have grown.
@(private)
Builder :: struct {
	nodes: [dynamic]Raw_Node,
	props: [dynamic]Raw_Prop,
	kids:  [dynamic]u32,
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
	}
	return b
}

@(private)
release_builder :: proc() {
	delete(building.nodes)
	delete(building.props)
	delete(building.kids)
	building = {}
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
node :: proc(kind: u16, args: []Arg) -> Node {
	b := builder()
	// A string given to a container is a text child: written first, so
	// this node's properties stay together.
	words: [16]Node
	words_len := 0
	if kind != KIND_TEXT {
		for arg in args {
			if s, ok := arg.(string); ok && words_len < len(words) {
				append(&b.props, string_prop(EXTRA_TEXT, s))
				append(&b.nodes, Raw_Node{kind = KIND_TEXT, props = u32(len(b.props) - 1), props_len = 1})
				words[words_len] = Node(len(b.nodes) - 1)
				words_len += 1
			}
		}
	}
	props := u32(len(b.props))
	kids := u32(len(b.kids))
	next_word := 0
	for arg in args {
		switch v in arg {
		case Prop:
			append(&b.props, Raw_Prop(v))
		case Node:
			append(&b.kids, u32(v))
		case string:
			if kind == KIND_TEXT {
				append(&b.props, string_prop(EXTRA_TEXT, v))
			} else if next_word < words_len {
				append(&b.kids, u32(words[next_word]))
				next_word += 1
			}
		case Int:
			append(&b.props, Raw_Prop{prop = EXTRA_TEXT, tag = TAG_STATE_INT, a = u64(uintptr(v))})
		case Num:
			append(&b.props, Raw_Prop{prop = EXTRA_TEXT, tag = TAG_STATE_NUM, a = u64(uintptr(v))})
		}
	}
	append(
		&b.nodes,
		Raw_Node {
			kind = kind,
			props = props,
			props_len = u32(len(b.props)) - props,
			kids = kids,
			kids_len = u32(len(b.kids)) - kids,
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

// Selectors, for what targets elements: carried with the element.
id :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_ID, name))}
class :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_CLASS, name))}
hook :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_HOOK, name))}
role :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_ROLE, name))}
label :: proc(name: string) -> Prop {return Prop(string_prop(EXTRA_LABEL, name))}

// Elements.

column :: proc(args: []Arg) -> Node {return node(KIND_COLUMN, args)}
row :: proc(args: []Arg) -> Node {return node(KIND_ROW, args)}
div :: proc(args: []Arg) -> Node {return node(KIND_DIV, args)}
button :: proc(args: []Arg) -> Node {return node(KIND_BUTTON, args)}
// A text: its words and states in order (`ui.text({ "Count: ", count })`),
// a state's part following it as it is set.
text :: proc(args: []Arg) -> Node {return node(KIND_TEXT, args)}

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
	return view
}

// States: one pointer each, read and set by one call.

Int :: distinct rawptr
Num :: distinct rawptr
Bool :: distinct rawptr

@(private, thread_local)
current_runtime: Raw_Runtime

state_int :: proc(value: int) -> Int {return Int(zgx_state_int_new(current_runtime, i64(value)))}
state_num :: proc(value: f64) -> Num {return Num(zgx_state_num_new(current_runtime, value))}
state_bool :: proc(value: bool) -> Bool {return Bool(zgx_state_bool_new(current_runtime, value))}
// A state holding `value`, on the app's (or the headless interface's) runtime.
state :: proc {
	state_int,
	state_num,
	state_bool,
}

get_int :: #force_inline proc(s: Int) -> int {return int(zgx_state_int_get(rawptr(s)))}
get_num :: #force_inline proc(s: Num) -> f64 {return zgx_state_num_get(rawptr(s))}
get_bool :: #force_inline proc(s: Bool) -> bool {return zgx_state_bool_get(rawptr(s))}
get :: proc {
	get_int,
	get_num,
	get_bool,
}

set_int :: #force_inline proc(s: Int, v: int) {zgx_state_int_set(rawptr(s), i64(v))}
set_num :: #force_inline proc(s: Num, v: f64) {zgx_state_num_set(rawptr(s), v)}
set_bool :: #force_inline proc(s: Bool, v: bool) {zgx_state_bool_set(rawptr(s), v)}
set :: proc {
	set_int,
	set_num,
	set_bool,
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
	on_click_int,
}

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

// An app: a window, run until it closes.

Window :: struct {
	title:  string,
	width:  f64,
	height: f64,
}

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

// Opens a window and runs until it closes, `build` making its interface
// (once: what changes, changes through states). 0 when it ran.
run :: proc(window: Window, build: proc() -> Node) -> int {
	assert(zgx_abi() == ABI, "zgx: the library and these bindings are of different versions")
	handler_context = context
	running := Running{build}
	raw := Raw_Window{raw_data(window.title), uint(len(window.title)), window.width, window.height}
	ran := int(zgx_app_run(&raw, setup, &running))
	release_builder()
	return ran
}

// Headless: an interface with no window, for tests.

Headless :: distinct Raw_Headless

headless :: proc(width: f32 = 800, height: f32 = 600) -> Headless {
	assert(zgx_abi() == ABI, "zgx: the library and these bindings are of different versions")
	handler_context = context
	h := zgx_headless_new(width, height)
	current_runtime = zgx_headless_runtime(h)
	return Headless(h)
}
// Mounts the tree written so far, its root `root`, and lays it out.
mount :: proc(h: Headless, root: Node) {zgx_headless_mount(Raw_Headless(h), take(root))}
// Whether a text shows exactly `s`.
has_text :: proc(h: Headless, s: string) -> bool {
	return zgx_headless_has_text(Raw_Headless(h), raw_data(s), uint(len(s)))
}
// Clicks the text showing exactly `s` (a button's label clicks its button).
click :: proc(h: Headless, s: string) -> bool {
	return zgx_headless_click_text(Raw_Headless(h), raw_data(s), uint(len(s)))
}
destroy :: proc(h: Headless) {
	zgx_headless_free(Raw_Headless(h))
	current_runtime = nil
	release_builder()
}
