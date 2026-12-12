// An Odin app in a page, as scripts/odin_web_smoke.py drives it in headless
// Chrome: its text shown, a button's press counted, f16 converted both
// ways through Odin's runtime helpers (wasm has no f16: compiler_builtins
// defines the same helpers, and the link must take Odin's, not trap), and
// messages read from its locales folder, which build.sh puts in the page.
//
//	bindings/odin/web/build.sh bindings/odin/tests/web target/odin-web-hello \
//	  -collection:lib=bindings/odin -collection:foreign=<folder>
//	python3 scripts/odin_web_smoke.py target/odin-web-hello
package hello

import "core:fmt"
import ui "lib:zgx"

LOCALES :: #directory + "/locales"

count: ui.Int

add_one :: proc(n: ui.Int) {ui.add(n, 1)}
in_french :: proc() {ui.set_locale("fr")}

// 0.1 to f16 and back: 0.0999755859375, f16's nearest, in f32 exactly. The
// value is read from state, so the conversions happen as the app runs.
half_trip :: proc() -> string {
	x := f32(ui.get(count)) + 0.1
	h := f16(x)
	back := f32(h)
	return fmt.aprintf("half %s", "ok" if back == 0.0999755859375 else fmt.tprint(back))
}

app :: proc() -> ui.Node {
	count = ui.state(0)
	loaded := "i18n ok"
	if ok, why := ui.i18n(LOCALES, allocator = context.temp_allocator); !ok {
		loaded = fmt.aprintf("i18n: %s", why)
	}
	return ui.column({
		ui.p(.Space_4), ui.gap(.Space_2),
		ui.text({"Hello from Odin"}),
		ui.text({half_trip()}),
		ui.text({"Clicked ", count, " times"}),
		ui.button({ui.on_click(add_one, count), "Add one"}),
		ui.text({loaded}),
		ui.text({ui.t("files", {"n", 2.0})}),
		ui.button({ui.on_click(in_french), "Français"}),
	})
}

main :: proc() {
	ui.run({title = "Odin in a page", width = 480, height = 320}, app)
}
