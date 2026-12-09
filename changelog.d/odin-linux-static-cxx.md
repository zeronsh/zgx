---
section: changed
---
- **Odin's Linux library holds its C++ runtime** (`bindings/odin/build.sh`, vendored mlua-sys): the script engine's libstdc++ is linked in statically on Linux (`ZGX_STATIC_CXX`), so the prebuilt library, video included, runs where no libstdc++.so is installed, and an app links no C++ runtime for it. Its shared library neither needs libstdc++.so nor exports its symbols.
