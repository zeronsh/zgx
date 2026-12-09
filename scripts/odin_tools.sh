#!/usr/bin/env bash
# odin_tools.sh <dir>: the Odin compiler CI pins and opm, for this platform,
# into <dir>/odin/ (the compiler, `odin` or `odin.exe`) and <dir>/opm/ (`opm`
# or `opm.exe`, its release's build). Prints the two programs' paths, the
# compiler's first. Kept between runs: a folder already holding them is used
# as it is. Exits 3 on a platform Odin ships no build for (macos-amd64).
#
# Odin is the release linux-odin tests with; opm is v0.3.0, its first release
# with `[foreign]` (prebuilt libraries from a package's releases). Each is
# checked against its digest here, opm's from its release's checksums.txt.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dir=$1
mkdir -p "$dir"
dir=$(cd "$dir" && pwd)
odin_tag=dev-2026-11a
opm_tag=v0.3.0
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
linux-amd64)
	sum=65c9f6e97d6f8a30930e151f270ce5aeaa98fe8b2ba49fe067394e2af04f7618
	opm_sum=97958e12bfeeab26bbda223e47f865fed9e11f837c7d98f9be2230ec878d6c8a
	;;
linux-arm64)
	sum=5bdba22447ea46a99765235e401c2ad83930f967f987aab1531ed76c3aa7ea3b
	opm_sum=8c3ba36fdf35efb1c70664c6f98ce86bb3db721c7c137dad01717deb0877d584
	;;
macos-arm64)
	sum=fa10eee280c8786758e3ff0b8fdd9355e1c9447b1f0b8c72764e25ee4ebc3e22
	opm_sum=284f59abccb58884baf7a2a7fb73b6cd73805e5e38c93b98ffac5e473ad78290
	;;
windows-amd64)
	sum=259effedf2997293c8fa4a5e497496f8ebce9f826652d9dd353a9dd2113c31fd
	opm_sum=a2557754404a0795969f2605343b40784cb2f77333ae1bd64f88d1c4a9fa7247
	;;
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
	mkdir -p "$dir/opm"
	opm_asset="opm-$os-$arch$exe"
	"$here/fetch_release.sh" zeronsh/opm "$opm_tag" "$opm_asset" "$dir/opm/opm.download"
	got=$("$python" -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$dir/opm/opm.download")
	[ "$got" = "$opm_sum" ] || { echo "odin_tools: $opm_asset is $got, not $opm_sum" >&2; exit 1; }
	mv "$dir/opm/opm.download" "$dir/opm/opm$exe"
	chmod +x "$dir/opm/opm$exe"
fi

echo "$dir/odin/odin$exe"
echo "$dir/opm/opm$exe"
