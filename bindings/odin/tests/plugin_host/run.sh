#!/bin/sh
# Builds the counter example as a plugin (wasi_wasm64p32) and the host
# (plugin_host_test.odin) at $1, then runs the host with the plugin. The
# rest of the arguments go to both `odin build`s (the collections); $ODIN
# names the compiler (`odin` on PATH).
set -eu
out=$1
shift
here=$(dirname "$0")
"${ODIN:-odin}" build "$here/../../examples/counter" "$@" -target:wasi_wasm64p32 -out:"$out.wasm"
"${ODIN:-odin}" build "$here" "$@" -out:"$out"
"$out" "$out.wasm"
