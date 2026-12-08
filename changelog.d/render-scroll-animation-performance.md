---
section: performance
---
- **Faster scrolling, glass compositing, animations, and geometry updates** (zgx, zgx-text, zgx-gpu, zgx-desktop, zgx-components, zgx-script):
  - `Scene::layer_items_painted_within` and precomputed `BandStrips` paint reaches skip non-painting containers and out-of-band items during GPU draws, and `Scene::outside_own_fades` walks down from marked roots instead of up every painted item's ancestors (`scroll-glass` steady-state GPU paint down ~44%, total down ~21%).
  - `Scene::write_transform_and_effects` marks moved leaf bounds in a single damage pass (`move_and_effect_leaf`), and `Slot::anchored` plus `OffsetPass` keep scroll/visibility anchors across unrelated style writes and mounts while `Ui::observe_window` keeps offscreen ancestor-virtualized lists idle across scroll frames (`anime` down ~10%, `style` down ~9%).
  - `GpuRenderer` shares linear samplers, caches pass scissor/source bindings, uses in-place/bounded-slack `splice` without tail shifts, coalesces dirty spans for discrete-GPU staging, and drives canvas tile deadlines with a condvar min-heap.
  - `zgx-text` packs scalar `FontStyle` keys and caps macOS `CoreText` face caches; `zgx-script` batches `ui.resource`/`ui.paged` state updates, uses single-task debouncing, skips `watch()` for static bundles, reuses `ui.sorted` scratch storage, and avoids unpacking folded lists across `lower`, `motion`, `windows`, and `estimate`.
