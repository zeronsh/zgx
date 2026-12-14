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
  `ui.peek` (read without tracking); `ui.computed(proc() -> int {...})`
  (an `Int`, `Num`, `Bool` or, returning a string, `Str`), `ui.effect`,
  `ui.batch`, `ui.after`, `ui.every`. A state given to an element *is* its
  binding: `ui.text({"Clicked ", count, " times"})` updates as `count`
  changes, with no proc run, as a Luau template does. What one state can't
  carry, a proc works out: `ui.reactive_text(subject_of, mail)` is a text's
  part and `ui.reactive_style(f)` a style, each asked again as the states
  it reads change and gone with its element (a row's with the row), as
  Luau's `function() return … end` and Rust's `text_signal(move || …)`
  are.
- **Records.** A list of the app's own structs, as a Luau state holding a
  list of tables: `mails := ui.records(Mail)`, `ui.add_record(mails, m)`,
  `ui.remove_record`, `ui.move_record` (its `ids` are written by these
  alone: the records are kept in their order beside them, what a filter's
  pass reads with no lookup an id). A row reads its record with
  `ui.read_record(ui.record(mails, row.key))` in what follows it, and
  `m := ui.edit_record(rec); m.unread = false` (Luau's `set_key` and
  `patch`) updates only what read that record, as the scope ends. Rows by
  record: `ui.each({items = mails.ids, …})`, or a virtual list's
  `{count = mails.count, key = ui.record_key, data = mails}` (its keys
  read in one copy of the ids, not one call a row).
  `ui.sorted_records` keeps them in order (Luau's `ui.sorted`: a record
  written is re-placed alone, by a binary search), or filtered alone in
  the list's order with no `less` (a mailbox's mails, a search's); its
  `before` proc reads the states `keep` compares with once a pass, as a
  closure would capture them, rather than once a record. And
  `ui.record_list` follows every record (a count of the unread).
- **What a build owns.** `ui.use_state`, `ui.use_effect`, `ui.use_computed`
  and `ui.use_new(T)` (a `T` on the heap) made in a component's build, a
  row's, or what `show`, `switch_view` and `tabs` build, are that
  instance's, as Luau's `ui.use_state` is: each row's own, and let go as
  what the build made goes (an effect stops, memory is freed). A row
  scrolled out of a list and back is made anew. `ui.state`, `ui.effect`
  and `ui.computed` are the app's wherever they are made, until
  `ui.release_state`, `ui.release_effect` or `ui.release_computed`.
- **Lists.** `ui.list({count = n, row = row_proc, key = key_proc})` is
  Luau's virtual list: rows are made as they come into view, keyed rows
  keep their elements as their items move. `ui.each` builds every row, for
  short lists.
- **Choices.** `ui.show(cond, then, otherwise, data)` takes a `Bool`
  state, or a proc read as Luau's `ui.show(function() … end, …)` is (made
  again as what it reads changes, and only a turned result builds the
  other branch): `ui.show(proc(p: ^Paper) -> bool {return ui.get(renaming)
  == p.id}, title_input, title_text, p)` is a row's own test with no state
  made for it, as cheap as Rust's `switch_or_none`.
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
  `JsonData`, `ui.component`): Odin has `core:encoding/json` and its own
  types (a list of them is `ui.records`), and a proc returning a `Node`
  already is a component.
- **Script conveniences Rust has no API for either** (`ui.zip`,
  `ui.sleep`, `ui.try`): Odin writes its files (`core:os`), waits with
  `after`, and returns failures as values. (`ui.persist`, `ui.sorted` and
  `ui.debounced` are Odin's too: `ui.persist`, `ui.sorted_items`,
  `ui.debounced`.)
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
- `messages` and `notes`: text input, a growing list, a thread posting
  to the app's (`ui.post`).
- `composed`: three empty regions filled by two owners.
- `tasks`: a real app: states and computed states, a keyed virtual list,
  a menu, a confirming modal and tooltips, markdown and messages in two
  languages, and two plugins: one adds a status bar, one guards Add.
