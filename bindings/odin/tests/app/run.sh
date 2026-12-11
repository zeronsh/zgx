#!/bin/sh
# Builds the app test (app_test.odin) at $1 and runs it: on macOS with
# ZGX_OFFSCREEN=1 (no window of it is ever shown), on Windows on the desktop
# it has, on Linux on the display set or else under Xvfb. The rest of the
# arguments go to `odin build` (the collections); $ODIN names the compiler
# (`odin` on PATH).
set -eu
out=$1
shift
case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) out="$out.exe" ;;
esac
"${ODIN:-odin}" build "$(dirname "$0")" "$@" -out:"$out"
case "$(uname -s)" in
Darwin) ZGX_OFFSCREEN=1 "$out" ;;
MINGW* | MSYS* | CYGWIN*) "$out" ;;
*) if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then "$out"; else xvfb-run -a "$out"; fi ;;
esac
