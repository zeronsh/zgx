// Ready-made effects (media.txt's zgx_fx rows): made by name or told why
// not, drawn by an element, a one-shot fired by its handle.
package zgx_test

import "core:slice"
import "core:strings"
import "core:testing"
import ui "lib:zgx"

@(test)
effects_are_made_by_name_and_drawn_by_elements :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	glow, why := ui.fx_make("glow", "neon", {"radius", f32(20)}, {"color", ui.rgb(0x22d3ee)})
	testing.expectf(t, glow != nil, "glow: %s", why)
	defer ui.release_fx(glow)
	info := ui.fx_info(glow)
	testing.expect(t, info.kind == .Layer && info.bleed > 0 && !info.one_shot)
	name, source := ui.fx_source(glow)
	testing.expect(t, name == "glow" && strings.contains(source, "fn layer("))
	testing.expect(t, slice.contains(ui.fx_names(), "mesh_gradient"))

	_, bad := ui.fx_make("nope")
	testing.expect(t, strings.contains(bad, "no effect `nope`"))
	_, wrong := ui.fx_make("glow", "", {"radius", true})
	testing.expect(t, strings.contains(wrong, "`radius`"))

	ripple, _ := ui.fx_make("ripple")
	defer ui.release_fx(ripple)
	testing.expect(t, ui.fx_info(ripple).one_shot && ui.fx_info(ripple).idle)

	r := ui.ref()
	defer ui.release_ref(r)
	ui.mount(h, ui.column({
		ui.div({ui.ref(r), ui.w(100), ui.h(60), ui.fx(glow)}),
		ui.div({ui.w(100), ui.h(60), ui.fx(ripple), ui.text({"rippled"})}),
		ui.div({ui.w(100), ui.h(60), ui.fx(proc() -> ui.Fx {
			fill, _ := ui.fx_make("mesh_gradient", "", {"drift", f32(0.5)})
			return fill
		})}),
	}))
	ui.wait(h, 0)
	testing.expect(t, ui.has_text(h, "rippled"))
	b, ok := ui.bounds(r)
	testing.expect(t, ok && b[2] >= 99.5 && b[2] <= 100.5)
	// Fired by the app's handle: the element's shot is alive.
	ui.fx_fire(ripple, 10, 10)
	testing.expect(t, !ui.fx_info(ripple).idle)
	ui.wait(h, 0)
	testing.expect_value(t, ui.FX_SHOTS, 3)
	testing.expect(t, ui.FX_FADE > 0)
}
