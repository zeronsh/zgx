#!/bin/sh
# Builds the app test (app_test.odin) at $1 and runs it offscreen: on macOS
# with ZGX_OFFSCREEN=1 (no window of it is ever shown), elsewhere on the
# display set or else under Xvfb. The rest of the arguments go to `odin
# build` (the collections); $ODIN names the compiler (`odin` on PATH).
set -eu
out=$1
shift
"${ODIN:-odin}" build "$(dirname "$0")" "$@" -out:"$out"
case "$(uname)" in
Darwin) ZGX_OFFSCREEN=1 "$out" ;;
*) if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then "$out"; else xvfb-run -a "$out"; fi ;;
esac
