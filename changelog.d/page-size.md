---
section: changed
---
- **A page is smaller.** The library for a page (`bindings/odin/build.sh --web`) is built as Cargo.toml's new `web` profile: the whole program optimized as one unit, the crates a page runs hot for speed and the rest for size, with `image`'s own JPEG decoder (a second zune-jpeg, never called) no longer linked. The hello page with 3D scenes and video rendering goes from 7.85 to 7.30 MB gzipped, and the Luau table benchmark is as fast. `ZGX_C_PROFILE=web-small` builds it all for size: 4.96 MB, starting sooner, with a script building its interface about 10% slower.
