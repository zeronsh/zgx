---
section: performance
---
- **An Odin page is 0.47 MB smaller, gzipped** (`bindings/odin/web/build.sh`): with binaryen's `wasm-opt` on the `PATH` (or `WASM_OPT` naming it), the module is optimized for size and its function names, which only stack traces read, are dropped. The hello app's page goes from 7.43 to 6.95 MB gzipped (19.7 to 16.7 MB raw) and reaches its first text in 48 ms instead of 53 (median of 9 local loads). `WASM_OPT=` keeps the names for debugging.
