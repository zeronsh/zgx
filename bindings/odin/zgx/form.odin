package zgx

import "base:intrinsics"
import "base:runtime"

// A form: its fields and its submit, as React Hook Form keeps them (Luau's
// `ui.form`). Fields are an enum's values, each with its first value (its
// type, its state's: text, a number, a whole number or a flag); a control
// given `ui.field(ui.form_field(f, Field.Email))` binds to one.
//
//	Field :: enum {Name, Email, Role}
//	f := ui.form(
//		[Field]ui.Form_Value{.Name = "", .Email = "", .Role = "Engineer"},
//		#partial [Field]ui.Form_Check{
//			.Name = proc(f: ^ui.Form) -> string {
//				return "A name is required" if ui.get(ui.form_str(f, Field.Name)) == "" else ""
//			},
//		},
//		{submit = save},
//	)
//	ui.input({ui.label("Name"), ui.field(ui.form_field(f, Field.Name))})
//	ui.button({"Save", ui.disabled(f.pending), ui.on_click(ui.form_submit, f)})
//
// A check runs as its field changes, and as another field it reads does.
// A field's `error` is its problem once it has been left or a submit was
// tried: what to show. `submit` is called once every check passes, the
// form `pending` until the app says it's done (`form_done`): at once, or
// later, as a request answers.
Form :: struct {
	// Every check passes; a submit has been tried; a submit is under way; a
	// field differs from what it was filled with (tracked).
	valid, attempted, pending, dirty: Bool,
	// What the last submit failed with ("" for nothing).
	failure:                          Str,
	// The app's.
	data:                             rawptr,
	cells:                            []Form_Cell,
	first:                            int,
	options:                          Form_Options,
	// One more at each reset or fill: what each field's `dirty` follows.
	resets:                           Int,
	ticket:                           Form_Ticket,
	effects:                          [dynamic]Effect,
	allocator:                        runtime.Allocator,
}
// A field's value: its first, its type its state's.
Form_Value :: union {
	string,
	f64,
	int,
	bool,
}
// A field's check: what is wrong with it ("" for nothing). It reads the
// form's states (`get(form_str(f, Field.Name))`), and runs again as they
// change.
Form_Check :: proc(f: ^Form) -> string
// Which submit `form_done` answers: a cancelled or older one isn't heard.
Form_Ticket :: distinct u64
Form_Options :: struct {
	// Called once every check passes; the form is `pending` until
	// `form_done(f, ticket)`. Without one, a submit is done at once.
	submit:     proc(f: ^Form, ticket: Form_Ticket),
	// Called as a submit is done without a failure: to reset the form to
	// what was saved (`form_reset`).
	on_success: proc(f: ^Form),
	// Run now and again as what it reads changes, to fill fields from a
	// loaded record (`form_fill`): a field takes the new value unless it
	// has been edited, so nothing typed is overwritten.
	values:     proc(f: ^Form),
	data:       rawptr,
}
// A field, as the form keeps it: the `Form_Field` controls bind to, its
// problem now, whether it differs from what it was filled with, and that.
Form_Cell :: struct {
	using field: Form_Field,
	problem:     Str,
	dirty:       Bool,
	check:       Form_Check,
	filled:      Form_Value,
	form:        ^Form,
}

// A form of `fields`, each checked by `checks`' (nil for none), or none.
form :: proc {
	form_checked,
	form_unchecked,
}
form_unchecked :: proc(fields: [$F]Form_Value, options := Form_Options{}, allocator := context.allocator) -> ^Form where intrinsics.type_is_enum(F) {
	return form_checked(fields, [F]Form_Check{}, options, allocator)
}
form_checked :: proc(fields: [$F]Form_Value, checks: [F]Form_Check, options := Form_Options{}, allocator := context.allocator) -> ^Form where intrinsics.type_is_enum(F) {
	f := new(Form, allocator)
	f.allocator = allocator
	f.options = options
	f.data = options.data
	f.first = int(min(F))
	f.cells = make([]Form_Cell, len(F), allocator)
	f.effects = make([dynamic]Effect, allocator)
	f.attempted = state(false)
	f.pending = state(false)
	f.failure = state("")
	f.resets = state(0)
	// Every state first: a check reads its others'.
	for value, name in fields {
		c := &f.cells[int(name) - f.first]
		c.form = f
		c.check = checks[name]
		c.filled = owned(value, allocator)
		switch v in value {
		case string: c.value_tag, c.value = TAG_STATE_STR, rawptr(state(v))
		case f64: c.value_tag, c.value = TAG_STATE_NUM, rawptr(state(v))
		case int: c.value_tag, c.value = TAG_STATE_INT, rawptr(state(v))
		case bool: c.value_tag, c.value = TAG_STATE_BOOL, rawptr(state(v))
		case: panic("zgx: a form's field needs its first value")
		}
		c.touched = state(false)
		c.error = state("")
		c.problem = state("")
		c.ref = ref()
		c.submit = proc "c" (data, _: rawptr) {
			context = handler_context
			form_submit((^Form)(data))
		}
		c.data = f
	}
	for &c in f.cells {
		c.dirty = computed(proc(c: ^Form_Cell) -> bool {
				get(c.form.resets)
				return !same(c, c.filled, true)
			}, &c)
		if c.check != nil {
			append(&f.effects, effect(proc(c: ^Form_Cell) {set(c.problem, c.check(c.form))}, &c))
		}
		append(&f.effects, effect(proc(c: ^Form_Cell) {
				shown := get(c.touched) || get(c.form.attempted)
				set(c.error, get(c.problem) if shown else "")
			}, &c))
	}
	f.valid = computed(proc(f: ^Form) -> bool {
			for c in f.cells {if get(c.problem) != "" {return false}}
			return true
		}, f)
	f.dirty = computed(proc(f: ^Form) -> bool {
			for c in f.cells {if get(c.dirty) {return true}}
			return false
		}, f)
	if options.values != nil {
		append(&f.effects, effect(proc(f: ^Form) {f.options.values(f)}, f))
	}
	return f
}
release_form :: proc(f: ^Form) {
	context.allocator = f.allocator
	form_cancel(f)
	for e in f.effects {release_effect(e)}
	delete(f.effects)
	release_computed(f.valid)
	release_computed(f.dirty)
	for &c in f.cells {
		release_computed(c.dirty)
		release_ref(c.ref)
		if s, ok := c.filled.(string); ok {delete(s)}
	}
	delete(f.cells)
	free(f)
}

// Field `name`: what `ui.field` binds a control to.
form_field :: proc(f: ^Form, name: $F) -> ^Form_Field where intrinsics.type_is_enum(F) {return &f.cells[int(name) - f.first].field}
// Its value's state, of its first value's type.
form_str :: proc(f: ^Form, name: $F) -> Str where intrinsics.type_is_enum(F) {return Str(value_of(f, int(name), TAG_STATE_STR))}
form_num :: proc(f: ^Form, name: $F) -> Num where intrinsics.type_is_enum(F) {return Num(value_of(f, int(name), TAG_STATE_NUM))}
form_int :: proc(f: ^Form, name: $F) -> Int where intrinsics.type_is_enum(F) {return Int(value_of(f, int(name), TAG_STATE_INT))}
form_bool :: proc(f: ^Form, name: $F) -> Bool where intrinsics.type_is_enum(F) {return Bool(value_of(f, int(name), TAG_STATE_BOOL))}
// What to show of what's wrong with it: its problem once it has been left
// or a submit was tried ("" for nothing).
form_error :: proc(f: ^Form, name: $F) -> Str where intrinsics.type_is_enum(F) {return f.cells[int(name) - f.first].error}
// What its check says now, shown or not.
form_problem :: proc(f: ^Form, name: $F) -> Str where intrinsics.type_is_enum(F) {return f.cells[int(name) - f.first].problem}
// Whether it has been left.
form_touched :: proc(f: ^Form, name: $F) -> Bool where intrinsics.type_is_enum(F) {return f.cells[int(name) - f.first].touched}
// Whether it differs from what it was filled with, or last reset to.
form_dirty :: proc(f: ^Form, name: $F) -> Bool where intrinsics.type_is_enum(F) {return f.cells[int(name) - f.first].dirty}

// Checks every field: one wrong shows so, and the first wrong (top, then
// left) takes focus; all fine, calls `submit`. A handler as it is
// (`ui.on_click(ui.form_submit, f)`). Nothing while a submit is under way.
form_submit :: proc(f: ^Form) {
	if peek(f.pending) {return}
	set(f.attempted, true)
	if !peek(f.valid) {
		first: ^Form_Cell
		at: [4]f32
		for &c in f.cells {
			if peek(c.problem) == "" {continue}
			r, ok := ref_bounds(c.ref)
			if !ok {continue}
			if first == nil || r.y < at.y || (r.y == at.y && r.x < at.x) {first, at = &c, r}
		}
		if first != nil {focus(first.ref)}
		return
	}
	f.ticket += 1
	set(f.failure, "")
	if f.options.submit == nil {
		finish(f)
		return
	}
	set(f.pending, true)
	f.options.submit(f, f.ticket)
}
// Submit `ticket` is done: failed with `failure`, or not ("" for none,
// then `on_success`). Not heard (false) for a cancelled or older submit.
form_done :: proc(f: ^Form, ticket: Form_Ticket, failure := "") -> bool {
	if ticket != f.ticket || !peek(f.pending) {return false}
	set(f.pending, false)
	if failure != "" {
		set(f.failure, failure)
		return true
	}
	finish(f)
	return true
}
// Stops a submit under way (a Cancel button): not `pending` any more, and
// its `form_done` isn't heard.
form_cancel :: proc(f: ^Form) {
	if !peek(f.pending) {return}
	f.ticket += 1
	set(f.pending, false)
}
// Back to the values it was filled with, nothing shown wrong.
form_reset :: proc(f: ^Form) {
	batch(proc(f: ^Form) {
		for &c in f.cells {
			put(&c, c.filled)
			set(c.touched, false)
		}
		set(f.attempted, false)
		set(f.failure, "")
		bump(f.resets)
	}, f)
}
// Field `name` filled with `value` (a loaded record's): what it is reset
// to and differs from; it takes it unless it has been edited.
form_fill :: proc(f: ^Form, name: $F, value: Form_Value) where intrinsics.type_is_enum(F) {
	c := &f.cells[int(name) - f.first]
	if !same(c, value, false) {
		edited := !same(c, c.filled, false)
		if s, ok := c.filled.(string); ok {delete(s, f.allocator)}
		c.filled = owned(value, f.allocator)
		if !edited {put(c, value)}
	}
	bump(f.resets)
}

// One more, read and not followed: a fill runs in the app's `values`
// effect, which would otherwise follow what it sets, and run again.
@(private = "file")
bump :: proc(s: Int) {set(s, peek(s) + 1)}
@(private = "file")
finish :: proc(f: ^Form) {
	if f.options.on_success != nil {f.options.on_success(f)}
}
@(private = "file")
value_of :: proc(f: ^Form, name: int, tag: u8) -> rawptr {
	c := &f.cells[name - f.first]
	assert(c.value_tag == tag, "zgx: a form field read as another type than its first value's")
	return c.value
}
@(private = "file")
owned :: proc(v: Form_Value, allocator: runtime.Allocator) -> Form_Value {
	if s, ok := v.(string); ok {
		out := make([]u8, len(s), allocator)
		copy(out, s)
		return string(out)
	}
	return v
}
// Whether the field's value is `v` (read and followed, or not).
@(private = "file")
same :: proc(c: ^Form_Cell, v: Form_Value, tracked: bool) -> bool {
	switch x in v {
	case string: return (get(Str(c.value)) if tracked else peek(Str(c.value))) == x
	case f64: return (get(Num(c.value)) if tracked else peek(Num(c.value))) == x
	case int: return (get(Int(c.value)) if tracked else peek(Int(c.value))) == x
	case bool: return (get(Bool(c.value)) if tracked else peek(Bool(c.value))) == x
	}
	return false
}
@(private = "file")
put :: proc(c: ^Form_Cell, v: Form_Value) {
	switch x in v {
	case string: set(Str(c.value), x)
	case f64: set(Num(c.value), x)
	case int: set(Int(c.value), x)
	case bool: set(Bool(c.value), x)
	}
}
