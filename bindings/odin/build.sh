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
set -eu
here=$(cd "$(dirname "$0")" && pwd)
archive=
[ "${1:-}" = --archive ] && { archive=1; shift; }
out=${1:-"$here/zgx/foreign"}
root="$here/../.."
target=${CARGO_TARGET_DIR:-"$root/target"}
# `ZGX_C_PROFILE=dev` builds unoptimized, sharing a test build's crates;
# `dist` is a release's (one codegen unit, whole-program LTO).
profile=${ZGX_C_PROFILE:-release}
[ "$profile" = dev ] && built="$target/debug" || built="$target/$profile"

# zgx-c's features: sound on the system's output, with Ogg Vorbis, MP3 and
# Opus beside WAV, 3D scenes, video, and plugins (apps built for wasm, loaded
# with `ui.plugin_load`). `ZGX_C_FEATURES=` (empty) builds the library
# without.
features=${ZGX_C_FEATURES-audio,audio-vorbis,audio-mp3,audio-opus,scene3d,video,plugins}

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
