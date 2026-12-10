---
section: added
---
- **Odin: zgx is an opm package.** `zgx = { git = "https://github.com/zeronsh/zgx", subdir = "bindings/odin/zgx", version = "v<version>" }` in an app's `odin.toml`, then `import ui "libs:zgx"`: opm installs the package and the prebuilt library of this platform from the release of that version, pinning every platform's archive by its digest. Nothing else is needed: no Rust, no checkout. A checkout links its own build instead (`opm link zgx <zgx>/bindings/odin/zgx`, after `bindings/odin/build.sh`, which now fills `bindings/odin/zgx/foreign` by default). CI installs it this way from the archive it builds and runs an app against it (`scripts/odin_package_check.sh`).
