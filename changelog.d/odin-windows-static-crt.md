---
section: changed
---
- **Odin's Windows library is built on the static C runtime** (`bindings/odin/build.sh`): MSVC's `/MT`, the runtime Odin links every app with (`libcmt`), so the library links with Odin's linker, which never loads `msvcrt.lib` a `/MD` build asks for and left its `__imp_` calls unresolved. The package names the C and C++ libraries it needs (`libucrt`, `libvcruntime`, `libcpmt`).
