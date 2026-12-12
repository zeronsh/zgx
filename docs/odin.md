# Apps in Odin

An Odin app builds zgx's interface as nested calls, with states, lists,
overlays, text and owners as Luau has them, and links zgx as a prebuilt
library: no Rust, no scripts, and a Rust app's cost (zgx-c builds the same
views from the tree in one call). The package is `bindings/odin/zgx`
(`import ui "libs:zgx"` with opm, `"lib:zgx"` from a checkout); its
reference is [`bindings/odin/README.md`](../bindings/odin/README.md), and
each area's procs are in `bindings/odin/zgx/<area>.odin`.

```odin
package counter

import ui "libs:zgx"

count: ui.Int

add_one :: proc(n: ui.Int) {ui.add(n, 1)}

app :: proc() -> ui.Node {
	count = ui.state(0)
	return ui.column({
		ui.bg(.Background), ui.p(.Space_4), ui.gap(.Space_3),
		ui.text({ui.text_size(.XL), "Clicked ", count, " times"}),
		ui.button({ui.on_click(add_one, count), "Add one"}),
	})
}

main :: proc() {ui.run({title = "Counter", width = 480, height = 320}, app)}
```

## Getting started

### With opm

[opm](https://github.com/zeronsh/opm) 0.3.0 or newer (its first with
foreign libraries) installs the package and this platform's library from
the release of the version an app asks for. opm installs with
`curl -fsSL https://raw.githubusercontent.com/zeronsh/opm/main/install.sh | OPM_VERSION=v0.3.0 sh`
(Windows: `install.ps1`, in opm's README), or `opm upgrade v0.3.0` from an
older one. zgx's releases carry the library from 0.3.0, its first with the
Odin package; earlier ones have no archives to fetch:

```toml
# odin.toml
[package]
name = "counter"

[dependencies]
zgx = { git = "https://github.com/zeronsh/zgx", subdir = "bindings/odin/zgx", version = "v0.3.0" }
```

```sh
opm sync          # the package, and zgx-foreign-<platform> from the v0.3.0 release
opm run .         # builds with -collection:foreign=.opm/foreign
```

`odin.lock` pins the package's commit and every platform's archive by the
digest GitHub publishes, so a teammate on another OS gets the same
library; only this machine's is downloaded, once, into opm's cache. A zgx
checkout is used instead with `opm link zgx <zgx>/bindings/odin/zgx`, after
`bindings/odin/build.sh` has built the library into its
`bindings/odin/zgx/foreign` (Rust needed there alone).

### Without opm

Unpack a release's `zgx-foreign-<platform>.tar.gz` (`.zip` on Windows) into
any folder, put `bindings/odin/zgx` where your collections are, and pass the
folder as the `foreign` collection:

```sh
odin run counter -collection:lib=<folder holding zgx/> -collection:foreign=<unpacked folder>
```

From a checkout, `bindings/odin/build.sh` builds the library (it needs
Rust), and the examples run as they are:

```sh
bindings/odin/build.sh
odin run bindings/odin/examples/tasks \
  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
```

Odin's own tests drive an app headless, with no window: `ui.headless`,
`ui.mount`, then `ui.click`, `ui.type_text`, `ui.press_key`, `ui.drag_to`,
`ui.drag_out` (let go outside the window: a tab torn off), `ui.has_text`
and `ui.bounds` (`bindings/odin/tests`, run with `odin test`). What needs a
running app (windows opened and closed, a page's and a session's events)
is `bindings/odin/tests/app`, a program of its own that `run.sh` builds
and runs offscreen.

### In a browser

The same app runs in a page, drawn by zgx-dom as a Luau or Rust app is
there. `bindings/odin/build.sh --web` builds the library for it (wasm32,
with [wasi-sdk](https://github.com/WebAssembly/wasi-sdk) 34 or later for the
script engine's C++), and `bindings/odin/web/build.sh` builds an app into a
folder to serve:

```sh
WASI_SDK=/opt/wasi-sdk bindings/odin/build.sh --web bindings/odin/zgx/foreign
bindings/odin/web/build.sh bindings/odin/examples/counter site \
  -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
zgx serve site                   # then open http://127.0.0.1:8000
```

`zgx serve` (zgx-script's CLI) serves the folder to this machine alone
(`--host` to be reached from elsewhere, which it warns of: the app's files
are then readable from the network; `--port` for another port) and
follows the app's folder the page was built from (its `files.js` names it;
`--app` names another) as it's saved, as `zgx run` follows a Luau app's:
the system says when a file changes, so nothing polls. Each change goes to
the page as a server-sent event (`/__zgx/changes`), and the changed files
come from `/__zgx/files/`. A page knows it is served so: each HTML page
goes out with `globalThis.zgxServe` set first. Nothing outside the site
and the app's folder is served: not `..` (nor `%2e%2e`), not an absolute
path, and not a link leading out of them. A changed Odin
source isn't sent, since the page can't rebuild it: build again and reload
the page. Any static server serves the folder too, without following.

The library for a page is built as Cargo.toml's `web` profile: the whole
program optimized as one unit, what a page runs hot (the script engine,
reactivity, layout, the DOM, drawing, text) for speed and the rest (shader
compiling, SVG, image codecs, 3D, video) for size. `ZGX_C_PROFILE=web-small`
builds it all for size: a third smaller and quicker to start, and a script
builds its interface about 10% slower (Cargo.toml has the measurements).
With binaryen's `wasm-opt` on the `PATH` (or `WASM_OPT` naming it),
`web/build.sh` optimizes the module for size and drops its function names,
which only a stack trace reads: about 0.4 MB less gzipped, and it starts a
little sooner. The hello app's page, with 3D scenes and video rendering in,
is 7.30 MB gzipped (4.96 MB as `web-small`). A page has
no word dictionaries for Chinese, Japanese and Thai (1.6 MB): only native
word selection reads them. Without `wasm-opt` the page is left as
linked and says so; `WASM_OPT=` keeps the names for debugging.

The app is built with Odin's `-target:js_wasm32` and the library linked
into it at its own link, never whole, with `--fatal-warnings`: a function
defined twice with two signatures (compiler_builtins' and Odin's f16
helpers would be, if both were linked) fails the link instead of trapping
where it's called. `wasm-bindgen` (Cargo.lock's version) then writes the
glue for the browser calls zgx-dom makes. The page loads Odin's `odin.js`,
gives it to that glue as the `odin_env` module (`odin_env.js`, through the
page's import map), and `zgx.js` runs the app's `main`; zgx keeps it
running with the page. `ui.run`'s window is the page: its title is the
page's, and it opens no other.

A page has no disk: `web/build.sh` puts the app's folder in it, every file
but its Odin source (`files.js`, which `zgx.js` hands to zgx before `main`
runs). What reads a folder reads those, by the path the app was built at
(`#directory + "/locales"`) or one relative to the app's folder: `ui.i18n`
loads its locale files from them as from the disk. A folder outside the
app's isn't in the page, and says so.

A page has one thread, and Odin's js_wasm32 has no `core:thread`: threads
in a page would take wasm's shared memory, which Rust's standard library
has only when rebuilt on nightly, and headers the page's server has to
send. `ui.background` is work off the app's thread on both: a thread of
its own on the desktop, and in a page the page's next turn (a task the
browser runs after what it has queued, a frame drawn first), so the work
mustn't wait there. It comes back by `ui.post` either way, as notes' peer
does. Luau's `ui.background` is the same on both, a module run in a VM of
its own.

`ui.render_canvas` makes its picture in a page as the page shows a canvas:
the drawing painted by the page's Canvas 2D on a canvas no one sees, read
back at once, so it returns as on the desktop. Its file is written by the
desktop's encoders (zgx-decode's), the same PNG, JPEG or lossless WebP for
the same pixels; the pixels are the page's (its anti-aliasing, its fonts).

3D scenes (`ui.scene3d`) are opt-in for a page, as they make it bigger:
`ZGX_C_WEB_FEATURES=video,scene3d bindings/odin/build.sh --web …` builds
the library with them. A scene draws through the browser's WebGPU into a
`<canvas>` filling its box, at the box's size and the screen's pixel
ratio, when it changes or while it moves, with one device for the page;
a browser without WebGPU leaves it empty and says so in its console.
Models and environments load from the app's files (`ui.load_model` with
`#directory + "/cube.glb"`, a glTF's buffers beside it) or from bytes,
made at the page's next turn rather than on a thread. Headless Chrome has
WebGPU only when told to: `--enable-unsafe-webgpu`, and with no GPU
`--use-angle=swiftshader`, so its canvas can be presented (CI's are so).

Exporting video is opt-in too, as it draws with the GPU:
`ZGX_C_WEB_FEATURES=video,scene3d,video-render` builds the library with
it. A page can't wait for a render, so `ui.render_video_then` renders
where `ui.render_video` would, its `done` hearing the report once the
file is written (`render_video` itself says why not there), and
`ui.render_view_then` where `ui.render_view` would: its builds run at
the page's turns the render takes, each in the composition's stage as
in `render_view`, and the app's own handlers between them in the app's.
A still is drawn the same way: `ui.render_still_then` tells the still
(the app's to release) once drawn, and `ui.write_still_png_then` writes
it where the page may write. Stages and films are made as on the
desktop once `ui.video_gpu_then` has heard the page's device, and are
stepped as there; a draw is told (`ui.stage_draw_then`,
`ui.film_draw_then`), the view built in its stage only while it draws.
Frames the app makes itself are encoded the same way:
`ui.start_encode_then` tells the sink, `ui.encode_frame_then` each frame
taken and `ui.finish_encode_then` the file written, and
`ui.concat_encoded_then` joins MP4s or WebMs of one encoding one after
another without encoding them again (a WAV given in place of their sound
is encoded by the page).
The frames are drawn through the browser's WebGPU and encoded by its
WebCodecs at the page's turns: H.264, HEVC, VP9 or AV1, the sound in AAC or Opus,
put in an MP4 or a WebM by the library; PNGs and GIFs are written as on
the desktop. The file goes where the page may write: a folder
`ui.open_folder` gave or a file `ui.save_file` did. What a browser has no
encoder for it can't write: ProRes, and alpha in an encoded video (PNGs
and GIFs keep it). A page has no system fonts, so a composition's text
uses the fonts among the app's files (`fonts/` beside its script).

`ui.show_context_menu` opens its entries as a menu in the page, at the
point given (CSS pixels from the page's top left): zgx-dom's menu, as a
secondary click opens a view's `context_menu`. A chosen item's action goes
to `ui.on_menu_action`'s handler, as from a desktop's pop-up menu (or runs
the command it names). Standard items (undo, copy, ...) are left out: the
browser's own menu has them.

A page's dialogs are the browser's. `ui.open_files` opens its file picker
(the filters as its `accept`); the page keeps the files picked, under paths
it names (`/picked/1/notes.txt`), and `ui.read_file` reads them: Odin's
`core:os` has no disk in a page, so `ui.read_file` and `ui.write_file` are
the way that works on both, reading and writing the disk on the desktop.
`ui.save_file` opens the browser's save picker where it has one
(`showSaveFilePicker`, Chromium's), `ui.write_file` writing to the file
chosen; elsewhere no dialog shows and each write downloads the file whole
(appending needs the picker). A picked file is read-only, as a page's are.
`ui.prompt` shows its heading, message and buttons as a modal dialog in
the page, in the app's look rather than `alert`'s and `confirm`'s, the
default button last and focused; Escape answers Cancel where it offers
one, else No, else OK. 
A page's folders are its own: `ui.open_folder` shows no dialog there and
gives a folder in the page's origin-private file system (OPFS), named by
the picker's `file_name` (else "folder"), which the browser keeps across
visits. `ui.read_file`, `ui.write_file` and `ui.list_folder` reach its
files (Odin's `core:os` reaches none in a page), and `ui.remember_folder`,
`ui.remembered_folder` and `ui.forget_folder` keep its grant in the page's
storage, `file` naming it there rather than a path.

A page's other windows are panels over it. `ui.open_window`, `ui.window`
and `ui.windows` open each in the page's top layer, the page live around
it, its title in a title bar a drag moves, a close button beside it, and
its content `width` by `height` CSS pixels (480 by 320 if not given); each
after the first opens a step down and right of the last. While its
content is built, `ui.on_close_request` and `ui.on_window_closed` hook its
close button and its closing, as a desktop window's;
`ui.set_window_title`, `ui.set_window_size` and `ui.close_window` reach it
by its number. Where it sits on a display, its glass, full screen and the
rest of `ui.Window` ask nothing there, and a window's own state
(`ui.window_shown`, `ui.window_size`) reads as a headless window's.

CI builds counter, tasks and notes for a page (linux-wasm), and runs
`bindings/odin/tests/web` in headless Chrome (`scripts/odin_web_smoke.py`):
its text, an f16 round trip through Odin's helpers, a press of its button,
a message from its locale files in English, then in French, and work given
`ui.background` posting back after `main` returned, and a drawing made
into a PNG by `ui.render_canvas` and decoded back, and a menu opened by
`ui.show_context_menu` whose item's action comes to its handler, a file
picked in the browser's picker and read, one saved through the save
picker's handle and one downloaded, a prompt answered by a press and by
Escape, other windows as panels (one renamed from inside, its close
refused, then allowed and heard; one declared, its close button setting
its state false), a folder of the page's own written, listed, read,
kept and found again once the page reloads, video: a WAV among the
app's files decoded, measured and made a WAV again, a script's
compositions listed, and one previewed live (opened, sought, played and
stopped), and a 3D scene, the page's screenshot showing its red cube on
its background, and a composition exported to a WebM in the page's
folder, played back by the page: its frames red on the left and blue on
the right, and its beep, and a view's composition exported to PNGs
there, its sequence blue from its fourth frame, and a still drawn and
written as a PNG there, a stage and a script's film drawn, and 15 frames
encoded into a WebM there and joined to itself with the beep for its
sound, played back red then blue in each half. `video_entry_of` finds
a script's first file among the app's files as on the disk. CI's page library has 3D and video export. It checks that each C function Odin's package declares is in a page's library, or is a
gap `bindings/odin/web/not-in-a-page.txt` lists (`scripts/odin_web_exports.py`:
none, now), and `odin_parity` lists zgx-dom's API as it does
zgx-desktop's (`bindings/odin/parity/web.txt`). Counter, messages,
composed, tasks and notes run in a page as they do on the desktop.

#### What a page doesn't do yet

Each of these works on the desktop and has to come to the page under the
same API, as it does for Luau there:

| | On the desktop | In a page, for now |
| --- | --- | --- |
| `ui.replace_font` | the family is shaped with the new font | the font is added, as `ui.load_font` adds it |
| `ui.on_close_request`, `ui.on_window_closed` | asked and told as the window closes | a panel's (another window's) are; the page's own isn't closed by the app: false |
| Other windows | as the platform has them | panels over the page, placed in it rather than on a display |
| The menu bar | as the platform has it | none, as for a headless interface |
| A folder of the person's | `ui.open_folder`'s dialog | the page's own folder (OPFS), no dialog |
| 3D scenes | `scene3d`, drawn by the window's renderer | opt-in (`ZGX_C_WEB_FEATURES=video,scene3d`), drawn through the browser's WebGPU into a canvas; none without WebGPU (no WebGL2 path) |
| Exporting video (`render_video`, `render_view`) | drawn by the GPU on a thread, encoded by ffmpeg or the system, and written to a file | opt-in (`ZGX_C_WEB_FEATURES=video,scene3d,video-render`): `render_video_then` and `render_view_then`, stills (`render_still_then`, `write_still_png_then`), and stages and films (`video_gpu_then` first, then `stage_draw_then`, `film_draw_then`), and the encoder (`start_encode_then`, `encode_frame_then`, `finish_encode_then`, `concat_encoded_then`, which joins MP4s and WebMs only), drawn through WebGPU and encoded by WebCodecs at the page's turns, into a folder or file the page may write; no ProRes, no alpha in an encoded video |
| Following a script as it's saved (`video_script_watch`) | the file watched, its compositions read again | under `zgx serve`, the page's app files followed as it says they change; served otherwise, never read again |
| Playing a composition (`video_player`) | its frames drawn on a thread of their own, as a render draws them | a live preview: the composition is the view itself, placed at each frame as it plays; what moves on the clock (a tween, a timer) moves on the app's, so a seek leaves that where it is |
| Sounds for video (`decode_video_sound`, `mix_video_audio`) | WAV, others through ffmpeg or macOS's afconvert | WAV files among the app's files; `write_wav` has no disk to write at once: `wav_bytes`, then `write_file` |
| Sound (`ui.audio_*`) | the app's engine on the system's output | plays nothing, as a desktop build without `audio` (zgx-dom's engine on the page's AudioContext is given to Luau hosts only) |

## The library

The `foreign` collection holds the library for each platform, one folder
each: `linux-amd64`, `linux-arm64`, `macos-arm64`, `macos-amd64` and
`windows-amd64`.

```
<foreign>/zgx/<platform>/static/libzgx_c.a       (zgx_c.lib on Windows)
<foreign>/zgx/<platform>/shared/libzgx_c.dylib   (libzgx_c.so; zgx_c.dll and zgx_c.dll.lib)
<foreign>/zgx/<platform>/LICENSE, THIRD-PARTY.md (an archive's: what the library holds)
```

- **Static by default.** Apps link the static library: nothing is
  installed or found as they run. `-define:ZGX_SHARED=true` links the
  shared one, for development and hot reload, found beside the app (macOS
  by `@rpath`, Linux by its SONAME, Windows beside the executable).
  `-define:ZGX_LIB=<file>` names the library file itself. A missing
  library fails the build with a message naming where it looked.
- **The C++ runtime.** Luau, zgx's script engine, is C++. On Linux the
  library holds its C++ runtime (the compiler's `libstdc++.a`), so an app
  links none and needs no `libstdc++.so` where it runs. On macOS (the
  system's libc++) an optimized library names it only when it needs it,
  with video, which plays Luau compositions: the library marks this
  (`static/links-c++`) and the package links `system:c++` from the mark. A
  development build always does. On Windows the library is built on MSVC's
  static runtime (`/MT`), the one Odin links every app with (`libcmt`), and
  the package names its C and C++ parts (`libucrt`, `libvcruntime`,
  `libcpmt`), since Odin's linker loads no library an object asks for: a
  DLL-runtime build (`/MD`) would leave its `__imp_` calls unresolved.
- **Only what an app calls.** On macOS the app is linked with
  `-dead_strip`: it keeps the zgx it calls, not the whole archive. Release
  archives build with one codegen unit and whole-program LTO.
- **Linux.** Linking needs libdbus-1's and ALSA's development packages
  (`libdbus-1-dev`, `libasound2-dev`); X11, Wayland, fonts and Vulkan are
  loaded as the app runs. The glibc an archive needs is the one of the
  machine that built it (GitHub's `ubuntu-latest` for a release's).
- **macOS.** Archives are built for macOS 11 and newer
  (`MACOSX_DEPLOYMENT_TARGET`).
- **What's in it.** Sound with Ogg Vorbis, MP3 and Opus beside WAV, 3D
  scenes and video (`ZGX_C_FEATURES=` builds the library without).
- **Licences.** An archive carries zgx's licence and every linked crate's
  (`THIRD-PARTY.md`): ship them with an app.

A release's archives are built and checked by `release.yml`'s `foreign`
job: each is installed by opm, as an app gets it, in a project outside the
repository, and an app is built and run against it
(`scripts/odin_package_check.sh`; CI does the same on Linux for every
change to the bindings). [`releasing.md`](releasing.md) says how they're
published.

## How Odin maps to Luau

Odin has everything an app can do with zgx's Luau API and its app-facing
Rust API, under the same names where Odin allows: `ui.column`,
`ui.button`, `ui.on_click`, `ui.text_size(.XL)`, `ui.bg(.Background)`.
`bindings/odin/parity/<area>.txt` lists every call, element, property,
event, method and style, each with its Odin proc or an exception and its
reason, and `cargo test -p zgx-c --test odin_parity` fails on anything
unlisted, so Odin can't fall behind silently.

What's the same:

- **The tree.** Elements are calls taking their props and children in one
  list: `ui.row({ui.gap(.Space_2), ui.text({"Name"}), ui.input({name})})`.
  Styles are the same props with the same tokens (`.Space_4`, `.Text_Primary`,
  `.MD`); an app names tokens of its own once (`ui.name_tokens`) and
  declares them as theme expressions (`ui.declare(t, "{surface.raised}")`).
  Recipes and variants (`ui.variants`, `ui.variant`), hover, focus and
  active styles, container queries, all of Luau's.
- **States.** `ui.state(0)` (an `Int`), `ui.state(1.5)` (`Num`),
  `ui.state(true)` (`Bool`), `ui.state("")` (`Str`), `ui.items_of(...)`
  (`Items`, a list of words); `ui.get`, `ui.set`, `ui.add`, `ui.toggle`,
  `ui.peek` (read without tracking); `ui.computed(proc() -> int {...})`,
  `ui.effect`, `ui.batch`, `ui.after`, `ui.every`. A state given to an
  element *is* its binding: `ui.text({"Clicked ", count, " times"})`
  updates as `count` changes, with no proc run, as a Luau template does.
- **Lists.** `ui.list({count = n, row = row_proc, key = key_proc})` is
  Luau's virtual list: rows are made as they come into view, keyed rows
  keep their elements as their items move. `ui.each` builds every row, for
  short lists.
- **Handlers** are Odin procs, with a value or a pointer to pass them
  (`ui.on_click(add_one, count)`, `ui.on_click(open, &item)`). A
  component's procs (a tree's, a data grid's, a calendar's, a time field's
  or a command palette's) and what `show`, `switch_view`, `disclosure` and
  `accordion` build run with `context.user_ptr` set to the `data` it was
  given, so two trees or grids can share their procs.
- **Overlays, text, media, sound, 3D, video, windows**: the same elements
  and props (`ui.modal`, `ui.menu`, `ui.tooltip`, `ui.rich`,
  `ui.markdown_view`, `ui.t`, `ui.canvas`, `ui.scene3d`, `ui.window`, …).

What differs is Odin, not zgx:

- **No templates.** A Luau string's `{count}` is a state given as itself:
  `ui.text({"Count: ", count})`. Braces are shown as written (`literal`
  props are Luau's alone).
- **No tables.** Props that take a table in Luau take a struct
  (`ui.List`, `ui.Number_Options`, `ui.Markdown_Options`), and procs
  that return a table return values (`ok` beside the result).
- **Memory.** Text read from zgx (`ui.get(str_state)`, `ui.locale()`) is
  made with an allocator the call takes, the temp allocator by default.
  Handles (states, owners, parsers) are released with the proc their
  reference names, or with the app.
- **Errors.** Failures come back beside the result (`ok`, a `why`
  string, an error enum), never raised.

### The exceptions, and why

A few of Luau's calls aren't Odin's because Odin, a compiled language, does
the job itself; each line in `parity/` says which and why:

- **A script's bridge to its host** (`ui.call`, `ui.call_sync`,
  `ui.action`, `ui.actions`, `ui.invoke`, `ui.shared`, `ui.module`,
  `ui.override`, `ui.highlighter`): an Odin app is the host, holding its
  states and procs itself, and calls native code directly.
- **What Lua tables need** (`ui.json`, `ui.null`, `ui.object`,
  `JsonData`, `State.patch`, `ui.component`): Odin has
  `core:encoding/json` and its own types; an Odin state holds one value,
  and a proc returning a `Node` already is a component.
- **Script conveniences Rust has no API for either** (`ui.persist`,
  `ui.sorted`, `ui.debounced`, `ui.zip`, `ui.sleep`, `ui.try`): they keep a
  script's work out of the VM; Odin writes its files (`core:os`), sorts
  (`core:slice`), restarts an `after`, waits with `after`, and returns
  failures as values.
- **Error values** (`UiError` and its string methods): Odin's failures are
  strings and enums beside what failed.
- **Element handles** (`Element.id`, `Element.tag`, `Element.has_class`,
  `Ref.get`, `Ref.elements`): Odin reaches elements through its own refs
  (`ui.focus(r)`, `ui.bounds(r)`), whose ids and classes it gave them.
- **A script's own test drivers** (`ui.press`, `ui.controls`,
  `ui.text_of`): Odin's tests drive a headless app (`ui.click`,
  `ui.press_key`, `ui.has_text`).
- **Internals** (`ui.focus_snapshot`, `ui.raw`, `ui.selector`, `ui.slot`,
  `Download.save_temp`): a hot reload's, the design lint's, or deprecated.

The Rust API's exceptions are marked `not-for-apps`: the renderer's and
the desktop host's own machinery (contexts, caches, accessibility trees,
diagnostics), which zgx runs for every app and no app calls.

## Composition from Odin

An app's elements carry what selectors match (`ui.id("save")`,
`ui.class`, `ui.role`, `ui.label`). An owner, a plugin of the app's, adds
at them while the app shows, wherever they are mounted, as Luau plugins do
([`plugins.md`](plugins.md)):

```odin
stats := ui.owner("stats")
ui.contribute(stats, "#status", .Append, summary)              // .Before, .After, .Replace, .Prepend, .Remove
ui.contribute(stats, "#board", .Wrap, proc(el: ui.Node) -> ui.Node {return ui.column({header(), el})})
ui.filter(stats, "#title", "text", proc(s: string) -> string {return "Tasks (beta)"})
ui.filter(stats, "#add", "on_click", proc() -> bool {return ui.get(editable)})  // whether its handler runs
ui.retract(stats)                                              // all of it, at once
```

- **Make owners before the tree mounts.** An owner made in `app`, before
  it returns its tree, reaches every element as it mounts. One made later
  applies once the tree names the element, so give a list whose rows name
  theirs an id too.
- An Odin tree's elements take every contribution and filter a script's
  do, from any owner (Luau's too): `text`, `label`, `hidden`, `disabled`,
  `tooltip`, `class`, `order`, every style, and all 17 handlers.
- `.Remove` hides an element as if it weren't there, and it shows again,
  its state kept, as the owner is taken back; `.Wrap`s stack by priority.
- Each call returns a `Compose_Error` (`.Stale_Owner`, `.Bad_Target`,
  `.Bad_Prop`).
- Each goes at priority 0 unless given one (`priority = 10`): lower goes
  first among owners at one element, and a wrap innermost.
- `ui.portable(key, child)` moves `child`, its state kept, to the next
  mount of `key` in the same build: a panel moving between columns, or
  what a branch shows in one place or another, is made once.

`examples/composed` is an app made of contributions alone, and
`examples/tasks` an app with a plugin of its own.

## Examples

All in `bindings/odin/examples`, built in CI, each with a test driving it
headless in `bindings/odin/tests`:

- `counter`: tokens of the app's own and a two-tone button recipe.
- `messages` and `notes`: text input, a growing list, work off the app's
  thread posting to it (`ui.background`, `ui.post`).
- `composed`: three empty regions filled by two owners.
- `tasks`: a real app: states and computed states, a keyed virtual list,
  a menu, a confirming modal and tooltips, markdown and messages in two
  languages, and two plugins: one adds a status bar, one guards Add.
