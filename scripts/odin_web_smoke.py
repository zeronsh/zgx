#!/usr/bin/env python3
"""An Odin app in a page, in headless Chrome: bindings/odin/tests/web built
for a page (bindings/odin/web/build.sh) shows its text and an f16 round
trip's result, a press of its button counts, its messages come from the
locale files build.sh put in the page, in English and then in French, and
work it gave `ui.background` ran after its `main` returned and posted back,
and a PNG decodes to its size and straight RGBA pixels.

    python3 scripts/odin_web_smoke.py <site>

The site is served from here, and Chrome driven by chromedriver
(`CHROMEDRIVER`, else the one on PATH; `CHROME` names the browser, else
chromedriver finds one). Each check is printed; any failing, or an error
in the page's console, exits 1."""

import functools
import http.server
import json
import os
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.request

DEADLINE = int(os.environ.get("ODIN_WEB_SMOKE_DEADLINE", 120))  # seconds, for the whole run


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Quiet(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript"}

    def log_message(self, *_):
        pass


def serve(site: str) -> int:
    port = free_port()
    handler = functools.partial(Quiet, directory=site)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return port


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
    page = f"http://127.0.0.1:{serve(site)}/"
    port = free_port()
    proc = subprocess.Popen([chromedriver, f"--port={port}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    driver = Driver(port)
    try:
        if not until("chromedriver answers", lambda: _ready(driver), end):
            return 1
        options = {"args": ["--headless=new", "--no-sandbox", "--disable-gpu"]}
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
        if ok:
            driver.click("Add one")
            ok = until("a press of its button counts", lambda: "Clicked 1 times" in driver.text(), end)
        ok = until("its locales folder loads in the page", lambda: "i18n ok" in driver.text(), end) and ok
        ok = until("a message formats from en.json", lambda: "Messages from 2 files" in driver.text(), end) and ok
        if ok:
            driver.click("Français")
            ok = until("asked for French, it formats from fr.json",
                       lambda: "Messages de 2 fichiers" in driver.text(), end)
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


def _ready(driver: Driver) -> bool:
    try:
        return bool(driver.call("GET", "/status").get("ready"))
    except OSError:
        return False


if __name__ == "__main__":
    sys.exit(main())
