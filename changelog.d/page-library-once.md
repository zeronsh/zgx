---
section: fixed
---
- **The C and C++ libraries go into a page's static library once** (`crates/zgx-dom/luau-env.sh`, `bindings/odin/build.sh --web`): they were bundled into every crate built for wasm32, so Odin's page library carried about 71 copies of each, 376 MB in 64,176 members, and one more crate ran it past the 65,535 members rustc's archive writer can index (a compiler panic). They are now linked where a module is (`-bundle`), and build.sh adds them once: 72 MB in 2,198 members. zgx-dom's browser tests link them as before.
