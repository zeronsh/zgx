# zgx for Odin

zgx's retained interface, built from Odin: windows, elements, styles from the
theme's tokens, states, lists and handlers, with no Rust in the app. The
package is `zgx/` (`import ui "lib:zgx"` with `-collection:lib=bindings/odin`);
`zgx/zgx.odin`'s header shows an app, and `examples/` has two (`counter`,
`messages`).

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

On Linux, linking needs libdbus-1's development package (`libdbus-1-dev`);
X11, Wayland, fonts and Vulkan are loaded as the app runs. A library built on
one machine links apps for the same platform anywhere; on Linux, the glibc it
needs is the one of the machine that built it.
