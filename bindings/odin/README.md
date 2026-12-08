# zgx for Odin

zgx's retained interface, built from Odin: windows, elements, styles from the
theme's tokens, states, lists and handlers, with no Rust in the app. The
package is `zgx/` (`import ui "lib:zgx"` with `-collection:lib=bindings/odin`);
`zgx/zgx.odin`'s header shows an app, and `examples/` has three (`counter`,
`messages`, `notes`).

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

```odin
click := ui.load_sound("assets/click.wav")      // once: decoded off the main thread
ui.button({"Save", ui.sound(click), ui.on_click(save)})
music := ui.play_music("assets/dawn.ogg", {loop = true, fade_in = 2})
ui.bus_gain(ui.bus("music"), volume)            // a Num state, followed: no proc per block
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

opm fills the folder from a release. Without opm, any of these gives one, and
`-collection:foreign=<folder>` is all Odin needs:

- A release's archive, `zgx-foreign-<platform>.tar.gz` (`.zip` on Windows),
  unpacked into the folder: it holds `zgx/<platform>/`, with zgx's licence and
  its dependencies' (`THIRD-PARTY.md`).
- `bindings/odin/build.sh [folder]` from a checkout of zgx (it needs Rust),
  into `bindings/odin/foreign` by default.

```sh
bindings/odin/build.sh
odin run bindings/odin/examples/counter \
  -collection:lib=bindings/odin -collection:foreign=bindings/odin/foreign
odin test bindings/odin/tests \
  -collection:lib=bindings/odin -collection:foreign=bindings/odin/foreign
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
