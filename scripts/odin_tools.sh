#!/usr/bin/env bash
# odin_tools.sh <dir>: the Odin compiler CI pins and opm, for this platform,
# into <dir>/odin/ (the compiler, `odin` or `odin.exe`) and <dir>/opm/ (`opm`
# or `opm.exe`, built with that Odin). Prints the two programs' paths, the
# compiler's first. Kept between runs: a folder already holding them is used
# as it is. Exits 3 on a platform Odin ships no build for (macos-amd64).
#
# Odin is the release linux-odin tests with, checked against its digest.
# opm is built from a pinned commit: its first with `[foreign]` (prebuilt
# libraries from a package's releases), which no release of it has yet.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dir=$1
mkdir -p "$dir"
dir=$(cd "$dir" && pwd)
odin_tag=dev-2026-11a
opm_commit=dc78cadc374f246537a8022d97938851fb62ec88
python=${PYTHON:-python3}

case "$(uname -s)" in
Darwin) os=macos ;;
MINGW* | MSYS* | CYGWIN*) os=windows ;;
*) os=linux ;;
esac
case "$(uname -m)" in
arm64 | aarch64) arch=arm64 ;;
*) arch=amd64 ;;
esac
exe=
[ "$os" = windows ] && exe=.exe
case "$os-$arch" in
linux-amd64) sum=65c9f6e97d6f8a30930e151f270ce5aeaa98fe8b2ba49fe067394e2af04f7618 ;;
linux-arm64) sum=5bdba22447ea46a99765235e401c2ad83930f967f987aab1531ed76c3aa7ea3b ;;
macos-arm64) sum=fa10eee280c8786758e3ff0b8fdd9355e1c9447b1f0b8c72764e25ee4ebc3e22 ;;
windows-amd64) sum=259effedf2997293c8fa4a5e497496f8ebce9f826652d9dd353a9dd2113c31fd ;;
*)
	echo "odin_tools: Odin $odin_tag has no build for $os-$arch" >&2
	exit 3
	;;
esac
asset="odin-$os-$arch-$odin_tag.tar.gz"
[ "$os" = windows ] && asset="odin-$os-$arch-$odin_tag.zip"

if [ ! -x "$dir/odin/odin$exe" ]; then
	rm -rf "$dir/odin" "$dir/odin-unpack"
	"$here/fetch_release.sh" odin-lang/Odin "$odin_tag" "$asset" "$dir/$asset"
	got=$("$python" -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$dir/$asset")
	[ "$got" = "$sum" ] || { echo "odin_tools: $asset is $got, not $sum" >&2; exit 1; }
	mkdir -p "$dir/odin-unpack"
	case "$asset" in
	*.zip) "$python" -m zipfile -e "$dir/$asset" "$dir/odin-unpack" ;;
	*) tar xzf "$dir/$asset" -C "$dir/odin-unpack" ;;
	esac
	rm "$dir/$asset"
	# The distribution, at the archive's root or in its one folder.
	top="$dir/odin-unpack"
	if [ ! -e "$top/odin$exe" ] && [ "$(ls "$top" | wc -l)" -eq 1 ]; then top="$top/$(ls "$top")"; fi
	mv "$top" "$dir/odin"
	rm -rf "$dir/odin-unpack"
	chmod +x "$dir/odin/odin$exe"
fi

if [ ! -x "$dir/opm/opm$exe" ]; then
	rm -rf "$dir/opm"
	git init -q "$dir/opm"
	git -C "$dir/opm" fetch -q --depth 1 https://github.com/zeronsh/opm "$opm_commit"
	git -C "$dir/opm" checkout -q FETCH_HEAD
	(cd "$dir/opm" && "$dir/odin/odin$exe" build src -out:"opm$exe" -o:speed >/dev/null)
fi

echo "$dir/odin/odin$exe"
echo "$dir/opm/opm$exe"
