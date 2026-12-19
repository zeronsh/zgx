package zgx

// Plugins: apps written with these bindings and built for wasm
// (`odin build <app> -target:wasi_wasm64p32`), loaded into this one. A
// plugin has all of zgx, a memory of its own, and the system as an app has
// it (files, the environment, the network). Needs zgx-c's `plugins`
// feature, which the released library has. Its C functions are
// foreign.odin's (whose `foreign import` is its file's alone).
//
//	plugin := ui.plugin_load(#load("todo.wasm"))
//	ui.contribute(ui.owner("todo"), "#side", .Append, plugin)

Plugin :: distinct rawptr

// Loads the module and runs its `main`; nil when it isn't a plugin or its
// `main` failed (said on stderr).
plugin_load :: proc(wasm: []u8) -> Plugin {
	return zgx_plugin_load(current_runtime, raw_data(wasm), uint(len(wasm)))
}

// Ends it, once no view it made is mounted.
plugin_free :: proc(plugin: Plugin) {
	zgx_plugin_free(plugin)
}

// The plugin's view (what its `ui.run` builds), put `place` each element
// `target` names, as `contribute` puts a tree.
contribute_plugin :: proc(o: Owner, target: string, place: Place, plugin: Plugin, priority := 0) -> Compose_Error {
	return Compose_Error(
		zgx_contribute(current_runtime, u64(o), raw_data(target), uint(len(target)), u32(place), i32(priority), call_plugin_view, rawptr(plugin), nil, nil),
	)
}
@(private)
call_plugin_view :: proc "c" (data, _: rawptr) -> Raw_View {
	return zgx_plugin_view(Plugin(data))
}
