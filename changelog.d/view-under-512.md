---
section: performance
---
- **A view is 496 bytes, from 600** (zgx): its interaction variants are boxed, made the first time one is set, and `disabled`, `events` and `focusable` are in its boxed rare fields. Counted over every view the gate's scenes mount, these are set on few views (variants on 3–9% of an app's, most of pointer-move's rows alone). A view moves whole through every builder call and level of mounting, and under 512 bytes each move copies 128 bytes fewer: across the gate's 8 heap shifts, pointer-move-icons is 1.26% fewer instructions, micro-vscroll-variable-luau 1.22%, micro-state-c 1.03%, mount-composed 0.95%.
