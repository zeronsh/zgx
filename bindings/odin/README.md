# zgx for Odin

zgx's retained interface, built from Odin: windows, elements, styles from the
theme's tokens, states, lists and handlers, with no Rust in the app. The
package is `zgx/` (`import ui "libs:zgx"` installed by opm, `"lib:zgx"` with
`-collection:lib=bindings/odin` from a checkout); `zgx/zgx.odin`'s header
shows an app, and `examples/` has five (`counter`, `messages`, `notes`,
`composed`, and `tasks`, an app using states, lists, overlays, text and
plugins together). [`docs/odin.md`](../../docs/odin.md) is the guide:
getting started, how Odin maps to Luau, composition, and the library.

```odin
app :: proc() -> ui.Node {
	count := ui.state(0)
	return ui.column({
		ui.bg(.Background), ui.p(.Space_4), ui.gap(.Space_3),
		ui.text({ui.text_size(.XL), "Clicked ", count, " times"}),
		ui.button({ui.on_click(add_one, count), "Add"}),
	})
}
```

## Text input, and posting from other threads

`ui.input` and `ui.textarea` are zgx's editor (selection, undo, the
clipboard and input methods its own), bound both ways to a text state, as
Luau's are. `ui.on_submit` hears Enter in a one-line input, and ⌘Enter
(Ctrl+Enter off macOS) in a textarea, whose plain Enter adds a line break.
`editing.odin` has the rest of Luau's input props: `ui.secure`,
`ui.read_only`, `ui.input_mode`, `ui.spellcheck`, caret and placeholder
colours, a code editor's `ui.line_numbers`, `ui.tab_indent` and
`ui.current_line`, `ui.on_caret`, `ui.on_top_line`, and `ui.on_commit`
(Enter, or leaving it changed). `ui.on_change` makes an input controlled:
its value is what it shows, and what is typed goes to the handler instead.
A text area takes a code editor's looks too: `ui.highlight` (a proc
styling each line, carrying a state from line to line), `ui.decorations`
and `ui.underlines` (ranges washed or underlined), `ui.find_matches`
(a query state's matches marked, the current one apart), and
`ui.line_insets`, `ui.line_marks` and `ui.group_scrollbar` (room, gutter
shapes and scroll groups for lines, as a notebook's cells have).
Atoms are chips in a text area's text (a mention, a skill) that edit as
one unit: `ui.atoms` gives them from the app's states, `ui.on_atoms` hears
them made and lost as the text is edited, `ui.on_atom_press` and
`ui.on_atom_hover` hear the pointer on one, and `ui.atom_wash` and
`ui.atom_style` say how they show (a colour, a weight, an underline, an
icon, or a picture in place of their text). A document's text goes in a
long text state, `ui.state_text`, bound with `ui.text_value`: the editor
holds it once, and an edit's new value shares the chunks it didn't touch.
`ui.post` runs a proc on the app's thread from any thread, in the order
posted. Posts made before the app runs wait for it; once it has ended, a
post only calls its `free`, which runs once either way. Nothing wakes
while nothing is posted.

```odin
draft := ui.state("")
ui.input({draft, ui.label("New note"), ui.placeholder("Write a note"), ui.on_submit(send)})

// On a reader's thread: `add_note(n)` runs on the app's, then `free_note(n)`.
ui.post(add_note, n, free_note)
```

## Pictures, painting and rich text

`ui.image`, `ui.svg`, `ui.canvas` and `ui.glass` are Luau's elements
(`zgx/media.odin`); a canvas's draw proc records rects, paths, gradients,
pictures, shadows and text into the canvas it is given, again only as its
size or the states it read change. Bitmaps and shaders are handles, held by
each element showing one; `ui.render_canvas` makes a drawing into a PNG,
JPEG or WebP with no window. `ui.rich` lays out its texts and `ui.span`s as
one paragraph (`zgx/text.odin`):

```odin
ui.image({ui.src("photo.png"), ui.label("The bay"), ui.w(240), ui.fallback(initials)})
ui.canvas({ui.h(120), ui.w_full(), ui.draw(draw_chart, &prices)})
ui.rich({"Read the ", ui.span({"guide", ui.href(url), ui.color(.Accent)}), "."})
```

A style bound to a `ui.tween`, `ui.spring` or `ui.loop` animates as its
state changes, stepped in Rust, never calling Odin a frame
(`zgx/anim.odin`); `ui.spring_to` runs a number state to a target:

```odin
ui.column({ui.animated(.W, ui.tween(open, ms = 120, from = 40, to = 200)), ui.animated(.Opacity, ui.loop(ms = 800, from = 0.3, to = 1))})
run := ui.spring_to(page, 3, {response = 300, bounce = 0.1}, landed)
```

`ui.animate` is Luau's `anime.animate`, run by the same engine: it animates
the elements an app named (`ui.id`, `ui.class`) by selectors, and the
`ui.Animation` it returns plays, pauses, seeks, reverses and says where it
is; callbacks come on events (begin, loop, completion), never a frame
unasked. An app's elements become anime's as it first animates, so an app
that never does pays nothing:

```odin
a := ui.animate("#card", {{"width", 200}, {"opacity", []ui.Anime_Value{0, 1}}}, {duration = 300, ease = "outQuad", on_complete = shown})
ui.animation_reverse(a)
```

Timelines, timers, `ui.stagger` and anime's engine and `utils` come with it:

```odin
tl := ui.timeline(defaults = ui.Animate{duration = 300, ease = "inOut(2)"})
ui.timeline_add(tl, "#card", {{"x", 100}})
ui.timeline_add(tl, ".dot", {{"y", -12}}, {delay = ui.stagger(60, from = "center")}, at = "-=100")
```

## Plugins: owners

An app's elements carry what selectors match (`ui.id("save")`,
`ui.class`, `ui.hook`, `ui.role`, `ui.label`), and an owner (a plugin, made
by `ui.owner(name)`) adds at them while the app shows, at once wherever
they are mounted, here and in every script host on the runtime, as Luau
plugins do (`docs/plugins.md`):

```odin
tools := ui.owner("tools")
ui.contribute(tools, "#save", .After, saved_note)         // or .Before, .Replace, .Prepend, .Append, .Remove
ui.contribute(tools, "#save", .Before, note_of, &mine, free_mine)
ui.contribute(tools, "#card", .Wrap, proc(el: ui.Node) -> ui.Node {return ui.column({ui.text({"New"}), el})})
ui.filter(tools, "#title", "text", proc(s: string) -> string {return "Draft"})
ui.filter(tools, ".note", "hidden", proc(_: bool) -> bool {return true})
ui.filter(tools, "#save", "w", proc(w: f64) -> f64 {return w + 40})        // a style's number, given the element's own
ui.filter(tools, "#save", "on_click", proc() -> bool {return confirmed})   // whether the element's handler runs (any of the 17)
ui.filter(tools, "#list", "order", proc(keys: string) -> string {return "b a"})  // children's ids (or places), in the order they go
ui.retract(tools)                                          // all of it, at once
```

`examples/composed` is an app whose tree is three empty regions, filled,
wrapped and filtered by two owners alone; its test is
`tests/composed_test.odin`.

Each returns a `Compose_Error`: `.Stale_Owner` once the owner is taken back,
`.Bad_Target` for a target that is no selector, `.Bad_Prop` for a prop the
filter doesn't take. `.Prepend` and `.Append` add a container's first and
last child, its own children kept; `.Remove` hides the element as if it
weren't there (no room in layout, accessible node, focus, tab stop, hits or
paint, and none of it laid out a frame) and calls no `build`: an Odin
tree's element is made once, so it shows again as the owner is taken
back, its state kept, where a script's element starts again. `.Wrap` puts
the element inside what its proc makes of `el`, the element: wraps stack by
`priority`, the lowest innermost, and the element moves between them as
they come and go, its state kept. What an owner adds is a target for other
owners' (name its elements), never for its own. An Odin tree's elements
take every contribution and every filter a script's element does, from
any owner (Luau's too): `text` (a single-literal text's), `label`,
`hidden`, `disabled`, `tooltip`, `class` (what selectors then find),
`order`, every style (each filter given the element's own value) and all
17 handlers. `items` filters lists whose rows are values, which an Odin
list (a count and a row proc) isn't. A contribution's `free` is called
once, as its owner is taken back or the app ends. An owner made after a tree
mounted applies to it if the tree names an element: give a list whose rows
name theirs an id too.

## Plugins in wasm

An app built for wasm is a plugin: the same code, `odin build <app>
-target:wasi_wasm64p32` (Odin dev-2026-12 or newer), its `ui.run` making
the module one. It has all of zgx (every function of the C interface is its
import), a memory of its own, and the system as an app has it (WASI: files,
the environment, the network). An app loads it and puts its view where an
owner puts a tree:

```odin
plugin := ui.plugin_load(wasm)                       // nil if it isn't one
ui.contribute(ui.owner("todo"), "#side", .Append, plugin)
ui.plugin_free(plugin)                               // once its view is taken back
```

`tests/plugin_host` loads the counter this way; `crates/zgx-c/tests/plugins.rs`
runs every example and zgx's Odin tests as plugins.

## Sound

`ui.load_sound`, `ui.play_sound`, `ui.play_music`, buses, effects (the stock
ones and the app's own, its procs on the audio thread) and `ui.sound(click)`
on a control are Luau's `audio` (`zgx/audio.odin`, `docs/reference/audio.md`).
The engine is the app's, made as first asked for. The prebuilt library
(what opm fetches, and `build.sh`'s by default) has sound built in, with
Ogg Vorbis, MP3 and Opus beside WAV. A library built without it
(`ZGX_C_FEATURES= bindings/odin/build.sh`) plays nothing: the first sound an
app plays logs once that sound isn't built in, rather than staying silent
without a word. `ui.audio_offline` makes an engine rendered by the app
(`ui.audio_render`: tests, a file with `ui.wav_write`), and
`ui.audio_pulled` one the app's own output pulls; both work in any build.
Sound in space (`zgx/spatial.odin`): an `Emitter` heard by a `Listener`
gives a voice its gain, pan, pitch and the air's cutoff (`emitter_update`,
ramped to the next update), with the falloff, cone, Doppler and panning
numbers alone beside it.

```odin
click := ui.load_sound("assets/click.wav")      // once: decoded off the main thread
ui.button({"Save", ui.sound(click), ui.on_click(save)})
music := ui.play_music("assets/dawn.ogg", {loop = true, fade_in = 2})
ui.bus_gain(ui.bus("music"), volume)            // a Num state, followed: no proc per block
```

## 3D

`ui.scene()` is a world of meshes, groups, lights and glTF models, as Luau's
`ui.scene3d` and a Rust app's `zgx_3d::World` (`zgx/scene3d.odin`,
`docs/reference/3d.md`); `ui.scene3d(s, …)` shows it, orbiting with
`ui.orbit()`. Objects are added and changed by id, a change drawn at the
next frame, a still scene drawing nothing. What a Luau prop follows as a
state an Odin app follows with an effect calling the setter. A click or the
pointer on a mesh goes to the nearest of it and its parents that has a
handler, as Luau's group hears its meshes'. Models and `.hdr` environments
are read off the main thread. The prebuilt library has 3D built in (zgx-c's
`scene3d`; it links the renderer); one built without it shows an empty box.

```odin
s := ui.scene()
ui.light(s, {kind = .Hemisphere})
ui.light(s, {direction = ui.Vec3{-0.5, -1, -0.4}, intensity = 3})
cube := ui.mesh(s, {material = {color = ui.rgb(0x4f8cff), roughness = 0.3}, click = picked})
ui.model(s, {model = ui.load_model("assets/fox.glb"), fit = 2, animation = "Run", position = {2, 0, 0}})
ui.scene3d(s, {ui.grow(1), ui.orbit(), ui.auto_rotate(f32(10))})
```

## Video

`ui.render_view` renders a composition built in Odin to a file, as Luau's
compositions and a Rust app's `zgx_video::compose::render_view` do
(`zgx/video.odin`, `docs/video.md`): the view is played on a virtual clock
a frame at a time, as fast as the machine draws and the same way each time,
and written as H.264, HEVC, ProRes 4444, VP9, AV1 (through ffmpeg, or macOS
itself), numbered PNGs or a GIF. Its states live in the stage's own runtime,
and its time is the clock's frame: `ui.video_sequence` shows its view only
from a frame, its own clock starting then, and a computed value reads a
clock with `ui.clock_frame`, `clock_map` or `clock_spring`. A Luau script's
compositions render with `ui.render_video`, a still with `ui.render_still`,
and play live in any app with `ui.video_player` and `ui.player_view`. Below
them are stages, films, an encoder, sounds mixed and analysed for drawing,
and captions. The prebuilt library has video built in (zgx-c's `video`).

```odin
Intro :: ui.Video_Composition{width = 1280, height = 720, fps = 30, duration = 90}
report, err := ui.render_view(Intro, {output = "intro.mp4"}, proc(clock: ^ui.Video_Clock, _: rawptr) -> ui.Node {
	return ui.column({ui.grow(1), ui.bg(ui.rgb(0x0d0a1f)),
		ui.video_sequence(clock, 15, nil, proc(local: ^ui.Video_Clock, _: rawptr) -> ui.Node {
			return ui.text({"Hello", ui.text_size(96)})
		}),
	})
})
```

## The library

The package links zgx's library (zgx-c, Rust built ahead of time) from the
`foreign` collection, a folder holding it for each platform:

```
<folder>/zgx/<platform>/static/libzgx_c.a       (zgx_c.lib on Windows)
<folder>/zgx/<platform>/shared/libzgx_c.dylib   (libzgx_c.so; zgx_c.dll and zgx_c.dll.lib)
```

`<platform>` is `linux-amd64`, `linux-arm64`, `macos-arm64`, `macos-amd64` or
`windows-amd64`. Apps link the static library by default, and nothing is
installed or found at run time; `-define:ZGX_SHARED=true` links the shared one
(found beside the app: macOS by `@rpath`, Linux by its SONAME, Windows beside
the executable). `-define:ZGX_LIB=<file>` names the library file itself.

opm fills the folder from a release: an app's `odin.toml` names the package
by version, and `opm sync` installs this platform's archive of that
release (`zgx/odin.toml` names them):

```toml
[dependencies]
zgx = { git = "https://github.com/zeronsh/zgx", subdir = "bindings/odin/zgx", version = "v0.3.0" }
```

A checkout is used in its place with `opm link zgx <zgx>/bindings/odin/zgx`
after `bindings/odin/build.sh`, which builds into `zgx/foreign`, the
package's folder for one. Without opm, any of these gives one, and
`-collection:foreign=<folder>` is all Odin needs:

- A release's archive, `zgx-foreign-<platform>.tar.gz` (`.zip` on Windows),
  unpacked into the folder: it holds `zgx/<platform>/`, with zgx's licence and
  its dependencies' (`THIRD-PARTY.md`).
- `bindings/odin/build.sh [folder]` from a checkout of zgx (it needs Rust),
  into `bindings/odin/zgx/foreign` by default.

```sh
bindings/odin/build.sh
odin run bindings/odin/examples/counter \
  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
odin test bindings/odin/tests \
  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
# windows and embeds in a running app, offscreen
bindings/odin/tests/app/run.sh target/odin-app-test \
  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
```

On Linux, linking needs libdbus-1's and ALSA's development packages
(`libdbus-1-dev`, `libasound2-dev`: the latter for sound);
X11, Wayland, fonts and Vulkan are loaded as the app runs. A library built on
one machine links apps for the same platform anywhere; on Linux, the glibc it
needs is the one of the machine that built it.

## Parity with Luau and Rust

Odin is to have everything an app can do with zgx. `parity/<area>.txt` lists
every call, element, property, event and method of Luau's API, every style,
and the public app-facing Rust API, each with its Odin proc, `missing`, or an
exception and its reason; `cargo test -p zgx-c --test odin_parity` fails on
anything unlisted, stale, or naming a proc that doesn't exist. Each area has
its own Odin file (`zgx/<area>.odin`, numbers in `zgx/generated_<area>.odin`;
`generated_windows_area.odin` for windows, as Odin builds a file ending
`_windows` on Windows alone), C module and header (`crates/zgx-c/src/<area>.rs`, `include/zgx_<area>.h`)
and views (`zgx_script::native::areas::<area>`), so areas grow apart.
An area's C functions are declared in `zgx/foreign.odin`'s `foreign lib`
block, under the area's name: Odin's `foreign import` is its file's alone.
