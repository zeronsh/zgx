#!/usr/bin/env bash
# odin_package_check.sh: zgx's Odin package installed by opm the way an app
# gets it, outside this checkout, and an app built and run against the
# prebuilt library it brings.
#
#   scripts/odin_package_check.sh <archive>
#     # a zgx-foreign-<platform> archive (bindings/odin/build.sh --archive):
#     # served as the release of the package's version by a local stand-in
#     # for GitHub, holding only the package's committed files
#   scripts/odin_package_check.sh --release
#     # the package's version from GitHub itself, once its release is out
#
# In a new project in a temporary folder, `opm sync` resolves the package
# (`subdir = "bindings/odin/zgx"`, by version), pins every platform's
# archive and installs this one's; `opm build` builds the counter example
# with `import ui "libs:zgx"`, and `opm run` runs its interface headless,
# clicked. Needs opm (OPM, else on the PATH), Odin (ODIN, else on the
# PATH), git, curl and Python (PYTHON, else python3). KEEP=1 keeps the
# folder.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
python=${PYTHON:-python3}
opm=${OPM:-opm}
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/bindings/odin/zgx/odin.toml" | head -n1)
[ -n "$version" ] || { echo "odin_package_check: no version in bindings/odin/zgx/odin.toml" >&2; exit 1; }
tag="v$version"

archive=
case "${1:-}" in
--release) ;;
"" | -*) sed -n '2,19p' "$0" >&2; exit 2 ;;
*) archive=$(cd "$(dirname "$1")" && pwd)/$(basename "$1") ;;
esac

case "$(uname -s)" in
Darwin) os=macos ;;
MINGW* | MSYS* | CYGWIN*) os=windows ;;
*) os=linux ;;
esac
case "$(uname -m)" in
arm64 | aarch64) arch=arm64 ;;
*) arch=amd64 ;;
esac
platform="$os-$arch"
exe=
[ "$os" = windows ] && exe=.exe
# Paths as native programs read them (opm, git and Odin on Windows).
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else printf '%s' "$1"; fi; }

work=$(mktemp -d "${TMPDIR:-/tmp}/zgx-odin-package.XXXXXX")
work=$(cd "$work" && pwd -P)
server=
cleanup() {
	[ -n "$server" ] && kill "$server" 2>/dev/null || true
	if [ -z "${KEEP:-}" ]; then chmod -R u+w "$work" 2>/dev/null || true; rm -rf "$work"; else echo "kept $work"; fi
}
trap cleanup EXIT
# opm's cache and settings of its own, so nothing installed before counts.
export OPM_CACHE=$(native "$work/cache") OPM_CONFIG_DIR=$(native "$work/config")
unset ODIN_ROOT

if [ -n "$archive" ]; then
	case "$archive" in
	*"/zgx-foreign-$platform".tar.gz | *"/zgx-foreign-$platform".zip) ;;
	*) echo "odin_package_check: $archive is not zgx-foreign-$platform's archive" >&2; exit 1 ;;
	esac
	gh="$work/gh"
	# The repository at the version's tag: the package's committed files
	# alone, at their place (what opm's snapshot of the subdir holds).
	repo="$gh/git/zeronsh/zgx"
	mkdir -p "$repo"
	(cd "$root" && git ls-files -z bindings/odin/zgx) | (cd "$root" && xargs -0 tar cf -) | tar xf - -C "$repo"
	grep -q '^\[foreign.zgx\]' "$repo/bindings/odin/zgx/odin.toml" 2>/dev/null ||
		{ echo "odin_package_check: bindings/odin/zgx/odin.toml isn't committed (git ls-files), or has no [foreign.zgx]" >&2; exit 1; }
	export GIT_CONFIG_GLOBAL="$work/gitconfig" GIT_CONFIG_NOSYSTEM=1
	git config --global user.name "zgx package check"
	git config --global user.email "check@example.invalid"
	git config --global init.defaultBranch main
	git config --global core.autocrlf false
	(cd "$repo" && git init -q && git add -A && git commit -q -m "$tag" && git tag -a -m "$tag" "$tag")
	git config --global url."file:///$(native "$gh/git" | sed 's#^/##')/".insteadOf "https://github.com/"
	# Its release: this platform's archive, and a stand-in for the others'
	# (pinned by the lock, never downloaded here).
	release="$gh/releases/zeronsh/zgx/$tag"
	mkdir -p "$release"
	for p in linux-amd64 linux-arm64 macos-arm64 macos-amd64 windows-amd64; do
		name="zgx-foreign-$p.tar.gz"
		[ "$p" = windows-amd64 ] && name="zgx-foreign-$p.zip"
		if [ "$p" = "$platform" ]; then cp "$archive" "$release/$name"; else echo "$p" >"$release/$name"; fi
	done
	# GitHub's release API and downloads, as opm reads them.
	cat >"$work/server.py" <<'EOF'
import hashlib, http.server, os, sys, json, urllib.parse
root, port_file = sys.argv[1], sys.argv[2]
class H(http.server.BaseHTTPRequestHandler):
    def send(self, code, body, kind="application/json"):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        p = urllib.parse.unquote(self.path).strip("/").split("/")
        if p[:2] == ["api", "repos"] and len(p) >= 7 and p[4:6] == ["releases", "tags"]:
            tag = "/".join(p[6:])
            d = os.path.join(root, p[2], p[3], tag)
            if not os.path.isdir(d):
                return self.send(404, b'{"message":"Not Found"}')
            port = self.server.server_address[1]
            assets = [{
                "name": n,
                "browser_download_url": f"http://127.0.0.1:{port}/{p[2]}/{p[3]}/releases/download/{tag}/{n}",
                "digest": "sha256:" + hashlib.sha256(open(os.path.join(d, n), "rb").read()).hexdigest(),
            } for n in sorted(os.listdir(d))]
            return self.send(200, json.dumps({"tag_name": tag, "assets": assets}).encode())
        if len(p) >= 6 and p[2:4] == ["releases", "download"]:
            f = os.path.join(root, p[0], p[1], "/".join(p[4:-1]), p[-1])
            if os.path.isfile(f):
                return self.send(200, open(f, "rb").read(), "application/octet-stream")
        self.send(404, b"not found", "text/plain")
    def log_message(self, *a):
        pass
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
open(port_file, "w").write(str(s.server_address[1]))
s.serve_forever()
EOF
	"$python" "$work/server.py" "$(native "$gh/releases")" "$(native "$work/port")" &
	server=$!
	for _ in $(seq 100); do [ -s "$work/port" ] && break; sleep 0.1; done
	port=$(cat "$work/port")
	export OPM_GITHUB_API="http://127.0.0.1:$port/api" OPM_GITHUB_URL="http://127.0.0.1:$port"
fi

# The app: counter, as a project of its own would hold it.
app="$work/app"
mkdir -p "$app/counter" "$app/check"
cat >"$app/odin.toml" <<EOF
[package]
name = "counter"

[dependencies]
zgx = { git = "https://github.com/zeronsh/zgx", subdir = "bindings/odin/zgx", version = "$tag" }
EOF
sed 's#"lib:zgx"#"libs:zgx"#' "$root/bindings/odin/examples/counter/counter.odin" >"$app/counter/counter.odin"
grep -q '"libs:zgx"' "$app/counter/counter.odin"
# Its interface, headless: the library's script engine, layout and state
# run, not only link.
cat >"$app/check/check.odin" <<'EOF'
package check

import "core:fmt"
import "core:os"
import ui "libs:zgx"
import counter "../counter"

main :: proc() {
	h := ui.headless(480, 320)
	ui.mount(h, counter.app())
	ok := ui.has_text(h, "Clicked 0 times") && ui.click(h, "Add one") && ui.has_text(h, "Clicked 1 times")
	ui.destroy(h)
	if !ok {
		fmt.eprintln("check: counter didn't count a click")
		os.exit(1)
	}
	fmt.println("check: counter counted a click")
}
EOF

cd "$app"
"$opm" sync
grep -q "platform = \"$platform\"" odin.lock || { echo "odin_package_check: odin.lock pins no $platform archive" >&2; cat odin.lock >&2; exit 1; }
for p in linux-amd64 linux-arm64 macos-arm64 macos-amd64 windows-amd64; do
	grep -q "platform = \"$p\"" odin.lock || { echo "odin_package_check: odin.lock pins no $p archive" >&2; exit 1; }
done
lib=.opm/foreign/zgx/$platform/static
ls "$lib" | grep -q 'zgx_c' || { echo "odin_package_check: no library in $lib" >&2; ls -R .opm/foreign >&2; exit 1; }
"$opm" build counter -out:"$(native "$app/counter-app$exe")"
[ -x "$app/counter-app$exe" ] || [ -f "$app/counter-app$exe" ]
"$opm" run check -out:"$(native "$app/check-app$exe")"
echo "odin_package_check: zgx $tag on $platform: installed by opm, counter built and ran"
