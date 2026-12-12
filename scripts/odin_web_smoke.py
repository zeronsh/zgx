#!/usr/bin/env python3
"""An Odin app in a page, in headless Chrome: bindings/odin/tests/web built
for a page (bindings/odin/web/build.sh) shows its text and an f16 round
trip's result, a press of its button counts, its messages come from the
locale files build.sh put in the page, in English and then in French, and
work it gave `ui.background` ran after its `main` returned and posted back,
a PNG decodes to its size and straight RGBA pixels, a drawing renders to a
PNG, a menu it opens chooses, a file picked in the browser's file picker
reads back, a file saves through the save picker's handle and, without
one, downloads, a prompt shows in the page, answered by a press and by
Escape, a folder of the page's own is written, listed and read, kept,
and found again once the page reloads, and other windows open as panels
over the page: one renamed from inside, its close refused and then
allowed, and one declared, its close button setting its state false. A
3D scene draws through the browser's WebGPU (with no GPU, SwiftShader's
adapter and ANGLE, which headless Chrome uses when told to): the page,
captured as it shows, has the red cube in the scene's middle on its dark
gray background. And a composition exports to a WebM in the page's
folder, drawn through WebGPU and encoded by WebCodecs, which the page
plays back: its frames' colours, and its sound; and a view's composition
to PNGs there, its sequence showing in its time; and a still drawn and
written as a PNG there; a stage and a script's film drawn; and frames
encoded into a WebM there, joined to itself with a WAV for its sound.
Served by `zgx serve` (`ZGX`, else the one on PATH), following a copy of
the app: its script, followed as it's saved, lists its compositions again
as the smoke saves the copy.

    python3 scripts/odin_web_smoke.py <site>

The site is served by `zgx serve`, and Chrome driven by chromedriver
(`CHROMEDRIVER`, else the one on PATH; `CHROME` names the browser, else
chromedriver finds one). Each check is printed; any failing, or an error
in the page's console, exits 1."""

import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

# hello.odin's sound: 0.25 seconds of stereo at 48 kHz, a square at half
# scale (-3 dB of a full-scale sine, on a -70 dB floor) then silence; as a
# 24-bit WAV, 3 bytes a sample past its header.
SOUNDED = "sound 24000 samples, level 0.95 then 0.00, peaks 0.50 0.00, wav 72044 bytes"
DEADLINE = int(os.environ.get("ODIN_WEB_SMOKE_DEADLINE", 120))  # seconds, for the whole run


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def zgx_serve(site: str, app: str, end: float):
    """`zgx serve` serving `site` and following `app`: the process, and its
    port once it listens."""
    port = free_port()
    zgx = os.environ.get("ZGX") or shutil.which("zgx")
    if not zgx:
        raise SystemExit("odin_web_smoke: no zgx to serve with (set ZGX: cargo build -p zgx-script --bin zgx)")
    proc = subprocess.Popen([zgx, "serve", "--port", str(port), "--app", app, site],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    while time.monotonic() < end:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=1):
                return proc, port
        except OSError:
            if proc.poll() is not None:
                raise SystemExit(f"odin_web_smoke: zgx serve ended ({proc.returncode})")
            time.sleep(0.1)
    raise SystemExit("odin_web_smoke: zgx serve never listened")


def app_copy(site: str) -> str:
    """A copy of the app the site was built from (its files.js names it),
    for the page to follow as the smoke saves its files."""
    with open(os.path.join(site, "files.js")) as f:
        root = re.search(r'export const root = "(.*)";', f.read()).group(1)
    copy = os.path.join(tempfile.mkdtemp(prefix="odin-web-smoke-"), "app")
    shutil.copytree(root, copy)
    return copy


class Driver:
    def __init__(self, port: int):
        self.base = f"http://127.0.0.1:{port}"
        self.session = ""

    def call(self, method: str, path: str, body=None):
        data = None if body is None else json.dumps(body).encode()
        url = f"{self.base}/session/{self.session}{path}" if self.session else f"{self.base}{path}"
        req = urllib.request.Request(url, data=data, method=method,
                                     headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=30) as r:
            return json.loads(r.read() or b"{}").get("value")

    def click(self, label: str, what: str = "button"):
        found = self.call("POST", "/element", {"using": "xpath", "value": f"//{what}[contains(., '{label}')]"})
        self.call("POST", f"/element/{next(iter(found.values()))}/click", {})

    def script(self, js: str):
        return self.call("POST", "/execute/sync", {"script": js, "args": []})

    def cdp(self, cmd: str, params: dict):
        return self.call("POST", "/goog/cdp/execute", {"cmd": cmd, "params": params})

    def keys(self, text: str):
        """`text` typed into what has focus (`\ue00c` is Escape)."""
        active = self.call("GET", "/element/active")
        self.call("POST", f"/element/{next(iter(active.values()))}/value", {"text": text})

    def text(self) -> str:
        return self.call("POST", "/execute/sync",
                         {"script": "return document.body ? document.body.innerText : ''", "args": []}) or ""


def until(what: str, check, end: float) -> bool:
    while time.monotonic() < end:
        if check():
            print(f"odin_web_smoke: ok: {what}")
            return True
        time.sleep(0.2)
    print(f"odin_web_smoke: FAILED: {what}")
    return False


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    end = time.monotonic() + DEADLINE
    site = sys.argv[1]
    chromedriver = os.environ.get("CHROMEDRIVER") or shutil.which("chromedriver")
    if not chromedriver:
        print("odin_web_smoke: no chromedriver (set CHROMEDRIVER)", file=sys.stderr)
        return 2
    app = app_copy(site)
    server, served = zgx_serve(site, app, end)
    page = f"http://127.0.0.1:{served}/"
    port = free_port()
    proc = subprocess.Popen([chromedriver, f"--port={port}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    driver = Driver(port)
    try:
        if not until("chromedriver answers", lambda: _ready(driver), end):
            return 1
        # WebGPU: SwiftShader's adapter, and its ANGLE for a canvas to
        # present to (with `--disable-gpu`, a canvas's texture is invalid).
        options = {"args": ["--headless=new", "--no-sandbox", "--enable-unsafe-webgpu",
                            "--use-angle=swiftshader", "--enable-unsafe-swiftshader"]}
        if os.environ.get("CHROME"):
            options["binary"] = os.environ["CHROME"]
        made = driver.call("POST", "/session", {"capabilities": {"alwaysMatch": {
            "browserName": "chrome", "goog:chromeOptions": options,
            "goog:loggingPrefs": {"browser": "ALL"}}}})
        driver.session = made["sessionId"]
        driver.call("POST", "/url", {"url": page})
        ok = until("the app's text is shown", lambda: "Hello from Odin" in driver.text(), end)
        ok = until("f16 converts both ways through Odin's helpers", lambda: "half ok" in driver.text(), end) and ok
        ok = until("the count starts at 0", lambda: "Clicked 0 times" in driver.text(), end) and ok
        ok = until("background work ran at the page's next turn and posted back",
                   lambda: "background ok" in driver.text(), end) and ok
        ok = until("a PNG decodes as on the desktop",
                   lambda: "decoded 2x1 ff0000ff 0000ff80" in driver.text(), end) and ok
        ok = until("a drawing renders to a PNG in the page, its view placed",
                   lambda: "rendered 2x1 0000ffff 00ff00ff" in driver.text(), end) and ok
        driver.click("Open menu")
        ok = until("a menu the app opens shows in the page, its shortcut beside its item",
                   lambda: "Say hi" in driver.text() and "Cmd+Shift+H" in driver.text(), end) and ok
        driver.click("Say hi", "*[@role='menuitem']")
        ok = until("its item's action comes to the menu action handler",
                   lambda: "menu chose hi" in driver.text(), end) and ok
        ok = files(driver, end) and ok
        driver.click("Ask")
        ok = until("a prompt shows in the page", lambda: "Discard changes?" in driver.text(), end) and ok
        driver.click("Yes", "dialog//button")
        ok = until("the button pressed answers it", lambda: "answered Yes" in driver.text(), end) and ok
        driver.click("Ask")
        until("it shows again", lambda: "Discard changes?" in driver.text(), end)
        driver.keys("\ue00c")
        ok = until("closed with Escape, a Yes/No prompt answers No",
                   lambda: "answered No" in driver.text(), end) and ok
        if ok:
            driver.click("Add one")
            ok = until("a press of its button counts", lambda: "Clicked 1 times" in driver.text(), end)
        ok = until("its locales folder loads in the page", lambda: "i18n ok" in driver.text(), end) and ok
        ok = until("a message formats from en.json", lambda: "Messages from 2 files" in driver.text(), end) and ok
        if ok:
            driver.click("Français")
            ok = until("asked for French, it formats from fr.json",
                       lambda: "Messages de 2 fichiers" in driver.text(), end)
        ok = windows(driver, end) and ok
        ok = video(driver, end) and ok
        ok = scene(driver, end) and ok
        driver.click("Use folder")
        ok = until("a folder of the page's own is written, listed and read, and kept",
                   lambda: "folder a.txt 11 | in a folder | kept true" in driver.text(), end) and ok
        ok = exported(driver, end) and ok
        ok = view_exported(driver, end) and ok
        ok = still_drawn(driver, end) and ok
        ok = staged(driver, end) and ok
        ok = encoded(driver, end) and ok
        driver.call("POST", "/url", {"url": page})
        until("the page loads again", lambda: "Hello from Odin" in driver.text(), end)
        driver.click("Find folder")
        ok = until("after a reload, the kept folder is found",
                   lambda: "found /opfs/notes" in driver.text(), end) and ok
        ok = followed(driver, end, app) and ok
        errors = [e["message"] for e in driver.call("POST", "/se/log", {"type": "browser"}) or []
                  if e.get("level") == "SEVERE"]
        for e in errors:
            print(f"odin_web_smoke: console: {e}")
        if errors:
            print("odin_web_smoke: FAILED: the page's console has errors")
        if not ok:
            print(f"odin_web_smoke: the page showed: {driver.text()!r}")
        return 0 if ok and not errors else 1
    finally:
        if driver.session:
            try:
                driver.call("DELETE", "")
            except OSError:
                pass
        proc.terminate()
        proc.wait(timeout=10)
        server.terminate()
        server.wait(timeout=10)
        shutil.rmtree(os.path.dirname(app), ignore_errors=True)


def followed(driver, end, app):
    """The app's script followed as it's saved (`ui.video_script_watch`),
    `zgx serve` telling the page each save of the app's copy it follows:
    its compositions listed again, a save that doesn't load said, and the
    next that does listed."""
    ok = until("the page's script is followed",
               lambda: "watching Pulse 80x40, Tone 64x48" in driver.text(), end)
    script = os.path.join(app, "video", "video.luau")
    with open(script) as f:
        source = f.read()

    def save(text):
        with open(script, "w") as f:
            f.write(text)

    save(source.replace("w = 80,", "w = 96,", 1))
    ok = until("a save of it lists its compositions again: Pulse wider",
               lambda: "watching Pulse 96x40, Tone 64x48" in driver.text(), end) and ok
    save("return {")
    ok = until("a save that doesn't load says why", lambda: "watch failed: " in driver.text(), end) and ok
    save(source)
    ok = until("and the next that does is listed",
               lambda: "watching Pulse 80x40, Tone 64x48" in driver.text(), end) and ok
    return ok


def files(driver: Driver, end: float) -> bool:
    """A file picked in the browser's picker read; one saved through the
    save picker's handle, then, with no save picker, downloaded."""
    folder = tempfile.mkdtemp(prefix="odin-web-smoke-")
    picked = os.path.join(folder, "picked.txt")
    with open(picked, "w") as f:
        f.write("from a file")
    # No chooser shows: its files are sent to the page's input, as a
    # person picking them.
    driver.cdp("Page.setInterceptFileChooserDialog", {"enabled": True})
    driver.click("Open file")
    found = driver.call("POST", "/element", {"using": "css selector", "value": "input[data-zgx-files]"})
    driver.call("POST", f"/element/{next(iter(found.values()))}/value", {"text": picked})
    ok = until("a file picked in the browser's file picker reads back",
               lambda: 'read "from a file"' in driver.text(), end)
    # Chromium's save picker, its handle a stand-in recording what is written.
    driver.script("""
        window.written = [];
        window.showSaveFilePicker = async (options) => ({
            name: options.suggestedName,
            getFile: async () => new File([], options.suggestedName),
            createWritable: async () => ({
                seek: async () => {},
                write: async (bytes) => { window.written.push(new TextDecoder().decode(bytes)); },
                close: async () => {},
            }),
        });""")
    driver.click("Save file")
    ok = until("a file saves through the save picker's handle",
               lambda: driver.script("return window.written.join('|')") == "saved by odin"
               and "save failed" not in driver.text(), end) and ok
    driver.cdp("Page.setDownloadBehavior", {"behavior": "allow", "downloadPath": folder})
    driver.script("window.showSaveFilePicker = undefined")
    driver.click("Save file")
    saved = os.path.join(folder, "from-odin.txt")
    ok = until("with no save picker, the file downloads",
               lambda: os.path.exists(saved) and open(saved).read() == "saved by odin", end) and ok
    shutil.rmtree(folder, ignore_errors=True)
    return ok


def windows(driver: Driver, end: float) -> bool:
    """Other windows as panels over the page."""
    panel = "*[@data-layer]"
    def shows(title: str) -> bool:
        return bool(driver.script(f"""
            return [...document.querySelectorAll('[data-layer]')].some(p =>
                p.matches(':popover-open') && p.textContent.includes({json.dumps(title)}));"""))
    driver.click("Open window")
    ok = until("a window the app opens shows as a panel over the page, its content in it",
               lambda: "window open" in driver.text() and shows("Notes inside") and shows("Notes"), end)
    driver.click("Rename", panel + "//button")
    ok = until("its title follows set_window_title", lambda: shows("Renamed notes"), end) and ok
    driver.click("", panel + "//button[@aria-label='Close']")
    ok = until("its close button asks on_close_request, which keeps it open",
               lambda: "close refused" in driver.text() and shows("Notes inside"), end) and ok
    driver.click("Allow close", panel + "//button")
    driver.click("", panel + "//button[@aria-label='Close']")
    ok = until("allowed, it closes, and on_window_closed hears it",
               lambda: "window closed" in driver.text() and not shows("Notes inside"), end) and ok
    driver.click("Settings")
    ok = until("a declared window opens as its state turns true",
               lambda: "settings true" in driver.text() and shows("Settings inside"), end) and ok
    driver.click("", panel + "//button[@aria-label='Close']")
    ok = until("closed by its button, its state turns false",
               lambda: "settings false" in driver.text() and not shows("Settings inside"), end) and ok
    return ok


def video(driver: Driver, end: float) -> bool:
    """Video as a page has it: a WAV among the app's files read, a
    script's compositions listed, and one previewed live."""
    def bar():
        """The width of the composition's bar, which is its frame's."""
        return driver.script("""
            const bar = [...document.querySelectorAll('div')].find(d =>
                getComputedStyle(d).backgroundColor == 'rgb(0, 255, 0)');
            return bar ? Math.round(bar.getBoundingClientRect().width) : null;""")

    def shown():
        m = re.search(r"showing (\d+)", driver.text())
        return int(m.group(1)) if m else None

    ok = until("a WAV among the app's files decodes, is measured and made a WAV again",
               lambda: SOUNDED in driver.text(), end)
    ok = until("a script among the app's files lists its compositions; a format's name reads; "
               "its folder's script starts at video.luau",
               lambda: "compositions Pulse 80x40 60 frames, Tone 64x48 15 frames, webm alpha true, "
               "starts at video.luau" in driver.text(), end) and ok
    ok = until("a composition opens in the page's preview at its first frame",
               lambda: "pulse 0" in driver.text() and "showing 0" in driver.text(), end) and ok
    driver.click("Seek")
    ok = until("sought, it shows that frame, its bar as wide",
               lambda: "pulse 30" in driver.text() and "showing 30" in driver.text()
               and bar() == 30, end) and ok
    driver.click("Play")
    ok = until("playing, its frames follow the page's", lambda: shown() not in (None, 30), end) and ok
    driver.click("Stop")
    time.sleep(0.3)
    stopped = shown()
    time.sleep(0.5)
    ok = until("stopped, it stays", lambda: stopped is not None and shown() == stopped, end) and ok
    return ok


# The exported WebM, read from the page's folder (its origin-private file
# system) and played: its size and length, a frame's colours, and its
# sound decoded.
PLAY_EXPORT = """
const done = arguments[arguments.length - 1];
(async () => {
  try {
    let dir = await navigator.storage.getDirectory();
    dir = await dir.getDirectoryHandle("notes");
    const file = await (await dir.getFileHandle("tone.webm")).getFile();
    const bytes = await file.arrayBuffer();
    const v = document.createElement("video");
    v.muted = true;
    v.src = URL.createObjectURL(file);
    await new Promise((ok, no) => {
      v.onloadeddata = ok;
      v.onerror = () => no("video error " + (v.error && v.error.message));
    });
    v.currentTime = 0.25;
    await new Promise((ok) => (v.onseeked = ok));
    const k = document.createElement("canvas");
    k.width = 64;
    k.height = 48;
    const g = k.getContext("2d");
    g.drawImage(v, 0, 0);
    const px = (x, y) => [...g.getImageData(x, y, 1, 1).data];
    const sound = await new OfflineAudioContext(2, 48000, 48000).decodeAudioData(bytes.slice(0));
    let peak = 0;
    for (const s of sound.getChannelData(0)) peak = Math.max(peak, Math.abs(s));
    window.exportPlayed = {
      bytes: bytes.byteLength, duration: v.duration, width: v.videoWidth, height: v.videoHeight,
      left: px(10, 24), right: px(54, 24), sound: sound.duration, peak,
    };
  } catch (e) {
    window.exportPlayed = { error: String(e) };
  }
  done();
})();
"""


def exported(driver, end):
    """`Tone` rendered to a WebM in the page's folder (`ui.render_video_then`):
    its frames drawn through WebGPU and encoded by WebCodecs, the beep mixed
    in as Opus; played back by the page, 0.5 s of 64x48 frames, red on the
    left and blue on the right, and sounding."""
    driver.click("Export")
    ok = until("a composition renders to a WebM in the page's folder",
               lambda: "exported 15 frames 64x48" in driver.text() or "export failed" in driver.text(), end)
    ok = ok and "exported 15 frames 64x48" in driver.text()
    if not ok:
        return False
    driver.call("POST", "/execute/async", {"script": PLAY_EXPORT, "args": []})
    played = driver.script("return window.exportPlayed") or {}
    print(f"odin_web_smoke: the export plays as {played}")
    left, right = played.get("left") or [0] * 4, played.get("right") or [0] * 4
    return until("it plays back: 0.5 s of 64x48 frames, red on the left and blue on the right, and the beep",
                 lambda: "error" not in played
                 and abs(played["duration"] - 0.5) < 0.05
                 and (played["width"], played["height"]) == (64, 48)
                 and left[0] > 160 and left[2] < 90 and right[2] > 160 and right[0] < 90
                 and played["peak"] > 0.3, end)


READ_VIEW_FRAMES = """
const done = arguments[arguments.length - 1];
(async () => {
  try {
    let dir = await navigator.storage.getDirectory();
    dir = await dir.getDirectoryHandle("notes");
    const middles = [];
    for (const n of [0, 3, 4, 7]) {
      const file = await (await dir.getFileHandle(`shift-000${n}.png`)).getFile();
      const image = await createImageBitmap(file);
      const k = document.createElement("canvas");
      k.width = image.width;
      k.height = image.height;
      const g = k.getContext("2d");
      g.drawImage(image, 0, 0);
      middles.push([...g.getImageData(image.width >> 1, image.height >> 1, 1, 1).data]);
    }
    window.viewFrames = middles;
  } catch (e) {
    window.viewFrames = { error: String(e) };
  }
  done();
})();
"""


def view_exported(driver, end):
    """A view's composition rendered to PNGs in the page's folder
    (`ui.render_view_then`): its sequence, built at one of the page's later
    turns in the composition's stage, shows blue from frame 4 over the red
    before it."""
    driver.click("Export view")
    ok = until("a view's composition renders to PNGs in the page's folder",
               lambda: "view exported 8 frames 16x8" in driver.text() or "view export failed" in driver.text(), end)
    ok = ok and "view exported 8 frames 16x8" in driver.text()
    if not ok:
        return False
    driver.call("POST", "/execute/async", {"script": READ_VIEW_FRAMES, "args": []})
    frames = driver.script("return window.viewFrames") or {}
    print(f"odin_web_smoke: the view's frames 0, 3, 4 and 7 are {frames}")
    red = lambda p: p[0] > 200 and p[2] < 60
    blue = lambda p: p[2] > 200 and p[0] < 60
    return until("its frames are red to frame 3 and blue from frame 4, as its sequence says",
                 lambda: isinstance(frames, list) and red(frames[0]) and red(frames[1])
                 and blue(frames[2]) and blue(frames[3]), end)


def still_drawn(driver, end):
    """A still of `Tone`'s frame 3, no wider than 32 pixels
    (`ui.render_still_then`): drawn through WebGPU, its left red and its
    right blue, and written as a PNG in the page's folder
    (`ui.write_still_png_then`), which the page finds there."""
    driver.click("Still")
    said = "still 32x24 red true blue true, written"
    ok = until("a still is drawn and written as a PNG in the page's folder",
               lambda: said in driver.text() or "still failed" in driver.text(), end)
    if not (ok and said in driver.text()):
        return False
    size = driver.call("POST", "/execute/async", {"script": """
        const done = arguments[arguments.length - 1];
        navigator.storage.getDirectory()
          .then((root) => root.getDirectoryHandle("notes"))
          .then((dir) => dir.getFileHandle("still.png"))
          .then((file) => file.getFile())
          .then((file) => done(file.size), (e) => done(String(e)));""", "args": []})
    print(f"odin_web_smoke: the still's PNG is {size} bytes")
    return isinstance(size, int) and size > 0


def staged(driver, end):
    """A stage and a script's film drawn in the page once its GPU is there
    (`ui.video_gpu_then`, `ui.stage_draw_then`, `ui.film_draw_then`): the
    stage's red box on black, and `Tone`'s frame 3 red on the left and blue
    on the right."""
    driver.click("Stage")
    said = "stage red true black true, film 64x48 red true blue true"
    ok = until("a stage and a script's film draw in the page",
               lambda: said in driver.text() or "stage failed" in driver.text() or "film failed" in driver.text(), end)
    return ok and said in driver.text()


PLAY_JOINED = """
const done = arguments[arguments.length - 1];
(async () => {
  try {
    let dir = await navigator.storage.getDirectory();
    dir = await dir.getDirectoryHandle("notes");
    const file = await (await dir.getFileHandle("joined.webm")).getFile();
    const bytes = await file.arrayBuffer();
    const v = document.createElement("video");
    v.muted = true;
    v.src = URL.createObjectURL(file);
    await new Promise((ok, no) => {
      v.onloadeddata = ok;
      v.onerror = () => no("video error " + (v.error && v.error.message));
    });
    const k = document.createElement("canvas");
    k.width = 64;
    k.height = 48;
    const g = k.getContext("2d");
    const at = async (t) => {
      v.currentTime = t;
      await new Promise((ok) => (v.onseeked = ok));
      g.drawImage(v, 0, 0);
      return [...g.getImageData(32, 24, 1, 1).data];
    };
    // Red then blue in each half.
    const colors = [await at(0.1), await at(0.4), await at(0.6), await at(0.9)];
    const sound = await new OfflineAudioContext(2, 48000, 48000).decodeAudioData(bytes.slice(0));
    let peak = 0;
    for (const s of sound.getChannelData(0)) peak = Math.max(peak, Math.abs(s));
    window.joinedPlayed = { duration: v.duration, colors, peak };
  } catch (e) {
    window.joinedPlayed = { error: String(e) };
  }
  done();
})();
"""


def encoded(driver, end):
    """Frames encoded by the browser into a WebM in the page's folder, and
    that part joined to itself with the beep in place of its sound
    (`ui.start_encode_then`, `ui.encode_frame_then`, `ui.finish_encode_then`,
    `ui.concat_encoded_then`): played back by the page, a second long, red
    then blue in each half, and sounding."""
    driver.click("Encode")
    ok = until("frames encode to a WebM and it joins to itself",
               lambda: "encoded 15 frames, joined" in driver.text() or " failed: " in driver.text(), end)
    if not (ok and "encoded 15 frames, joined" in driver.text()):
        return False
    driver.call("POST", "/execute/async", {"script": PLAY_JOINED, "args": []})
    played = driver.script("return window.joinedPlayed") or {}
    print(f"odin_web_smoke: the joined file plays as {played}")
    red = lambda p: p[0] > 160 and p[2] < 90
    blue = lambda p: p[2] > 160 and p[0] < 90
    c = played.get("colors") or [[0] * 4] * 4
    return ("error" not in played and abs(played["duration"] - 1.0) < 0.06
            and red(c[0]) and blue(c[1]) and red(c[2]) and blue(c[3]) and played["peak"] > 0.3)


def scene(driver: Driver, end: float) -> bool:
    """The 3D scene as the page shows it: a screenshot of its canvas (a
    copy of the canvas itself is empty once presented), decoded by the
    page, its middle the cube's red and its corner the background's gray."""
    def pixels():
        box = driver.script("""
            const canvas = document.querySelector('canvas[aria-label="A red cube"]');
            if (!canvas || !canvas.width) return null;
            canvas.scrollIntoView({block: 'center'});
            const r = canvas.getBoundingClientRect();
            // The capture's clip is in the document's coordinates.
            return [r.x + scrollX, r.y + scrollY, r.width, r.height];""")
        if not box:
            return None
        x, y, width, height = box
        shot = driver.cdp("Page.captureScreenshot", {"format": "png", "clip": {
            "x": x, "y": y, "width": width, "height": height, "scale": 1}})["data"]
        return driver.call("POST", "/execute/async", {"script": """
            const [png, done] = arguments;
            const image = new Image();
            image.onload = () => {
                const copy = document.createElement('canvas');
                copy.width = image.width;
                copy.height = image.height;
                const g = copy.getContext('2d');
                g.drawImage(image, 0, 0);
                const at = (x, y) => [...g.getImageData(x, y, 1, 1).data];
                done([at(image.width >> 1, image.height >> 1), at(2, 2)]);
            };
            image.onerror = () => done(null);
            image.src = 'data:image/png;base64,' + png;""", "args": [shot]})

    def drawn() -> bool:
        seen = pixels()
        if not seen:
            return False
        (r, g, b, a), corner = seen
        red = a == 255 and r > 100 and r > 2 * g and r > 2 * b
        gray = corner[3] == 255 and all(abs(c - 0x20) <= 12 for c in corner[:3])
        return red and gray

    ok = until("a 3D scene draws through WebGPU: its red cube in the middle, its background around",
               drawn, end)
    if not ok:
        print(f"odin_web_smoke: the scene's canvas: {pixels()}")
    return ok


def _ready(driver: Driver) -> bool:
    try:
        return bool(driver.call("GET", "/status").get("ready"))
    except OSError:
        return False


if __name__ == "__main__":
    sys.exit(main())
