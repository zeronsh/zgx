package zgx

// Layout animations, as Luau's `layout` and `layout_id`: what layout
// changes eases on the compositor, with no layout pass and no Odin run a
// frame.
//
//     ui.div({ui.layout(), ui.layout_clip(), …})       // its height eases
//     ui.div({ui.layout(.Position), …})                 // its moves ease
//     ui.div({ui.layout_id("selection"), …})            // a shared element

// What of an element's layout animates.
Layout :: enum u32 {
	// Its height eases to its content's (Luau's `layout = true`).
	Height   = 1,
	Width    = 2,
	Size     = 3,
	// Where layout puts it eases, its size taken at once.
	Position = 4,
}
// Its layout's changes animate: its height's by default.
layout :: proc(what := Layout.Height) -> Prop {return {prop = EXTRA_LAYOUT, word = u32(what)}}
// How long they take, in ms: a spring's own settling time without.
layout_duration :: proc(ms: f32) -> Prop {return area_num(EXTRA_LAYOUT_DURATION, ms)}
// Their ease, by name (`"outQuint"`, `"spring(1, 80, 10, 0)"`): the default
// a spring with a little bounce.
layout_ease :: proc(ease: string) -> Prop {
	return {prop = EXTRA_LAYOUT_EASE, tag = TAG_STR, a = u64(uintptr(raw_data(ease))), b = u64(len(ease))}
}
// Its size grows from nothing as it first shows.
layout_enter :: proc(on := true) -> Prop {return area_flag(EXTRA_LAYOUT_ENTER, on)}
// Its content is clipped to its easing size.
layout_clip :: proc(on := true) -> Prop {return area_flag(EXTRA_LAYOUT_CLIP, on)}
// An element showing as another with the same id goes away moves and
// scales from where that one showed: a tab's underline, a card opening.
layout_id :: proc(id: string) -> Prop {
	return {prop = EXTRA_LAYOUT_ID, tag = TAG_STR, a = u64(uintptr(raw_data(id))), b = u64(len(id))}
}
