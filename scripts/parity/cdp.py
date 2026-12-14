"""Chrome's headless shell driven over the DevTools protocol, for what its
command line can't set: a page's generic font families (`Page.setFontFamilies`).

The headless shell's generic families aren't desktop Chrome's. On macOS its
sans-serif is Arial and its standard and serif fonts are Times New Roman,
where desktop Chrome's are Helvetica and Times. Its profile's preferences
don't change them. So `run.py` draws each page on macOS here, with the
families desktop Chrome gives (`MAC_FAMILIES`), and its pictures and
geometry are desktop Chrome's.

Standard library only: one pipe each way (`--remote-debugging-pipe`), each
message JSON ending in a NUL.
"""
import base64
import json
import math
import os
import platform
import subprocess
import time

# How long a page runs before it is captured, in virtual time: run.py's
# `--virtual-time-budget`.
BUDGET_MS = 2000

# Desktop Chrome's generic families on macOS (chrome/app/resources/
# locale_settings_mac.grd, registered by chrome/browser/ui/prefs/
# prefs_tab_helper.cc). A list starting with a comma is resolved to the
# first family installed, as Chrome resolves it (`resolve`).
MAC_FAMILIES = {
    "standard": "Times",
    "fixed": "Menlo",
    "serif": "Times",
    "sansSerif": "Helvetica",
    "cursive": "Apple Chancery",
    "fantasy": "Papyrus",
    "math": "STIX Two Math",
}
MAC_SCRIPT_FAMILIES = {
    "Jpan": {
        "standard": "Hiragino Kaku Gothic ProN",
        "fixed": ",Osaka,BIZ UDGothic,Menlo",
        "serif": "Hiragino Mincho ProN",
        "sansSerif": "Hiragino Kaku Gothic ProN",
    },
    "Hang": {
        "standard": "Apple SD Gothic Neo",
        "serif": "AppleMyungjo",
        "sansSerif": "Apple SD Gothic Neo",
    },
    "Hans": {
        "standard": ",PingFang SC,STHeiti",
        "serif": "Songti SC",
        "sansSerif": ",PingFang SC,STHeiti",
        "cursive": "Kaiti SC",
    },
    "Hant": {
        "standard": ",PingFang TC,Heiti TC",
        "serif": "Songti TC",
        "sansSerif": ",PingFang TC,Heiti TC",
        "cursive": "Kaiti TC",
    },
    "Deva": {
        "standard": "Devanagari MT",
        "fixed": "Menlo",
        "serif": "Devanagari MT",
        "sansSerif": "Kohinoor Devanagari",
    },
    "Aran": {
        "standard": "Noto Nastaliq Urdu",
        "serif": "Noto Nastaliq Urdu",
        "sansSerif": "Noto Nastaliq Urdu",
    },
}


def installed_families():
    """The font families installed here, as AppKit lists them."""
    script = (
        "ObjC.import('AppKit');"
        "ObjC.deepUnwrap($.NSFontManager.sharedFontManager.availableFontFamilies).join('\\n')"
    )
    found = subprocess.run(
        ["osascript", "-l", "JavaScript", "-e", script], capture_output=True, text=True, check=True
    ).stdout
    return set(found.splitlines())


def resolve(families, installed):
    """`families` with each comma list taken as its first family installed
    (none of them: left out, as Chrome leaves the setting empty)."""
    out = {}
    for generic, name in families.items():
        if name.startswith(","):
            name = next((n for n in name.split(",") if n and n in installed), "")
        if name:
            out[generic] = name
    return out


def mac_font_families():
    """`Page.setFontFamilies`' parameters for desktop Chrome's macOS families."""
    installed = installed_families()
    return {
        "fontFamilies": resolve(MAC_FAMILIES, installed),
        "forScripts": [
            {"script": script, "fontFamilies": resolve(families, installed)}
            for script, families in MAC_SCRIPT_FAMILIES.items()
        ],
    }


# A page holding this asks for classic scrollbars, always shown.
CLASSIC_MARK = "<!-- zgx-parity: classic scrollbars -->"


def asks_classic(page):
    """Whether `page` asks for classic scrollbars (`CLASSIC_MARK`)."""
    with open(page, encoding="utf-8") as f:
        return CLASSIC_MARK in f.read()


def classic_target(page):
    """The last words of the shell's command line for `page`: on macOS, for
    a page asking for classic scrollbars, AppKit's own default for them as
    its argument domain takes one (`-AppleShowScrollBars Always`: nothing
    is written to any setting), in place of the first page (Chrome takes a
    word after it as a second page, which headless refuses); otherwise
    `about:blank`."""
    if platform.system() == "Darwin" and asks_classic(page):
        return ("-AppleShowScrollBars", "Always")
    return ("about:blank",)


# Linux's and Windows' headless shell draws classic scrollbars: its overlay
# ones are off there (`kOverlayScrollbar`, disabled by default; enabled, its
# "device" mode follows a system setting it doesn't read). Forced on, it
# draws its overlay scrollbar, as zgx does where scrollbars may hide.
OVERLAY_FLAGS = ["--enable-features=OverlayScrollbar:mode/overlay"]


def scrollbar_flags(page):
    """The shell's flags for `page`'s scrollbars: overlay ones on Linux and
    Windows unless it asks for classic ones (macOS's are overlay already)."""
    if platform.system() in ("Linux", "Windows") and not asks_classic(page):
        return OVERLAY_FLAGS
    return []


class Page:
    """One headless shell showing one page, `width` by `height` at `scale`."""

    def __init__(self, chrome, flags, width, height, scale, target=("about:blank",)):
        """`target`: the command line's last words, the page it opens first
        (`classic_target` on a page asking for classic scrollbars)."""
        # Chrome reads commands on its fd 3 and writes on its fd 4.
        to_chrome_r, self.to_chrome = os.pipe()
        self.from_chrome, from_chrome_w = os.pipe()

        def fds():
            # Both copied first: either may be 3 or 4 already.
            read, write = os.dup(to_chrome_r), os.dup(from_chrome_w)
            os.dup2(read, 3)
            os.dup2(write, 4)

        self.process = subprocess.Popen(
            [
                chrome,
                "--remote-debugging-pipe",
                f"--window-size={int(float(width))},{int(float(height))}",
                f"--force-device-scale-factor={scale}",
                *flags,
                *target,
            ],
            preexec_fn=fds,
            pass_fds=(3, 4),
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        os.close(to_chrome_r)
        os.close(from_chrome_w)
        self.size = (float(width), float(height), float(scale))
        self.buffer = b""
        self.next_id = 0
        self.events = []
        targets = self.call("Target.getTargets")["targetInfos"]
        page = next(t for t in targets if t["type"] == "page")
        self.session = self.call("Target.attachToTarget", targetId=page["targetId"], flatten=True)[
            "sessionId"
        ]
        self.call("Page.enable", session=True)

    def call(self, method, session=False, **params):
        self.next_id += 1
        message = {"id": self.next_id, "method": method, "params": params}
        if session:
            message["sessionId"] = self.session
        os.write(self.to_chrome, json.dumps(message).encode() + b"\0")
        while True:
            reply = self.read()
            if reply.get("id") == self.next_id:
                if "error" in reply:
                    raise RuntimeError(f"{method}: {reply['error']}")
                return reply.get("result", {})
            self.events.append(reply)

    def read(self):
        while b"\0" not in self.buffer:
            chunk = os.read(self.from_chrome, 1 << 16)
            if not chunk:
                raise RuntimeError("Chrome closed its pipe")
            self.buffer += chunk
        message, self.buffer = self.buffer.split(b"\0", 1)
        return json.loads(message)

    def wait_for(self, method, timeout=30.0):
        deadline = time.monotonic() + timeout
        while True:
            for i, event in enumerate(self.events):
                if event.get("method") == method:
                    del self.events[i]
                    return event
            if time.monotonic() > deadline:
                raise RuntimeError(f"no {method} in {timeout} s")
            self.events.append(self.read())

    def show(self, url, families=None):
        """Load `url` with `families` set, wait until its fonts are loaded,
        then run it in virtual time to `BUDGET_MS` past its start, as
        `--virtual-time-budget` does: a page's own timers (a scene scrolling
        its views at 1.9 s, so their overlay scrollbars show) run as they do
        under `--screenshot`, without waiting for them in real time. (Set
        before the navigation, waiting for it, the policy left the page
        unloaded.)"""
        if families:
            self.call("Page.setFontFamilies", session=True, **families)
        self.call("Page.navigate", session=True, url=url)
        self.wait_for("Page.loadEventFired")
        started = self.evaluate("document.fonts.ready.then(() => performance.now())")
        self.call(
            "Emulation.setVirtualTimePolicy",
            session=True,
            policy="pauseIfNetworkFetchesPending",
            budget=max(BUDGET_MS - started, 0),
        )
        self.wait_for("Emulation.virtualTimeBudgetExpired")

    def evaluate(self, expression):
        result = self.call(
            "Runtime.evaluate",
            session=True,
            expression=expression,
            awaitPromise=True,
            returnByValue=True,
        )
        if "exceptionDetails" in result:
            raise RuntimeError(f"{expression}: {result['exceptionDetails']}")
        return result["result"].get("value")

    def screenshot(self):
        """The page as `--screenshot` takes it: whole device pixels, a size
        between them rounded to the nearest (265 points at 1.25x are 331
        pixels, where the protocol's own capture takes 332; 150 are 188)."""
        width, height, scale = self.size
        clip = {
            "x": 0,
            "y": 0,
            "width": math.floor(width * scale + 0.5) / scale,
            "height": math.floor(height * scale + 0.5) / scale,
            "scale": 1,
        }
        shot = self.call("Page.captureScreenshot", session=True, format="png", clip=clip)
        return base64.b64decode(shot["data"])

    def close(self):
        try:
            self.call("Browser.close")
        except (RuntimeError, OSError):
            pass
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.kill()
        os.close(self.to_chrome)
        os.close(self.from_chrome)
