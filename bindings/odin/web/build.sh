#!/bin/sh
# Builds an Odin app for a page: its module (Odin's js_wasm32, zgx-c's
# library from `bindings/odin/build.sh --web` linked in), wasm-bindgen's
# glue for the browser calls zgx-dom makes, the app's files (its folder but
# its Odin source), and what loads them, in <out>; serve <out> and open it.
#
#   bindings/odin/web/build.sh <app> <out> -collection:lib=bindings/odin \
#     -collection:foreign=<folder> [odin build flags]
#
# Needs `odin`, and `wasm-bindgen` as Cargo.lock's (or `WASM_BINDGEN`
# naming it). Odin links with `wasm-ld`: Rust's own when none is on PATH.
# binaryen's `wasm-opt` (or `WASM_OPT` naming it; `WASM_OPT=` for none)
# makes the module smaller.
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
# Optimized for size, its function names (only stack traces read them)
# dropped: a 7 MB page (gzipped) 0.47 MB smaller, and quicker to compile.
# The features are those Rust's wasm32 target builds with, which browsers
# have had since 2021.
opt=${WASM_OPT-wasm-opt}
if [ -n "$opt" ] && command -v "$opt" >/dev/null 2>&1; then
	"$opt" -Oz --strip-debug --strip-producers \
		--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
		--enable-mutable-globals --enable-reference-types --enable-multivalue \
		"$out/app_bg.wasm" -o "$out/app_bg.wasm"
elif [ -n "$opt" ]; then
	echo "web/build.sh: no $opt (binaryen's): the page is left as linked, about 7% bigger" >&2
fi
# The app's folder, its Odin source aside (its locale files, say), as the
# page's files: what reads a folder (`ui.i18n`) reads them, by the path the
# app was built at (`#directory`) or one relative to it.
if [ -d "$app" ]; then root=$(cd "$app" && pwd -P); else root=$(cd "$(dirname "$app")" && pwd -P); fi
{
	printf 'export const root = "%s";\nexport const files = {\n' "$root"
	(cd "$root" && find . -type f ! -name '*.odin' ! -path '*/.*' | LC_ALL=C sort) |
		while IFS= read -r file; do
			case "$file" in *'"'* | *'\'*) echo "web/build.sh: can't name $file in a page" >&2; exit 1 ;; esac
			printf '\t"%s": "%s",\n' "${file#./}" "$(base64 <"$root/$file" | tr -d '\n')"
		done
	printf '};\n'
} >"$out/files.js"
cp "$("$odin" root)/core/sys/wasm/js/odin.js" "$here/odin_env.js" "$here/zgx.js" "$here/index.html" "$out/"
echo "$out"
