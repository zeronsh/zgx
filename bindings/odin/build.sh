#!/bin/sh
# Builds zgx for the Odin bindings from this checkout, into a `native`
# collection: `<out>/zgx/` holds the static library (what apps link by
# default) and the shared one (`-define:ZGX_SHARED=true`, for development).
#
#   bindings/odin/build.sh [out]        # out defaults to bindings/odin/native
#   odin run bindings/odin/examples/counter \
#     -collection:lib=bindings/odin -collection:native=bindings/odin/native
#
# Apps on opm get the same directory from a release, with no Rust.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:-"$here/native"}
target=${CARGO_TARGET_DIR:-"$here/../../target"}
# `ZGX_C_PROFILE=dev` builds unoptimized, sharing a test build's crates.
profile=${ZGX_C_PROFILE:-release}
[ "$profile" = dev ] && built="$target/debug" || built="$target/$profile"

# The oldest macOS Rust targets, so what links it needn't be newer.
[ "$(uname -s)" = Darwin ] && export MACOSX_DEPLOYMENT_TARGET=${MACOSX_DEPLOYMENT_TARGET:-11.0}
cargo build --profile "$profile" --locked -p zgx-c --manifest-path "$here/../../Cargo.toml"

mkdir -p "$out/zgx"
case "$(uname -s)" in
Darwin)
	cp "$built/libzgx_c.a" "$out/zgx/"
	cp "$built/libzgx_c.dylib" "$out/zgx/"
	# Found beside the app, as Odin's executables look (`@loader_path`).
	install_name_tool -id @rpath/libzgx_c.dylib "$out/zgx/libzgx_c.dylib"
	;;
MINGW* | MSYS* | CYGWIN*)
	cp "$built/zgx_c.lib" "$out/zgx/"
	cp "$built/zgx_c.dll" "$built/zgx_c.dll.lib" "$out/zgx/"
	;;
*)
	cp "$built/libzgx_c.a" "$built/libzgx_c.so" "$out/zgx/"
	;;
esac
echo "$out/zgx"
