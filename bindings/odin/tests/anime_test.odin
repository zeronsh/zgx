// anime: named elements animated by ui.animate, frame by frame in Rust.
package zgx_test

import "core:testing"
import ui "lib:zgx"

Anime_Seen :: struct {
	completed, began: int,
	last:             ui.Animation,
}
anime_seen: Anime_Seen
anime_completed :: proc(a: ui.Animation) {anime_seen.completed += 1; anime_seen.last = a}
anime_began :: proc(a: ui.Animation) {anime_seen.began += 1}
wider_each :: proc(index, count: int, data: rawptr) -> f64 {return 60 + 20 * f64(index)}

@(test)
an_animation_moves_what_it_names :: proc(t: ^testing.T) {
	anime_seen = {}
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})}),
		ui.column({ui.class("dot"), ui.w(10), ui.text({"dot one"})}),
		ui.column({ui.class("dot"), ui.w(10), ui.text({"dot two"})}),
	}))
	a := ui.animate("#card", {{"width", 200}}, {duration = 300, ease = "linear", on_begin = anime_began, on_complete = anime_completed})
	testing.expect(t, a != nil)
	testing.expect_value(t, ui.animation_duration(a), 300)
	ui.wait(h, 150)
	r, ok := ui.headless_bounds(h, "card", 1)
	testing.expect(t, ok)
	testing.expectf(t, r[2] > 80 && r[2] < 160, "half way, got %v", r[2])
	testing.expect(t, !ui.animation_completed(a))
	ui.wait(h, 300)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 200)
	testing.expect(t, ui.animation_completed(a))
	testing.expect_value(t, anime_seen.began, 1)
	testing.expect_value(t, anime_seen.completed, 1)
	testing.expect_value(t, anime_seen.last, a)
	// Back again, from where it is.
	ui.animation_reverse(a)
	ui.wait(h, 400)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 40)
	ui.release_animation(a)

	// A value per target, and keyframes; paused, then sought.
	b := ui.animate(".dot", {{"width", ui.Per_Target{f = wider_each}}}, {duration = 100, paused = true})
	testing.expect(t, ui.animation_paused(b))
	ui.animation_seek(b, 100)
	ui.wait(h, 20)
	one, _ := ui.headless_bounds(h, "dot one", 1)
	two, _ := ui.headless_bounds(h, "dot two", 1)
	testing.expect_value(t, one[2], 60)
	testing.expect_value(t, two[2], 80)
	ui.release_animation(b)
	c := ui.animate("#card", {{"width", []ui.Anime_Value{100, 300, 120}}}, {duration = 200, ease = "linear"})
	ui.wait(h, 300)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 120)
	ui.release_animation(c)

	// Set now, and a target nothing names animates nothing.
	testing.expect(t, ui.set_now("#card", {{"width", 64}}))
	ui.wait(h, 1)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 64)
	d := ui.animate("#nothing", {{"width", 10}})
	ui.wait(h, 50)
	testing.expect(t, d != nil)
	ui.release_animation(d)
	// A property that isn't one says why as it builds, and animates nothing.
	e := ui.animate("#card", {{"sideways", 10}}, {duration = 50})
	ui.wait(h, 100)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 64)
	ui.release_animation(e)
}

// Each interface a thread shows animates, the first's engine gone with it.
// A number state animates as a Luau state does (its number, whatever the
// property is named), and named states as a Luau table's fields.
@(test)
an_animation_moves_states_and_fields :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	count, x, y := ui.state_num(0), ui.state_num(10), ui.state_num(0)
	ui.mount(h, ui.text({"x"}))
	a := ui.animate(count, {{"value", 100}}, {duration = 200, ease = "linear"})
	b := ui.animate(ui.Anime_Fields{{"x", x}, {"y", y}}, {{"x", 50}, {"y", -20}}, {duration = 200, ease = "linear"})
	testing.expect(t, a != nil && b != nil)
	defer {ui.release_animation(a); ui.release_animation(b)}
	ui.wait(h, 100)
	testing.expectf(t, ui.get(count) > 25 && ui.get(count) < 75, "half way, got %v", ui.get(count))
	ui.wait(h, 200)
	testing.expect_value(t, ui.get(count), 100)
	testing.expect_value(t, ui.get(x), 50)
	testing.expect_value(t, ui.get(y), -20)
	// Set now, by name.
	testing.expect(t, ui.set_now(ui.Anime_Fields{{"x", x}}, {{"x", 7}}))
	testing.expect_value(t, ui.get(x), 7)
	testing.expect(t, ui.set_now(count, {{"n", 3}}))
	testing.expect_value(t, ui.get(count), 3)
	// In a timeline: the state, then a field after it.
	tl := ui.timeline(defaults = ui.Animate{duration = 100, ease = "linear"})
	defer ui.release_animation(tl)
	testing.expect(t, ui.timeline_add(tl, count, {{"value", 13}}))
	testing.expect(t, ui.timeline_add(tl, ui.Anime_Fields{{"y", y}}, {{"y", 0}}))
	testing.expect_value(t, ui.animation_duration(tl), 200)
	ui.wait(h, 300)
	testing.expect_value(t, ui.get(count), 13)
	testing.expect_value(t, ui.get(y), 0)
	// A second animation of the same state takes it from the first, as a
	// Luau state's does.
	slow := ui.animate(count, {{"value", 1000}}, {duration = 1000, ease = "linear"})
	defer ui.release_animation(slow)
	ui.wait(h, 200)
	fast := ui.animate(count, {{"value", -50}}, {duration = 100, ease = "linear"})
	defer ui.release_animation(fast)
	ui.wait(h, 400)
	testing.expect_value(t, ui.get(count), -50)
}

@(test)
the_next_interface_animates_too :: proc(t: ^testing.T) {
	for want in ([2]f64{120, 140}) {
		h := ui.headless()
		ui.mount(h, ui.column({ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})})}))
		a := ui.animate("#card", {{"width", want}}, {duration = 100, ease = "linear"})
		ui.wait(h, 200)
		r, _ := ui.headless_bounds(h, "card", 1)
		testing.expect_value(t, r[2], f32(want))
		ui.release_animation(a)
		ui.destroy(h)
	}
}

// An interface mounted over another (a stage over an app's, here a second
// headless one) has an engine of its own: the first's animations go on
// through it, and the first animates again once it goes.
@(test)
the_interface_before_animates_again_after :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})})}))
	a := ui.animate("#card", {{"width", 200}}, {duration = 300, ease = "linear"})
	defer ui.release_animation(a)
	ui.wait(h, 100)
	over := ui.headless()
	ui.mount(over, ui.column({ui.column({ui.id("bar"), ui.w(20), ui.h(20), ui.text({"bar"})})}))
	b := ui.animate("#bar", {{"width", 140}}, {duration = 100, ease = "linear"})
	testing.expect(t, b != nil)
	ui.wait(over, 50)
	ui.release_animation(b)
	ui.destroy(over)
	ui.wait(h, 300)
	r, _ := ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 200)
	testing.expect(t, ui.animation_completed(a))
	c := ui.animate("#card", {{"width", 60}}, {duration = 100, ease = "linear"})
	testing.expect(t, c != nil)
	ui.wait(h, 150)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 60)
	ui.release_animation(c)
}

@(test)
nothing_animates_before_an_interface_shows :: proc(t: ^testing.T) {
	testing.expect(t, ui.animate("#card", {{"x", 10}}) == nil)
}

Timeline_Seen :: struct {
	called: int,
}
timeline_seen: Timeline_Seen
timeline_called :: proc(a: ui.Animation) {timeline_seen.called += 1}
halve :: proc(n: f64) -> f64 {return n / 2}

@(test)
a_timeline_plays_what_it_holds_in_order :: proc(t: ^testing.T) {
	timeline_seen = {}
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.column({ui.id("a"), ui.w(10), ui.h(10), ui.text({"a"})}),
		ui.column({ui.id("b"), ui.w(10), ui.h(10), ui.text({"b"})}),
		ui.column({ui.class("dot"), ui.w(10), ui.text({"dot one"})}),
		ui.column({ui.class("dot"), ui.w(10), ui.text({"dot two"})}),
		ui.column({ui.class("dot"), ui.w(10), ui.text({"dot three"})}),
	}))
	tl := ui.timeline(defaults = ui.Animate{duration = 100, ease = "linear"})
	testing.expect(t, tl != nil)
	testing.expect(t, ui.timeline_add(tl, "#a", {{"width", 110}}))
	testing.expect(t, ui.timeline_label(tl, "next"))
	testing.expect(t, ui.timeline_add(tl, "#b", {{"width", 210}}, at = "next+=50"))
	testing.expect(t, ui.timeline_call(tl, timeline_called, at = "next"))
	testing.expect(t, ui.timeline_set(tl, ".dot", {{"width", 30}}, at = 0))
	at, ok := ui.animation_label(tl, "next")
	testing.expect(t, ok)
	testing.expect_value(t, at, 100)
	testing.expect_value(t, ui.animation_duration(tl), 250)
	_, none := ui.animation_label(tl, "nowhere")
	testing.expect(t, !none)

	ui.wait(h, 50)
	a, _ := ui.headless_bounds(h, "a", 1)
	b, _ := ui.headless_bounds(h, "b", 1)
	dot, _ := ui.headless_bounds(h, "dot one", 1)
	testing.expectf(t, a[2] > 30 && a[2] < 90, "a half way, got %v", a[2])
	testing.expect_value(t, b[2], 10)
	testing.expect_value(t, dot[2], 30)
	ui.wait(h, 300)
	a, _ = ui.headless_bounds(h, "a", 1)
	b, _ = ui.headless_bounds(h, "b", 1)
	testing.expect_value(t, a[2], 110)
	testing.expect_value(t, b[2], 210)
	testing.expect_value(t, timeline_seen.called, 1)
	testing.expect(t, ui.animation_completed(tl))

	// Only a timeline takes children.
	plain := ui.animate("#a", {{"width", 40}}, {duration = 10})
	testing.expect(t, !ui.timeline_add(plain, "#b", {{"width", 10}}))
	ui.release_animation(plain)
	ui.release_animation(tl)

	// A stagger: a value per target, from the centre; rounded in Rust.
	s := ui.animate(".dot", {{"width", ui.stagger(20, from = "center", start = 40)}}, {duration = 50, ease = "linear", modifier = ui.round(0)})
	ui.wait(h, 200)
	one, _ := ui.headless_bounds(h, "dot one", 1)
	two, _ := ui.headless_bounds(h, "dot two", 1)
	three, _ := ui.headless_bounds(h, "dot three", 1)
	testing.expect_value(t, one[2], 60)
	testing.expect_value(t, two[2], 40)
	testing.expect_value(t, three[2], 60)
	ui.release_animation(s)
	// A modifier proc, and a range spread over the targets.
	m := ui.animate(".dot", {{"width", ui.stagger(20, to = 60)}}, {duration = 50, modifier = halve})
	ui.wait(h, 200)
	one, _ = ui.headless_bounds(h, "dot one", 1)
	three, _ = ui.headless_bounds(h, "dot three", 1)
	testing.expect_value(t, one[2], 10)
	testing.expect_value(t, three[2], 30)
	ui.release_animation(m)
	testing.expect_value(t, ui.ease("outElastic", 1, 0.5), "outElastic(1,0.5)")
}

@(test)
timers_the_engine_and_utils :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.column({ui.id("box"), ui.w(10), ui.h(10), ui.text({"box"})}),
	}))
	timer := ui.timer({duration = 100})
	ui.wait(h, 50)
	now := ui.animation_current_time(timer)
	testing.expectf(t, now > 30 && now < 70, "a timer's time, got %v", now)
	ui.wait(h, 100)
	testing.expect(t, ui.animation_completed(timer))
	ui.release_animation(timer)
	endless := ui.timer()
	ui.wait(h, 100)
	testing.expect(t, !ui.animation_completed(endless))
	ui.release_animation(endless)

	// The engine: its speed scales everything; paused, nothing moves.
	testing.expect_value(t, ui.engine_speed(), 1)
	ui.set_engine_speed(2)
	a := ui.animate("#box", {{"width", 110}}, {duration = 200, ease = "linear"})
	ui.wait(h, 50)
	r, _ := ui.headless_bounds(h, "box", 1)
	testing.expectf(t, r[2] > 40 && r[2] < 80, "twice as fast, got %v", r[2])
	ui.engine_pause()
	testing.expect(t, ui.engine_paused())
	ui.wait(h, 200)
	paused, _ := ui.headless_bounds(h, "box", 1)
	testing.expect_value(t, paused[2], r[2])
	ui.engine_resume()
	ui.set_engine_speed(1)
	ui.wait(h, 300)
	r, _ = ui.headless_bounds(h, "box", 1)
	testing.expect_value(t, r[2], 110)
	ui.release_animation(a)

	// utils: get, clean, remove.
	testing.expect_value(t, ui.utils_get("#box", "width"), 110)
	testing.expect(t, ui.utils_get("#nothing", "width") == nil)
	testing.expect(t, ui.set_now("#box", {{"rotate", 90}, {"backgroundColor", "#ff0000"}}))
	ui.wait(h, 1)
	// In degrees, as it was given (kept in radians).
	rotate, _ := ui.utils_get("#box", "rotate").(f64)
	testing.expectf(t, abs(rotate - 90) < 1e-4, "rotate, got %v", rotate)
	colour := ui.utils_get("#box", "backgroundColor", context.temp_allocator)
	_, is_text := colour.(string)
	testing.expectf(t, is_text, "a colour reads as a text, got %v", colour)
	testing.expect(t, ui.clean_inline_styles("#box", "width"))
	ui.wait(h, 1)
	r, _ = ui.headless_bounds(h, "box", 1)
	testing.expect_value(t, r[2], 10)
	b := ui.animate("#box", {{"width", 300}}, {duration = 1000})
	ui.wait(h, 50)
	testing.expect(t, ui.utils_remove("#box"))
	ui.wait(h, 100)
	moved, _ := ui.headless_bounds(h, "box", 1)
	ui.wait(h, 300)
	still, _ := ui.headless_bounds(h, "box", 1)
	testing.expect_value(t, still[2], moved[2])
	ui.release_animation(b)
}

// A tree built while an owner is on, before the app's first animation, is
// animated by id all the same: built again as the engine comes, as one
// built with no owner is.
@(test)
anime_finds_an_element_mounted_while_owners_are_on :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	owner := ui.owner("anime probe")
	defer ui.retract(owner)
	ui.mount(h, ui.column({ui.column({ui.id("owned"), ui.w(10), ui.h(10), ui.text({"owned"})})}))
	a := ui.animate("#owned", {{"width", 110}}, {duration = 100, ease = "linear"})
	defer ui.release_animation(a)
	ui.wait(h, 200)
	r, _ := ui.headless_bounds(h, "owned", 1)
	testing.expect_value(t, r[2], 110)
	testing.expect_value(t, ui.utils_get("#owned", "width"), 110)
}

// What an interface loaded and made (messages, an owner) ends with it: the
// thread's next interface is built and animated as if none had been.
@(test)
messages_and_owners_end_with_their_interface :: proc(t: ^testing.T) {
	{
		h := ui.headless()
		defer ui.destroy(h)
		ok, why := ui.i18n(#directory + "/../examples/tasks/locales", allocator = context.temp_allocator)
		testing.expectf(t, ok, "loaded: %s", why)
		owner := ui.owner("ended")
		ui.mount(h, ui.column({ui.text({"before"})}))
		ui.retract(owner)
	}
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.column({ui.id("after"), ui.w(10), ui.h(10), ui.text({"after"})})}))
	a := ui.animate("#after", {{"width", 110}}, {duration = 100, ease = "linear"})
	defer ui.release_animation(a)
	ui.wait(h, 200)
	r, _ := ui.headless_bounds(h, "after", 1)
	testing.expect_value(t, r[2], 110)
	testing.expect_value(t, ui.utils_get("#after", "width"), 110)
}

@(test)
an_animatable_animates_each_property_as_told :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})})}))
	a := ui.create_animatable("#card", {{name = "width", duration = 100}, {name = "height"}}, duration = 200, ease = "linear")
	testing.expect(t, a != nil)
	defer ui.release_animatable(a)
	testing.expect(t, ui.animatable_to(a, "width", 240))
	ui.wait(h, 50)
	r, _ := ui.headless_bounds(h, "card", 1)
	testing.expectf(t, r[2] > 80 && r[2] < 200, "its own duration, half way: %v", r[2])
	ui.wait(h, 100)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 240)
	testing.expect_value(t, ui.animatable_get(a, "width"), ui.Anime_Scalar(f64(240)))
	// The animatable's duration, or the call's.
	testing.expect(t, ui.animatable_to(a, "height", 60))
	ui.wait(h, 150)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expectf(t, r[3] > 20 && r[3] < 60, "the animatable's duration, not yet there: %v", r[3])
	testing.expect(t, ui.animatable_to(a, "height", 80, duration = 20))
	ui.wait(h, 60)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[3], 80)
	// Reverted: as it was before what it plays.
	testing.expect(t, ui.animatable_to(a, "width", 100))
	ui.wait(h, 30)
	ui.animatable_revert(a)
	ui.wait(h, 10)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 240)
	// A property it doesn't animate.
	testing.expect(t, !ui.animatable_to(a, "opacity", 0.5))
}

scope_made: ui.Animation
@(test)
a_scope_gives_its_defaults_and_reverts_together :: proc(t: ^testing.T) {
	scope_made = nil
	s := ui.create_scope(ui.Animate{duration = 100, ease = "linear"})
	defer ui.release_scope(s)
	testing.expect(t, !ui.scope_add(s, proc(s: ui.Scope) {}), "nothing shows yet")
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})})}))
	testing.expect(t, ui.scope_add(s, proc(s: ui.Scope) {scope_made = ui.animate("#card", {{"width", 140}})}))
	first := scope_made
	testing.expect_value(t, ui.animation_duration(first), 100)
	ui.wait(h, 200)
	r, _ := ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 140)
	// Its own duration over the scope's; outside it, anime's.
	ui.scope_add(s, proc(s: ui.Scope) {scope_made = ui.animate("#card", {{"height", 30}}, {duration = 40})})
	own := scope_made
	testing.expect_value(t, ui.animation_duration(own), 40)
	outside := ui.animate("#card", {{"opacity", 0.5}}, {paused = true})
	testing.expect_value(t, ui.animation_duration(outside), 1000)
	ui.release_animation(outside)
	ui.wait(h, 100)
	ui.scope_revert(s)
	ui.wait(h, 10)
	r, _ = ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 40)
	testing.expect_value(t, r[3], 20)
	ui.release_animation(first)
	ui.release_animation(own)
}

@(test)
a_spring_eases_for_as_long_as_it_takes_to_settle :: proc(t: ^testing.T) {
	testing.expect_value(t, ui.create_spring(), "spring(1,100,10,0)")
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.column({ui.id("card"), ui.w(40), ui.h(20), ui.text({"card"})})}))
	quick := ui.animate("#card", {{"height", 30}}, {ease = ui.spring_ease(bounce = 0, duration = 200), paused = true})
	slow := ui.animate("#card", {{"height", 30}}, {ease = ui.spring_ease(bounce = 0, duration = 800), paused = true})
	q, s := ui.animation_duration(quick), ui.animation_duration(slow)
	testing.expectf(t, q > 0 && q < s && s < 1000 * 60, "settling times %v and %v", q, s)
	ui.release_animation(quick)
	ui.release_animation(slow)
	a := ui.animate("#card", {{"width", 200}}, {ease = ui.create_spring(stiffness = 300, damping = 30)})
	d := ui.animation_duration(a)
	testing.expectf(t, d > 0 && d != 1000, "a spring's own duration: %v", d)
	ui.wait(h, d + 100)
	r, _ := ui.headless_bounds(h, "card", 1)
	testing.expect_value(t, r[2], 200)
	ui.release_animation(a)
}

@(test)
split_text_is_a_piece_to_animate_for_each_character_or_word :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.text_split("Hé"), ui.text_split("two  words", words = true, class_name = "w")}))
	for piece in ([]string{"H", "é", "two", "words"}) {
		_, ok := ui.headless_bounds(h, piece)
		testing.expectf(t, ok, "%q is a piece", piece)
	}
	_, whole := ui.headless_bounds(h, "two  words")
	testing.expect(t, !whole)
	a := ui.animate(".char", {{"opacity", 0.5}}, {duration = 10})
	b := ui.animate(".w", {{"opacity", 0.25}}, {duration = 10})
	ui.wait(h, 50)
	testing.expect_value(t, ui.utils_get(".char", "opacity"), ui.Anime_Scalar(f64(0.5)))
	testing.expect_value(t, ui.utils_get(".w", "opacity"), ui.Anime_Scalar(f64(0.25)))
	ui.release_animation(a)
	ui.release_animation(b)
}

// A tween's own composition and modifier, a whole pass eased, and keyframes
// in turn or by percentage.
@(test)
timing_takes_what_luau_timing_takes :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	box :: proc(name: string) -> ui.Node {
		return ui.column({ui.id(name), ui.w(40), ui.h(10), ui.text({name})})
	}
	ui.mount(h, ui.column({box("added"), box("halved"), box("eased"), box("turns"), box("stops")}))
	width :: proc(t: ^testing.T, h: ui.Headless, name: string) -> f32 {
		r, ok := ui.headless_bounds(h, name, 1)
		testing.expect(t, ok)
		return r[2]
	}

	// 40 to 100 replaced, and 50 more added by a tween of its own.
	a := ui.animate("#added", {{"width", 100}}, {duration = 100, ease = "linear"})
	b := ui.animate("#added", {{"width", ui.Tween{to = 50, duration = 100, ease = "linear", composition = "add"}}})
	c := ui.animate("#halved", {{"width", ui.Tween{to = 200, duration = 100, modifier = halve}}})
	ui.wait(h, 200)
	testing.expect_value(t, width(t, h, "added"), 150)
	testing.expect_value(t, width(t, h, "halved"), 100)

	// Half way through a pass eased inQuad is a quarter of the way.
	d := ui.animate("#eased", {{"width", 240}}, {duration = 100, ease = "linear", playback_ease = "inQuad", paused = true})
	ui.animation_seek(d, 50)
	ui.wait(h, 20)
	eased := width(t, h, "eased")
	testing.expectf(t, eased > 85 && eased < 95, "a quarter of the way, got %v", eased)

	// In turn, sharing the duration; by percentage, each from the stop before.
	e := ui.animate("#turns", {}, {duration = 200, ease = "linear", paused = true, keyframes = {
		{props = {{"width", 100}}},
		{props = {{"width", 60}}},
	}})
	ui.animation_seek(e, 100)
	ui.wait(h, 20)
	testing.expect_value(t, width(t, h, "turns"), 100)
	ui.animation_seek(e, 200)
	ui.wait(h, 20)
	testing.expect_value(t, width(t, h, "turns"), 60)
	f := ui.animate("#stops", {}, {duration = 200, ease = "linear", paused = true, keyframes = {
		{at = 0, props = {{"width", 20}}},
		{at = 50, props = {{"width", 120}}},
		{at = 100, props = {{"width", 60}}},
	}})
	ui.animation_seek(f, 50)
	ui.wait(h, 20)
	testing.expect_value(t, width(t, h, "stops"), 70)
	ui.animation_seek(f, 150)
	ui.wait(h, 20)
	testing.expect_value(t, width(t, h, "stops"), 90)
	for x in ([]ui.Animation{a, b, c, d, e, f}) {ui.release_animation(x)}
}

@(test)
animes_utils_and_eases_are_odins :: proc(t: ^testing.T) {
	testing.expect_value(t, ui.utils_round(3.14159, 2), 3.14)
	testing.expect_value(t, ui.utils_snap(17, 5), 15)
	testing.expect_value(t, ui.utils_snap(18, 5), 20)
	testing.expect_value(t, ui.utils_snap(7, 0), 7)
	testing.expect_value(t, ui.utils_wrap(370, 0, 360), 10)
	testing.expect_value(t, ui.utils_wrap(-10, 0, 360), 350)
	testing.expect_value(t, ui.utils_wrap(5, 3, 3), 3)
	// Damping 1000 ms in one step or ten lands at the same place.
	once := ui.utils_damp(0, 100, 1000, 2)
	stepped := 0.0
	for _ in 0 ..< 10 {stepped = ui.utils_damp(stepped, 100, 100, 2)}
	testing.expect(t, abs(once - stepped) < 1e-9 && once > 86 && once < 87)
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({ui.column({ui.id("box"), ui.w(40), ui.h(10), ui.text({"box"})})}))
	// Jumping at each step's start, a quarter of the way at once.
	a := ui.animate("#box", {{"width", 80}}, {duration = 1000, ease = "steps(4, true)"})
	ui.wait(h, 20)
	r, _ := ui.headless_bounds(h, "box", 1)
	testing.expect_value(t, r[2], 50)
	ui.release_animation(a)
	for e in ([]string{ui.ease("irregular", 10, 1), ui.ease("cubicBezier", 0.2, 0, 0.2, 1), ui.ease("outInBounce"), ui.ease("outElastic", 1, 0.5)}) {
		b := ui.animate("#box", {{"width", 120}}, {duration = 50, ease = e})
		ui.wait(h, 100)
		r, _ = ui.headless_bounds(h, "box", 1)
		testing.expectf(t, r[2] == 120, "eased by %s to %v", e, r[2])
		ui.release_animation(b)
		ui.set_now("#box", {{"width", 40}})
	}
}

// What one card's animations heard: their `data`, as `context.user_ptr`.
Card_Heard :: struct {
	began, completed, then, called, landed: int,
}
card_of :: proc() -> ^Card_Heard {return cast(^Card_Heard)context.user_ptr}
card_began :: proc(_: ui.Animation) {card_of().began += 1}
card_completed :: proc(_: ui.Animation) {card_of().completed += 1}
card_then :: proc(_: ui.Animation) {card_of().then += 1}
card_called :: proc(_: ui.Animation) {card_of().called += 1}
card_landed :: proc() {card_of().landed += 1}

// Cards sharing one set of handlers each hear their own data: an
// animation's handlers, what follows it, a timeline's call and a spring's
// landing.
@(test)
animation_handlers_run_with_their_data :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	ui.mount(h, ui.column({
		ui.column({ui.id("left"), ui.w(40), ui.h(20)}),
		ui.column({ui.id("right"), ui.w(40), ui.h(20)}),
	}))
	left, right: Card_Heard
	a := ui.animate("#left", {{"width", 80}}, {duration = 100, on_begin = card_began, on_complete = card_completed, data = &left})
	b := ui.animate("#right", {{"width", 80}}, {duration = 200, on_complete = card_completed, data = &right})
	ui.animation_then(b, card_then, &right)
	tl := ui.timeline()
	testing.expect(t, ui.timeline_call(tl, card_called, data = &left))
	page := ui.state(0.0)
	run := ui.spring_to(page, 1, {response = 100}, card_landed, &right)
	ui.wait(h, 2000)
	testing.expect_value(t, left, Card_Heard{began = 1, completed = 1, called = 1})
	testing.expect_value(t, right, Card_Heard{completed = 1, then = 1, landed = 1})
	ui.spring_stop(run)
	ui.release_animation(a)
	ui.release_animation(b)
	ui.release_animation(tl)
	// Taken by a scroll's and a drag's options too.
	_ = ui.on_scroll(on_enter = card_called, data = &left)
	_ = ui.Draggable_Params{on_grab = proc(_: ui.Draggable) {card_of().began += 1}, data = &left}
}

@(test)
an_animation_moves_what_holds_a_ref :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	first, second := ui.ref(), ui.ref()
	defer ui.release_ref(first)
	defer ui.release_ref(second)
	ui.mount(h, ui.column({
		ui.column({ui.ref(first, animated = true), ui.w(40), ui.h(20), ui.text({"first card"})}),
		ui.column({ui.ref(second, animated = true), ui.w(40), ui.h(20), ui.text({"second card"})}),
		ui.column({ui.ref(second, animated = true), ui.w(40), ui.h(20), ui.text({"third card"})}),
	}))
	a := ui.animate(first, {{"width", 200}}, {duration = 100, ease = "linear"})
	testing.expect(t, a != nil)
	ui.wait(h, 200)
	r, _ := ui.headless_bounds(h, "first card", 1)
	testing.expect_value(t, r[2], 200)
	// The others hold another ref: untouched.
	r, _ = ui.headless_bounds(h, "second card", 1)
	testing.expect_value(t, r[2], 40)
	ui.release_animation(a)
	// Every element holding it.
	testing.expect(t, ui.set_now(second, {{"width", 64}}))
	ui.wait(h, 1)
	r, _ = ui.headless_bounds(h, "second card", 1)
	testing.expect_value(t, r[2], 64)
	r, _ = ui.headless_bounds(h, "third card", 1)
	testing.expect_value(t, r[2], 64)
	r, _ = ui.headless_bounds(h, "first card", 1)
	testing.expect_value(t, r[2], 200)
}
