#!/bin/sh
# Builds an Odin app for a page: its module (Odin's js_wasm32, zgx-c's
# library from `bindings/odin/build.sh --web` linked in), wasm-bindgen's
# glue for the browser calls zgx-dom makes, and what loads them, in <out>;
# serve <out> and open it.
#
#   bindings/odin/web/build.sh <app> <out> -collection:lib=bindings/odin \
#     -collection:foreign=<folder> [odin build flags]
#
# Needs `odin`, and `wasm-bindgen` as Cargo.lock's (or `WASM_BINDGEN`
# naming it). Odin links with `wasm-ld`: Rust's own when none is on PATH.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
[ $# -ge 2 ] || { sed -n '2,12p' "$0" >&2; exit 2; }
app=$1 out=$2
shift 2
odin=${ODIN:-odin}
bindgen=${WASM_BINDGEN:-wasm-bindgen}
foreign=
for flag in "$@"; do
	case "$flag" in -collection:foreign=*) foreign=${flag#-collection:foreign=} ;; esac
done
[ -n "$foreign" ] || { echo "web/build.sh: give -collection:foreign=<folder>" >&2; exit 2; }
static="$foreign/zgx/js-wasm32/static"
[ -f "$static/exports" ] || { echo "web/build.sh: no $static; run bindings/odin/build.sh --web <folder>" >&2; exit 2; }
if ! command -v wasm-ld >/dev/null 2>&1; then
	host=$(rustc -vV | sed -n 's/^host: //p')
	PATH="$(rustc --print sysroot)/lib/rustlib/$host/bin/gcc-ld:$PATH"
fi
mkdir -p "$out"
# Its names kept as linked (`--no-demangle`): wasm-bindgen names its glue
# from them, and two closures' demangled ones are the same. `exports` keeps
# what the glue calls.
"$odin" build "$app" -target:js_wasm32 "$@" -out:"$out/app.wasm" \
	-extra-linker-flags:"--no-demangle @$static/exports"
"$bindgen" "$out/app.wasm" --target web --out-dir "$out" --out-name app --no-typescript
rm "$out/app.wasm"
cp "$("$odin" root)/core/sys/wasm/js/odin.js" "$here/odin_env.js" "$here/zgx.js" "$here/index.html" "$out/"
echo "$out"
