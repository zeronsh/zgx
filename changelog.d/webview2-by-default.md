---
section: changed
---
- **Luau and Odin apps show web pages on Windows** (zgx-run, zgx-c): both turn on zgx-desktop's `webview2` by default, as they do `webkitgtk` for Linux, so `ui.webview` and Odin's `webview` are WebView2 pages there instead of placeholders. They use the WebView2 runtime Windows 11 ships (Windows 10 has it with Edge); where it is missing, pages stay placeholders. The loader is linked in: zgx_c.dll grows by about 0.5 MB (50.6 to 51.0 MB) and loads no other DLL. `--no-default-features` leaves it out.
