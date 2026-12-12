---
section: added
---
- **`zgx serve`.** It serves a page's site (`bindings/odin/web/build.sh`'s folder) to this machine alone (`--host`, `--port` otherwise) and follows the app's folder the page was built from as it's saved, with the same system file events `zgx run` uses, so nothing polls. Each change goes to the page as a server-sent event at `/__zgx/changes`, with the changed files at `/__zgx/files/`. Each HTML page is served with `globalThis.zgxServe` set, which tells the page it may subscribe.
