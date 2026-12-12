#!/bin/sh
# Builds zgx for the Odin bindings from this checkout into a `foreign`
# collection: `<out>/zgx/<platform>/static/` holds the static library (what
# apps link by default), `<out>/zgx/<platform>/shared/` the shared one
# (`-define:ZGX_SHARED=true`, for development). A release archive holds the
# same `zgx/<platform>/` folder (`--archive`), and opm fills it from one.
#
#   bindings/odin/build.sh [out]        # out defaults to bindings/odin/zgx/foreign
#   odin run bindings/odin/examples/counter \
#     -collection:lib=bindings/odin -collection:foreign=bindings/odin/zgx/foreign
#
#   ZGX_C_PROFILE=dist bindings/odin/build.sh --archive <out>
#     # also writes <out>/zgx-foreign-<platform>.tar.gz (.zip on Windows),
#     # with the licences of everything the library holds
#
#   WASI_SDK=<wasi-sdk> bindings/odin/build.sh --web [out]
#     # `<out>/zgx/js-wasm32/`, for apps built for a page (profile `web`)
#     # (`bindings/odin/web/build.sh`, docs/odin.md's "In a browser")
set -eu
here=$(cd "$(dirname "$0")" && pwd)
archive= web=
[ "${1:-}" = --web ] && { web=1; shift; }
[ "${1:-}" = --archive ] && { archive=1; shift; }
out=${1:-"$here/zgx/foreign"}
root="$here/../.."
target=${CARGO_TARGET_DIR:-"$root/target"}
# `ZGX_C_PROFILE=dev` builds unoptimized, sharing a test build's crates;
# `dist` is a release's (one codegen unit, whole-program LTO).
profile=${ZGX_C_PROFILE:-release}
[ "$profile" = dev ] && built="$target/debug" || built="$target/$profile"

# zgx-c's features: sound on the system's output, with Ogg Vorbis, MP3 and
# Opus beside WAV, 3D scenes, and video. `ZGX_C_FEATURES=` (empty) builds the
# library without.
features=${ZGX_C_FEATURES-audio,audio-vorbis,audio-mp3,audio-opus,scene3d,video}

# For a page (wasm32): zgx-dom draws the app in it. The script engine's C++
# is built with wasi-sdk (zgx-dom's luau-env.sh), and the C and C++ libraries it
# calls are added to the archive, so an app's link needs nothing else. The
# archive is named as an object (foreign.odin says why), and `exports` names
# what wasm-bindgen's glue calls, for the app's link to keep.
if [ -n "$web" ]; then
	[ -z "$archive" ] || { echo "build.sh: --web makes no archive yet" >&2; exit 2; }
	: "${WASI_SDK:?set WASI_SDK to a wasi-sdk (34 or later) to build for a page}"
	. "$root/crates/zgx-dom/luau-env.sh"
	# A debug script engine is too slow for a page: `dev` is the browser
	# tests' profile (optimized, no LTO), sharing their crates. A page is
	# otherwise built as `web` (Cargo.toml: what it runs hot for speed, the
	# rest for size); `ZGX_C_PROFILE=web-small` is all for size.
	[ "$profile" = dev ] && profile=wasm-test
	[ -n "${ZGX_C_PROFILE:-}" ] || profile=web
	# A page's features: video (its sounds, compositions and a live preview;
	# no GPU draws or writes its frames). `ZGX_C_WEB_FEATURES=` builds it
	# without; `video,scene3d` adds 3D scenes and `video,video-render`
	# renders to files (`zgx_video_render_then`), each drawn through the
	# browser's WebGPU (a bigger page: they're opt-in).
	cargo rustc --profile "$profile" --locked -p zgx-c --lib --crate-type staticlib \
		--features "${ZGX_C_WEB_FEATURES-video}" \
		--target wasm32-unknown-unknown --manifest-path "$root/Cargo.toml"
	dir="$out/zgx/js-wasm32"
	rm -rf "$dir"
	mkdir -p "$dir/static"
	cp "$target/wasm32-unknown-unknown/$profile/libzgx_c.a" "$dir/static/libzgx_c.o"
	# The C and C++ libraries the script engine's C++ needs, once each:
	# luau-env.sh leaves them out of each crate (`-bundle`).
	sysroot="$WASI_SDK/share/wasi-sysroot/lib/wasm32-wasip1"
	"$WASI_SDK/bin/llvm-ar" qL "$dir/static/libzgx_c.o" \
		"$sysroot/eh/libc++.a" "$sysroot/eh/libc++abi.a" "$sysroot/eh/libunwind.a" "$sysroot/libc.a"
	"$WASI_SDK/bin/llvm-nm" --defined-only -j "$dir/static/libzgx_c.o" 2>/dev/null |
		grep -E '^(__wbindgen_|__externref_)' | sort -u | sed 's/^/--export-if-defined=/' >"$dir/static/exports"
	echo "$dir"
	exit 0
fi

# The platform names opm and foreign.odin use.
case "$(uname -s)" in
Darwin) os=macos ;;
MINGW* | MSYS* | CYGWIN*) os=windows ;;
FreeBSD) os=freebsd ;;
*) os=linux ;;
esac
case "$(uname -m)" in
arm64 | aarch64) arch=arm64 ;;
*) arch=amd64 ;;
esac
platform="$os-$arch"

# On Linux the C++ runtime the script engine needs is linked in, the
# compiler's own libstdc++.a (vendor/mlua-sys's `ZGX_STATIC_CXX`): a
# prebuilt library needs no libstdc++.so where it runs, and an app links no
# C++ runtime for it. macOS has libc++ in the system; Windows uses MSVC's,
# static (below).
[ "$os" = linux ] && export ZGX_STATIC_CXX=1
# On Windows it is built on the static C runtime (`/MT`, the C and C++ it
# compiles too), as Odin links every app (`/defaultlib:libcmt`): a library on
# the DLL runtime (`/MD`) asks for `msvcrt.lib`, which Odin's linker
# (radlink) never loads, and its `__imp_` calls go unresolved.
[ "$os" = windows ] && export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
# The oldest macOS Rust targets, so what links it needn't be newer.
[ "$os" = macos ] && export MACOSX_DEPLOYMENT_TARGET=${MACOSX_DEPLOYMENT_TARGET:-11.0}
# One kind of library per build: a crate built as several kinds at once gets
# no LTO (the static library was 218 MB, 34 MB alone). zgx-c's build.rs names
# the shared library for where apps find it (`@rpath`, its SONAME).
for kind in staticlib cdylib; do
	cargo rustc --profile "$profile" --locked -p zgx-c --lib --crate-type "$kind" \
		--features "$features" --manifest-path "$root/Cargo.toml"
done

dir="$out/zgx/$platform"
rm -rf "$dir"
mkdir -p "$dir/static" "$dir/shared"
case "$os" in
macos)
	cp "$built/libzgx_c.a" "$dir/static/"
	cp "$built/libzgx_c.dylib" "$dir/shared/"
	;;
windows)
	cp "$built/zgx_c.lib" "$dir/static/"
	cp "$built/zgx_c.dll" "$built/zgx_c.dll.lib" "$dir/shared/"
	;;
*)
	cp "$built/libzgx_c.a" "$dir/static/"
	cp "$built/libzgx_c.so" "$dir/shared/"
	;;
esac
# A static library that calls the script engine's C++ names the C++ runtime
# for the apps linking it (foreign.odin reads this): an unoptimized one
# always (nothing removes what no call reaches), an optimized one only with
# `video`, which plays Luau compositions; one that calls none doesn't name a
# library it never uses. Linux's holds its C++ runtime (above).
case "$os,$profile,$features," in
linux,*) ;;
*,dev,* | *video,*) : >"$dir/static/links-c++" ;;
esac

if [ -n "$archive" ]; then
	python=${PYTHON:-python3}
	cp "$root/LICENSE" "$dir/"
	"$python" "$root/scripts/third_party_notices.py" -p zgx-c --features "$features" \
		--manifest-path "$root/Cargo.toml" >"$dir/THIRD-PARTY.md"
	name="zgx-foreign-$platform"
	if [ "$os" = windows ]; then
		(cd "$out" && rm -f "$name.zip" && "$python" -m zipfile -c "$name.zip" zgx)
		echo "$out/$name.zip"
	else
		tar czf "$out/$name.tar.gz" -C "$out" "zgx/$platform"
		echo "$out/$name.tar.gz"
	fi
else
	echo "$dir"
fi
