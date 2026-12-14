"""Chrome's headless shell driven over the DevTools protocol, for what its
command line can't set: a page's generic font families (`Page.setFontFamilies`).

The headless shell's generic families aren't desktop Chrome's. On macOS its
sans-serif is Arial and its standard and serif fonts are Times New Roman,
where desktop Chrome's are Helvetica and Times. Its profile's preferences
don't change them. So `run.py` draws each page on macOS here, with the
families desktop Chrome gives (`MAC_FAMILIES`), and its pictures and
geometry are desktop Chrome's.

Chrome itself (`run.py --chrome-itself`) is driven here on every platform:
its window keeps the least size of a browser's (500 wide on macOS) and its
frame, so a page's size and scale are set over the protocol
(`Emulation.setDeviceMetricsOverride`), not by the window.

Standard library only: one pipe each way (`--remote-debugging-pipe`, on
Windows the handles `--remote-debugging-io-pipes` names), each message JSON
ending in a NUL.
"""
import base64
import json
import math
import os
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


class Page:
    """One headless Chrome showing one page, `width` by `height` at `scale`:
    the shell's window, or with `viewport` the page itself (Chrome itself)."""

    def __init__(self, chrome, flags, width, height, scale, viewport=False):
        # Chrome reads commands on its fd 3 and writes on its fd 4; on
        # Windows, on the two handles --remote-debugging-io-pipes names.
        to_chrome_r, self.to_chrome = os.pipe()
        self.from_chrome, from_chrome_w = os.pipe()
        command = [
            chrome,
            "--remote-debugging-pipe",
            f"--window-size={int(float(width))},{int(float(height))}",
            f"--force-device-scale-factor={scale}",
            *flags,
        ]
        if os.name == "nt":
            import msvcrt

            handles = [msvcrt.get_osfhandle(to_chrome_r), msvcrt.get_osfhandle(from_chrome_w)]
            for handle in handles:
                os.set_handle_inheritable(handle, True)
            info = subprocess.STARTUPINFO()
            info.lpAttributeList = {"handle_list": handles}
            self.process = subprocess.Popen(
                [*command, f"--remote-debugging-io-pipes={handles[0]},{handles[1]}", "about:blank"],
                startupinfo=info,
                close_fds=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        else:

            def fds():
                # Both copied first: either may be 3 or 4 already.
                read, write = os.dup(to_chrome_r), os.dup(from_chrome_w)
                os.dup2(read, 3)
                os.dup2(write, 4)

            self.process = subprocess.Popen(
                [*command, "about:blank"],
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
        # A page attached to here isn't focused, as `--screenshot`'s is: a
        # focused field drew no caret (`field_caret`).
        self.call("Emulation.setFocusEmulationEnabled", session=True, enabled=True)
        if viewport:
            # Chrome itself keeps its window's least size (500 wide on
            # macOS) and its frame: the page's own size and scale are set
            # here instead, as the shell's window gives them.
            self.call(
                "Emulation.setDeviceMetricsOverride",
                session=True,
                width=int(float(width)),
                height=int(float(height)),
                deviceScaleFactor=float(scale),
                mobile=False,
            )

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
        # A caret held lit: in real time it blinks, and was out when taken.
        self.evaluate(
            "document.head.append(Object.assign(document.createElement('style'),"
            " {textContent: '* { caret-animation: manual }'}))"
        )
        started =self.evaluate("document.fonts.ready.then(() => performance.now())")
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
        def capture():
            shot = self.call("Page.captureScreenshot", session=True, format="png", clip=clip)
            return base64.b64decode(shot["data"])

        shot = capture()
        # An image decoded ahead at the size it's drawn (Chrome's
        # SpeculativeImageDecodes) can land after virtual time ends, and the
        # page then shows its first frame's filtering: a page with images is
        # taken until two shots a quarter of a second apart agree, as it
        # stays (images_smoothing at 2x, one run in four on macOS).
        if self.evaluate("document.images.length"):
            for _ in range(8):
                time.sleep(0.25)
                again = capture()
                if again == shot:
                    break
                shot = again
        return shot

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
