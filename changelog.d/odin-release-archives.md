---
section: added
---
- **Odin: release archives of zgx's library**, `zgx-foreign-<platform>.tar.gz` (`.zip` on Windows), built with the release's profile and carrying the licences of everything they hold (`THIRD-PARTY.md`). Unpacked into a folder, they are all an Odin app needs: no Rust, with or without opm (`bindings/odin/README.md`). The shared library is found by `@rpath` on macOS and by its SONAME on Linux.
