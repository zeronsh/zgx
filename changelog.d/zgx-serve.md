---
section: added
---
- **`zgx serve`.** It serves a page's site (`bindings/odin/web/build.sh`'s folder) to this machine alone (`--host`, which warns that the app's files are then readable from the network, and `--port` otherwise), and nothing outside the site and the app's folder (no `..`, `%2e%2e`, absolute path or link leading out) and follows the app's folder the page was built from as it's saved, with the same system file events `zgx run` uses, so nothing polls. Each change goes to the page as a server-sent event at `/__zgx/changes`, with the changed files at `/__zgx/files/`. Each HTML page is served with `globalThis.zgxServe` set, which tells the page it may subscribe.
