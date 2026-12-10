---
section: changed
---
- **Odin: the library is found in the `foreign` collection**, one folder per platform: `-collection:foreign=<folder>` in place of `-collection:native=<folder>`, holding `zgx/<platform>/static/` and `zgx/<platform>/shared/` (`linux-amd64`, `macos-arm64`, …). `bindings/odin/build.sh` writes that layout (into `bindings/odin/zgx/foreign` by default), and a missing library says where it was looked for. `-define:ZGX_LIB=<file>` names the library file itself.
