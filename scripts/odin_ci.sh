#!/usr/bin/env bash
# odin_ci.sh ODIN FOREIGN: the Odin bindings' checks, as CI runs them on
# each platform (linux-odin, macos-odin in the macos job, windows-odin).
# With the compiler at ODIN and zgx-c's `foreign` collection at FOREIGN
# (bindings/odin/build.sh's): their tests, the app test (windows and embeds
# in a running app: bindings/odin/tests/app), and the examples built. Each
# part's seconds go to the step summary when CI has one.
set -eu
odin=$1 foreign=$2
c=(-collection:lib=bindings/odin "-collection:foreign=$foreign")
exe=
case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) exe=.exe ;;
esac
timed() {
	local what=$1 start=$SECONDS
	shift
	"$@"
	echo "odin_ci: $what took $((SECONDS - start)) s"
	[ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "- Odin: $what, $((SECONDS - start)) s" >>"$GITHUB_STEP_SUMMARY"
}
timed tests "$odin" test bindings/odin/tests "${c[@]}" -out:"target/odin-tests$exe"
timed "app test" env ODIN="$odin" bindings/odin/tests/app/run.sh target/odin-app-test "${c[@]}"
examples() {
	for e in counter messages tasks composed notes; do
		"$odin" build "bindings/odin/examples/$e" "${c[@]}" -out:"target/odin-$e$exe"
	done
}
timed examples examples
