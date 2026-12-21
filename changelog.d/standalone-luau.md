---
section: added
---
- **`zgx build --standalone` ships a Luau desktop app with its runtime.** It makes a macOS `.app` or a folder with a launcher on Windows and Linux. The tool downloads and checks the matching release once per target, or takes a local `zgx-app` with `--runtime`. A Luau-only build needs no Rust toolchain. [Packaging](docs/modules.md#standalone-desktop-apps)
